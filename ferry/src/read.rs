//! Reads a file of labels, whichever wallet or spreadsheet it is from. Every entry of the file becomes a label,
//! an entry without one, or a problem with the reason, so that the three always add up to what the file has.

use std::collections::BTreeMap;

use crate::json;
use crate::json::Value;
use crate::record;
use crate::record::Kind;
use crate::record::Record;
use crate::secrets::Found;
use crate::secrets::Words;
use crate::table;
use crate::text;

/// An entry that couldn't be read.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub place: usize,
    pub why: String,
    /// The start of what stands there.
    pub text: String,
}

/// What a file has in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Contents {
    /// What the file is, in words for a person.
    pub title: String,
    /// Why nothing is taken from the file, or nothing.
    pub refused: String,
    /// What was found that belongs in no label file, such as recovery words. Then nothing else of the file is kept.
    pub secret: Option<Found>,
    /// What an entry's place is counted in: `line`, `row` or `entry`.
    pub unit: &'static str,
    /// How many entries the file has. It is always the records, the blanks and the unreadable ones together.
    pub count: usize,
    pub blank: usize,
    pub unreadable: usize,
    pub records: Vec<Record>,
    /// The first of the entries that couldn't be read. A file of another kind can have millions.
    pub problems: Vec<Problem>,
    pub notes: Vec<&'static str>,
    /// Something else to know about it, which no note says since it has a name in it.
    pub remark: String,
    /// The columns, if the file is a table with more than two.
    pub columns: Option<Columns>,
}

/// The columns of a table: their names, and which of them the labels and what they belong to are taken from.
/// Without the second, each row decides.
#[derive(Debug, Clone, PartialEq)]
pub struct Columns {
    pub names: Vec<String>,
    pub label: Option<usize>,
    pub reference: Option<usize>,
}

/// The columns that a person chose, where they did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub label: Option<usize>,
    pub reference: Option<usize>,
}

pub const NO_CHOICE: Choice = Choice { label: None, reference: None };

pub fn contents(title: &str, unit: &'static str) -> Contents {
    Contents {
        title: String::from(title),
        refused: String::new(),
        secret: None,
        unit,
        count: 0,
        blank: 0,
        unreadable: 0,
        records: Vec::new(),
        problems: Vec::new(),
        notes: Vec::new(),
        remark: String::new(),
        columns: None,
    }
}

pub fn refused(title: &str, why: &str) -> Contents {
    let mut out = contents(title, "line");
    out.refused = String::from(why);
    out
}

/// How many of the entries that can't be read are kept with their text, for a person to look at.
const MOST_PROBLEMS: usize = 1000;
/// How many parts an entry may have, and how long the name of what it is for may be. No wallet's file comes near
/// either, and a file that was made to be slow would.
const MOST_PARTS: usize = 64;
const LONGEST_REFERENCE: usize = 1100;

/// The start of a text, for a person who looks for it in the file.
pub fn start_of(text: &str) -> String {
    let mut out = String::new();
    for c in text.trim().chars().take(80) {
        out.push(if text::is_unseen(c) { ' ' } else { c });
    }
    if text.trim().chars().count() > 80 {
        out.push('…');
    }
    out
}

impl Contents {
    /// What there is to know about the file, in sentences.
    pub fn remarks(&self) -> Vec<String> {
        let mut out: Vec<String> = self.notes.iter().map(|note| String::from(record::words_of(note))).collect();
        if !self.remark.is_empty() {
            out.push(self.remark.clone());
        }
        out
    }

    /// Which columns of a table the labels were taken from, for those who don't see the choice on the page.
    pub fn columns_taken(&self) -> Option<String> {
        let columns = self.columns.as_ref()?;
        let labels = &columns.names[columns.label?];
        if columns.names.len() < 3 {
            return None;
        }
        Some(match columns.reference {
            Some(at) => format!("The labels are from the column “{labels}”, and what they belong to is from “{}”.", columns.names[at]),
            None => format!("The labels are from the column “{labels}”."),
        })
    }

    pub fn problem(&mut self, place: usize, why: &str, text: &str) {
        self.count += 1;
        self.unreadable += 1;
        if self.problems.len() < MOST_PROBLEMS {
            self.problems.push(Problem { place, why: String::from(why), text: start_of(text) });
        }
    }

    /// Adds an entry, as a label if it has one.
    pub fn entry(&mut self, mut record: Record, label: Option<&str>) {
        if record.reference.len() > LONGEST_REFERENCE {
            return self.problem(record.place, "what it is for is too long to be an ID or an address", &record.reference);
        }
        // Nothing that a label can belong to has a line break in it, or a character that nobody can see. Without those,
        // it may turn out what it is.
        for part in [&mut record.reference, &mut record.word, &mut record.origin] {
            if part.contains(|c: char| c.is_control() || text::is_unseen(c)) {
                *part = text::shown(part);
            }
        }
        if record.kind == Kind::Other && record.word.is_empty() {
            record.kind = record::guess(&record.reference);
            record.word = String::from(record::word_of(record.kind));
        }
        // Only a coin can be frozen.
        if record.kind != Kind::Output {
            record.spendable = None;
        }
        let text = label.unwrap_or("");
        if let Some(label) = label {
            let (label, notes) = record::clean_label(label);
            record.label = label;
            for note in notes {
                record.note(note);
            }
        }
        if !record.is_blank() && record.reference.trim().is_empty() {
            return self.problem(record.place, "the entry doesn't say which one it is for", text);
        }
        self.count += 1;
        if record.is_blank() {
            self.blank += 1;
            return;
        }
        record::clean_reference(&mut record);
        self.records.push(record);
    }
}

