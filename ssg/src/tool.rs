//! The label tool on its page: the markup, the script with the WebAssembly module in it, and the copy that works
//! without the internet. Also what several pages share: the facts, such as the version of a wallet that they
//! were checked against, and the tables.

use crate::base64;
use crate::config;
use crate::config::Entry;
use crate::csv;
use crate::data::Dataset;
use crate::escape;
use crate::files;
use crate::json;
use crate::json::Json;
use crate::markdown::Block;
use crate::markdown::Links;
use crate::sha256;
use crate::site;
use crate::site::Site;

/// What a page with the tool carries in itself, so that it never has to load anything.
#[derive(Debug, Clone, PartialEq)]
pub struct Inline {
    /// The policy that the page asks the browser to enforce. It names the hash of the one script and the one
    /// style that may be used, lets the script compile the module that it carries, and allows no connection at
    /// all, not even to the site that the page came from.
    pub policy: String,
    pub css: String,
    pub js: String,
}

/// The file that is the whole tool.
pub const OFFLINE: &str = "label-ferry.html";

/// A file that comes from the tool and not from a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Extra {
    /// Where it is, from the site's root, with no slash before it.
    pub path: String,
    pub title: String,
    pub text: String,
}

struct Parts {
    html: String,
    /// What stands in the Markdown copy of the page in place of the tool.
    words: String,
    css: String,
    /// The script, with the module and the examples in it.
    js: String,
}

pub struct Tool {
    facts: Vec<Entry>,
    parts: Option<Parts>,
    tables: Vec<Dataset>,
}

/// A script that stands inside a page must not have the characters that would end it there.
fn is_inlinable(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    !lower.contains("</script") && !lower.contains("</style") && !lower.contains("<!--")
}

fn replaced(text: &str, name: &str, value: &str) -> Result<String, String> {
    let mark = format!("{{{{{name}}}}}");
    if text.matches(mark.as_str()).count() != 1 {
        return Err(format!("{mark} should stand in it once"));
    }
    Ok(text.replace(mark.as_str(), value))
}

/// A table for the tests of the pages.
#[cfg(test)]
fn sample() -> Dataset {
    Dataset {
        name: String::from("sample"),
        title: String::from("A sample table"),
        description: String::from("Two rows, for the generator's own tests."),
        header: vec![String::from("Size"), String::from("Amount")],
        rows: vec![vec![String::from("13.5"), String::from("$5,022")], vec![String::from("10"), String::from("$3,720")]],
    }
}

impl Tool {
    /// A site without the tool, as in the tests of the pages.
    #[cfg(test)]
    pub fn empty() -> Tool {
        Tool { facts: Vec::new(), parts: None, tables: vec![sample()] }
    }

