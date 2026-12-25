//! The files that are open, what a person has changed, and what comes out. The page and the command-line
//! program both work through this, so that they give the same results.

use std::collections::BTreeMap;

use crate::json;
use crate::json::Value;
use crate::merge;
use crate::merge::Entry;
use crate::read;
use crate::read::Choice;
use crate::read::Contents;
use crate::record;
use crate::record::Kind;
use crate::record::Record;
use crate::record::Weight;
use crate::secrets::Words;
use crate::sha256;
use crate::text;
use crate::wallets;
use crate::wallets::Wallet;
use crate::write;
use crate::write::Item;
use crate::write::Written;

/// How many labels for one thing are shown to choose from.
const MOST_CHOICES: usize = 20;

struct Open {
    /// Its own number, which no other file gets, also after it is closed.
    id: usize,
    name: String,
    bytes: Vec<u8>,
    choice: Choice,
    contents: Contents,
}

/// What a person did to an entry.
#[derive(Debug, Clone, PartialEq)]
struct Edit {
    /// The label that was typed or chosen, which is empty for one that was taken away.
    label: Option<String>,
    skip: bool,
    /// The labels that the files had for it at the time. One that comes later is something new to decide.
    known: Vec<String>,
}

/// The notes that are about a label, and say nothing any more once a person has typed or chosen another.
const ABOUT_THE_LABEL: [&str; 14] = ["conflict", "repeat", "long", "uneven", "fewer", "twice", "commas", "commas-look", "marks", "outer", "hiding", "breaks", "unseen", "not-text"];

/// What a person wants in the file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wish<'a> {
    pub wallet: &'a Wallet,
    /// Whether to keep the note of which wallet a label came from, if the new wallet looks at it.
    pub keep_origin: bool,
    /// The wallet whose labels are wanted, by that note, or nothing for all of them.
    pub only: &'a str,
}

pub struct Session {
    words: Words,
    files: Vec<Open>,
    entries: Vec<Entry>,
    /// What a person did, each time under the next number.
    edits: BTreeMap<usize, Edit>,
    /// The places in the files that each of those was done to. An entry can come apart when a file is closed, and
    /// grow when one is opened, so this is what an edit holds on to. First what the entry is about, then the
    /// file's own number and the place in it, and the number of the edit.
    edited: BTreeMap<String, BTreeMap<(usize, usize), usize>>,
    /// How many files were opened, and how many edits made, for the next number of each.
    opened: usize,
    made: usize,
}

/// How the numbers add up: what was read is what is saved and everything that isn't, with the reason.
#[derive(Debug, Clone, PartialEq)]
pub struct Count {
    /// All that the files have in them.
    pub read: usize,
    pub unreadable: usize,
    pub blank: usize,
    /// Entries that went into another one, since both are about the same thing.
    pub joined: usize,
    /// Entries that a person left out.
    pub skipped: usize,
    /// Entries that can't come along, for whichever reason.
    pub no_place: usize,
    pub saved: usize,
}