pub fn new_record(kind: Kind, reference: &str, file: usize, place: usize) -> Record {
    Record {
        kind,
        word: String::from(record::word_of(kind)),
        reference: String::from(reference),
        label: None,
        origin: String::new(),
        spendable: None,
        extra: Vec::new(),
        file,
        place,
        notes: Vec::new(),
    }
}

/// A label's value as text, whatever type it was written as, and whether it was text.
fn label_of(value: &Value) -> Option<(String, bool)> {
    match value {
        Value::Text(text) => Some((text.clone(), true)),
        Value::Number(digits) => Some((digits.clone(), false)),
        Value::Bool(true) => Some((String::from("true"), false)),
        Value::Bool(false) => Some((String::from("false"), false)),
        _ => None,
    }
}

/// Adds an entry in the form of BIP 329: an object that says what it is about.
fn standard_entry(value: &Value, line: &str, file: usize, place: usize, out: &mut Contents) {
    let members = match value {
        Value::Object(members) => members,
        _ => return out.problem(place, "an entry should stand in curly brackets", line),
    };
    let word = match json::member(value, "type") {
        Some(Value::Text(word)) if !word.trim().is_empty() => word.clone(),
        _ => return out.problem(place, "it doesn't say what the label is for: “type” is missing", line),
    };
    let reference = match json::member(value, "ref") {
        Some(Value::Text(reference)) if !reference.trim().is_empty() => reference.clone(),
        _ => return out.problem(place, "it doesn't say which one the label is for: “ref” is missing", line),
    };
    if members.len() > MOST_PARTS {
        return out.problem(place, "it has more parts than any wallet writes", line);
    }
    let (kind, own) = record::kind_of(&word);
    let mut record = new_record(kind, &reference, file, place);
    if kind == Kind::Other {
        record.word = String::from(word.trim());
    } else if !own {
        record.note("renamed");
    }
    if let Some(Value::Text(origin)) = json::member(value, "origin") {
        record.origin = String::from(origin.trim());
    }
    if let Some(Value::List(_) | Value::Object(_)) = json::member(value, "label") {
        return out.problem(place, "its label isn't text", line);
    }
    let labels: Vec<&Value> = members.iter().filter(|member| member.0 == "label").map(|member| &member.1).collect();
    if labels.iter().any(|label| *label != labels[labels.len() - 1]) {
        record.note("twice");
    }
    if kind == Kind::Output {
        match json::member(value, "spendable") {
            Some(Value::Bool(can)) => record.spendable = Some(*can),
            Some(Value::Text(text)) if text.trim().eq_ignore_ascii_case("true") || text.trim().eq_ignore_ascii_case("false") => {
                record.spendable = Some(text.trim().eq_ignore_ascii_case("true"));
                record.note("quoted");
            }
            None | Some(Value::Null) => {}
            Some(_) if json::member(value, "label").and_then(label_of).is_none() => {
                return out.problem(place, "whether the coin can be spent should be true or false", line);
            }
            Some(_) => record.note("odd-freeze"),
        }
        // Nunchuk's export has nothing but tags as the label of a coin that it wrongly calls frozen.
        let tagged = json::member(value, "label").and_then(label_of).is_some_and(|label| label.0.trim_start().starts_with('#'));
        if record.spendable == Some(false) && tagged {
            record.note("tag-frozen");
        }
    }
    for (name, value) in members {
        if name != "type" && name != "ref" && name != "label" && name != "origin" && name != "spendable" && *value != Value::Null {
            record.extra.push((name.clone(), value.clone()));
        }
    }
    let label = json::member(value, "label").and_then(label_of);
    match &label {
        Some((text, was_text)) => {
            if !was_text {
                record.note("not-text");
            }
            out.entry(record, Some(text));
        }
        None => out.entry(record, None),
    }
}

/// Adds an entry of Electrum's file: an ID or address, and its label.
fn electrum_entry(name: &str, value: &Value, file: usize, place: usize, out: &mut Contents) {
    let label = match value {
        Value::Null => None,
        _ => match label_of(value) {
            Some(label) => Some(label),
            None => return out.problem(place, "its label isn't text", name),
        },
    };
    let kind = record::guess(name);
    let mut record = new_record(kind, name, file, place);
    if kind == Kind::Tx && !out.notes.contains(&"guessed") {
        out.notes.push("guessed");
    }
    match &label {
        Some((text, was_text)) => {
            if !was_text {
                record.note("not-text");
            }
            out.entry(record, Some(text));
        }
        None => out.entry(record, None),
    }
}

const STANDARD: &str = "Labels in the standard format (BIP 329)";
const WALLET: &str = "This is a whole wallet, not a file of labels. A wallet file can hold the recovery words, so nothing was read from it. Export the labels from the wallet instead: in Electrum, choose Wallet, then Labels, then Export.";

