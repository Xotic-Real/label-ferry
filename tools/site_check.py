#!/usr/bin/env python3
"""Checks a built site from the outside, the way a browser, a crawler and a careful reader would.

It shares no code with the generator. It parses every page with a strict HTML5 parser, follows every link and
fragment, and checks the promises that the site makes: no script on any page but the one with the tool, a policy
there that names exactly that script and allows no connection, a module without imports, a Markdown copy that says
what the page says, and a head that tells a program what the page tells a reader. It also holds the site to its
own rules about words: it never calls itself verified or secure, and it names the language that it is written in on
the About page only, with the sentence that it isn't affiliated with that language's maker.

With --published, for the build that readers are to see, it also refuses anything that would hide the site: a page
that tells search engines to stay away, a robots.txt that does, or a sitemap that lacks a page.

Usage: python3 tools/site_check.py BUILT_FOLDER BASE_URL [--published]
"""
import base64
import collections
import csv
import hashlib
import json
import pathlib
import posixpath
import re
import sys
import xml.etree.ElementTree as ElementTree
from urllib.parse import urlsplit

import html5lib
from bs4 import BeautifulSoup

LIMIT = 50_000
CLAIMS = re.compile(r"\b(verified|guaranteed|guarantees|official|officially|certified|secure|secured|securely|authoritative|trustless|unhackable)\b", re.IGNORECASE)
TRACKING = re.compile(r"\b(no tracking|tracking-free|tracker-free|doesn't track|don't track|never tracks?)\b", re.IGNORECASE)
NAMES = re.compile(r"\b(?:anthropic|claude|rattle|antt)", re.IGNORECASE)
NAMED_IN = ("about/index.html", "about/index.md", "llms-full.txt")
KINDS = (".html", ".md", ".txt", ".xml", ".json", ".csv", ".css", ".svg", "_headers", ".nojekyll")
TEXT = KINDS[:-1]
LICENCE = "https://creativecommons.org/licenses/by/4.0/"
# The two files with the tool in them: the front page, and the copy to use without the internet.
TOOL = ("index.html", "label-ferry.html")
POLICY = "default-src 'none'; style-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'"
TOOL_POLICY = re.compile(
    r"default-src 'none'; script-src 'sha256-([A-Za-z0-9+/=]{44})' 'wasm-unsafe-eval'; style-src 'sha256-([A-Za-z0-9+/=]{44})'; "
    r"img-src data:; connect-src 'none'; worker-src 'none'; base-uri 'none'; form-action 'none'"
)
OWN = ("about", "changes", "offline", "privacy", "sources", "support", "terms")
ROBOTS = "User-agent: *\nContent-Signal: search=yes, ai-input=yes, ai-train=yes\nAllow: /\n\nSitemap: {}/sitemap.xml\n"
# What stands in the front page's Markdown copy in place of the tool.
STAND_IN = re.compile(r"(?ms)^\*\*To use the tool,\*\* open its web page.*?without the internet\.$")


def repository(base):
    found = re.fullmatch(r"https://([a-z0-9-]+)\.github\.io(?:/([a-z0-9._-]+))?", base)
    return f"https://github.com/{found[1]}/{found[2] or found[1] + '.github.io'}" if found else None


def tokens(text):
    return collections.Counter(re.findall(r"[^\W_]+", text))


def without_frame(text):
    """A Markdown copy without the lines that only the copy has: where the page and the index are."""
    return re.sub(r"\n(?:Updated|Web page)[^\n]*\n\nIndex of every page[^\n]*\n", "\n", STAND_IN.sub("", text), count=1)


def twin_tokens(text):
    text = re.sub(r"!?\[((?:\\.|[^\]\\])*)\]\([^)]*\)", r"\1", without_frame(text))
    text = re.sub(r"(?m)^```\w*$|^\|(?: *:?-+:? *\|)+$", "", text)
    return tokens(re.sub(r"(?m)^\d+\. ", "", text).replace("\\", ""))


def twin_links(text):
    found = re.findall(r"\[((?:\\.|[^\]\\])*)\]\(([^)\s]*)\)", without_frame(text))
    return collections.Counter((re.sub(r"\\(.)", r"\1", shown).replace("**", ""), address) for shown, address in found)


def imports_of(module):
    """The size of a WebAssembly module's list of imports, or None if it has no such list."""
    assert module[:8] == b"\0asm\1\0\0\0"
    at = 8
    while at < len(module):
        kind, at = module[at], at + 1
        size = shift = 0
        while True:
            byte, at = module[at], at + 1
            size |= (byte & 127) << shift
            shift += 7
            if byte < 128:
                break
        if kind == 2:
            return size
        at += size
    return None