    /// Reads `facts.conf`, the tables that it names and the folder `tool/`.
    pub fn load(site_dir: &str) -> Result<Tool, String> {
        let mut facts: Vec<Entry> = Vec::new();
        if let Some(text) = files::read_optional(&files::join(site_dir, "facts.conf"))? {
            facts = match config::parse(&text, 1) {
                Ok(facts) => facts,
                Err(why) => return Err(format!("facts.conf: {why}")),
            };
        }
        let mut tables: Vec<Dataset> = Vec::new();
        #[cfg(test)]
        tables.push(sample());
        for line in config::all(&facts, "table") {
            // `table: wallets | Which wallets ... | What the table has.`
            let (name, rest) = match site::pair(&line) {
                Some(parts) => parts,
                None => return Err(format!("facts.conf: 'table: {line}' should be a name, a title and a description with | between them")),
            };
            let (title, description) = match site::pair(&rest) {
                Some(parts) => parts,
                None => return Err(format!("facts.conf: 'table: {line}' has no description")),
            };
            let path = format!("data/{name}.csv");
            let mut rows = match csv::parse(&files::read(&files::join(site_dir, &path))?) {
                Ok(rows) if rows.len() > 1 => rows,
                Ok(_) => return Err(format!("{path}: it has no rows")),
                Err(why) => return Err(format!("{path}: {why}")),
            };
            let header = rows.remove(0);
            tables.push(Dataset { name, title, description, header, rows });
        }
        let folder = files::join(site_dir, "tool");
        let mut parts: Option<Parts> = None;
        if files::is_dir(&folder) {
            let module = files::read_bytes(&files::join(&folder, "ferry.wasm"))?;
            let mut examples: Vec<Json> = Vec::new();
            for file in files::list_sources(&files::join(&folder, "examples"))? {
                let text = files::read(&files::join(&folder, &format!("examples/{file}")))?;
                examples.push(Json::List(vec![json::text(&file), json::text(&text)]));
            }
            let html = files::read(&files::join(&folder, "tool.html"))?;
            let words = files::read(&files::join(&folder, "tool.md"))?;
            let css = files::read(&files::join(&folder, "tool.css"))?;
            let js = files::read(&files::join(&folder, "tool.js"))?;
            parts = match assemble(html, words, css, js, &module, examples) {
                Ok(parts) => Some(parts),
                Err(why) => return Err(format!("tool/tool.js: {why}")),
            };
        }
        Ok(Tool { facts, parts, tables })
    }

    /// The value of a directive that stands in a sentence, or `None` for a name that isn't one.
    pub fn value(&self, name: &str, arguments: &[String]) -> Option<Result<String, String>> {
        if cfg!(test) && name == "double" {
            return Some(match arguments.first().and_then(|text| text.parse::<i64>().ok()) {
                Some(number) => Ok(format!("{}", number * 2)),
                None => Err(String::from("'double' takes a whole number")),
            });
        }
        if name != "fact" {
            return None;
        }
        if arguments.len() != 1 || arguments[0] == "table" {
            return Some(Err(String::from("'fact' takes the name of one line of facts.conf")));
        }
        Some(match config::get(&self.facts, &arguments[0]) {
            Ok(Some(value)) => Ok(value),
            Ok(None) => Err(format!("facts.conf has no '{}'", arguments[0])),
            Err(why) => Err(why),
        })
    }

    /// The script and the style of a page with the tool, and its policy.
    pub fn inline(&self) -> Result<Inline, String> {
        let parts = match &self.parts {
            Some(parts) => parts,
            None => return Err(String::from("the site has no folder 'tool'")),
        };
        let css = format!("{}\n{}", include_str!("site.css"), parts.css);
        if !is_inlinable(&css) || !is_inlinable(&parts.js) {
            return Err(String::from("the tool's script or style has characters in it that would end it early inside a page"));
        }
        let hash = |text: &str| base64::encode(&sha256::digest(text.as_bytes()));
        let policy = format!(
            "default-src 'none'; script-src 'sha256-{}' 'wasm-unsafe-eval'; style-src 'sha256-{}'; img-src data:; connect-src 'none'; worker-src 'none'; base-uri 'none'; form-action 'none'",
            hash(&parts.js),
            hash(&css)
        );
        Ok(Inline { policy, css, js: parts.js.clone() })
    }

    pub fn datasets(&self) -> Vec<Dataset> {
        self.tables.clone()
    }

    /// The tool as a part of a page. Its Markdown says how the tool is used, which a reader of that can't see.
    pub fn block(&self, site: &Site, links: &Links) -> Result<Block, String> {
        let parts = match &self.parts {
            Some(parts) => parts,
            None => return Err(String::from("the site has no folder 'tool'")),
        };
        let html = filled(&parts.html, site, &links.html("/support/"))?;
        let markdown = replaced(&parts.words, "home", &format!("{}/", site.base_url))?;
        let markdown = replaced(&markdown, "offline", &format!("{}/{OFFLINE}", site.base_url))?;
        Ok(Block::Html { html, markdown })
    }