fn is_wallet(value: &Value) -> bool {
    for name in ["keystore", "seed_version", "wallet_type", "seed", "xprv", "master_private_keys", "accounts"] {
        if json::member(value, name).is_some() {
            return true;
        }
    }
    false
}

/// Adds a payment of Electrum's history: an object that has a transaction's ID and its label among other things.
fn payment_entry(value: &Value, line: &str, file: usize, place: usize, out: &mut Contents) {
    let text_of = |name: &str| match json::member(value, name) {
        Some(Value::Text(text)) => text.clone(),
        _ => String::new(),
    };
    let (reference, label) = (text_of("txid"), text_of("label"));
    if label.trim().is_empty() {
        out.count += 1;
        out.blank += 1;
    } else if reference.is_empty() && !text_of("payment_hash").is_empty() {
        out.problem(place, LIGHTNING, line);
    } else if record::guess(&reference) != Kind::Tx {
        out.problem(place, "it has a label and no transaction ID that it could belong to", &label);
    } else {
        out.entry(new_record(Kind::Tx, &reference, file, place), Some(&label));
    }
}

pub const LIGHTNING: &str = "it is a Lightning payment, and label files have no place for those";

fn is_payment(value: &Value) -> bool {
    json::member(value, "label").is_some() && (json::member(value, "txid").is_some() || json::member(value, "payment_hash").is_some())
}

fn from_payments(items: &[&Value], file: usize) -> Contents {
    let mut out = contents("A list of payments", "entry");
    let mut place = 1;
    for item in items {
        let mut line = String::new();
        json::write(item, &mut line);
        payment_entry(item, &line, file, place, &mut out);
        // Electrum puts payments that belong together into one, such as the two halves of a swap.
        if let Some(Value::List(children)) = json::member(item, "children") {
            for child in children {
                payment_entry(child, &line, file, place, &mut out);
            }
        }
        place += 1;
    }
    out
}

/// Reads Nunchuk's own file, where a note belongs to a transaction or to a coin. Tags and collections have lists
/// of coins of their own, and go to the end of the label, as in Nunchuk's own export for other wallets.
fn from_nunchuk(value: &Value, items: &[Value], file: usize) -> Contents {
    let mut out = contents("Nunchuk labels", "entry");
    let list = |name: &str| match json::member(value, name) {
        Some(Value::List(items)) => items.clone(),
        _ => Vec::new(),
    };
    // Each coin with the words that are to follow its label, in the order in which they are found.
    let mut order: Vec<String> = Vec::new();
    let mut words: BTreeMap<String, String> = BTreeMap::new();
    for (groups, before) in [(list("tags"), " "), (list("collections"), " #collection_")] {
        for group in &groups {
            if let (Some(Value::Text(name)), Some(Value::List(coins))) = (json::member(group, "name"), json::member(group, "coins")) {
                for coin in coins {
                    if let Value::Text(coin) = coin {
                        if !words.contains_key(coin.as_str()) {
                            order.push(coin.clone());
                            words.insert(coin.clone(), String::new());
                        }
                        if let Some(words) = words.get_mut(coin.as_str()) {
                            words.push_str(before);
                            words.push_str(name);
                        }
                    }
                }
            }
        }
    }
    if !order.is_empty() {
        out.notes.push("tags");
    }
    let mut place = 1;
    for item in items {
        let (coin, memo) = match (json::member(item, "coin"), json::member(item, "memo")) {
            (Some(Value::Text(coin)), Some(Value::Text(memo))) => (coin, memo),
            _ => {
                let mut line = String::new();
                json::write(item, &mut line);
                out.problem(place, "it doesn't say what the note is for", &line);
                place += 1;
                continue;
            }
        };
        let label = format!("{memo}{}", words.remove(coin.as_str()).unwrap_or(String::new()));
        let mut record = new_record(record::guess(coin), coin, file, place);
        if json::member(item, "locked") == Some(&Value::Number(String::from("1"))) {
            record.spendable = Some(false);
        }
        out.entry(record, Some(label.trim()));
        place += 1;
    }
    // Those that have a tag and no note.
    for coin in order {
        if let Some(words) = words.get(coin.as_str()) {
            out.entry(new_record(record::guess(&coin), &coin, file, place), Some(words.trim()));
            place += 1;
        }
    }
    out
}

/// Reads Specter's labels, where each label has the addresses that bear it.
fn from_specter(members: &[(String, Value)], file: usize) -> Contents {
    let mut out = contents("Specter labels", "entry");
    let mut place = 1;
    for (label, addresses) in members {
        if let Value::List(addresses) = addresses {
            for address in addresses {
                match address {
                    Value::Text(address) => out.entry(new_record(record::guess(address), address, file, place), Some(label)),
                    _ => out.problem(place, "it isn't an address", label),
                }
            }
        }
        place += 1;
    }
    out
}