/// What saving gives: the file, the count, and how often each note was given.
pub struct Outcome {
    pub written: Written,
    pub count: Count,
    /// The codes of the notes with how many entries have each, first those of entries that stay behind.
    pub behind: Vec<(&'static str, usize)>,
    pub changed: Vec<(&'static str, usize)>,
    /// With one of several wallets chosen: how many entries of the file don't say which one they are from.
    pub unnamed: usize,
}

/// What an entry is about: the kind of thing, and its ID or address.
fn thing(record: &Record) -> String {
    format!("{}\n{}", record.word, record.reference)
}

/// What tells an entry from every other. A page sends it back with a change, which then can't go to a wrong one.
fn key(record: &Record) -> String {
    let all = format!("{}\n{}", thing(record), merge::same_origin(&record.origin));
    sha256::hex(&sha256::digest(all.as_bytes())[..12])
}

/// The labels that the files have for an entry.
fn labels_of(entry: &Entry) -> Vec<String> {
    if entry.choices.is_empty() {
        entry.record.label.iter().cloned().collect()
    } else {
        entry.choices.iter().map(|choice| choice.label.clone()).collect()
    }
}

fn tally(list: &mut Vec<(&'static str, usize)>, code: &'static str) {
    match list.iter_mut().find(|known| known.0 == code) {
        Some(known) => known.1 += 1,
        None => list.push((code, 1)),
    }
}

/// `1 label` or `2 labels`.
pub fn counted(number: usize, one: &str, many: &str) -> String {
    format!("{number} {}", if number == 1 { one } else { many })
}

impl Session {
    pub fn new() -> Session {
        Session { words: Words::new(), files: Vec::new(), entries: Vec::new(), edits: BTreeMap::new(), edited: BTreeMap::new(), opened: 0, made: 0 }
    }

    /// Opens a file. One that has a secret in it leaves nothing behind but its name and the reason.
    pub fn open(&mut self, name: &str, bytes: Vec<u8>, choice: Choice) -> &Contents {
        let contents = read::read(&bytes, self.files.len(), &choice, &self.words);
        let bytes = if contents.columns.is_some() { bytes } else { Vec::new() };
        self.opened += 1;
        self.files.push(Open { id: self.opened, name: text::shown(name), bytes, choice, contents });
        self.join();
        &self.files[self.files.len() - 1].contents
    }

    /// Reads a table again with the columns that a person chose.
    pub fn choose_columns(&mut self, file: usize, choice: Choice) {
        if file < self.files.len() && self.files[file].contents.columns.is_some() {
            self.files[file].choice = choice;
            self.files[file].contents = read::read(&self.files[file].bytes, file, &choice, &self.words);
            self.join();
        }
    }

    pub fn close(&mut self, file: usize) {
        if file < self.files.len() {
            self.files.remove(file);
            let mut i = file;
            while i < self.files.len() {
                for record in self.files[i].contents.records.iter_mut() {
                    record.file = i;
                }
                i += 1;
            }
            self.join();
        }
    }

    fn join(&mut self) {
        let mut records: Vec<Record> = Vec::new();
        for file in &self.files {
            records.extend(file.contents.records.iter().cloned());
        }
        self.entries = merge::merge(&records);
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The numbers of what a person did to the places that an entry is from, the last of them at the end. There can be
    /// two if the entry was two when it was done.
    fn edits_of(&self, entry: &Entry) -> Vec<usize> {
        let mut numbers: Vec<usize> = Vec::new();
        if self.edited.is_empty() {
            return numbers;
        }
        if let Some(places) = self.edited.get(thing(&entry.record).as_str()) {
            for (file, place) in &entry.found {
                if let Some(number) = places.get(&(self.files[*file].id, *place)) {
                    numbers.push(*number);
                }
            }
        }
        numbers.sort_unstable();
        numbers.dedup();
        numbers
    }

    /// What a person did last to any of the places that an entry is from.
    fn edit_of(&self, entry: &Entry) -> Option<&Edit> {
        match self.edits_of(entry).last() {
            Some(number) => self.edits.get(number),
            None => None,
        }
    }

    /// The labels that a person typed for parts of an entry before they were one, except the one that counts.
    fn typed_before(&self, entry: &Entry) -> Vec<&str> {
        let numbers = self.edits_of(entry);
        let mut typed: Vec<&str> = Vec::new();
        let mut last = "";
        for number in &numbers {
            last = match self.edits.get(number) {
                Some(Edit { label: Some(label), .. }) => label,
                _ => "",
            };
            if !last.is_empty() && !typed.contains(&last) {
                typed.push(last);
            }
        }
        typed.retain(|label| *label != last);
        typed
    }

    /// Changes what is kept of a person's work on an entry, and forgets it if nothing is left of it.
    fn edit(&mut self, id: usize, change: impl FnOnce(&mut Edit)) {
        if id >= self.entries.len() {
            return;
        }
        let entry = &self.entries[id];
        let mut edit = match self.edit_of(entry) {
            Some(edit) => edit.clone(),
            None => Edit { label: None, skip: false, known: Vec::new() },
        };
        edit.known = labels_of(entry);
        change(&mut edit);
        if edit.label == entry.record.label && entry.choices.is_empty() {
            edit.label = None;
        }
        // Each place has one edit, so an older one is gone from these.
        let about = thing(&entry.record);
        let mut places = self.edited.remove(about.as_str()).unwrap_or(BTreeMap::new());
        let done = edit.label.is_some() || edit.skip;
        if done {
            self.made += 1;
            self.edits.insert(self.made, edit);
        }
        for (file, place) in &entry.found {
            let at = (self.files[*file].id, *place);
            if done {
                places.insert(at, self.made);
            } else {
                places.remove(&at);
            }
        }
        if !places.is_empty() {
            self.edited.insert(about, places);
        }
    }

    /// Gives an entry a label. One that was left out is back with it.
    pub fn set_label(&mut self, id: usize, label: &str) {
        let (label, _) = record::clean_label(label);
        self.edit(id, |edit| {
            edit.skip = edit.skip && label.is_none();
            edit.label = Some(label.unwrap_or(String::new()));
        });
    }

    pub fn skip(&mut self, id: usize, on: bool) {
        self.edit(id, |edit| edit.skip = on);
    }

    /// Takes back what a person did to an entry.
    pub fn undo(&mut self, id: usize) {
        self.edit(id, |edit| {
            edit.label = None;
            edit.skip = false;
        });
    }

    /// The wallets that the labels name, each as it is first written, and how many labels name one.
    fn origins(&self) -> (Vec<(&str, usize)>, usize) {
        let mut origins: Vec<(String, &str, usize)> = Vec::new();
        let mut named = 0;
        for entry in &self.entries {
            let origin = entry.record.origin.as_str();
            if origin.is_empty() {
                continue;
            }
            named += 1;
            let same = merge::same_origin(origin);
            match origins.iter().position(|known| known.0 == same) {
                Some(at) => origins[at].2 += 1,
                None if origins.len() < 50 => origins.push((same, origin, 1)),
                None => {}
            }
        }
        (origins.into_iter().map(|origin| (origin.1, origin.2)).collect(), named)
    }

    /// Whether it is better to keep the note of which wallet a label came from. Sparrow skips each label that
    /// names a wallet with other keys or another kind of address, and says nothing. With labels of one wallet
    /// the note has no use, so it goes. With several, it is what keeps them apart.
    pub fn should_keep_origin(&self) -> bool {
        self.origins().0.len() > 1
    }

    /// Whether a person has changed anything that isn't in the files.
    pub fn is_edited(&self) -> bool {
        self.entries.iter().any(|entry| self.edit_of(entry).is_some())
    }

    /// An entry as it will be saved, with a person's changes.
    fn current(&self, entry: &Entry) -> Item {
        self.changed(entry, &entry.record)
    }

    /// An entry, or the part of it that `record` is, with a person's changes.
    fn changed(&self, entry: &Entry, record: &Record) -> Item {
        let mut record = record.clone();
        let mut skip = None;
        if let Some(edit) = self.edit_of(entry) {
            if let Some(label) = &edit.label {
                record.notes.retain(|note| !ABOUT_THE_LABEL.contains(note));
                if label.chars().count() > record::LONGEST {
                    record.note("long");
                }
                record.label = if label.is_empty() { None } else { Some(label.clone()) };
            }
            // Without its label there may be nothing left to save.
            if edit.skip || record.is_blank() {
                skip = Some("skipped");
            }
            let own = edit.label.as_deref().unwrap_or("").trim();
            let new = labels_of(entry).iter().any(|found| !edit.known.contains(found) && (edit.skip || found.trim() != own));
            if new || !self.typed_before(entry).is_empty() {
                record.note(if skip.is_some() { "later-out" } else { "later" });
            }
        }
        Item { record, skip }
    }

    /// The entries as they will be saved. If the labels of one wallet are wanted, those of the others are left
    /// out. A label that doesn't say where it is from comes along, since nobody can tell, and a wallet has no harm
    /// from it. A public key without a name on it doesn't: it would show a whole other account to whoever gets the
    /// file.
    fn items(&self, only: &str) -> Vec<Item> {
        let from = |origin: &str| merge::same_origin(&text::shown(origin));
        let only = from(only);
        let mut items: Vec<Item> = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            let mut item = self.current(entry);
            if !only.is_empty() && item.skip.is_none() && from(&item.record.origin) != only {
                if matches!(item.record.kind, Kind::Xpub | Kind::Spscan | Kind::Pubkey) {
                    item.skip = Some(if item.record.origin.is_empty() { "unnamed-key" } else { "other-wallet" });
                } else if !item.record.origin.is_empty() {
                    match &entry.loose {
                        Some(loose) => {
                            item = self.changed(entry, loose);
                            item.record.note("loose");
                        }
                        None => item.skip = Some("other-wallet"),
                    }
                }
            }
            items.push(item);
        }
        items
    }

    /// What a page or a command line asks for, with what it leaves open filled in.
    pub fn wish<'a>(&self, wallet: &'a Wallet, keep_origin: Option<bool>, only: &'a str) -> Wish<'a> {
        Wish { wallet, keep_origin: keep_origin.unwrap_or(only.is_empty() && self.should_keep_origin()), only }
    }

    /// The name for the file. With the labels of one wallet only, it says which wallet.
    pub fn file_name(&self, wish: &Wish) -> String {
        let name = wish.wallet.file_name();
        let mut which = String::new();
        for c in wish.only.chars() {
            if c.is_ascii_alphanumeric() {
                which.push(c);
            } else if !which.is_empty() && !which.ends_with('-') {
                which.push('-');
            }
        }
        which.truncate(80);
        let which = which.trim_end_matches('-');
        if which.is_empty() { String::from(name) } else { name.replace("labels", &format!("labels-{which}")) }
    }

    /// What there would be in a file for a wallet.
    pub fn outcome(&self, wish: &Wish) -> Outcome {
        let items = self.items(wish.only);
        let written = write::write(&items, wish.wallet, wish.keep_origin, !wish.only.is_empty());
        let mut count = Count { read: 0, unreadable: 0, blank: 0, joined: 0, skipped: 0, no_place: 0, saved: 0 };
        let mut records = 0;
        for file in &self.files {
            count.read += file.contents.count;
            count.unreadable += file.contents.unreadable;
            count.blank += file.contents.blank;
            records += file.contents.records.len();
        }
        count.joined = records - self.entries.len();
        let mut behind: Vec<(&'static str, usize)> = Vec::new();
        let mut changed: Vec<(&'static str, usize)> = Vec::new();
        let mut unnamed = 0;
        let mut i = 0;
        while i < items.len() {
            let fate = &written.fates[i];
            if fate.kept {
                count.saved += 1;
                if items[i].record.origin.is_empty() {
                    unnamed += 1;
                }
                if items[i].record.notes.contains(&"loose") {
                    tally(&mut changed, "loose");
                }
            } else if fate.joined {
                count.joined += 1;
            } else if items[i].skip == Some("skipped") {
                count.skipped += 1;
            } else {
                count.no_place += 1;
            }
            for note in &fate.notes {
                tally(if fate.kept { &mut changed } else { &mut behind }, note);
            }
            i += 1;
        }
        Outcome { written, count, behind, changed, unnamed: if wish.only.is_empty() { 0 } else { unnamed } }
    }

    /// Whether a person should look at an entry: something is wrong with it, and it isn't left out. One that is left
    /// out is there too if something new has come for it since.
    fn is_doubtful(&self, item: &Item) -> bool {
        (item.skip.is_none() && merge::needs_a_look(&item.record)) || item.record.notes.contains(&"later-out")
    }

    /// Everything that a page shows above the list, as JSON.
    pub fn overview(&self) -> Value {
        let mut files: Vec<Value> = Vec::new();
        for file in &self.files {
            files.push(overview_of(file, self.changes_in(file)));
        }
        let items = self.items("");
        let mut look = 0;
        let mut fixed = 0;
        let mut skipped = 0;
        let mut frozen = 0;
        let (origins, named) = self.origins();
        let mut kinds: Vec<(&'static str, usize)> = Vec::new();
        for item in &items {
            if self.is_doubtful(item) {
                look += 1;
            }
            if is_fixed(&item.record) {
                fixed += 1;
            }
            if item.skip.is_some() {
                skipped += 1;
            }
            if is_frozen(item) {
                frozen += 1;
            }
            tally(&mut kinds, if item.record.kind == Kind::Other { "other" } else { record::word_of(item.record.kind) });
        }
        object(vec![
            ("files", Value::List(files)),
            ("total", number(items.len())),
            ("look", number(look)),
            ("fixed", number(fixed)),
            ("skipped", number(skipped)),
            ("frozen", number(frozen)),
            ("named", number(named)),
            ("origins", Value::List(origins.iter().map(|origin| object(vec![("note", text(&text::shown(origin.0))), ("count", number(origin.1))])).collect())),
            ("keep_origin", Value::Bool(self.should_keep_origin())),
            ("kinds", Value::Object(kinds.iter().map(|kind| (String::from(kind.0), number(kind.1))).collect())),
            ("edited", Value::Bool(self.is_edited())),
        ])
    }

    /// Some of the entries, as JSON: those that a view lets through, that have every word of a query in them, and
    /// that come after the one with the number `after`, if that is given.
    pub fn rows(&self, view: &View, query: &str, after: Option<usize>, most: usize, wish: &Wish) -> Value {
        let items = self.items(if view.is_about_the_file() { wish.only } else { "" });
        let fates = if view.is_about_the_file() { write::write(&items, wish.wallet, wish.keep_origin, !wish.only.is_empty()).fates } else { Vec::new() };
        let query = query.to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut rows: Vec<Value> = Vec::new();
        let mut found = 0;
        let mut left = 0;
        let mut id = 0;
        while id < items.len() {
            let item = &items[id];
            let wanted = match view.filter {
                "look" => self.is_doubtful(item),
                "fixed" => is_fixed(&item.record),
                "skipped" => item.skip.is_some(),
                "frozen" => is_frozen(item),
                "behind" => !fates[id].kept && !fates[id].joined && item.skip != Some("skipped"),
                "why" => fates[id].notes.contains(&view.why) || (view.why == "loose" && fates[id].kept && item.record.notes.contains(&"loose")),
                _ => true,
            };
            if wanted && self.has_words(id, &item.record, &words) {
                found += 1;
                if after.is_none_or(|after| id > after) {
                    if rows.len() < most {
                        rows.push(self.row(id, item, if fates.is_empty() { &[] } else { &fates[id].notes }, wish.wallet.name));
                    } else {
                        left += 1;
                    }
                }
            }
            id += 1;
        }
        object(vec![("found", number(found)), ("left", number(left)), ("rows", Value::List(rows))])
    }

    fn has_words(&self, id: usize, record: &Record, words: &[&str]) -> bool {
        if words.is_empty() {
            return true;
        }
        // Nearly every ID has any two digits in it, so a short word is looked for in what people write only.
        let mut said = String::new();
        let mut ids = String::new();
        let frozen = if record.spendable == Some(false) { "frozen" } else { "" };
        for part in [record.word.as_str(), kind_name(record.kind), record.label.as_deref().unwrap_or(""), frozen] {
            said.push_str(&part.to_lowercase());
            said.push('\n');
        }
        for choice in &self.entries[id].choices {
            said.push_str(&choice.label.to_lowercase());
            said.push('\n');
        }
        for part in [&record.reference, &record.origin] {
            ids.push_str(&part.to_lowercase());
            ids.push('\n');
        }
        words.iter().all(|word| said.contains(word) || (word.chars().count() > 3 && ids.contains(word)))
    }

    /// The names of the files that some places are in, or the places themselves if they are all in one file.
    fn where_from(&self, found: &[(usize, usize)], one_file: bool) -> String {
        let mut parts: Vec<String> = Vec::new();
        for (file, place) in found {
            let part = if one_file { place.to_string() } else { self.files[*file].name.clone() };
            if parts.len() < 4 && !parts.contains(&part) {
                parts.push(part);
            }
        }
        if parts.len() == 4 {
            parts[3] = String::from("others");
        }
        match found.first() {
            Some((file, _)) if one_file => format!("{}, {} {}", self.files[*file].name, self.files[*file].contents.unit, parts.join(" and ")),
            _ => parts.join(" and "),
        }
    }

    /// An entry as JSON. `reasons` are the notes on what becomes of it in the file for the wallet called `wallet`.
    pub fn row(&self, id: usize, item: &Item, reasons: &[&'static str], wallet: &str) -> Value {
        let entry = &self.entries[id];
        let record = &item.record;
        let mut notes: Vec<Value> = Vec::new();
        for wanted in [Weight::Look, Weight::Fixed, Weight::Know] {
            for note in reasons.iter().chain(record.notes.iter().filter(|note| !reasons.contains(note))) {
                if record::weight_of(note) == wanted && *note != "skipped" {
                    notes.push(object(vec![("code", text(note)), ("weight", text(weight_name(wanted))), ("words", text(&record::words_for(note, wallet)))]));
                }
            }
        }
        // The labels of the files, if there is something to choose.
        let one_file = entry.found.iter().all(|found| found.0 == entry.found[0].0);
        let mut choices: Vec<Value> = Vec::new();
        for choice in entry.choices.iter().take(MOST_CHOICES) {
            choices.push(object(vec![("label", text(&choice.label)), ("from", text(&self.where_from(&choice.found, one_file)))]));
        }
        let later = record.notes.iter().any(|note| note.starts_with("later"));
        if choices.is_empty() && later {
            choices.push(object(vec![("label", text(entry.record.label.as_deref().unwrap_or(""))), ("from", text(&self.where_from(&entry.found, one_file)))]));
        }
        for typed in self.typed_before(entry) {
            choices.push(object(vec![("label", text(typed)), ("from", text("typed by you"))]));
        }
        object(vec![
            ("id", number(id)),
            ("key", text(&key(&entry.record))),
            ("kind", text(kind_name(record.kind))),
            ("ref", text(&text::shown(&record.reference))),
            ("short", text(&read::short(&text::shown(&record.reference)))),
            ("label", text(record.label.as_deref().unwrap_or(""))),
            ("origin", text(&text::shown(&record.origin))),
            ("frozen", Value::Bool(record.spendable == Some(false))),
            ("notes", Value::List(notes)),
            ("choices", Value::List(choices)),
            ("more_choices", number(entry.choices.len().saturating_sub(MOST_CHOICES))),
            ("together", text(&merge::together(&entry.choices))),
            ("later", Value::Bool(later)),
            ("from", text(&self.where_from(&entry.found, false))),
            ("edited", Value::Bool(self.edit_of(entry).is_some())),
            ("skip", Value::Bool(item.skip == Some("skipped"))),
        ])
    }

    /// The row of one entry, as it is after a change. In a list that is about the new file, it says what becomes of
    /// it there.
    pub fn one(&self, id: usize, view: &View, wish: &Wish) -> Value {
        if id >= self.entries.len() {
            return Value::Null;
        }
        if !view.is_about_the_file() {
            return self.row(id, &self.current(&self.entries[id]), &[], wish.wallet.name);
        }
        let items = self.items(wish.only);
        let fates = write::write(&items, wish.wallet, wish.keep_origin, !wish.only.is_empty()).fates;
        self.row(id, &items[id], &fates[id].notes, wish.wallet.name)
    }

    /// Whether a change that a page sends is meant for the entry with this number.
    fn is_about(&self, id: usize, wanted: &str) -> bool {
        id < self.entries.len() && (wanted.is_empty() || key(&self.entries[id].record) == wanted)
    }

    /// The report that goes with a saved file: what was read, what was saved, and the reason for everything that
    /// wasn't or that is different now. The page and the program both offer it.
    pub fn report(&self, wish: &Wish, file_name: &str) -> String {
        let wallet = wish.wallet;
        let outcome = self.outcome(wish);
        let items = self.items(wish.only);
        let count = &outcome.count;
        let mut out = String::new();
        out.push_str("What became of your labels\n");
        let version = if wallet.version.is_empty() { String::new() } else { format!(", by the rules of version {}", wallet.version) };
        // The page offers the report before the file is saved, or when there is nothing to save.
        if count.saved > 0 {
            out.push_str(&format!("The file {}, for {}{version}.\n", text::shown(file_name), wallet.name));
        } else {
            out.push_str(&format!("There is no file for {}{version}, since no label can come along.\n", wallet.name));
        }
        if !wish.only.is_empty() {
            let more = match outcome.unnamed {
                0 => String::new(),
                1 => String::from(", and one that doesn't say where it is from"),
                more => format!(", and {more} that don't say where they are from"),
            };
            out.push_str(&format!("In it are the labels from {}{more}.\n", text::shown(wish.only)));
        }
        out.push_str("This report has your labels in it, so keep it as private as the label file, or delete it.\n\nFILES\n");
        for file in &self.files {
            out.push_str(&format!("  {}: {}\n", file.name, sentence_of(&file.contents)));
            for remark in file.contents.columns_taken().into_iter().chain(file.contents.remarks()) {
                out.push_str(&format!("      {remark}\n"));
            }
        }
        out.push_str("\nTHE COUNT\n");
        out.push_str(&format!("  {:>7}  read\n", count.read));
        for (number, words) in [
            (count.unreadable, "couldn't be read"),
            (count.blank, "had no label"),
            (count.joined, "were about the same thing as another entry, and are one with it"),
            (count.skipped, "you left out"),
            (count.no_place, "stay behind, each with its reason below"),
        ] {
            if number > 0 {
                out.push_str(&format!("  {:>7}  {words}\n", format!("- {number}")));
            }
        }
        out.push_str(&format!("  {:>7}  in the new file\n", format!("= {}", count.saved)));
        let mut section = String::new();
        for file in &self.files {
            for problem in &file.contents.problems {
                section.push_str(&format!("  {}, {} {}: {}.\n      {}\n", file.name, file.contents.unit, problem.place, problem.why, problem.text));
            }
            let more = file.contents.unreadable - file.contents.problems.len();
            if more > 0 {
                section.push_str(&format!("  {}: and {more} more\n", file.name));
            }
        }
        titled("COULDN'T BE READ", &section, &mut out);
        let mut behind = String::new();
        let mut look = String::new();
        let mut different = String::new();
        let mut i = 0;
        while i < items.len() {
            let record = &items[i].record;
            let fate = &outcome.written.fates[i];
            // Where several entries share a place in the file, this is the label that they have there together.
            let label = fate.label.as_deref().or(record.label.as_deref()).unwrap_or("(no label)");
            let line = format!("  {} {}{}\n      {label}\n", kind_name(record.kind), text::shown(&record.reference), if record.spendable == Some(false) { ", frozen" } else { "" });
            if fate.joined {
                // The entry that it is a part of says so.
            } else if !fate.kept {
                behind.push_str(&line);
                push_words(&fate.notes, wallet, &mut behind);
                // What there is to say of the entry itself, such as that the coin may never have been frozen.
                if !fate.notes.contains(&"skipped") {
                    let doubts: Vec<&'static str> = record.notes.iter().copied().filter(|note| record::weight_of(note) == Weight::Look && !fate.notes.contains(note)).collect();
                    push_words(&doubts, wallet, &mut behind);
                }
            } else {
                let of = |weight: Weight| -> Vec<&'static str> { record.notes.iter().chain(fate.notes.iter()).copied().filter(|note| record::weight_of(note) == weight).collect() };
                let doubts = of(Weight::Look);
                if !doubts.is_empty() {
                    look.push_str(&line);
                    push_words(&doubts, wallet, &mut look);
                }
                let changes = of(Weight::Fixed);
                let edited = self.edit_of(&self.entries[i]).is_some();
                if edited || !changes.is_empty() {
                    different.push_str(&line);
                }
                if edited {
                    different.push_str(&format!("      You changed this label. In your files it is: {}\n", labels_of(&self.entries[i]).join(", and ")));
                }
                push_words(&changes, wallet, &mut different);
            }
            i += 1;
        }
        titled("NOT IN THE NEW FILE", &behind, &mut out);
        titled("IN THE NEW FILE, AND WORTH A LOOK", &look, &mut out);
        titled("IN THE NEW FILE, AND DIFFERENT FROM YOUR OLD ONE", &different, &mut out);
        out
    }

    /// The names of the files, each with the sentence that says what it is and what there is to know of it.
    pub fn sentences(&self) -> Vec<(String, String, Vec<String>)> {
        self.files.iter().map(|file| (file.name.clone(), sentence_of(&file.contents), file.contents.columns_taken().into_iter().chain(file.contents.remarks()).collect())).collect()
    }

    /// How many changes would be lost if a file were closed: those to entries that no other open file has.
    fn changes_in(&self, file: &Open) -> usize {
        let is_elsewhere = |id: usize| id != file.id && self.files.iter().any(|other| other.id == id);
        self.edited.values().filter(|places| places.keys().any(|place| place.0 == file.id) && !places.keys().any(|place| is_elsewhere(place.0))).count()
    }
}

fn push_words(notes: &[&'static str], wallet: &Wallet, out: &mut String) {
    for note in notes {
        out.push_str(&format!("      {}\n", record::words_for(note, wallet.name)));
    }
}

fn titled(title: &str, section: &str, out: &mut String) {
    if !section.is_empty() {
        out.push_str(&format!("\n{title}\n{section}"));
    }
}

/// Which entries a page wants to show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View<'a> {
    pub filter: &'a str,
    /// With the filter `why`: the code of the note that the entries have.
    pub why: &'a str,
}

impl View<'_> {
    /// Whether it depends on what becomes of the entries in the new file.
    fn is_about_the_file(&self) -> bool {
        self.filter == "behind" || self.filter == "why"
    }
}

fn is_frozen(item: &Item) -> bool {
    item.record.spendable == Some(false) && item.skip.is_none()
}

fn is_fixed(record: &Record) -> bool {
    record.notes.iter().any(|note| record::weight_of(note) == Weight::Fixed)
}

/// What a file has in it, as a sentence.
pub fn sentence_of(contents: &Contents) -> String {
    if let Some(found) = &contents.secret {
        let (what, _) = found.words_for();
        return format!("{}: it {what}", contents.title);
    }
    if !contents.refused.is_empty() {
        return format!("{}. {}", contents.title, contents.refused);
    }
    let frozen = contents.records.iter().filter(|record| record.label.is_none()).count();
    let mut out = format!("{}, {}", contents.title, counted(contents.records.len() - frozen, "entry with a label", "entries with labels"));
    if frozen > 0 {
        out.push_str(&format!(", {}", counted(frozen, "frozen coin without one", "frozen coins without one")));
    }
    if contents.blank > 0 {
        out.push_str(&format!(", {} without{}", contents.blank, if frozen > 0 { " either" } else { "" }));
    }
    if contents.unreadable > 0 {
        out.push_str(&format!(", {} that couldn't be read", contents.unreadable));
    }
    out.push('.');
    out
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Tx => "transaction",
        Kind::Addr => "address",
        Kind::Pubkey => "public key",
        Kind::Input => "input",
        Kind::Output => "coin",
        Kind::Xpub => "wallet key",
        Kind::Spscan => "scan key",
        Kind::Other => "unknown",
    }
}

fn weight_name(weight: Weight) -> &'static str {
    match weight {
        Weight::Look => "look",
        Weight::Fixed => "fixed",
        Weight::Know => "know",
    }
}

fn overview_of(file: &Open, changes: usize) -> Value {
    let contents = &file.contents;
    let mut problems: Vec<Value> = Vec::new();
    for problem in &contents.problems {
        problems.push(object(vec![("place", number(problem.place)), ("why", text(&problem.why)), ("text", text(&problem.text))]));
    }
    let place = |at: Option<usize>| match at {
        Some(at) => number(at),
        None => Value::Null,
    };
    let columns = match &contents.columns {
        Some(columns) => object(vec![
            ("names", Value::List(columns.names.iter().map(|name| text(name)).collect())),
            ("label", place(columns.label)),
            ("reference", place(columns.reference)),
        ]),
        None => Value::Null,
    };
    object(vec![
        ("name", text(&file.name)),
        ("title", text(&contents.title)),
        ("refused", text(&contents.refused)),
        ("secret", match &contents.secret {
            Some(found) => {
                let (what, todo) = found.words_for();
                Value::List(vec![text(&what), text(&todo)])
            }
            None => Value::Null,
        }),
        ("sentence", text(&sentence_of(contents))),
        ("unit", text(contents.unit)),
        ("count", number(contents.count)),
        ("labels", number(contents.records.len())),
        ("blank", number(contents.blank)),
        ("unreadable", number(contents.unreadable)),
        ("problems", Value::List(problems)),
        ("notes", Value::List(contents.remarks().iter().map(|remark| text(remark)).collect())),
        ("columns", columns),
        ("changes", number(changes)),
    ])
}

pub fn object(members: Vec<(&str, Value)>) -> Value {
    Value::Object(members.into_iter().map(|member| (String::from(member.0), member.1)).collect())
}

pub fn text(text: &str) -> Value {
    Value::Text(String::from(text))
}

pub fn number(number: usize) -> Value {
    Value::Number(format!("{number}"))
}

/// An outcome's numbers and reasons as JSON, without the file itself.
fn summary(outcome: &Outcome, wallet: &Wallet, name: &str) -> Vec<(&'static str, Value)> {
    let count = &outcome.count;
    let reasons = |list: &[(&'static str, usize)]| {
        Value::List(list.iter().map(|reason| object(vec![("code", text(reason.0)), ("count", number(reason.1)), ("words", text(&record::words_for(reason.0, wallet.name)))])).collect())
    };
    vec![
        ("name", text(name)),
        ("wallet", text(wallet.name)),
        ("read", number(count.read)),
        ("unreadable", number(count.unreadable)),
        ("blank", number(count.blank)),
        ("joined", number(count.joined)),
        ("skipped", number(count.skipped)),
        ("no_place", number(count.no_place)),
        ("saved", number(count.saved)),
        ("unnamed", number(outcome.unnamed)),
        ("behind", reasons(&outcome.behind)),
        ("changed", reasons(&outcome.changed)),
    ]
}

fn at_of(request: &Value, name: &str) -> Option<usize> {
    match json::member(request, name) {
        Some(Value::Number(digits)) => digits.parse::<usize>().ok(),
        _ => None,
    }
}

fn text_of<'a>(request: &'a Value, name: &str) -> &'a str {
    match json::member(request, name) {
        Some(Value::Text(text)) => text.as_str(),
        _ => "",
    }
}

impl Session {
    /// Does what a page asks for, in JSON, and answers in JSON. Files are opened by `open`, since they are bytes.
    pub fn answer(&mut self, request: &str) -> String {
        let request = json::parse(request).unwrap_or(Value::Null);
        let id = at_of(&request, "id").unwrap_or(usize::MAX);
        let any = &wallets::WALLETS[wallets::WALLETS.len() - 2];
        let wallet = wallets::find(text_of(&request, "target")).unwrap_or(any);
        let keep_origin = match json::member(&request, "origin") {
            Some(Value::Bool(keep)) => Some(*keep),
            _ => None,
        };
        let wish = self.wish(wallet, keep_origin, text_of(&request, "only"));
        let view = View { filter: text_of(&request, "filter"), why: text_of(&request, "why") };
        // A change that was meant for another entry than the one with this number now is refused.
        let what = match text_of(&request, "do") {
            "label" | "skip" | "undo" if !self.is_about(id, text_of(&request, "key")) => "nothing",
            what => what,
        };
        let answer = match what {
            "overview" => self.overview(),
            "wallets" => Value::List(
                wallets::WALLETS
                    .iter()
                    .map(|wallet| {
                        object(vec![
                            ("key", text(wallet.key)),
                            ("name", text(wallet.name)),
                            ("version", text(wallet.version)),
                            ("origin", Value::Bool(wallet.compares_origin)),
                        ])
                    })
                    .collect(),
            ),
            "close" => {
                self.close(id);
                self.overview()
            }
            "columns" => {
                self.choose_columns(id, Choice { label: at_of(&request, "label"), reference: at_of(&request, "reference") });
                self.overview()
            }
            "rows" => self.rows(&view, text_of(&request, "query"), at_of(&request, "after"), at_of(&request, "most").unwrap_or(100), &wish),
            "row" => self.one(id, &view, &wish),
            "label" => {
                self.set_label(id, text_of(&request, "text"));
                self.one(id, &view, &wish)
            }
            "skip" => {
                self.skip(id, json::member(&request, "on") == Some(&Value::Bool(true)));
                self.one(id, &view, &wish)
            }
            "undo" => {
                self.undo(id);
                self.one(id, &view, &wish)
            }
            "preview" => object(summary(&self.outcome(&wish), wallet, &self.file_name(&wish))),
            "save" => {
                let outcome = self.outcome(&wish);
                let name = self.file_name(&wish);
                let mut members = summary(&outcome, wallet, &name);
                members.push(("report", text(&self.report(&wish, &name))));
                members.push(("text", Value::Text(outcome.written.text)));
                object(members)
            }
            _ => Value::Null,
        };
        let mut out = String::new();
        json::write(&answer, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read::NO_CHOICE;
    use crate::record::tests::ADDRESS;
    use crate::record::tests::TXID;

    const ALL: View = View { filter: "", why: "" };

    fn session(files: &[(&str, String)]) -> Session {
        let mut session = Session::new();
        for (name, text) in files {
            session.open(name, text.clone().into_bytes(), NO_CHOICE);
        }
        session
    }

    /// All labels for a wallet, with the note of where each is from.
    fn to(key: &str) -> Wish<'static> {
        Wish { wallet: wallets::find(key).unwrap(), keep_origin: true, only: "" }
    }

    fn adds_up(count: &Count) -> bool {
        count.read == count.unreadable + count.blank + count.joined + count.skipped + count.no_place + count.saved
    }

    fn two() -> Session {
        session(&[
            ("a.json", format!("{{\"{TXID}\": \"Rent\", \"{ADDRESS}\": \"Dave\", \"{TXID}:0\": \"change\", \"x\": null}}")),
            ("b.jsonl", format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"Rent\",\"height\":5}}\n{{\"type\":\"addr\",\"ref\":\"{ADDRESS}\",\"label\":\"David\"}}\nbroken\n{{\"type\":\"output\",\"ref\":\"{TXID}:0\",\"spendable\":false}}\n")),
        ])
    }

    #[test]
    fn everything_that_was_read_is_accounted_for() {
        let session = two();
        for wallet in wallets::WALLETS {
            let outcome = session.outcome(&to(wallet.key));
            assert!(adds_up(&outcome.count), "{:?}", outcome.count);
            assert_eq!((outcome.count.read, outcome.count.unreadable, outcome.count.blank, outcome.count.joined), (8, 1, 1, 3));
            assert_eq!(outcome.count.saved + outcome.count.no_place, 3);
        }
        let electrum = session.outcome(&to("electrum"));
        assert_eq!((electrum.count.saved, electrum.changed), (3, vec![("no-details", 1), ("no-freeze", 1), ("electrum-coin", 1)]));
        assert_eq!(session.outcome(&to("bluewallet")).behind, vec![("hand-addr", 1), ("no-freeze", 1), ("hand-output", 1)]);
    }

    #[test]
    fn a_choice_and_an_edit_outlive_one_more_file() {
        let mut session = two();
        assert_eq!(session.current(&session.entries[1]).record.label.as_deref(), Some("Dave / David"));
        session.set_label(1, "David");
        session.skip(0, true);
        assert!(session.is_edited());
        session.open("c.json", format!("{{\"{TXID}:7\": \"new\"}}").into_bytes(), NO_CHOICE);
        let item = session.current(&session.entries[1]);
        assert_eq!((item.record.label.as_deref(), item.skip, session.is_doubtful(&item)), (Some("David"), None, false));
        let outcome = session.outcome(&to("standard"));
        assert!(adds_up(&outcome.count) && !outcome.written.text.contains("Rent"));
        assert_eq!((outcome.count.skipped, outcome.count.saved, outcome.behind.clone()), (1, 3, vec![("skipped", 1)]));
        session.undo(0);
        session.undo(1);
        assert!(!session.is_edited());
        // What is typed in as it was isn't a change.
        session.set_label(0, "Rent");
        assert!(!session.is_edited());
        // An empty label leaves nothing to save.
        session.set_label(0, " ");
        assert_eq!(session.outcome(&to("standard")).count.skipped, 1);
    }

    #[test]
    fn a_new_label_for_what_was_edited_is_not_lost() {
        let mut session = session(&[("a.json", format!("{{\"{TXID}\": \"Rent\"}}"))]);
        session.set_label(0, "Rent May");
        assert!(!session.is_doubtful(&session.current(&session.entries[0])));
        // The same label again is nothing new.
        session.open("b.json", format!("{{\"{TXID}\": \"Rent\"}}").into_bytes(), NO_CHOICE);
        assert!(!session.is_doubtful(&session.current(&session.entries[0])));
        session.open("c.json", format!("{{\"{TXID}\": \"Food for Dave\"}}").into_bytes(), NO_CHOICE);
        let item = session.current(&session.entries[0]);
        assert_eq!((item.record.label.as_deref(), item.record.notes.contains(&"later"), session.is_doubtful(&item)), (Some("Rent May"), true, true));
        let row = session.one(0, &ALL, &to("standard"));
        assert!(matches!(json::member(&row, "choices"), Some(Value::List(choices)) if choices.len() == 2));
        assert!(session.report(&to("table"), "x").contains("In your files it is: Rent, and Food for Dave"));
        session.set_label(0, "Rent May");
        assert!(!session.is_doubtful(&session.current(&session.entries[0])));
        // With only the new file left, its one label is still there to choose.
        session.set_label(0, "Mine");
        session.close(0);
        session.close(0);
        session.edits.values_mut().for_each(|edit| edit.known = vec![String::from("Rent")]);
        assert!(matches!(json::member(&session.one(0, &ALL, &to("standard")), "choices"), Some(Value::List(choices)) if choices.len() == 1));
    }

    #[test]
    fn an_edit_goes_along_when_a_file_says_which_wallet_it_is() {
        let mut session = session(&[("a.json", format!("{{\"{TXID}\": \"Secret one\", \"{ADDRESS}\": \"Rent\"}}"))]);
        session.skip(0, true);
        session.set_label(1, "Mine");
        let named = |origin: &str| format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"Secret one\",\"origin\":\"{origin}\"}}\n{{\"type\":\"addr\",\"ref\":\"{ADDRESS}\",\"label\":\"Rent\",\"origin\":\"{origin}\"}}\n");
        session.open("b.jsonl", named("wpkh([d34db33f/84h/0h/0h])").into_bytes(), NO_CHOICE);
        for _ in 0..2 {
            let text = session.outcome(&to("standard")).written.text;
            assert!(!text.contains("Secret") && text.contains("\"Mine\"") && !text.contains("Rent"), "{text}");
            // And again when that file is closed.
            session.close(1);
        }
        // Another wallet's entry for the same thing isn't touched.
        session.open("b.jsonl", named("wpkh([d34db33f/84h/0h/0h])").into_bytes(), NO_CHOICE);
        session.open("c.jsonl", named("wpkh([00000001/84h/0h/0h])").into_bytes(), NO_CHOICE);
        let outcome = session.outcome(&to("standard"));
        assert_eq!((outcome.count.saved, outcome.count.skipped), (3, 1));
        assert!(adds_up(&outcome.count));
    }

    /// A line for a transaction, from the wallet with that number, or from none that it names.
    fn tx(label: &str, wallet: usize) -> String {
        let origin = if wallet == 0 { String::new() } else { format!(",\"origin\":\"wpkh([d34db33f/84'/0'/{wallet}'])\"") };
        format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"{label}\"{origin}}}\n")
    }

    /// The labels in a file for any wallet, with a star where a person should look.
    fn saved(session: &Session) -> String {
        let mut out: Vec<String> = Vec::new();
        for entry in &session.entries {
            let item = session.current(entry);
            let mark = if session.is_doubtful(&item) { "*" } else { "" };
            let label = item.record.label.clone().unwrap_or(String::new());
            out.push(if item.skip.is_some() { format!("({label}){mark}") } else { format!("{label}{mark}") });
        }
        assert!(adds_up(&session.outcome(&to("standard")).count));
        out.join(", ")
    }

    #[test]
    fn what_was_left_out_asks_again_when_something_new_comes_for_it() {
        let mut session = session(&[("old.jsonl", tx("test", 0))]);
        session.skip(0, true);
        assert_eq!(saved(&session), "(test)");
        // The same label again is nothing new.
        session.open("same.jsonl", tx("test", 0).into_bytes(), NO_CHOICE);
        assert_eq!(saved(&session), "(test)");
        session.open("laptop.jsonl", tx("House deposit", 0).into_bytes(), NO_CHOICE);
        assert_eq!(saved(&session), "(test / House deposit)*");
        let row = session.answer("{\"do\":\"rows\",\"filter\":\"look\"}");
        assert!(row.contains("\"found\":1") && row.contains("\"code\":\"later-out\"") && row.contains("\"label\":\"House deposit\",\"from\":\"laptop.jsonl\""), "{row}");
        // Left out again, it is settled, and a label that is chosen brings it back.
        session.skip(0, true);
        assert_eq!(saved(&session), "(test / House deposit)");
        session.set_label(0, "House deposit");
        assert_eq!(saved(&session), "House deposit");
        // The same for one whose label was taken away.
        session.set_label(0, "");
        assert_eq!(saved(&session), "()");
        session.open("phone.jsonl", tx("Flat", 0).into_bytes(), NO_CHOICE);
        assert_eq!(saved(&session), "()*");
    }

    #[test]
    fn what_was_done_goes_with_the_file_that_it_was_done_to() {
        let mut session = session(&[("wrong.jsonl", tx("Rent", 0))]);
        session.skip(0, true);
        session.close(0);
        session.open("right.jsonl", tx("House deposit", 0).into_bytes(), NO_CHOICE);
        assert_eq!(saved(&session), "House deposit");
    }

    #[test]
    fn an_edit_outlives_closing_the_other_files() {
        // The label without a wallet's name goes from one wallet's entry to the other's.
        let mut session = session(&[("electrum.jsonl", tx("Rent", 0)), ("one.jsonl", tx("R", 1))]);
        session.set_label(0, "Rent for May, Ann");
        session.open("two.jsonl", tx("Rent", 2).into_bytes(), NO_CHOICE);
        assert_eq!(saved(&session), "Rent for May, Ann, Rent");
        session.close(1);
        assert_eq!(saved(&session), "Rent for May, Ann");
        // Alone again, it still has it.
        session.close(1);
        assert_eq!(saved(&session), "Rent for May, Ann");
        session.undo(0);
        assert_eq!(saved(&session), "Rent");
    }

    #[test]
    fn a_secret_that_was_left_out_stays_out() {
        let mut session = session(&[("electrum.jsonl", tx("secret gift for Ann", 0)), ("savings.jsonl", tx("secret gift for Ann", 1)), ("spending.jsonl", tx("from savings", 2))]);
        assert_eq!(saved(&session), "secret gift for Ann, from savings");
        session.skip(0, true);
        session.close(1);
        // It is one with the other wallet's entry now, which asks what to do.
        assert_eq!(saved(&session), "(secret gift for Ann / from savings)*");
        session.set_label(0, "from savings");
        assert_eq!(saved(&session), "from savings");
    }

    #[test]
    fn the_newest_edit_counts() {
        let mut session = session(&[("a.jsonl", tx("Rent", 1))]);
        session.set_label(0, "Rent, old idea");
        session.close(0);
        session.open("b.jsonl", tx("Rent", 2).into_bytes(), NO_CHOICE);
        session.open("u.jsonl", tx("Rent", 0).into_bytes(), NO_CHOICE);
        session.set_label(0, "Rent for May, final");
        session.close(0);
        assert_eq!(saved(&session), "Rent for May, final");
        // Two edits meet when a file joins what they were made on.
        let mut session = self::session(&[("one.jsonl", tx("A", 1)), ("two.jsonl", tx("B", 2))]);
        session.set_label(0, "first");
        session.set_label(1, "second");
        assert_eq!(saved(&session), "first, second");
        session.open("three.jsonl", tx("C", 0).into_bytes(), NO_CHOICE);
        assert_eq!(saved(&session), "first*, second");
        session.set_label(0, "third");
        assert_eq!(saved(&session), "third, second");
        session.close(0);
        // What was typed for the third file goes to the second one's entry with it, and the older words are there to choose.
        assert_eq!(saved(&session), "third*");
        assert!(session.answer("{\"do\":\"row\",\"id\":0}").contains("{\"label\":\"second\",\"from\":\"typed by you\"}"));
        session.set_label(0, "second");
        assert_eq!(saved(&session), "second");
    }

    #[test]
    fn a_change_that_was_meant_for_another_entry_is_refused() {
        let mut session = two();
        let row = session.answer("{\"do\":\"row\",\"id\":1}");
        let key = row.split("\"key\":\"").nth(1).unwrap().split('"').next().unwrap();
        let ask = |session: &mut Session, id: usize| session.answer(&format!("{{\"do\":\"label\",\"id\":{id},\"key\":\"{key}\",\"text\":\"Kim\"}}"));
        assert_eq!(ask(&mut session, 0), "null");
        assert_eq!(ask(&mut session, 99), "null");
        assert!(!session.is_edited() && ask(&mut session, 1).contains("\"label\":\"Kim\""));
        assert_eq!(session.answer(&format!("{{\"do\":\"skip\",\"on\":true,\"id\":2,\"key\":\"{key}\"}}")), "null");
    }

    #[test]
    fn a_typed_label_takes_the_remarks_on_the_old_one_away() {
        let mut session = session(&[("a.csv", format!("Transaction ID,Label,Amount\n{TXID},Rent,May,0.1\n"))]);
        assert_eq!(saved(&session), "Rent,May*");
        session.set_label(0, "Rent for May");
        assert_eq!(saved(&session), "Rent for May");
        assert!(!session.report(&to("standard"), "x").contains("WORTH A LOOK"));
    }

    #[test]
    fn two_labels_in_one_file_are_told_apart_by_their_place() {
        let session = session(&[("one.csv", format!("Txid,Label\n{TXID},Rent\n{TXID},Rent for May\n{TXID},Rent\n"))]);
        let row = session.one(0, &ALL, &to("standard"));
        let mut out = String::new();
        json::write(&row, &mut out);
        assert!(out.contains("{\"label\":\"Rent\",\"from\":\"one.csv, row 2 and 4\"},{\"label\":\"Rent for May\",\"from\":\"one.csv, row 3\"}"), "{out}");
        assert!(out.contains("\"together\":\"Rent / Rent for May\"") && out.contains("\"from\":\"one.csv\""));
    }

    #[test]
    fn a_label_without_a_wallets_name_comes_along_with_each() {
        let mut session = session(&[("a.jsonl", format!("{}{}", tx("to spending", 1), tx("lunch", 2).replace(TXID, &TXID.replace('f', "e")))), ("b.json", format!("{{\"{TXID}\": \"from savings\"}}"))]);
        let electrum = wallets::find("electrum").unwrap();
        let wish = |session: &Session, only: &'static str| session.outcome(&session.wish(electrum, None, only));
        let (one, two) = ("wpkh([d34db33f/84'/0'/1'])", "wpkh([d34db33f/84'/0'/2'])");
        // The other wallet has an entry for the same transaction, and only that label stays out.
        let second = wish(&session, two);
        assert!(adds_up(&second.count) && second.written.text.contains("from savings") && !second.written.text.contains("to spending") && second.written.text.contains("lunch"), "{}", second.written.text);
        assert_eq!((second.count.saved, second.count.no_place, second.unnamed), (2, 0, 1));
        assert!(second.changed.contains(&("loose", 1)));
        // With the chosen wallet's own entry for the same thing, it is one entry, in every kind of file.
        session.open("c.jsonl", tx("for the flat", 2).into_bytes(), NO_CHOICE);
        for wallet in ["electrum", "table", "standard"] {
            let part = session.outcome(&session.wish(wallets::find(wallet).unwrap(), Some(true), two));
            assert!(adds_up(&part.count) && part.written.text.matches(TXID).count() == 1 && part.written.text.contains("from savings / for the flat"), "{wallet}: {}", part.written.text);
        }
        session.close(2);
        let first = wish(&session, one);
        assert!(first.written.text.contains("to spending / from savings") && first.unnamed == 0 && adds_up(&first.count));
        let report = session.report(&session.wish(electrum, None, two), "x.json");
        assert!(report.contains("In it are the labels from wpkh([d34db33f/84'/0'/2']), and one that doesn't say where it is from.") && report.contains("The label of the other wallet is left out."), "{report}");
        // What a person typed for it is there with either.
        session.set_label(0, "moved to spending");
        assert!(wish(&session, one).written.text.contains("moved to spending") && wish(&session, two).written.text.contains("moved to spending"));
        session.skip(0, true);
        assert!(!wish(&session, two).written.text.contains("moved") && wish(&session, two).count.skipped == 1);
    }

    #[test]
    fn the_file_for_one_account_doesnt_show_the_other_one() {
        let xpub = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
        let session = session(&[("a.jsonl", format!("{{\"type\":\"xpub\",\"ref\":\"{xpub}\",\"label\":\"BitBox02\"}}\n{}{}", tx("a", 1), tx("b", 2)))]);
        for wallet in ["standard", "table", "sparrow"] {
            let only = session.outcome(&session.wish(wallets::find(wallet).unwrap(), None, "wpkh([d34db33f/84'/0'/1'])"));
            assert!(!only.written.text.contains("xpub") && only.behind.contains(&("unnamed-key", 1)) && adds_up(&only.count), "{wallet}");
            assert!(session.outcome(&to(wallet)).written.text.contains("xpub"));
        }
    }

    #[test]
    fn the_report_has_the_label_that_two_wallets_share() {
        let session = session(&[("a.jsonl", format!("{}{}", tx("Savings", 1), tx("Spending", 2)))]);
        let report = session.report(&to("electrum"), "x");
        assert!(report.contains("\n      Savings / Spending\n      There is more than one label for this, from different wallets or files."), "{report}");
    }

    #[test]
    fn saves_the_labels_of_one_wallet() {
        let line = |origin: &str, label: &str, n: usize| format!("{{\"type\":\"output\",\"ref\":\"{TXID}:{n}\",\"label\":\"{label}\",\"origin\":\"{origin}\"}}\n");
        let (one, two) = ("wpkh([d34db33f/84'/0'/0'])", "wpkh([d34db33f/84'/0'/1'])");
        let mut session = session(&[("a.jsonl", format!("{}{}{}", line(one, "a", 0), line(two, "b", 0), line(two, "c", 1)))]);
        let trezor = wallets::find("trezor").unwrap();
        // A file for all of them has one place for a coin that both have a label for.
        let all = session.outcome(&session.wish(trezor, None, ""));
        assert_eq!((all.count.saved, all.count.joined, all.changed.clone()), (2, 1, vec![("two-wallets", 1)]));
        assert!(adds_up(&all.count) && all.written.text.contains("a / b"));
        let second = session.outcome(&session.wish(trezor, None, "wpkh([D34DB33F/84h/0h/1h])"));
        assert_eq!((second.count.saved, second.count.no_place, second.behind.clone(), second.unnamed), (2, 1, vec![("other-wallet", 1)], 0));
        assert!(adds_up(&second.count) && !second.written.text.contains("\"a\""));
        assert_eq!((session.file_name(&session.wish(trezor, None, "")), session.file_name(&session.wish(trezor, None, two))), (String::from("labels.jsonl"), String::from("labels-wpkh-d34db33f-84-0-1.jsonl")));
        let answer = session.answer(&format!("{{\"do\":\"rows\",\"filter\":\"behind\",\"target\":\"trezor\",\"only\":\"{two}\"}}"));
        assert!(answer.contains("\"found\":1") && answer.contains("another wallet or account"), "{answer}");
        assert!(session.answer("{\"do\":\"overview\"}").contains(&format!("\"origins\":[{{\"note\":\"{one}\",\"count\":1}},{{\"note\":\"{two}\",\"count\":2}}]")));
        // One that doesn't say where it is from comes along with either.
        session.open("b.json", format!("{{\"{ADDRESS}\": \"Dave\"}}").into_bytes(), NO_CHOICE);
        for (only, saved) in [(one, 2), (two, 3)] {
            let outcome = session.outcome(&session.wish(trezor, None, only));
            assert!(outcome.count.saved == saved && adds_up(&outcome.count) && outcome.written.text.contains("Dave"), "{only}");
        }
    }

    #[test]
    fn a_row_that_is_changed_still_says_why_it_cannot_come_along() {
        let mut session = session(&[("a.jsonl", format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"Rent\"}}\n"))]);
        let ask = |session: &mut Session, more: &str| session.answer(&format!("{{\"do\":\"label\",\"id\":0,\"text\":\"x\",\"target\":\"trezor\"{more}}}"));
        assert!(ask(&mut session, ",\"filter\":\"behind\"").contains("\"code\":\"no-tx\",\"weight\":\"look\",\"words\":\"Trezor Suite"));
        assert!(!ask(&mut session, "").contains("no-tx"));
    }