def check_tool(name, soup, problems):
    policy = TOOL_POLICY.fullmatch(soup.find("meta", attrs={"http-equiv": "Content-Security-Policy"})["content"])
    scripts = [tag for tag in soup.find_all("script") if tag.get("type") != "application/ld+json"]
    styles = soup.find_all("style")
    if not policy or len(scripts) != 1 or len(styles) != 1 or scripts[0].attrs or styles[0].attrs:
        return problems.append(f"{name}: it should have one script and one style in itself, and a policy that names them")
    for tag, said in ((scripts[0], policy[1]), (styles[0], policy[2])):
        if base64.b64encode(hashlib.sha256(tag.string.encode()).digest()).decode() != said:
            problems.append(f"{name}: the policy names another <{tag.name}> than the one in the page")
    if re.search(r"@import|url\s*\(", styles[0].string):
        problems.append(f"{name}: its style asks for another file")
    script = scripts[0].string
    for word in ("fetch(", "XMLHttpRequest", "WebSocket", "sendBeacon", "EventSource", "localStorage", "sessionStorage", "indexedDB", "document.cookie", "innerHTML", "outerHTML", "insertAdjacentHTML", "eval(", "new Function", "importScripts", "http:", "https:", "window.open", "location."):
        if word in script:
            problems.append(f"{name}: its script has {word!r} in it, which the tool has no use for")
    module = base64.b64decode(re.search(r'const MODULE = "([A-Za-z0-9+/=]+)"', script)[1])
    if imports_of(module) is not None:
        problems.append(f"{name}: the module has imports, so it could do more than compute")


