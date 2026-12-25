#!/usr/bin/env python3
"""Looks for facts that were typed by hand into a page where the program should have written them, and for words
that a page of this site doesn't use.

It reads every page's source, takes out the placeholders and the code, and refuses:

  - a date with a year in it, however it is written, such as 15 July 2026, July 2026, 15/7/2026 or 2026-07-15. The
    day of a reading comes from the record of sources, by a placeholder such as {{read-day sparrow-labels}};
  - an HTML tag or a picture, which the generator shows as text, since the pages have neither;
  - a word that will be untrue later, such as currently or next year;
  - a promise about somebody else's server, such as "no tracking";
  - a long dash, which these pages don't use;
  - the version of a wallet on that wallet's own page, unless it is a fact from facts.conf.

Usage: python3 tools/prose_check.py SITE_FOLDER
"""
import pathlib
import re
import sys

MONTHS = "January|February|March|April|May|June|July|August|September|October|November|December"
MONTH = rf"(?:{MONTHS}|Jan|Feb|Mar|Apr|Jun|Jul|Aug|Sept?|Oct|Nov|Dec)\b\.?"
WEEKDAY = r"\b(?:Mon|Tue|Tues|Wed|Wednes|Thu|Thur|Thurs|Fri|Sat|Satur|Sun)(?:day)?\b,?"
DAY = r"\b\d{1,2}(?:st|nd|rd|th)?\b"
# A year, and not the first half of a financial year like 2026-27.
YEAR = r"\d{4}\b(?![-\u2013]\d\d\b)"
DATES = [
    (re.compile(rf"(?:{WEEKDAY} )?{DAY}(?: of)? {MONTH},? {YEAR}"), "a date typed by hand"),
    (re.compile(rf"(?:{WEEKDAY} )?\b{MONTH} {DAY},? {YEAR}"), "a date typed by hand"),
    (re.compile(rf"{WEEKDAY} (?:the )?{DAY}(?: of)? {MONTH}"), "a date typed by hand"),
    (re.compile(rf"{WEEKDAY} {MONTH} {DAY}"), "a date typed by hand"),
    (re.compile(rf"\b{MONTH},? {YEAR}"), "a month and year typed by hand"),
    (re.compile(r"\b\d{4}-\d{2}-\d{2}\b"), "a date typed by hand"),
    (re.compile(r"\b\d{1,2}/\d{1,2}/(?:\d{4}|\d{2})\b"), "a date typed by hand"),
]
STALE = re.compile(
    r"\b(today|tomorrow|yesterday|this (?:week|month|year)|next (?:week|month|year)|last (?:week|month|year)"
    r"|currently|recently|upcoming|at the moment|right now|so far)\b",
    re.IGNORECASE,
)
# A promise about someone else's servers. The site says what it sets and runs, and that its host keeps logs.
TRACKING = re.compile(r"\b(no tracking|tracking-free|tracker-free|doesn't track|don't track|never tracks?)\b", re.IGNORECASE)
# The start of an HTML tag, or a picture.
MARKUP = re.compile(r"<[A-Za-z/!]|!\[")
# The lines of a page's settings that a person doesn't read as prose.
SETTINGS = ("updated:", "checked:", "source:", "related:", "order:", "kind:", "noindex:", "draft:", "unchecked:", "when:")
DASH = re.compile(r"[\u2013\u2014]")


def problems_of(name, text, versions=()):
    problems = []
    fenced = False
    for number, line in enumerate(text.splitlines(), start=1):
        if line.startswith("```"):
            fenced = not fenced
            continue
        if fenced or line.startswith(SETTINGS):
            continue
        prose = re.sub(r"\{\{[^}]*\}\}", " ", line)
        prose = re.sub(r"`[^`]*`", " ", prose)
        if MARKUP.search(prose):
            problems.append(f"{name}:{number}: a page is words, lists and tables, and an HTML tag or a picture would be shown as text")
        if DASH.search(prose):
            problems.append(f"{name}:{number}: a long dash; use a comma, a colon or a new sentence")
        # The target of a link is an address, not prose.
        prose = re.sub(r"\]\([^)]*\)", "]", prose)
        seen = set()
        for pattern, what in DATES:
            for found in pattern.finditer(prose):
                # A full date also holds a month and year; one report for it is enough.
                if any(found.start() >= start and found.end() <= end for start, end in seen):
                    continue
                seen.add((found.start(), found.end()))
                problems.append(f"{name}:{number}: {what}: {found.group(0)!r}; use a placeholder, so that the program writes it")
        for found in STALE.findall(prose):
            problems.append(f"{name}:{number}: {found!r} will be untrue later; give the date or leave it out")
        for found in TRACKING.findall(prose):
            problems.append(f"{name}:{number}: {found!r} promises more than a site on someone else's servers can; say that it sets no cookies and runs no analytics")
        for version in versions:
            if version in prose:
                problems.append(f"{name}:{number}: the version {version} is typed by hand; use its fact")
    return problems


def self_test():
    """The check has to catch what it says it catches, or a pass would mean nothing."""
    caught = problems_of("test", "Read on 15 July 2026.\nFrom July 2026 on.\nSee 2026-07-15.\nIt is currently so.\nNo tracking here.\nA dash \u2014 here.\n<b>Bold</b>\nIn 2.5.8 it is so.\n", ["2.5.8"])
    kept = problems_of("test", "---\ntitle: A page\nsource: a-key\n---\nFrom {{read-day a-key}} on.\n`15 July 2026`\n[x](/due-dates/2026-07/)\nupdated: 2026-12-23\nSince version 4.6.0, 5 columns.\n", ["2.5.8"])
    if len(caught) != 8 or kept:
        sys.exit(f"this script is broken: it caught {caught} and refused {kept}")


def main():
    self_test()
    site = pathlib.Path(sys.argv[1])
    facts = dict(line.split(": ", 1) for line in (site / "facts.conf").read_text().splitlines() if ": " in line and not line.startswith(("#", "table")))
    problems = []
    count = 0
    for path in sorted((site / "pages").rglob("*.md")):
        count += 1
        problems.extend(problems_of(str(path.relative_to(site / "pages")), path.read_text(), facts.values()))
    for problem in problems[:60]:
        print("PROBLEM:", problem)
    print(f"{count} page sources read; {len(problems)} problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