    #[test]
    fn nothing_in_a_file_can_pass_for_a_line_of_the_report() {
        let session = session(&[("labels\u{202e}gnp.jsonl", format!("{{\"type\":\"tx\",\"ref\":\"abc\\u202e fed\\n\\nTHE COUNT\\n        9  read\",\"label\":\"x\",\"origin\":\"a\\nb\"}}"))]);
        let report = session.report(&to("standard"), "x\ny");
        assert_eq!(report.lines().filter(|line| *line == "THE COUNT").count(), 1);
        assert!(!report.contains('\u{202e}') && report.contains("labelsgnp.jsonl: ") && !session.rows(&ALL, "", None, 9, &to("standard")).clone().eq(&Value::Null));
        let mut row = String::new();
        json::write(&session.one(0, &ALL, &to("standard")), &mut row);
        assert!(!row.contains('\u{202e}') && !row.contains("\\n"), "{row}");
    }

    #[test]
    fn counts_frozen_coins_apart_from_labels() {
        let session = session(&[("a.jsonl", format!("{{\"type\":\"output\",\"ref\":\"{TXID}:0\",\"spendable\":false}}\n{{\"type\":\"output\",\"ref\":\"{TXID}:1\",\"label\":\"x\"}}\n{{\"type\":\"output\",\"ref\":\"{TXID}:2\"}}\n"))]);
        assert_eq!(session.sentences()[0].1, "Labels in the standard format (BIP 329), 1 entry with a label, 1 frozen coin without one, 1 without either.");
    }