fn from_object(value: &Value, file: usize) -> Contents {
    if let Some(Value::List(items)) = json::member(value, "coininfo") {
        return from_nunchuk(value, items, file);
    }
    // Liana's backup has the labels of each account in the standard's form.
    if let Some(Value::List(accounts)) = json::member(value, "accounts") {
        let mut items: Vec<Value> = Vec::new();
        for account in accounts {
            if let Some(Value::List(labels)) = json::member(account, "labels") {
                items.extend(labels.iter().cloned());
            }
        }
        if !items.is_empty() {
            let mut out = from_list(&items, file);
            out.title = String::from("The labels in a wallet's backup");
            out.notes.retain(|note| *note != "list");
            return out;
        }
    }
    if is_wallet(value) {
        return refused("A wallet file", WALLET);
    }
    if json::member(value, "type").is_some() && json::member(value, "ref").is_some() {
        let mut out = contents(STANDARD, "entry");
        standard_entry(value, "", file, 1, &mut out);
        return out;
    }
    let members = match value {
        Value::Object(members) => members,
        _ => return refused("Something else", "This isn't a file of labels that this tool knows."),
    };
    // Some programs put the labels one level down.
    match json::member(value, "labels") {
        Some(Value::Object(labels)) if !labels.is_empty() && labels.iter().all(|label| matches!(label.1, Value::List(_))) => return from_specter(labels, file),
        Some(Value::Object(labels)) => return from_object(&Value::Object(labels.clone()), file),
        Some(Value::List(items)) => return from_list(items, file),
        _ => {}
    }
    if let Some(Value::List(items)) = json::member(value, "transactions") {
        if !items.is_empty() && items.iter().all(is_payment) {
            return from_list(items, file);
        }
    }
    if members.is_empty() {
        return refused("An empty file of labels", "There are no labels in this file.");
    }
    if members.iter().all(|member| is_payment(&member.1)) {
        let items: Vec<&Value> = members.iter().map(|member| &member.1).collect();
        return from_payments(&items, file);
    }
    let nested = members.iter().filter(|member| matches!(member.1, Value::Object(_) | Value::List(_))).count();
    let known = members.iter().filter(|member| record::guess(&member.0) != Kind::Other).count();
    if nested > 0 || known == 0 {
        return refused("Something else", "This is a JSON file, but not one of labels: nothing in it is a transaction ID or a Bitcoin address with a label beside it.");
    }
    let mut out = contents("Electrum labels", "entry");
    let mut place = 1;
    for (name, value) in members {
        electrum_entry(name, value, file, place, &mut out);
        place += 1;
    }
    out
}

fn from_list(items: &[Value], file: usize) -> Contents {
    if !items.is_empty() && items.iter().all(is_payment) {
        let items: Vec<&Value> = items.iter().collect();
        return from_payments(&items, file);
    }
    let mut out = contents(STANDARD, "entry");
    out.notes.push("list");
    let mut place = 1;
    for item in items {
        let mut line = String::new();
        json::write(item, &mut line);
        standard_entry(item, &line, file, place, &mut out);
        place += 1;
    }
    if out.records.is_empty() && out.blank == 0 {
        return refused("Something else", "This is a JSON file, but not one of labels.");
    }
    out
}

/// Reads a file in the standard's own form, one object on each line.
fn from_lines(all: &[&str], file: usize) -> Contents {
    let mut out = contents(STANDARD, "line");
    let mut place = 1;
    for line in all {
        if !line.trim().is_empty() {
            match json::parse(line) {
                Ok(value) => standard_entry(&value, line, file, place, &mut out),
                Err(problem) => out.problem(place, problem.why, line),
            }
        }
        place += 1;
    }
    out
}

/// Reads Electrum's file line by line when it is broken as a whole, such as one that was cut short or edited by
/// hand. Electrum writes each label on a line of its own.
fn from_broken(all: &[&str], file: usize) -> Contents {
    let mut out = contents("Electrum labels", "line");
    out.notes.push("mended");
    let mut place = 1;
    for line in all {
        let bare = line.trim();
        if !bare.is_empty() && bare != "{" && bare != "}" {
            let bare = bare.strip_prefix('{').unwrap_or(bare);
            let bare = bare.strip_suffix('}').unwrap_or(bare).trim_end();
            let bare = bare.strip_suffix(',').unwrap_or(bare);
            match json::parse(&format!("{{{bare}}}")) {
                Ok(Value::Object(members)) => {
                    for (name, value) in &members {
                        electrum_entry(name, value, file, place, &mut out);
                    }
                }
                Ok(_) => out.problem(place, "it isn't an ID or address with a label", line),
                Err(problem) => out.problem(place, problem.why, line),
            }
        }
        place += 1;
    }
    // Some other file that has names with texts beside them.
    if out.records.iter().all(|record| record.kind == Kind::Other) {
        return refused("Something else", BROKEN);
    }
    out
}

const BROKEN: &str = "This looks like a JSON file that is broken, and no label could be read from it.";

