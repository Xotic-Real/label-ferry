//! Writes labels as a file for the next wallet, and says of every entry what became of it.

use std::collections::BTreeMap;

use crate::address;
use crate::csv;
use crate::json;
use crate::json::Value;
use crate::merge;
use crate::record::Kind;
use crate::record::Record;
use crate::wallets::Format;
use crate::wallets::Freeze;
use crate::wallets::Wallet;

/// What became of an entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Fate {
    /// Whether it is in the file, as an entry of its own.
    pub kept: bool,
    /// Whether it is in the file as a part of another entry, which is about the same thing.
    pub joined: bool,
    /// Why it isn't there, or what of it stayed behind.
    pub notes: Vec<&'static str>,
    /// The label that the file has for it, where that is one that several entries share.
    pub label: Option<String>,
}

pub struct Written {
    pub text: String,
    pub fates: Vec<Fate>,
}

/// An entry to write. One that is to be left out comes along too, with the reason, so that it is counted.
pub struct Item {
    pub record: Record,
    pub skip: Option<&'static str>,
}

fn behind(notes: &[&'static str]) -> Fate {
    Fate { kept: false, joined: false, notes: notes.to_vec(), label: None }
}

fn along(notes: Vec<&'static str>) -> Fate {
    Fate { kept: true, joined: false, notes, label: None }
}

/// The kind of entry that the BitBoxApp has for the notes of Lightning payments.
const BITBOX_LIGHTNING: &str = "bitboxapp-lightning-payment";

/// Whether a detail that goes with a label in the old file has a use in the new wallet.
fn carries(wallet: &Wallet, record: &Record, name: &str) -> bool {
    let has = |wanted: &str| record.extra.iter().any(|(known, _)| known == wanted);
    match wallet.key {
        // The notes of Lightning payments are only taken with it.
        "bitbox" => record.word == BITBOX_LIGHTNING && name == "bitboxapp",
        // What Cove itself writes about a payment that several people paid the fee of.
        "cove" => record.kind == Kind::Tx && ["protocol", "fee", "fee_share", "value"].contains(&name) && (has("protocol") || has("fee_share")),
        _ => wallet.details,
    }
}

/// What a wallet will make of an entry: why the entry stays behind, or what there is to know of it.
fn judge(record: &Record, wallet: &Wallet, keep_origin: bool) -> Fate {
    if wallet.format == Format::Table {
        return along(Vec::new());
    }
    for note in &record.notes {
        // No wallet could match it, and some refuse a whole file for one of them.
        if note.starts_with("bad-") {
            return behind(&[note]);
        }
        if *note == "odd-address" && wallet.is_named() {
            return behind(&["no-odd-address"]);
        }
    }
    let frozen = record.kind == Kind::Output && record.spendable == Some(false);
    // What a person has to be told of a frozen coin, since the wallet won't learn it from the file.
    let warning = match wallet.freeze {
        Freeze::ByHand if frozen => "no-freeze",
        Freeze::Never if frozen => "never-freeze",
        _ => "",
    };
    let usable = wallet.uses.contains(&record.kind);
    let by_hand = wallet.key == "bluewallet";
    match record.kind {
        // Electrum's own file is the only one that doesn't say what an entry is.
        Kind::Other if wallet.format == Format::Electrum && usable && record.word.is_empty() => {}
        Kind::Other if wallet.format == Format::Lines && usable && !record.word.is_empty() => {}
        Kind::Other if wallet.key == "bitbox" && record.word == BITBOX_LIGHTNING && !record.extra.is_empty() => {}
        Kind::Other => return behind(&[if record.word.is_empty() { "no-kind" } else { "no-odd" }]),
        // The library that Cove reads a file with knows the older kinds of address only.
        Kind::Addr if wallet.key == "cove" && address::is_silent(&record.reference) => return behind(&["no-silent"]),
        // The BitBoxApp gives an account the label of its key as a name. Its own file has the name of the account
        // there, and others have the name of the key.
        Kind::Xpub if wallet.key == "bitbox" && !record.extra.iter().any(|(name, _)| name == "bitboxapp") => return behind(&["no-account"]),
        _ if usable => {}
        Kind::Tx => return behind(&["no-tx"]),
        Kind::Addr => return behind(&[if by_hand { "hand-addr" } else { "no-addr" }]),
        Kind::Output => {
            let mut why: Vec<&'static str> = Vec::new();
            if !warning.is_empty() {
                why.push(warning);
            }
            if record.label.is_some() {
                why.push(if by_hand { "hand-output" } else { "no-output" });
            }
            return behind(&why);
        }
        Kind::Input => return behind(&["no-input"]),
        Kind::Pubkey | Kind::Xpub | Kind::Spscan => return behind(&["no-key"]),
    }
    let mut notes: Vec<&'static str> = Vec::new();
    if !warning.is_empty() {
        notes.push(warning);
    }
    match &record.label {
        // All that there is to move is that the coin is frozen.
        None if wallet.freeze == Freeze::WithLabel => return behind(&["freeze-alone"]),
        None if !warning.is_empty() => return behind(&notes),
        None => {}
        Some(label) => {
            if wallet.longest > 0 && label.chars().count() > wallet.longest {
                notes.insert(0, "too-long");
                return behind(&notes);
            }
            match (wallet.key, record.kind) {
                ("sparrow", Kind::Xpub | Kind::Spscan) if label.chars().count() > 16 => notes.push("key-cut"),
                ("electrum", Kind::Output) => notes.push("electrum-coin"),
                ("nunchuk", Kind::Output) => notes.push("hidden-coin"),
                ("specter", Kind::Tx) => notes.push("specter-tx"),
                ("safe", _) if label.contains(" #") => notes.push("hash"),
                ("bitbox", _) if label.len() > 1024 => notes.push("cut"),
                _ => {}
            }
        }
    }
    if frozen && wallet.follows_freeze() {
        // Nobody knows what an unnamed wallet does with the mark.
        notes.push(if wallet.is_named() { "freezes" } else { "may-freeze" });
    }
    if record.spendable == Some(true) && wallet.follows_freeze() {
        notes.push("no-free");
    }
    if !record.origin.is_empty() && wallet.compares_origin && !keep_origin {
        notes.push("no-origin");
    }
    if record.extra.iter().any(|(name, _)| !carries(wallet, record, name)) {
        notes.push("no-details");
    }
    along(notes)
}

/// The standard's form: an object on each line, in the order that BIP 329 has its keys.
fn line(record: &Record, wallet: &Wallet, keep_origin: bool, text: &mut String) {
    text.push_str("{\"type\":");
    json::quote(&record.word, false, text);
    text.push_str(",\"ref\":");
    json::quote(&record.reference, false, text);
    if let Some(label) = &record.label {
        text.push_str(",\"label\":");
        json::quote(label, false, text);
    }
    if !record.origin.is_empty() && wallet.compares_origin && keep_origin {
        text.push_str(",\"origin\":");
        json::quote(&record.origin, false, text);
    }
    // That a coin may be spent is never written: in some wallets it would unfreeze a coin that a person froze.
    if record.spendable == Some(false) && wallet.follows_freeze() {
        text.push_str(",\"spendable\":false");
    }
    for (name, value) in &record.extra {
        if carries(wallet, record, name) {
            text.push(',');
            json::quote(name, false, text);
            text.push(':');
            json::write(value, text);
        }
    }
    text.push_str("}\n");
}

/// Electrum's form, as Electrum itself writes it: one object with an ID or address for each label, in order.
fn electrum(kept: &[Record]) -> String {
    let mut labels: Vec<(&str, &str)> = Vec::new();
    for record in kept {
        if let Some(label) = &record.label {
            labels.push((&record.reference, label));
        }
    }
    labels.sort_unstable();
    let mut text = String::from("{");
    let mut i = 0;
    while i < labels.len() {
        text.push_str(if i > 0 { ",\n    " } else { "\n    " });
        json::quote(labels[i].0, true, &mut text);
        text.push_str(": ");
        json::quote(labels[i].1, true, &mut text);
        i += 1;
    }
    text.push_str(if labels.is_empty() { "}" } else { "\n}" });
    text
}

/// An entry of the new file, and the items that went into it, of which the first stands for it.
struct Group {
    first: usize,
    record: Record,
    labels: merge::Together,
}

/// Puts items about the same thing into one entry, for a file that doesn't say which wallet each is from. A
/// transaction between two wallets of one person can have a label in each, and in such a file the wallet would
/// keep one of the two and say nothing.
fn put_together(items: &[Item], wallet: &Wallet, fates: &mut [Fate]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let mut places: BTreeMap<String, usize> = BTreeMap::new();
    let mut i = 0;
    while i < items.len() {
        let record = &items[i].record;
        if items[i].skip.is_some() {
            i += 1;
            continue;
        }
        // Electrum's file has an ID or address and doesn't say what it is.
        let word = if wallet.format == Format::Electrum { "" } else { record.word.as_str() };
        let key = format!("{word}\n{}", record.reference);
        match places.get(key.as_str()).copied() {
            None => {
                places.insert(key, groups.len());
                let mut labels = merge::Together::default();
                if let Some(label) = &record.label {
                    labels.add(label);
                }
                groups.push(Group { first: i, record: record.clone(), labels });
            }
            Some(place) => {
                fates[i].joined = true;
                let group = &mut groups[place];
                if let Some(label) = &record.label {
                    let alone = group.labels.text.is_empty();
                    let more = group.labels.add(label);
                    if more && !alone {
                        group.record.note("two-wallets");
                    }
                }
                // Frozen in one of them is frozen.
                group.record.spendable = match (group.record.spendable, record.spendable) {
                    (Some(false), _) | (_, Some(false)) => Some(false),
                    (known, None) => known,
                    (_, new) => new,
                };
                if group.record.origin.is_empty() {
                    group.record.origin = record.origin.clone();
                }
                for note in &record.notes {
                    group.record.note(note);
                }
                merge::add_details(&mut group.record, record);
            }
        }
        i += 1;
    }
    for group in &mut groups {
        if group.record.notes.contains(&"two-wallets") {
            group.record.label = Some(group.labels.text.clone());
        } else if group.record.label.is_none() && !group.labels.text.is_empty() {
            group.record.label = Some(group.labels.text.clone());
        }
    }
    groups
}

/// A row for a spreadsheet, which this tool can read back without losing anything.
fn row(record: &Record, text: &mut String) {
    let mut other = String::new();
    if !record.extra.is_empty() {
        json::write(&Value::Object(record.extra.clone()), &mut other);
    }
    let label = match &record.label {
        Some(label) => csv::protect(label),
        None => String::new(),
    };
    let spendable = match record.spendable {
        Some(true) => "true",
        Some(false) => "false",
        None => "",
    };
    csv::write_row(&[&csv::protect(&record.word), &csv::protect(&record.reference), &label, &csv::protect(&record.origin), spendable, &csv::protect(&other)], text);
}

/// The file for a wallet, and what became of each item. `keep_origin` keeps the note of which wallet a label came from,
/// if the new wallet looks at it. With `one_wallet`, all items are from one wallet or say nothing of theirs, so what is
/// about the same thing is one entry in every kind of file.
pub fn write(items: &[Item], wallet: &Wallet, keep_origin: bool, one_wallet: bool) -> Written {
    let mut fates: Vec<Fate> = Vec::with_capacity(items.len());
    for item in items {
        fates.push(match item.skip {
            Some(why) => behind(&[why]),
            None => behind(&[]),
        });
    }
    let says_which = !one_wallet && (wallet.format == Format::Table || (wallet.compares_origin && keep_origin));
    let mut kept: Vec<Record> = Vec::new();
    if says_which {
        let mut i = 0;
        while i < items.len() {
            if items[i].skip.is_none() {
                fates[i] = judge(&items[i].record, wallet, keep_origin);
                if fates[i].kept {
                    kept.push(items[i].record.clone());
                }
            }
            i += 1;
        }
    } else {
        // They are judged once they are one, since two labels together can be too long, or have a mark in them
        // that means something, and since one of the two can be frozen.
        for group in put_together(items, wallet, &mut fates) {
            let mut fate = judge(&group.record, wallet, keep_origin);
            if group.record.notes.contains(&"two-wallets") {
                fate.label = group.record.label.clone();
                if fate.kept {
                    fate.notes.insert(0, "two-wallets");
                }
            }
            if fate.kept {
                kept.push(group.record);
            }
            fates[group.first] = fate;
        }
    }
    let text = match wallet.format {
        Format::Lines => {
            let mut text = String::new();
            for record in &kept {
                line(record, wallet, keep_origin, &mut text);
            }
            text
        }
        Format::Electrum => electrum(&kept),
        Format::Table => {
            // It starts with the mark that tells a spreadsheet that the text is UTF-8.
            let mut text = String::from("\u{feff}");
            csv::write_row(&["type", "ref", "label", "origin", "spendable", "other"], &mut text);
            for record in &kept {
                row(record, &mut text);
            }
            text
        }
    };
    Written { text, fates }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::merge::merge;
    use crate::read::NO_CHOICE;
    use crate::read::read;
    use crate::record::tests::ADDRESS;
    use crate::record::tests::TXID;
    use crate::record::tests::record;
    use crate::secrets::Words;
    use crate::wallets::ANY;
    use crate::wallets::TABLE;
    use crate::wallets::WALLETS;
    use crate::wallets::find;

    fn items(text: &str) -> Vec<Item> {
        let contents = read(text.as_bytes(), 0, &NO_CHOICE, &Words::new());
        merge(&contents.records).into_iter().map(|entry| Item { record: entry.record, skip: None }).collect()
    }

    fn to(key: &str, items: &[Item]) -> Written {
        write(items, find(key).unwrap(), true, false)
    }

    /// Which entries are in the file, as a row of ones and dots, and the notes of the others.
    fn seen(key: &str, items: &[Item]) -> (String, Vec<&'static str>) {
        let written = to(key, items);
        let kept: String = written.fates.iter().map(|fate| if fate.kept { '1' } else { '.' }).collect();
        (kept, written.fates.iter().filter(|fate| !fate.kept).flat_map(|fate| fate.notes.clone()).collect())
    }

    /// One of each: a transaction, an address, a public key, an input, a frozen coin, a wallet's key, a scan key
    /// and another transaction.
    const STANDARD: &str = include_str!("fixtures/bip-0329.jsonl");

    #[test]
    fn the_standards_example_comes_through_whole() {
        let first = to(ANY, &items(STANDARD));
        assert_eq!(first.text.lines().count(), 8);
        assert!(first.fates.iter().all(|fate| fate.kept && fate.notes.iter().all(|note| *note == "may-freeze")));
        assert_eq!(first.text.lines().next().unwrap(), format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"Transaction\",\"origin\":\"wpkh([d34db33f/84'/0'/0'])\"}}"));
        // Written, read and written again, it doesn't change, and neither does it by way of a spreadsheet.
        assert_eq!(to(ANY, &items(&first.text)).text, first.text);
        assert_eq!(to(ANY, &items(&to(TABLE, &items(STANDARD)).text)).text, first.text);
        let bare = write(&items(STANDARD), find(ANY).unwrap(), false, false);
        assert!(!bare.text.contains("origin") && bare.fates[0].notes == vec!["no-origin"] && bare.fates[1].notes.is_empty());
    }

    #[test]
    fn each_wallet_gets_what_it_has_a_place_for() {
        let all = items(STANDARD);
        for (key, kept, why) in [
            ("sparrow", "11.11111", vec!["no-key"]),
            ("electrum", "11..1..1", vec!["no-key", "no-input", "no-key", "no-key"]),
            ("bitbox", "1......1", vec!["no-addr", "no-key", "no-input", "never-freeze", "no-output", "no-account", "no-key"]),
            ("keeper", "11..1..1", vec!["no-key", "no-input", "no-key", "no-key"]),
            ("safe", "11.....1", vec!["no-key", "no-input", "never-freeze", "no-output", "no-key", "no-key"]),
            ("bluewallet", "1......1", vec!["hand-addr", "no-key", "no-input", "no-freeze", "hand-output", "no-key", "no-key"]),
            ("cove", "11.11..1", vec!["no-key", "no-key", "no-key"]),
            ("nunchuk", "1...1..1", vec!["no-addr", "no-key", "no-input", "no-key", "no-key"]),
            ("specter", "11.....1", vec!["no-key", "no-input", "no-freeze", "no-output", "no-key", "no-key"]),
            ("trezor", ".1..1...", vec!["no-tx", "no-key", "no-input", "no-key", "no-key", "no-tx"]),
            (ANY, "11111111", vec![]),
            (TABLE, "11111111", vec![]),
        ] {
            assert_eq!(seen(key, &all), (String::from(kept), why), "{key}");
        }
        // A wallet that compares the note of where a label is from gets it, and the others don't.
        for wallet in WALLETS {
            let text = to(wallet.key, &all).text;
            assert_eq!(text.contains("d34db33f"), wallet.compares_origin || wallet.key == TABLE, "{}", wallet.key);
            assert_eq!(text.contains("spendable\":false"), wallet.format == Format::Lines && wallet.follows_freeze(), "{}", wallet.key);
        }
    }

    #[test]
    fn what_no_wallet_could_match_stays_behind() {
        let all = vec![
            Item { record: record(Kind::Tx, "abc", "x"), skip: None },
            Item { record: record(Kind::Addr, "LM2WMpR1Rp6j3Sa59cMXMs1SPzj9eXpGc1", "x"), skip: None },
            Item { record: record(Kind::Addr, ADDRESS, "x"), skip: None },
        ];
        assert_eq!(seen("sparrow", &all), (String::from("..1"), vec!["bad-tx", "no-odd-address"]));
        assert_eq!(seen(ANY, &all), (String::from(".11"), vec!["bad-tx"]));
        assert_eq!(seen(TABLE, &all), (String::from("111"), vec![]));
    }

    #[test]
    fn a_frozen_coin_is_never_unfrozen_and_never_forgotten() {
        let coin = format!("{TXID}:0");
        let with = |label: &str, spendable: Option<bool>| {
            let mut coin = record(Kind::Output, &coin, label);
            coin.spendable = spendable;
            vec![Item { record: coin, skip: None }]
        };
        for wallet in WALLETS {
            let free = to(wallet.key, &with("x", Some(true)));
            assert_eq!(free.text.contains("true"), wallet.key == TABLE, "{}", wallet.key);
            let frozen = to(wallet.key, &with("x", Some(false)));
            let told = frozen.fates[0].notes.iter().any(|note| ["no-freeze", "never-freeze"].contains(note));
            assert!(frozen.text.contains("false") != told, "{}", wallet.key);
            // The same if another wallet has the coin too, and whichever of them comes first.
            let mut two = with("Change", None);
            two[0].record.origin = String::from("a");
            two.extend(with("KYC", Some(false)));
            two[1].record.origin = String::from("b");
            for _ in 0..2 {
                let both = write(&two, wallet, false, false);
                let told = both.fates.iter().any(|fate| fate.notes.iter().any(|note| ["no-freeze", "never-freeze"].contains(note)));
                assert!(both.text.contains("false") != told, "{}", wallet.key);
                two.swap(0, 1);
            }
        }
        // A coin without a label has one reason and no more.
        assert_eq!(seen("bluewallet", &with("", Some(false))).1, vec!["no-freeze"]);
        assert_eq!(seen("bitbox", &with("", Some(false))).1, vec!["never-freeze"]);
        assert_eq!(seen("nunchuk", &with("", Some(false))).1, vec!["freeze-alone"]);
        assert_eq!(seen("trezor", &with("", Some(false))).1, vec!["never-freeze"]);
        assert_eq!(seen("keeper", &with("", Some(false))).1, vec!["no-freeze"]);
        assert_eq!(to("cove", &with("", Some(false))).text, format!("{{\"type\":\"output\",\"ref\":\"{coin}\",\"spendable\":false}}\n"));
        assert_eq!(to("sparrow", &with("x", Some(true))).fates[0].notes, vec!["no-free"]);
    }

    #[test]
    fn says_what_is_special_about_a_wallet() {
        let one = |kind: Kind, reference: &str, label: &str| vec![Item { record: record(kind, reference, label), skip: None }];
        let coin = format!("{TXID}:0");
        assert_eq!(to("electrum", &one(Kind::Output, &coin, "x")).fates[0].notes, vec!["electrum-coin"]);
        assert_eq!(to("nunchuk", &one(Kind::Output, &coin, "x")).fates[0].notes, vec!["hidden-coin"]);
        assert_eq!(to("specter", &one(Kind::Tx, TXID, "x")).fates[0].notes, vec!["specter-tx"]);
        assert_eq!(to("safe", &one(Kind::Tx, TXID, "Lunch #3")).fates[0].notes, vec!["hash"]);
        assert_eq!(to("bitbox", &one(Kind::Tx, TXID, &"x".repeat(1025))).fates[0].notes, vec!["cut"]);
        let xpub = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
        assert_eq!(to("sparrow", &one(Kind::Xpub, xpub, "Savings, 16 long")).fates[0].notes, Vec::<&str>::new());
        assert_eq!(to("sparrow", &one(Kind::Xpub, xpub, "Savings, 17 longs")).fates[0].notes, vec!["key-cut"]);
        assert_eq!(seen("trezor", &one(Kind::Addr, ADDRESS, &"é".repeat(1001))).1, vec!["too-long"]);
        assert_eq!(seen("trezor", &one(Kind::Addr, ADDRESS, &"é".repeat(1000))).0, "1");
        // The BitBoxApp would call the account by the name of the key, unless it wrote the file itself.
        let mut key = one(Kind::Xpub, xpub, "BitBox02");
        assert_eq!(seen("bitbox", &key), (String::from("."), vec!["no-account"]));
        key[0].record.extra.push((String::from("bitboxapp"), Value::Object(Vec::new())));
        assert_eq!(seen("bitbox", &key).0, "1");
        let mut detailed = one(Kind::Tx, TXID, "x");
        detailed[0].record.extra.push((String::from("fee"), Value::Number(String::from("5"))));
        assert_eq!(to("bluewallet", &detailed).fates[0].notes, vec!["no-details"]);
        assert!(!to("bluewallet", &detailed).text.contains("fee") && to("sparrow", &detailed).text.contains("\"fee\":5"));
        // Cove has a use for these only if its own file says how a fee was shared.
        assert!(!to("cove", &detailed).text.contains("fee"));
        detailed[0].record.extra.push((String::from("fee_share"), Value::Number(String::from("2"))));
        detailed[0].record.extra.push((String::from("height"), Value::Number(String::from("9"))));
        assert!(to("cove", &detailed).text.ends_with("\"label\":\"x\",\"fee\":5,\"fee_share\":2}\n"));
        // A silent payment address, as BIP 352 has it, would make Cove refuse the whole file.
        let silent = "sp1qqgste7k9hx0qftg6qmwlkqtwuy6cycyavzmzj85c6qdfhjdpdjtdgqjuexzk6murw56suy3e0rd2cgqvycxttddwsvgxe2usfpxumr70xc9pkqwv";
        assert_eq!(seen("cove", &one(Kind::Addr, silent, "x")).1, vec!["no-silent"]);
        assert_eq!(seen("sparrow", &one(Kind::Addr, silent, "x")).0, "1");
        // The BitBoxApp takes its own note of a Lightning payment, with what says whose it is.
        let mut lightning = one(Kind::Other, "abc", "Zap");
        lightning[0].record.word = String::from("bitboxapp-lightning-payment");
        assert_eq!(seen("bitbox", &lightning).1, vec!["no-odd"]);
        lightning[0].record.extra.push((String::from("bitboxapp"), Value::Object(vec![(String::from("code"), Value::Text(String::from("v0")))])));
        assert!(to("bitbox", &lightning).text.contains("\"bitboxapp\":{\"code\":\"v0\"}"));
    }

    #[test]
    fn writes_electrums_file_as_electrum_does() {
        let text = format!("{{\n    \"{ADDRESS}\": \"Dave\",\n    \"{TXID}\": \"Caf\\u00e9 \\ud83d\\ude00 \\\"x\\\"\",\n    \"{TXID}:1\": \"change\",\n    \"oddity\": \"=b\"\n}}");
        assert_eq!(to("electrum", &items(&text)).text, text);
        assert_eq!(to("electrum", &[]).text, "{}");
        // An entry that nobody can name stays behind in the other formats, and a spreadsheet keeps it.
        assert_eq!(seen("sparrow", &items(&text)), (String::from("111."), vec!["no-kind"]));
        assert_eq!(to("electrum", &items(&to(TABLE, &items(&text)).text)).text, text);
    }

    #[test]
    fn a_transaction_between_two_wallets_is_there_once_unless_the_file_says_which_is_which() {
        let from = |origin: &str, label: &str| {
            let mut record = record(Kind::Tx, TXID, label);
            record.origin = String::from(origin);
            Item { record, skip: None }
        };
        let two = vec![from("a", "Savings"), from("b", "Spending"), from("c", "Savings")];
        for wallet in WALLETS {
            let written = to(wallet.key, &two);
            if !wallet.uses.contains(&Kind::Tx) {
                continue;
            }
            if wallet.compares_origin || wallet.key == TABLE {
                assert!(written.fates.iter().all(|fate| fate.kept && fate.notes.is_empty()), "{}", wallet.key);
                continue;
            }
            assert!(written.text.contains("\"Savings / Spending\"") && written.text.matches(TXID).count() == 1, "{}", wallet.key);
            assert_eq!(written.fates.iter().map(|fate| (fate.kept, fate.joined)).collect::<Vec<(bool, bool)>>(), vec![(true, false), (false, true), (false, true)]);
            assert!(written.fates[0].notes.contains(&"two-wallets"));
        }
        let dropped = write(&two, find("sparrow").unwrap(), false, false);
        assert_eq!(dropped.text, format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"Savings / Spending\"}}\n"));
        assert_eq!((dropped.fates[0].label.as_deref(), dropped.fates[1].label.is_none()), (Some("Savings / Spending"), true));
        // Each label is there once, though it is a part of another one.
        let parts = vec![from("a", "to spending"), from("b", "from savings / to spending"), from("c", "from savings")];
        assert!(to("electrum", &parts).text.contains("\"to spending / from savings\""));
        // One that a person left out isn't in it.
        let mut left = two;
        left[1].skip = Some("skipped");
        let written = to("electrum", &left);
        assert!(!written.text.contains("Spending") && written.fates[1].notes == vec!["skipped"] && written.fates[0].notes.is_empty());
    }

    #[test]
    fn two_labels_that_are_joined_are_held_to_the_limits_as_one() {
        let two = |one: &str, two: &str| {
            let mut all: Vec<Item> = Vec::new();
            for (origin, label) in [("a", one), ("b", two)] {
                let mut record = record(Kind::Addr, ADDRESS, label);
                record.origin = String::from(origin);
                all.push(Item { record, skip: None });
            }
            all
        };
        let long = two(&"a".repeat(600), &"b".repeat(600));
        let trezor = to("trezor", &long);
        assert_eq!((trezor.text.as_str(), trezor.fates[0].notes.clone(), trezor.fates[1].joined), ("", vec!["too-long"], true));
        for pair in [two("Lunch", "Order #3"), two("Order #3", "Lunch")] {
            assert!(to("safe", &pair).fates[0].notes.contains(&"hash"));
        }
        let mut cut = long;
        for item in &mut cut {
            item.record.kind = Kind::Tx;
            item.record.word = String::from("tx");
            item.record.reference = String::from(TXID);
        }
        assert_eq!(to("bitbox", &cut).fates[0].notes, vec!["two-wallets", "cut"]);
    }

    #[test]
    fn a_label_that_looks_like_a_formula_survives_a_spreadsheet() {
        for label in ["=HYPERLINK(\"http://x\")", "+61 for Dave", "-0.5 fee", "@dave", "'quoted'", "two, \"three\"", "é😀", " \u{a0}=x"] {
            let all = vec![Item { record: record(Kind::Tx, TXID, label), skip: None }];
            let back = items(&to(TABLE, &all).text);
            assert_eq!(back[0].record.label.as_deref(), Some(label));
        }
    }
}