    #[test]
    fn closing_a_file_takes_its_labels_away() {
        let mut session = two();
        session.close(0);
        assert_eq!(session.entries.len(), 3);
        assert_eq!(session.entries[0].found, vec![(0, 1)]);
        assert_eq!(session.entries[1].record.label.as_deref(), Some("David"));
        session.close(0);
        assert!(session.is_empty());
        session.close(5);
    }

    #[test]
    fn finds_rows() {
        let session = two();
        let found = |filter: &str, query: &str| {
            let rows = session.rows(&View { filter, why: "" }, query, None, 10, &to("electrum"));
            (json::member(&rows, "found").cloned(), match json::member(&rows, "rows") {
                Some(Value::List(rows)) => rows.len(),
                _ => 0,
            })
        };
        assert_eq!(found("", ""), (Some(number(3)), 3));
        assert_eq!(found("look", ""), (Some(number(1)), 1));
        assert_eq!(found("", "DAVID addr"), (Some(number(1)), 1));
        assert_eq!(found("", "coin"), (Some(number(1)), 1));
        assert_eq!(found("", "nobody"), (Some(number(0)), 0));
        assert_eq!(json::member(&session.rows(&ALL, "", Some(1), 10, &to("standard")), "rows").map(|rows| matches!(rows, Value::List(rows) if rows.len() == 1)), Some(true));
    }