fn from_text(text: &str, file: usize, choice: &Choice) -> Contents {
    let start = text.trim_start();
    if start.is_empty() {
        return refused("An empty file", "There is nothing in this file.");
    }
    if text.contains('\0') {
        return refused("Something else", BINARY);
    }
    if start.starts_with("BIE1") || start.starts_with("QklFMQ") {
        return refused("A wallet file", WALLET);
    }
    if start.starts_with('{') || start.starts_with('[') {
        let all = text::lines(text);
        return match json::parse(text) {
            Ok(Value::List(items)) => from_list(&items, file),
            // One entry by itself is a file of one line.
            Ok(value) if all.len() == 1 && json::member(&value, "ref").is_some() => from_lines(&all, file),
            Ok(value) => from_object(&value, file),
            Err(_) => {
                let first = all.iter().find(|line| !line.trim().is_empty()).copied().unwrap_or("");
                let whole = matches!(json::parse(first), Ok(Value::Object(_)));
                // Entries that a program has laid out over several lines each.
                if !whole {
                    if let Some(values) = json::parse_many(text) {
                        if values.iter().all(|value| json::member(value, "ref").is_some()) || values.iter().all(is_payment) {
                            let mut out = from_list(&values, file);
                            out.notes.retain(|note| *note != "list");
                            return out;
                        }
                    }
                }
                let by_line = from_lines(&all, file);
                if whole || !by_line.records.is_empty() || by_line.blank > 0 {
                    return by_line;
                }
                from_broken(&all, file)
            }
        };
    }
    table::from_table(text, file, choice)
}

const BINARY: &str = "This isn't a text file, so it isn't a file of labels.";

/// What a file is that isn't text at all, by its first bytes.
fn not_text(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"PK\x03\x04") {
        return Some("This is a zip archive, or a spreadsheet file such as .xlsx, which is one inside. Unzip it and open the file that is in it, or save the spreadsheet as CSV.");
    }
    if bytes.starts_with(b"7z\xbc\xaf") || bytes.starts_with(b"Rar!") || bytes.starts_with(b"\x1f\x8b") {
        return Some("This is an archive. Unpack it, and open the file that is in it.");
    }
    if bytes.starts_with(b"\xd0\xcf\x11\xe0") {
        return Some("This may be a spreadsheet of an older Excel (.xls). Open it in a spreadsheet and save it as CSV.");
    }
    for start in [&b"\x89PNG"[..], b"%PDF", b"\xff\xd8\xff", b"GIF8", b"SQLite format 3", b"\x7fELF", b"MZ\x90"] {
        if bytes.starts_with(start) {
            return Some(BINARY);
        }
    }
    None
}

/// Reads a file. `file` is its number among those that are open.
pub fn read(bytes: &[u8], file: usize, choice: &Choice, words: &Words) -> Contents {
    if let Some(why) = not_text(bytes) {
        return refused("Something else", why);
    }
    let decoded = text::decode(bytes);
    // Looked for in the whole text, wherever in the file it stands and whether or not the file can be read.
    if let Some(found) = words.secret_in(&decoded.text) {
        let mut out = refused("A file with a secret in it", "Nothing was kept of this file.");
        out.secret = Some(found);
        return out;
    }
    let mut out = from_text(&decoded.text, file, choice);
    if !decoded.note.is_empty() && out.refused.is_empty() {
        out.notes.push(decoded.note);
    }
    out
}

