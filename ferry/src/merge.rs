//! Joins the labels of several files, so that each thing that has a label is there once.

use std::collections::BTreeMap;
use std::collections::BTreeSet;

use crate::record;
use crate::record::Record;

/// One of the labels that the files have for the same thing.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub label: String,
    /// Where it was found: the number of each file with the place in it.
    pub found: Vec<(usize, usize)>,
}

/// A thing with its label, and where in the files it was found.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub record: Record,
    pub found: Vec<(usize, usize)>,
    /// What the entry is by those places alone that don't say which wallet they are from, if others do say.
    pub loose: Option<Record>,
    /// The labels to choose from, when the files don't agree. Until somebody chooses, the entry has them all.
    pub choices: Vec<Choice>,
}

/// What stands between two labels that are both kept.
pub const BOTH: &str = " / ";

/// The parts of a descriptor that say what kind of address it makes.
const SCRIPTS: [&str; 6] = ["sh", "wsh", "wpkh", "pkh", "tr", "sp"];

/// The note of which wallet a label came from, in a form that is the same for each way of writing it. It has what
/// Sparrow compares: the kind of address, and the fingerprint and path of each key, whatever their order. A
/// hardened step has a `'` or an `h`, and a fingerprint has small letters or capitals. It is only for comparing.
pub fn same_origin(origin: &str) -> String {
    let mut plain = String::new();
    for c in origin.chars() {
        if !c.is_whitespace() {
            plain.push(c.to_ascii_lowercase());
        }
    }
    let mut keys: Vec<String> = Vec::new();
    let mut before = "";
    let mut rest = plain.as_str();
    while let Some(start) = rest.find('[') {
        if keys.is_empty() {
            before = &rest[..start];
        }
        let after = &rest[start + 1..];
        let end = match after.find(']') {
            Some(end) => end,
            None => break,
        };
        keys.push(after[..end].replace('h', "'"));
        rest = &after[end + 1..];
    }
    if keys.is_empty() {
        return plain;
    }
    keys.sort_unstable();
    keys.dedup();
    let mut out = String::new();
    for part in before.split('(') {
        if SCRIPTS.contains(&part) {
            out.push_str(part);
            out.push('(');
        }
    }
    if out.is_empty() {
        out.push_str(before);
    }
    for key in &keys {
        out.push('[');
        out.push_str(key);
        out.push(']');
    }
    out
}

/// What two entries have in common when they are about the same thing.
fn key(record: &Record) -> String {
    format!("{}:{}", record.word, record.reference)
}

/// The labels of one thing in one text, each of them once.
#[derive(Debug, Clone, Default)]
pub struct Together {
    pub text: String,
    known: BTreeSet<String>,
}

impl Together {
    /// Adds a label, which may itself be several that were joined. Says whether there was anything new in it.
    pub fn add(&mut self, label: &str) -> bool {
        let mut added = false;
        for part in label.split(BOTH) {
            if self.known.insert(String::from(part.trim())) {
                if !self.text.is_empty() {
                    self.text.push_str(BOTH);
                }
                self.text.push_str(part);
                added = true;
            }
        }
        added
    }
}

/// The labels of an entry together, for as long as nobody has chosen one.
pub fn together(choices: &[Choice]) -> String {
    let mut all = Together::default();
    for choice in choices {
        all.add(&choice.label);
    }
    all.text
}

/// How many details of an entry are kept. No wallet writes as many.
const MOST_DETAILS: usize = 64;

/// Adds the details that an entry doesn't have yet.
pub fn add_details(into: &mut Record, from: &Record) {
    for (name, value) in &from.extra {
        if into.extra.len() < MOST_DETAILS && !into.extra.iter().any(|(known, _)| known == name) {
            into.extra.push((name.clone(), value.clone()));
        }
    }
}