    /// What a page says of the copy that works without the internet: its size and its hash.
    pub fn offline_line(&self, site: &Site, links: &Links) -> Result<Block, String> {
        let text = self.offline(site)?;
        let address = format!("/{OFFLINE}");
        let hash = sha256::hex(&sha256::digest(text.as_bytes()));
        let size = (text.len() + 512) / 1024;
        Ok(Block::Html {
            html: format!(
                "<p><a class=\"button\" href=\"{}\" download>Download {OFFLINE}</a></p>\n<p class=\"hash\">{size} KB. SHA-256: <code>{hash}</code></p>",
                escape::html(&links.html(&address))
            ),
            markdown: format!("[Download {OFFLINE}]({}), {size} KB. SHA-256: `{hash}`\n", links.absolute(&address)),
        })
    }

    /// The whole tool as one file, which can be kept and opened without the internet.
    fn offline(&self, site: &Site) -> Result<String, String> {
        let parts = match &self.parts {
            Some(parts) => parts,
            None => return Err(String::from("the site has no folder 'tool'")),
        };
        let html = filled(&parts.html, site, &format!("{}/support/", site.canonical_base))?;
        let Inline { policy, css, js } = self.inline()?;
        let home = escape::html(&format!("{}/", site.canonical_base));
        let name = escape::html(&site.name);
        let mut out = String::new();
        out.push_str(&format!("<!doctype html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n", escape::html(&site.language)));
        out.push_str(&format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{policy}\">\n"));
        out.push_str("<meta name=\"referrer\" content=\"no-referrer\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
        out.push_str(&format!("<title>{name}, to use without the internet</title>\n<meta name=\"robots\" content=\"noindex\">\n"));
        out.push_str(&format!("<link rel=\"canonical\" href=\"{home}\">\n<meta name=\"color-scheme\" content=\"light dark\">\n<style>{css}</style>\n</head>\n<body>\n"));
        out.push_str(&format!(
            "<header class=\"site-header\"><div class=\"wrap\"><span class=\"brand\">{name}</span></div></header>\n<main class=\"wrap\">\n<h1>{}</h1>\n",
            escape::html(&site.tagline)
        ));
        out.push_str(&format!("<p>This file is the whole tool. It needs no internet, and it can’t use it. The page that it comes from, with help: <a href=\"{home}\">{home}</a></p>\n"));
        out.push_str(&html);
        out.push_str(&format!("\n</main>\n<script>{js}</script>\n</body>\n</html>\n"));
        Ok(out)
    }

    /// The files that the tool adds to the site.
    pub fn files(&self, site: &Site) -> Result<Vec<Extra>, String> {
        let mut out: Vec<Extra> = Vec::new();
        if self.parts.is_some() {
            out.push(Extra {
                path: String::from(OFFLINE),
                title: String::from("The whole tool in one file, to use in a browser without the internet"),
                text: self.offline(site)?,
            });
        }
        Ok(out)
    }
}

fn assemble(html: String, words: String, css: String, js: String, module: &[u8], examples: Vec<Json>) -> Result<Parts, String> {
    if !module.starts_with(b"\0asm") {
        return Err(String::from("tool/ferry.wasm isn't a WebAssembly module"));
    }
    let js = replaced(&js, "module", &base64::encode(module))?;
    let js = replaced(&js, "examples", &json::compact(&Json::List(examples)))?;
    Ok(Parts { html, words, css, js })
}