/// The text of an address or an ID, shortened in the middle, for a line that a person reads.
pub fn short(reference: &str) -> String {
    if reference.len() <= 24 || !reference.is_ascii() {
        return String::from(reference);
    }
    format!("{}…{}", &reference[..10], &reference[reference.len() - 8..])
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::record::tests::ADDRESS;
    use crate::record::tests::TXID;

    const STANDARD_NAME: &str = super::STANDARD;

    /// Reads a text as a file, and checks that nothing in it goes uncounted.
    pub fn open(text: &str) -> Contents {
        let out = read(text.as_bytes(), 0, &NO_CHOICE, &Words::new());
        assert_eq!(out.count, out.records.len() + out.blank + out.unreadable, "{text}");
        out
    }

    /// The fragment in BIP 329's own list of test vectors.
    const STANDARD: &str = include_str!("fixtures/bip-0329.jsonl");

    #[test]
    fn reads_the_standards_own_example() {
        let out = open(STANDARD);
        assert_eq!((out.count, out.records.len(), out.problems.len(), out.unit), (8, 8, 0, "line"));
        let kinds: Vec<Kind> = out.records.iter().map(|record| record.kind).collect();
        assert_eq!(kinds, vec![Kind::Tx, Kind::Addr, Kind::Pubkey, Kind::Input, Kind::Output, Kind::Xpub, Kind::Spscan, Kind::Tx]);
        assert_eq!(out.records[0].origin, "wpkh([d34db33f/84'/0'/0'])");
        assert_eq!(out.records[4].spendable, Some(false));
        assert_eq!(out.records[7].label.as_deref(), Some("Account #1 Transaction"));
        let noted: Vec<usize> = out.records.iter().filter(|record| !record.notes.is_empty()).map(|record| record.place).collect();
        assert_eq!(noted, vec![7], "only the scan key has something to know");
    }

    #[test]
    fn keeps_what_else_a_wallet_says_and_leaves_out_what_has_no_label() {
        let out = open(&format!(
            "{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"Coffee\",\"height\":800000,\"rate\":{{\"USD\":105620.00}}}}\n{{\"type\":\"addr\",\"ref\":\"{ADDRESS}\",\"heights\":[]}}\n\n{{\"type\":\"output\",\"ref\":\"{TXID}:1\",\"spendable\":false}}\n"
        ));
        assert_eq!((out.count, out.records.len(), out.blank), (3, 2, 1));
        assert_eq!(out.records[0].extra[1], (String::from("rate"), Value::Object(vec![(String::from("USD"), Value::Number(String::from("105620.00")))])));
        assert_eq!((out.records[1].label.clone(), out.records[1].spendable, out.records[1].place), (None, Some(false), 4));
    }

    #[test]
    fn nothing_that_is_odd_goes_without_a_word() {
        let entry = |more: &str| open(&format!("{{\"type\":\"output\",\"ref\":\"{TXID}:0\"{more}}}"));
        for more in [",\"label\":[\"C\"]", ",\"label\":{}", ",\"spendable\":0", ",\"spendable\":\"no\""] {
            assert_eq!(entry(more).unreadable, 1, "{more}");
        }
        assert_eq!(open(&format!("{{\"type\":\" \",\"ref\":\"{TXID}\",\"label\":\"x\"}}")).unreadable, 1);
        assert_eq!(entry(",\"label\":\"C\",\"spendable\":0").records[0].notes, vec!["odd-freeze"]);
        assert_eq!(entry(",\"label\":\"A\",\"label\":\"B\"").records[0].notes, vec!["twice"]);
        assert_eq!(entry(",\"label\":\"#kyc #collection_savings\",\"spendable\":false").records[0].notes, vec!["tag-frozen"]);
        for more in [",\"label\":\"#kyc\",\"spendable\":true", ",\"label\":\"#kyc\"", ",\"label\":\"Rent #kyc\",\"spendable\":false"] {
            assert!(entry(more).records[0].notes.is_empty(), "{more}");
        }
        assert!(entry(",\"label\":\"A\",\"label\":\"A\"").records[0].notes.is_empty());
        // Only a coin can be frozen.
        let tx = open(&format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"spendable\":false}}\n{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"x\",\"spendable\":false}}"));
        assert_eq!((tx.blank, tx.records.len(), tx.records[0].spendable), (1, 1, None));
        let table = open(&format!("type,ref,label,origin,spendable,other\ntx,{TXID},x,,FALSE,\noutput,{TXID}:0,x,,FALSE,\noutput,{TXID}:1,x,,no,\n"));
        assert_eq!(table.records.iter().map(|record| (record.spendable, record.notes.len())).collect::<Vec<(Option<bool>, usize)>>(), vec![(None, 0), (Some(false), 0), (None, 1)]);
        let nunchuk = open(&format!("{{\"coininfo\":[{{\"coin\":\"{TXID}\",\"memo\":\"x\",\"locked\":1}}]}}"));
        assert_eq!(nunchuk.records[0].spendable, None);
        // Neither a very long name nor thousands of parts can make it slow.
        let long = open(&format!("{{\"type\":\"xpub\",\"ref\":\"xpub{}\",\"label\":\"x\"}}", "a".repeat(300_000)));
        assert_eq!((long.unreadable, long.problems[0].text.chars().count()), (1, 81));
        let mut parts = String::new();
        for n in 0..1000 {
            parts.push_str(&format!(",\"p{n}\":1"));
        }
        assert_eq!(entry(&parts).unreadable, 1);
        for text in [format!("Txid,Label\nxpub{},x\n{TXID},\n", "a".repeat(300_000)), format!("{{\"{}\":\"x\",\"{TXID}\":\"\"}}", "1".repeat(300_000)), format!("type,ref,label,origin,spendable,other\naddr,{},x,,,\n", "q".repeat(300_000))] {
            assert_eq!((open(&text).unreadable, open(&text).records.len()), (1, 0), "{}", &text[..20]);
        }
        let zeros = open(&format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"x\"}}\n{}", "0\n".repeat(3000)));
        assert_eq!((zeros.count, zeros.unreadable, zeros.problems.len()), (3001, 3000, 1000));
    }

    #[test]
    fn reads_entries_that_are_laid_out_over_several_lines() {
        let out = open(&format!("{{\n  \"type\": \"tx\",\n  \"ref\": \"{TXID}\",\n  \"label\": \"Rent\"\n}}\n{{\n  \"type\": \"addr\",\n  \"ref\": \"{ADDRESS}\",\n  \"label\": \"Dave\"\n}}\n"));
        assert_eq!((out.title.as_str(), out.unit, found(&out), out.notes.len()), (STANDARD_NAME, "entry", vec![(Kind::Tx, "Rent"), (Kind::Addr, "Dave")], 0));
        // The same with a slip in it is not taken for a file of Electrum's.
        assert!(open(&format!("{{\n  \"type\": \"tx\",\n  \"ref\": \"{TXID}\"\n  \"label\": \"Rent\"\n}}\n")).refused.contains("broken"));
    }

    #[test]
    fn an_id_of_nothing_but_hidden_characters_is_none() {
        let line = |more: &str| open(&format!("{{\"type\":\"output\",\"ref\":\"\u{200b}\"{more}}}\n{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"Rent\"}}\n"));
        for (more, unreadable, blank) in [(",\"label\":\"Food\"", 1, 0), (",\"spendable\":false", 1, 0), ("", 0, 1), (",\"label\":\"\"", 0, 1)] {
            let out = line(more);
            assert_eq!((out.count, out.unreadable, out.blank, found(&out)), (2, unreadable, blank, vec![(Kind::Tx, "Rent")]), "{more}");
        }
        assert_eq!(line(",\"label\":\"Food\"").problems[0].text, "Food");
    }

    #[test]
    fn a_lightning_payment_is_not_a_transaction() {
        let hash = "c".repeat(64);
        let node = format!("02{}", "d".repeat(64));
        let zeus = open(&format!("Destination,Payment Request,Payment Hash,Amount Paid (sat),Memo,Note,Creation Date\n{node},lnbc1x,{hash},5,,for Ann,2026\n{node},lnbc1x,{hash},5,,,2026\n"));
        assert_eq!((zeus.records.len(), zeus.unreadable, zeus.blank, zeus.problems[0].why.as_str()), (0, 1, 1, LIGHTNING));
        let invoices = open(&format!("Amount Paid (sat),Payment Request,Payment Hash,Memo,Note,Creation Date,Expiry\n5,lnbc1x,{hash},,for Ann,2026,1\n"));
        assert_eq!((invoices.records.len(), invoices.unreadable), (0, 1));
        // BlueWallet has the payment's hash in place of a transaction's ID, and says so in another column.
        let blue = open(&format!("Date,Transaction ID,Type,Memo,Block Hash,Payment Hash,Payment Request\n1,{hash},x,Coffee,,{hash},\n1,{TXID},x,Rent,,,\n"));
        assert_eq!((found(&blue), blue.unreadable), (vec![(Kind::Tx, "Rent")], 1));
        let own = open(&format!("Payment hash,Label\n{hash},Coffee\n"));
        assert!(own.records.is_empty() && !own.refused.is_empty() || own.unreadable == 1, "{own:?}");
    }

    #[test]
    fn mends_what_wallets_would_skip() {
        let out = open(&format!(
            "{{\"type\":\"Address\",\"ref\":\" {} \",\"label\":\"a\\nb\"}}\n{{\"type\":\"output\",\"ref\":\"{TXID}:0\",\"label\":2024,\"spendable\":\"false\"}}",
            ADDRESS.to_uppercase()
        ));
        assert_eq!(out.records[0].reference, ADDRESS);
        assert_eq!((out.records[0].kind, out.records[0].word.as_str(), out.records[0].label.as_deref()), (Kind::Addr, "addr", Some("a b")));
        assert_eq!(out.records[0].notes, vec!["renamed", "breaks", "spaces", "capitals"]);
        assert_eq!((out.records[1].label.as_deref(), out.records[1].spendable), (Some("2024"), Some(false)));
        assert_eq!(out.records[1].notes, vec!["quoted", "not-text"]);
    }

    #[test]
    fn says_what_is_wrong_with_a_line() {
        let out = open(&format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"ok\"}}\n{{\"type\":\"tx\",\"label\":\"no ref\"}}\n{{\"ref\":\"{TXID}\"}}\n{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"cut\n[1]\n"));
        assert_eq!(out.records.len(), 1);
        let whys: Vec<(usize, &str)> = out.problems.iter().map(|problem| (problem.place, problem.why.as_str())).collect();
        assert_eq!(
            whys,
            vec![
                (2, "it doesn't say which one the label is for: “ref” is missing"),
                (3, "it doesn't say what the label is for: “type” is missing"),
                (4, "a text has no closing quotation mark"),
                (5, "an entry should stand in curly brackets"),
            ]
        );
        assert_eq!(out.problems[0].text, "{\"type\":\"tx\",\"label\":\"no ref\"}");
    }

    #[test]
    fn reads_electrums_file() {
        let out = open(&format!("{{\n    \"{ADDRESS}\": \"Dave\",\n    \"{TXID}\": \"Caf\\u00e9\",\n    \"{TXID}:1\": \"change\",\n    \"{}\": null,\n    \"oddity\": \"x\"\n}}", TXID.replace('f', "0")));
        assert_eq!((out.title.as_str(), out.count, out.blank, out.unit), ("Electrum labels", 5, 1, "entry"));
        let found: Vec<(Kind, &str)> = out.records.iter().map(|record| (record.kind, record.label.as_deref().unwrap_or(""))).collect();
        assert_eq!(found, vec![(Kind::Addr, "Dave"), (Kind::Tx, "Café"), (Kind::Output, "change"), (Kind::Other, "x")]);
        assert_eq!(out.notes, vec!["guessed"]);
    }

    #[test]
    fn reads_what_is_left_of_a_broken_file() {
        let out = open(&format!("{{\n    \"{ADDRESS}\": \"Dave\",\n    \"{TXID}\": \"the \"big\" one\",\n    \"{TXID}:1\": \"change\",\n    \"{TXID}:2\": \"cut of"));
        assert_eq!((out.records.len(), out.problems.len(), out.unit), (2, 2, "line"));
        assert_eq!(out.notes, vec!["mended"]);
        assert_eq!((out.problems[0].place, out.problems[0].why.as_str()), (3, "a comma or a closing bracket is missing"));
        assert_eq!((out.problems[1].place, out.problems[1].why.as_str()), (5, "a text has no closing quotation mark"));
    }

    #[test]
    fn a_whole_wallet_or_a_secret_is_refused_and_not_shown() {
        for text in [
            "{\"keystore\":{\"type\":\"bip32\",\"seed\":\"x\"},\"seed_version\":59,\"labels\":{}}",
            "QklFMQKnRm0pLvNfPD3+cGVwUW1r",
        ] {
            let out = open(text);
            assert!(out.refused.contains("whole wallet") && out.records.is_empty(), "{text}");
        }
        let words = "legal winner thank year wave sausage worth useful legal winner thank yellow";
        let out = open(&format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"{words}\"}}"));
        assert_eq!((out.secret.map(|found| found.what), out.records.len(), out.problems.len()), (Some("recovery words"), 0, 0));
        assert!(!format!("{out:?}").contains("sausage"));
    }

    pub fn found(out: &Contents) -> Vec<(Kind, &str)> {
        out.records.iter().map(|record| (record.kind, record.label.as_deref().unwrap_or(""))).collect()
    }

    #[test]
    fn says_why_a_file_is_not_one_of_labels() {
        for (text, why) in [
            ("a,b\n1,2\n", "it needs a column with your labels"),
            ("Label,Colour\nDave,red\n", "none with transaction IDs"),
            ("Dear Dave, here are my labels.", "isn't a file of labels"),
            ("\u{0}Label", "isn't a text file"),
            ("  \n ", "nothing in this file"),
            ("{}", "no labels"),
            ("[]", "not one of labels"),
            ("{\"name\":\"x\",\"version\":\"1\"}", "not one of labels"),
            ("{\"a", "broken"),
            ("PK\u{3}\u{4}....", "Unzip it"),
            ("%PDF-1.7", "isn't a text file"),
            ("a\0b", "isn't a text file"),
        ] {
            let out = open(text);
            assert!(out.refused.contains(why) && out.records.is_empty(), "{text}: {}", out.refused);
        }
    }

    #[test]
    fn reads_other_json() {
        assert_eq!(open(&format!("[{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"x\"}}]")).notes, vec!["list"]);
        let specter = open(&format!("{{\"alias\":\"w\",\"keys\":[],\"labels\":{{\"Dave\":[\"{ADDRESS}\"],\"Rent\":[\"{ADDRESS}\",\"1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2\"]}}}}"));
        assert_eq!((specter.title.as_str(), found(&specter)), ("Specter labels", vec![(Kind::Addr, "Dave"), (Kind::Addr, "Rent"), (Kind::Addr, "Rent")]));
        // Electrum's history, whose entries have names of their own.
        let history = open(&format!(
            "{{\"{TXID}\":{{\"txid\":\"{TXID}\",\"label\":\"Rent\",\"height\":1}},\"x\":{{\"payment_hash\":\"{TXID}\",\"label\":\"Zap\"}},\"group:y\":{{\"txid\":\"\",\"label\":\"Swap\",\"children\":[{{\"txid\":\"{TXID}\",\"label\":\"One half\"}}]}},\"z\":{{\"txid\":\"{TXID}\",\"label\":\"\"}}}}"
        ));
        assert_eq!((history.title.as_str(), found(&history), history.blank, history.problems.len()), ("A list of payments", vec![(Kind::Tx, "Rent"), (Kind::Tx, "One half")], 1, 2));
        let nunchuk = open(&format!(
            "{{\"tags\":[],\"collections\":[],\"coininfo\":[{{\"coin\":\"{TXID}\",\"memo\":\"Rent\",\"locked\":0}},{{\"coin\":\"{TXID}:1\",\"memo\":\"\",\"locked\":1}},{{\"coin\":\"{TXID}:2\",\"memo\":\"\",\"locked\":0}},{{\"coin\":5}}]}}"
        ));
        assert_eq!((nunchuk.title.as_str(), found(&nunchuk), nunchuk.blank, nunchuk.problems.len()), ("Nunchuk labels", vec![(Kind::Tx, "Rent"), (Kind::Output, "")], 1, 1));
        assert_eq!(nunchuk.records[1].spendable, Some(false));
        let tagged = open(&format!(
            "{{\"tags\":[{{\"name\":\"#kyc\",\"coins\":[\"{TXID}:0\",\"{TXID}:5\"]}}],\"collections\":[{{\"name\":\"savings\",\"coins\":[\"{TXID}:0\"]}}],\"coininfo\":[{{\"coin\":\"{TXID}:0\",\"memo\":\"Rent\",\"locked\":0}}]}}"
        ));
        assert_eq!((found(&tagged), tagged.count, tagged.notes.clone()), (vec![(Kind::Output, "Rent #kyc #collection_savings"), (Kind::Output, "#kyc")], 2, vec!["tags"]));
        let liana = open(&format!("{{\"accounts\":[{{\"descriptor\":\"wsh()\",\"labels\":[{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"Rent\"}}]}}],\"network\":\"bitcoin\"}}"));
        assert_eq!((liana.title.as_str(), found(&liana), liana.notes.len()), ("The labels in a wallet's backup", vec![(Kind::Tx, "Rent")], 0));
        let listed = open(&format!("{{\"summary\":{{}},\"transactions\":[{{\"txid\":\"{TXID}\",\"label\":\"Rent\"}}]}}"));
        assert_eq!(found(&listed), vec![(Kind::Tx, "Rent")]);
        assert_eq!(open(&format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"x\"}}")).unit, "line");
    }

    #[test]
    fn shortens_a_long_reference() {
        assert_eq!(short(TXID), "f91d0a8a78…96c8aafd");
        assert_eq!(short("1BvBM"), "1BvBM");
    }
}