fn join(records: &[Record], group: &[usize]) -> Entry {
    let mut first = records[group[0]].clone();
    let mut found: Vec<(usize, usize)> = Vec::new();
    let mut choices: Vec<Choice> = Vec::new();
    // Where each label stands among the choices, since a file can have thousands of them for one thing.
    let mut places: BTreeMap<&str, usize> = BTreeMap::new();
    let mut frozen = false;
    let mut free = false;
    let mut labels = 0;
    for at in group {
        let record = &records[*at];
        found.push((record.file, record.place));
        if let Some(label) = &record.label {
            labels += 1;
            match places.get(label.trim()).copied() {
                Some(place) => choices[place].found.push((record.file, record.place)),
                None => {
                    places.insert(label.trim(), choices.len());
                    choices.push(Choice { label: label.clone(), found: vec![(record.file, record.place)] });
                }
            }
        }
        match record.spendable {
            Some(true) => free = true,
            Some(false) => frozen = true,
            None => {}
        }
        if first.origin.is_empty() {
            first.origin = record.origin.clone();
        }
        if found.len() > 1 {
            add_details(&mut first, record);
        }
        for note in &record.notes {
            first.note(note);
        }
    }
    // Many wallets write that a coin may be spent of every coin, whether or not anybody looked. So a file that says
    // that it is frozen counts for more.
    first.spendable = if frozen {
        Some(false)
    } else if free {
        Some(true)
    } else {
        None
    };
    first.label = if choices.is_empty() { None } else { Some(together(&choices)) };
    if choices.len() > 1 {
        first.note("conflict");
    } else {
        if labels > 1 {
            first.note("repeat");
        }
        choices.clear();
    }
    let unnamed: Vec<usize> = group.iter().copied().filter(|at| records[*at].origin.is_empty()).collect();
    let loose = if unnamed.is_empty() || unnamed.len() == group.len() { None } else { Some(join(records, &unnamed).record) };
    Entry { record: first, found, loose, choices }
}

/// Joins the entries that are about the same thing, in the order in which each was first seen. Two that name
/// different wallets stay apart, since the same transaction can have a label in each.
pub fn merge(records: &[Record]) -> Vec<Entry> {
    let mut order: Vec<(String, usize)> = Vec::new();
    let mut i = 0;
    while i < records.len() {
        order.push((key(&records[i]), i));
        i += 1;
    }
    order.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut entries: Vec<(usize, Entry)> = Vec::new();
    let mut start = 0;
    while start < order.len() {
        let mut end = start + 1;
        while end < order.len() && order[end].0 == order[start].0 {
            end += 1;
        }
        // The groups for each wallet that is named, and the first of them takes those that name none.
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut places: BTreeMap<String, usize> = BTreeMap::new();
        let mut unnamed: Vec<usize> = Vec::new();
        for (_, at) in &order[start..end] {
            let origin = same_origin(&records[*at].origin);
            if origin.is_empty() {
                unnamed.push(*at);
                continue;
            }
            match places.get(origin.as_str()).copied() {
                Some(place) => groups[place].push(*at),
                None => {
                    places.insert(origin, groups.len());
                    groups.push(vec![*at]);
                }
            }
        }
        if groups.is_empty() {
            groups.push(unnamed);
        } else {
            groups[0].append(&mut unnamed);
        }
        for mut group in groups {
            group.sort_unstable();
            entries.push((group[0], join(records, &group)));
        }
        start = end;
    }
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    entries.into_iter().map(|entry| entry.1).collect()
}