    #[test]
    fn answers_a_page() {
        let mut session = two();
        let overview = json::parse(&session.answer("{\"do\":\"overview\"}")).unwrap();
        assert_eq!(json::member(&overview, "total"), Some(&number(3)));
        assert_eq!(json::member(&overview, "look"), Some(&number(1)));
        assert_eq!(json::member(&overview, "frozen"), Some(&number(1)));
        let row = json::parse(&session.answer("{\"do\":\"label\",\"id\":1,\"text\":\"Dave\"}")).unwrap();
        assert_eq!((json::member(&row, "label"), json::member(&row, "edited")), (Some(&text("Dave")), Some(&Value::Bool(true))));
        let saved = json::parse(&session.answer("{\"do\":\"save\",\"target\":\"electrum\"}")).unwrap();
        assert_eq!(json::member(&saved, "saved"), Some(&number(3)));
        assert_eq!(json::member(&saved, "name"), Some(&text("labels.json")));
        assert!(matches!(json::member(&saved, "text"), Some(Value::Text(file)) if file.contains("\"Dave\"") && !file.contains("David")));
        for request in ["", "{}", "{\"do\":\"skip\",\"id\":99}", "{\"do\":\"columns\",\"id\":0}", "{\"do\":\"nothing\"}"] {
            session.answer(request);
        }
    }