/// The tool's markup with the addresses that differ between the page and the copy.
fn filled(html: &str, site: &Site, support: &str) -> Result<String, String> {
    let source = site.source();
    let source = if source.is_empty() { format!("{}/", site.canonical_base) } else { source };
    let html = replaced(html, "source", &escape::html(&source))?;
    let tip = if site.has_support() {
        format!("<p class=\"thanks\">Did it save you some time? It’s free, with no ads, cookies or analytics. <a href=\"{}\">A tip</a> keeps it going.</p>", escape::html(support))
    } else {
        String::new()
    };
    let html = replaced(&html, "tip", &tip)?;
    Ok(String::from(html.trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONF: &str = "name: Example\ntagline: Do a thing\ndescription: What the site is.\nbase_url: https://name.github.io/example\nlanguage: en-AU\nfooter: Not advice.\n";

    fn parts(js: &str) -> Result<Parts, String> {
        assemble(
            String::from("<p><a href=\"{{source}}\">code</a>{{tip}}</p>\n"),
            String::from("At <{{home}}>, or [one file]({{offline}}).\n"),
            String::from("p{}"),
            String::from(js),
            b"\0asm\x01",
            vec![Json::List(vec![json::text("a.csv"), json::text("</script>,1\n")])],
        )
    }

    fn tool() -> Tool {
        Tool { facts: config::parse("sparrow: 2.5.8\ntable: a | b | c\n", 1).unwrap(), parts: parts("m=\"{{module}}\";e={{examples}};").ok(), tables: Vec::new() }
    }

    #[test]
    fn puts_the_module_and_the_examples_into_the_script() {
        let site = Site::parse(CONF).unwrap();
        assert_eq!(tool().files(&site).unwrap().len(), 1);
        assert_eq!(tool().inline().unwrap().js, "m=\"AGFzbQE=\";e=[[\"a.csv\",\"\\u003c/script\\u003e,1\\n\"]];");
        assert!(parts("m={{module}}").is_err() && parts("{{module}}{{module}}{{examples}}").is_err());
        assert!(assemble(String::new(), String::new(), String::new(), String::new(), b"wasm", Vec::new()).is_err());
    }

    #[test]
    fn the_copy_names_the_hash_of_what_may_run() {
        let site = Site::parse(CONF).unwrap();
        let copy = tool().offline(&site).unwrap();
        let script = copy.split("<script>").nth(1).unwrap().split("</script>").next().unwrap();
        let style = copy.split("<style>").nth(1).unwrap().split("</style>").next().unwrap();
        for part in [script, style] {
            assert!(copy.contains(&format!("'sha256-{}'", base64::encode(&sha256::digest(part.as_bytes())))));
        }
        assert!(copy.contains("href=\"https://github.com/name/example\"") && !copy.contains("{{"));
        let mut bad = tool();
        bad.parts.as_mut().unwrap().js.push_str("</SCRIPT>");
        assert!(bad.offline(&site).is_err());
    }

    #[test]
    fn asks_for_a_tip_only_if_there_is_a_way_to_give_one() {
        let links = Links { root: String::new(), base: String::from("https://name.github.io/example") };
        let without = tool().block(&Site::parse(CONF).unwrap(), &links).unwrap();
        assert!(matches!(&without, Block::Html { html, markdown } if !html.contains("thanks") && markdown == "At <https://name.github.io/example/>, or [one file](https://name.github.io/example/label-ferry.html).\n"));
        let site = Site::parse(&format!("{CONF}tip: bitcoin | bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq\n")).unwrap();
        assert!(matches!(tool().block(&site, &links).unwrap(), Block::Html { html, markdown: _ } if html.contains("<a href=\"support/\">A tip</a>")));
        assert!(Tool::empty().block(&site, &links).is_err());
        assert!(matches!(tool().offline_line(&site, &links).unwrap(), Block::Html { html, markdown: _ } if html.contains("download>Download label-ferry.html</a>") && html.contains("1 KB") || html.contains(" KB. SHA-256: <code>")));
    }

    #[test]
    fn gives_the_facts() {
        let tool = tool();
        let ask = |name: &str| tool.value("fact", &[String::from(name)]);
        assert_eq!(ask("sparrow"), Some(Ok(String::from("2.5.8"))));
        assert!(matches!(ask("nothing"), Some(Err(_))) && matches!(ask("table"), Some(Err(_))));
        assert_eq!(tool.value("due", &[]), None);
    }
}