/// Whether a person should look at an entry before it is saved.
pub fn needs_a_look(record: &Record) -> bool {
    record.notes.iter().any(|note| record::weight_of(note) == record::Weight::Look)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Kind;
    use crate::record::tests::ADDRESS;
    use crate::record::tests::TXID;
    use crate::record::tests::record;

    fn at(mut record: Record, file: usize, place: usize) -> Record {
        record.file = file;
        record.place = place;
        record
    }

    #[test]
    fn joins_the_same_label_and_keeps_both_of_two() {
        let records = vec![
            at(record(Kind::Tx, TXID, "Coffee"), 0, 1),
            at(record(Kind::Addr, ADDRESS, "Dave"), 0, 2),
            at(record(Kind::Tx, &TXID.to_uppercase(), "Coffee "), 1, 7),
            at(record(Kind::Addr, ADDRESS, "Rent"), 1, 8),
            at(record(Kind::Addr, ADDRESS, "Dave"), 2, 1),
            at(record(Kind::Output, &format!("{TXID}:0"), "Coffee"), 2, 2),
        ];
        let entries = merge(&records);
        assert_eq!(entries.len(), 3);
        assert_eq!((entries[0].record.label.as_deref(), entries[0].found.clone()), (Some("Coffee"), vec![(0, 1), (1, 7)]));
        assert_eq!(entries[0].record.notes, vec!["capitals", "repeat"]);
        assert_eq!(entries[1].record.label.as_deref(), Some("Dave / Rent"));
        assert_eq!(entries[1].choices, vec![Choice { label: String::from("Dave"), found: vec![(0, 2), (2, 1)] }, Choice { label: String::from("Rent"), found: vec![(1, 8)] }]);
        assert!(needs_a_look(&entries[1].record) && !needs_a_look(&entries[0].record));
        assert_eq!(entries[2].record.kind, Kind::Output);
    }

    #[test]
    fn two_wallets_stay_apart() {
        let mut one = at(record(Kind::Tx, TXID, "Savings"), 0, 1);
        one.origin = String::from("wpkh([d34db33f/84'/0'/0'])");
        let mut same = at(record(Kind::Tx, TXID, "Savings"), 0, 2);
        same.origin = String::from("wpkh([D34DB33F/84h/0h/0h])");
        let mut other = at(record(Kind::Tx, TXID, "Spending"), 0, 3);
        other.origin = String::from("wpkh([d34db33f/84'/0'/1'])");
        let unnamed = at(record(Kind::Tx, TXID, "Savings"), 1, 1);
        let entries = merge(&[one, same, other, unnamed]);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].found, vec![(0, 1), (0, 2), (1, 1)]);
        assert_eq!((entries[1].record.label.as_deref(), entries[1].choices.len()), (Some("Spending"), 0));
        // What doesn't say where it is from can be told from the rest.
        let loose = entries[0].loose.as_ref().unwrap();
        assert_eq!((loose.label.as_deref(), loose.origin.as_str(), entries[1].loose.is_none()), (Some("Savings"), "", true));
    }

    #[test]
    fn one_wallet_is_one_however_its_note_is_written() {
        for (one, two) in [
            ("wpkh([d34db33f/84'/0'/0'])", " WPKH( [D34DB33F/84h/0H/0h] )"),
            // The keys of a wallet with several signers have no order of their own.
            ("wsh(sortedmulti(2,[aaaaaaaa/48'/0'/0'/2'],[bbbbbbbb/48'/0'/0'/2']))", "wsh(sortedmulti(2,[bbbbbbbb/48h/0h/0h/2h],[aaaaaaaa/48h/0h/0h/2h]))"),
            ("sh(wpkh([d34db33f/49'/0'/0']))", "sh(wpkh([d34db33f/49'/0'/0'])"),
        ] {
            assert_eq!(same_origin(one), same_origin(two));
        }
        let mut all: Vec<String> = Vec::new();
        for other in ["wpkh([d34db33f/84'/0'/0'])", "wpkh([d34db33f/84'/0'/1'])", "tr([d34db33f/84'/0'/0'])", "sh(wpkh([d34db33f/84'/0'/0']))", "wpkh([00000000/84'/0'/0'])", "wsh(multi(1,[d34db33f/84'/0'/0'],[00000000/84'/0'/0']))", "my wallet", "", "[broken"] {
            all.push(same_origin(other));
        }
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }

    #[test]
    fn labels_that_are_together_are_there_once_each() {
        let mut all = Together::default();
        assert!(all.add("Savings") && all.add("Spending") && !all.add("Spending ") && !all.add("Spending / Savings") && all.add("Rent / Savings"));
        assert_eq!(all.text, "Savings / Spending / Rent");
    }

    #[test]
    fn a_coin_that_is_frozen_in_one_file_is_frozen() {
        let coin = format!("{TXID}:1");
        let mut frozen = record(Kind::Output, &coin, "");
        frozen.spendable = Some(false);
        let mut free = record(Kind::Output, &coin, "Change");
        free.spendable = Some(true);
        let entry = &merge(&[frozen.clone(), free])[0];
        assert_eq!((entry.record.spendable, entry.record.label.as_deref()), (Some(false), Some("Change")));
        assert!(entry.record.notes.is_empty());
        let plain = record(Kind::Output, &coin, "Change");
        assert_eq!(merge(&[plain, frozen])[0].record.spendable, Some(false));
        assert!(merge(&[]).is_empty());
    }
}