    #[test]
    fn the_report_says_what_became_of_everything() {
        let mut session = two();
        session.set_label(2, "=change");
        let report = session.report(&to("electrum"), "x.json");
        for part in [
            "The file x.json, for Electrum, by the rules of version 4.9.0.",
            "a.json: Electrum labels, 3 entries with labels, 1 without.",
            "b.jsonl: Labels in the standard format (BIP 329), 2 entries with labels, 1 frozen coin without one, 1 that couldn't be read.",
            "        8  read\n      - 1  couldn't be read\n      - 1  had no label\n      - 3  were about the same thing",
            "      = 3  in the new file",
            "b.jsonl, line 3: ",
            "Dave / David\n      There is more than one label for this.",
            "You changed this label. In your files it is: change",
        ] {
            assert!(report.contains(part), "{part}\n---\n{report}");
        }
    }

    #[test]
    fn keeps_the_note_of_the_wallet_only_if_there_are_several() {
        let line = |origin: &str, n: usize| format!("{{\"type\":\"output\",\"ref\":\"{TXID}:{n}\",\"label\":\"x\",\"origin\":\"{origin}\"}}\n");
        let mut session = session(&[("a.jsonl", format!("{}{}", line("wpkh([d34db33f/84'/0'/0'])", 0), line("wpkh([D34DB33F/84h/0h/0h])", 1)))]);
        assert!(!session.should_keep_origin());
        assert!(session.answer("{\"do\":\"preview\",\"target\":\"sparrow\"}").contains("\"code\":\"no-origin\",\"count\":2"));
        assert!(session.answer("{\"do\":\"save\",\"target\":\"sparrow\",\"origin\":true}").contains("origin\\\":"));
        session.open("b.jsonl", line("wpkh([00000000/84'/0'/0'])", 2).into_bytes(), NO_CHOICE);
        assert!(session.should_keep_origin() && !session.answer("{\"do\":\"preview\"}").contains("no-origin"));
    }

    #[test]
    fn a_secret_leaves_no_trace() {
        let words = "legal winner thank year wave sausage worth useful legal winner thank yellow";
        let mut session = session(&[("notes.csv", format!("Label,Address\n\"{words}\",{ADDRESS}\n"))]);
        assert!(session.is_empty() && session.files[0].bytes.is_empty());
        let answer = session.answer("{\"do\":\"overview\"}");
        assert!(answer.contains("recovery words") && !answer.contains("sausage") && !session.report(&to("table"), "x").contains("sausage"));
    }

    #[test]
    fn reads_a_table_again_with_other_columns() {
        let mut session = session(&[("odd.csv", format!("When,Reference,Who\n2026,{TXID},Dave\n"))]);
        assert!(session.is_empty());
        session.answer("{\"do\":\"columns\",\"id\":0,\"label\":2,\"reference\":null}");
        assert_eq!(session.entries.len(), 1);
        assert_eq!(session.entries[0].record.label.as_deref(), Some("Dave"));
    }
}