def main():
    published = "--published" in sys.argv
    root, base = [argument for argument in sys.argv[1:] if argument != "--published"]
    root, base = pathlib.Path(root), base.rstrip("/")
    problems = []
    files = {str(path.relative_to(root)) for path in root.rglob("*") if path.is_file()}
    pages = sorted(name for name in files if name.endswith(".html"))
    own = repository(base)
    known = {"creativecommons.org", "github.com"}
    with open(root / "data/sources.csv", newline="") as record:
        known |= {urlsplit(row[column]).netloc for row in csv.DictReader(record) for column in ("address", "document")}

    def exists(path):
        path = path.lstrip("/")
        return (path + "index.html" if path == "" or path.endswith("/") else path) in files

    parsed, ids = {}, {}
    for name in pages:
        raw = (root / name).read_bytes().decode("utf-8")
        try:
            html5lib.HTMLParser(strict=True).parse(raw)
        except Exception as error:  # the strict parser raises on the first error
            problems.append(f"{name}: not valid HTML: {error}")
        soup = parsed[name] = BeautifulSoup(raw, "html5lib")
        found = [tag["id"] for tag in soup.find_all(id=True)]
        ids[name] = set(found)
        if len(found) != len(set(found)):
            problems.append(f"{name}: an id is used twice")
        for tag in "main article section header footer nav h1 h2 h3 p ul ol li table tr td th a fieldset label button".split():
            opened, closed = len(re.findall(rf"<{tag}[ >]", raw.split("<script>")[0])), raw.split("<script>")[0].count(f"</{tag}>")
            if opened != closed:
                problems.append(f"{name}: it opens <{tag}> {opened} times and closes it {closed} times")

    home = parsed["index.html"].find("title").get_text().partition(":")[0]
    titles = collections.Counter(soup.find("title").get_text() for soup in parsed.values())
    everything = (root / "llms-full.txt").read_text()
    index = (root / "llms.txt").read_text()
    for name in pages:
        soup = parsed[name]
        here = "/" + name.removesuffix("index.html")
        copy = name == "label-ferry.html"
        if name in TOOL:
            check_tool(name, soup, problems)
        else:
            if soup.find("meta", attrs={"http-equiv": "Content-Security-Policy"})["content"] != POLICY:
                problems.append(f"{name}: its content security policy should be {POLICY}")
            if any(tag.get("type") != "application/ld+json" for tag in soup.find_all("script")) or soup.find("style"):
                problems.append(f"{name}: has a script or a style in it")
        if soup.find(style=True) or any(key.startswith("on") for tag in soup.find_all(True) for key in tag.attrs):
            problems.append(f"{name}: has a style or a handler as an attribute, which its policy would block")
        for tag in soup.find_all(["img", "link", "iframe", "object", "embed", "video", "audio", "source"]):
            address = tag.get("src") or tag.get("href") or ""
            if tag.name == "link" and " ".join(tag.get("rel", [])) in ("canonical", "alternate", "describedby"):
                continue
            if name in TOOL and not address.startswith("data:") or re.match(r"[a-z][a-z0-9+.-]*:|//", address) and not address.startswith((base + "/", "data:")):
                problems.append(f"{name}: loads {address[:80]}")
        if len(soup.find_all("h1")) != 1 or soup.find("html").get("lang") != "en-AU":
            problems.append(f"{name}: should have one h1, and say that it is in Australian English")
        title = soup.find("title").get_text()
        heading = soup.find("h1").get_text().strip()
        if titles[title] > 1 or not copy and title not in (f"{heading} | {home}", f"{home}: {heading}"):
            problems.append(f"{name}: its title is '{title}', and its heading is '{heading}'")
        if re.search(r"\*\*|\]\(|\{\{", soup.find("body").get_text().split("const MODULE")[0]):
            problems.append(f"{name}: a mark of its source is left in its text")
        robots = soup.find("meta", attrs={"name": "robots"})
        originals = [link["href"] for link in soup.find_all("link", rel="canonical")]
        if originals != ([f"{base}/"] if copy else [] if robots else [base + here]):
            problems.append(f"{name}: it names {originals} as the original")
        if published and bool(robots) != (name in ("404.html", "label-ferry.html")):
            problems.append(f"{name}: it should {'not ' * (not robots)}be left to search engines")
        for table in soup.select(".table-wrap table"):
            if not table.parent.get("aria-label") or any(row.find(["td", "th"]).get("scope") != "row" for row in table.select("tbody tr")):
                problems.append(f"{name}: a table has no name, or a row that doesn't start with the cell that names it")

        for link in soup.find_all("a", href=True):
            href = link["href"]
            if href.startswith("bitcoin:") and name == "support/index.html":
                continue
            if re.match(r"[a-z][a-z0-9+.-]*:|//", href) and not (href + "/").startswith(base + "/"):
                host = urlsplit(href).netloc
                if not href.startswith("https://") or host not in known or host == "creativecommons.org" and href != LICENCE:
                    problems.append(f"{name}: links to {href}, and that isn't a place that it may link to")
                elif host == "github.com" and own and href.startswith(own) and href not in (own, f"{own}/issues"):
                    problems.append(f"{name}: links to {href}")
                continue
            path, _, fragment = href.partition("#")
            if path.startswith(base):
                resolved = path[len(base):] or "/"
            elif not path:
                resolved = here
            else:
                resolved = posixpath.normpath(posixpath.join(here, path))
                if path.endswith("/") or path.endswith("..") or path in (".", "./"):
                    resolved = resolved.rstrip("/") + "/"
            if not exists(resolved):
                problems.append(f"{name}: the link {href} leads to {resolved}, which isn't in the site")
                continue
            target = resolved.lstrip("/")
            target = target + "index.html" if target == "" or target.endswith("/") else target
            if fragment and fragment not in ids.get(target, set()):
                problems.append(f"{name}: the link {href} points at a part that isn't there")
            link["href"] = base + resolved + (f"#{fragment}" if fragment else "")

        for block in soup.find_all("script", attrs={"type": "application/ld+json"}):
            graph = json.loads(block.string)["@graph"]
            kinds = [part["@type"] for part in graph]
            wanted = ["WebApplication", "WebSite"] if name == "index.html" else [kinds[0], "BreadcrumbList"]
            if kinds != wanted or kinds[0] not in ("WebApplication", "Article", "WebPage") or any(part.get("url", base + here) != base + here for part in graph):
                problems.append(f"{name}: its structured data describes {kinds}")

        if robots or not name.endswith("index.html"):
            continue
        description = soup.find("meta", attrs={"name": "description"})["content"]
        if not 50 <= len(description) <= 200:
            problems.append(f"{name}: its description has {len(description)} characters, and should have 50 to 200")
        for prop, value in (("og:title", heading), ("og:description", description), ("og:url", base + here), ("og:site_name", home)):
            if soup.find("meta", attrs={"property": prop})["content"] != value:
                problems.append(f"{name}: its {prop} should be '{value}'")
        # The Markdown copy has to say what the page's article says, apart from the tool itself.
        twin = root / (name.removesuffix("index.html") + "index.md")
        text = twin.read_text()
        if len(text) > LIMIT:
            problems.append(f"{twin.relative_to(root)}: {len(text)} characters is over {LIMIT}")
        article = soup.find("article")
        for extra in article.find_all(class_=["anchor", "meta", "qr", "ferry"]):
            extra.decompose()
        leads = collections.Counter((" ".join(link.get_text().split()), link["href"]) for link in article.find_all("a", href=True))
        if leads != twin_links(text):
            problems.append(f"{name}: the page and its Markdown copy lead to other places: {sorted((leads - twin_links(text)).elements())[:3]} and {sorted((twin_links(text) - leads).elements())[:3]}")
        shown, copied = tokens(article.get_text(" ")), twin_tokens(text)
        if shown != copied:
            problems.append(f"{name}: the page alone has {sorted((shown - copied).elements())[:8]}, and its Markdown copy alone {sorted((copied - shown).elements())[:8]}")
        # An address to pay to stands on its own page and nowhere else, so that page isn't in the one file.
        if (text.strip() in everything) != (name != "support/index.html"):
            problems.append(f"llms-full.txt: it has the page on paying, or lacks {name}")
        lists = any(other != name and other.startswith(name.removesuffix("index.html")) for other in pages)
        if not lists and f"]({base}{here}index.md)" not in index:
            problems.append(f"llms.txt: it doesn't have {here}index.md")
        if lists and name != "index.html":
            left_out = {other for other in pages if other != name and other.startswith(name.removesuffix("index.html"))} - {address.removeprefix(base + "/") + "index.html" for _, address in leads}
            if left_out:
                problems.append(f"{name}: its list leaves out {sorted(left_out)}")

    # What the site says of itself, outside quotations and the titles of its sources.
    for name in pages:
        soup = BeautifulSoup((root / name).read_bytes(), "html5lib")
        for quoted in soup.find_all(["blockquote", "script", "style"]) + soup.find_all(class_="sources"):
            quoted.decompose()
        for words in (CLAIMS, TRACKING):
            for word in sorted({found.lower() for found in words.findall(soup.get_text(" "))}):
                problems.append(f"{name}: says '{word}'; say what was checked, or what the site does, instead")
    address = re.compile(re.escape(base) + r"(/[^\s\"'<>()\[\]`]*)?")
    for name in sorted(files):
        if not name.endswith(KINDS) or (name.endswith(".svg") and name != "favicon.svg"):
            problems.append(f"{name}: a file of a kind that the site doesn't have")
        if name.endswith(".csv"):
            with open(root / name, newline="") as table:
                rows = list(csv.reader(table))
            document = json.loads((root / (name.removesuffix(".csv") + ".json")).read_text())
            if [document["columns"]] + document["rows"] != rows:
                problems.append(f"{name}: its JSON copy doesn't have the same columns and rows")
        if not name.endswith(TEXT):
            continue
        text = (root / name).read_text(errors="replace")
        if NAMES.search(re.sub(r'const MODULE = "[^"]*"', "", text)) and name not in NAMED_IN:
            problems.append(f"{name}: names the tool's language or its maker, which only the About page does")
        for path in sorted({found or "/" for found in address.findall(text)}):
            path = path.split("#")[0].split("?")[0].rstrip(".,;:*")
            if path and not exists(path):
                problems.append(f"{name}: names {base}{path}, which isn't in the site")
    named = [part for part in (root / "about/index.md").read_text().split("\n\n") if NAMES.search(part)]
    if not any("not affiliated with or endorsed by Anthropic" in part for part in named):
        problems.append("about/index.md: it names the tool's language, and doesn't say that the site isn't affiliated with or endorsed by its maker")
    asks = [link["href"] for link in parsed["about/index.html"].find_all("a", href=True) if link.get_text() == "open an issue"]
    if own and asks != [f"{own}/issues"]:
        problems.append(f"about/index.html: a mistake is to be reported at {asks}")

    if (root / "robots.txt").read_text() != ROBOTS.format(base) and published:
        problems.append("robots.txt: it should let every program in, allow search and name the sitemap")
    listed = set(re.findall(r"<url><loc>([^<]*)</loc><lastmod>\d{4}-\d\d-\d\d</lastmod></url>", (root / "sitemap.xml").read_text()))
    wanted = {f"{base}/{name.removesuffix('index.html')}" for name in pages if name.endswith("index.html")}
    if listed != wanted:
        problems.append(f"sitemap.xml: it differs from the site's pages by {sorted(listed ^ wanted)[:5]}")
    for name in ("feed.xml", "sitemap.xml", "favicon.svg"):
        ElementTree.parse(root / name)

    for problem in problems[:60]:
        print("PROBLEM:", problem)
    print(f"{len(pages)} pages and {len(files)} files checked; {len(problems)} problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
