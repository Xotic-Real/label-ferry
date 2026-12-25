//! A label, what it is attached to, and the notes that go with it.

use crate::address;
use crate::address::Place;
use crate::json::Value;
use crate::text;

/// What a label can be attached to, by BIP 329.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Tx,
    Addr,
    Pubkey,
    Input,
    Output,
    Xpub,
    Spscan,
    /// A kind that the standard doesn't have, which wallets are told to skip.
    Other,
}

/// The kinds with the words that the standard has for them.
const KINDS: [(Kind, &str); 7] = [
    (Kind::Tx, "tx"),
    (Kind::Addr, "addr"),
    (Kind::Pubkey, "pubkey"),
    (Kind::Input, "input"),
    (Kind::Output, "output"),
    (Kind::Xpub, "xpub"),
    (Kind::Spscan, "spscan"),
];

/// Words that people and programs write in place of the standard's.
const NEARLY: [(&str, Kind); 8] = [
    ("address", Kind::Addr),
    ("transaction", Kind::Tx),
    ("txid", Kind::Tx),
    ("utxo", Kind::Output),
    ("outpoint", Kind::Output),
    ("public key", Kind::Pubkey),
    ("publickey", Kind::Pubkey),
    ("extended public key", Kind::Xpub),
];

/// The longest label that BIP 329 suggests a wallet should keep.
pub const LONGEST: usize = 255;

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub kind: Kind,
    /// The kind's word. For a kind that the standard doesn't have, it is the file's own.
    pub word: String,
    pub reference: String,
    pub label: Option<String>,
    /// Which wallet it belongs to, as an abbreviated descriptor, or nothing.
    pub origin: String,
    pub spendable: Option<bool>,
    /// Everything else that the file says of it, kept as it stands.
    pub extra: Vec<(String, Value)>,
    /// The file that it is from, and its line, row or entry there.
    pub file: usize,
    pub place: usize,
    pub notes: Vec<&'static str>,
}

impl Record {
    pub fn note(&mut self, code: &'static str) {
        if !self.notes.contains(&code) {
            self.notes.push(code);
        }
    }

    /// Whether there is nothing in it to move: no label, and no coin that is frozen. That a coin may be spent goes
    /// without saying.
    pub fn is_blank(&self) -> bool {
        self.label.is_none() && self.spendable != Some(false)
    }
}

pub fn word_of(kind: Kind) -> &'static str {
    for (known, word) in KINDS {
        if known == kind {
            return word;
        }
    }
    ""
}

/// The kind that a word in a file stands for, and whether it is the standard's own word.
pub fn kind_of(word: &str) -> (Kind, bool) {
    for (kind, known) in KINDS {
        if word == known {
            return (kind, true);
        }
    }
    let lower = word.trim().to_ascii_lowercase();
    for (kind, known) in KINDS {
        if lower == known {
            return (kind, false);
        }
    }
    for (known, kind) in NEARLY {
        if lower == known {
            return (kind, false);
        }
    }
    (Kind::Other, true)
}

/// What a reference is by the look of it, for a file that doesn't say.
pub fn guess(reference: &str) -> Kind {
    let text = reference.trim();
    if address::is_txid(text) {
        Kind::Tx
    } else if text.len() > 65 && address::is_txid(&text.split(':').next().unwrap_or("").to_ascii_lowercase()) && text.contains(':') {
        Kind::Output
    } else if address::address(text) != Place::Unknown {
        Kind::Addr
    } else if address::is_pubkey(&text.to_ascii_lowercase()) {
        Kind::Pubkey
    } else if address::is_xpub(text) {
        Kind::Xpub
    } else if address::is_spscan(text) {
        Kind::Spscan
    } else if text.len() >= 56 && text.len() <= 72 && address::is_hex(text) {
        // A transaction ID that has lost a character or got one too many.
        Kind::Tx
    } else {
        Kind::Other
    }
}

/// A label as it can stand on one line, or nothing if there is nothing to see in it. The second part says
/// what was changed.
pub fn clean_label(label: &str) -> (Option<String>, Vec<&'static str>) {
    let mut out = String::new();
    let mut notes: Vec<&'static str> = Vec::new();
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if "\n\r\t\u{b}\u{c}\u{85}\u{2028}\u{2029}".contains(c) {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push(' ');
            if !notes.contains(&"breaks") {
                notes.push("breaks");
            }
        } else if text::is_unseen(c) {
            if !notes.contains(&"unseen") {
                notes.push("unseen");
            }
        } else {
            out.push(c);
        }
    }
    // Marks that join letters have a use inside a word, and show nothing by themselves.
    if out.chars().all(|c| c.is_whitespace() || (c >= '\u{200b}' && c <= '\u{200f}') || c == '\u{ad}') {
        return (None, Vec::new());
    }
    if out.chars().count() > LONGEST {
        notes.push("long");
    }
    (Some(out), notes)
}

/// Puts a reference into the form that wallets compare, letter by letter, and notes what is odd about it.
pub fn clean_reference(record: &mut Record) {
    let trimmed = String::from(record.reference.trim());
    if trimmed != record.reference {
        record.reference = trimmed;
        record.note("spaces");
    }
    let hexadecimal = matches!(record.kind, Kind::Tx | Kind::Input | Kind::Output | Kind::Pubkey);
    if hexadecimal || (record.kind == Kind::Addr && address::is_caseless(&record.reference)) {
        let lower = record.reference.to_ascii_lowercase();
        // An address with some capitals in it, such as the one that a phone puts at its start, is right if it is right
        // in small letters.
        let slip = record.kind == Kind::Addr && address::address(&lower) == Place::Slip;
        if lower != record.reference && !slip {
            record.reference = lower;
            record.note("capitals");
        }
    }
    let reference = record.reference.as_str();
    let doubt = match record.kind {
        Kind::Tx if !address::is_txid(reference) => "bad-tx",
        Kind::Input | Kind::Output if !address::is_outpoint(reference) => "bad-output",
        Kind::Pubkey if !address::is_pubkey(reference) => "bad-pubkey",
        Kind::Xpub if !address::is_xpub(reference) => "bad-xpub",
        Kind::Spscan if !address::is_spscan(reference) => "bad-spscan",
        Kind::Spscan => "scan-key",
        Kind::Addr => match address::address(reference) {
            Place::Main => "",
            Place::Test => "test-address",
            Place::Slip => "bad-address",
            Place::Unknown => "odd-address",
        },
        Kind::Other => "odd-kind",
        _ => "",
    };
    if !doubt.is_empty() {
        record.note(doubt);
    }
}

/// How much a note matters: whether a person should look, something was put right, or it is only worth knowing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Weight {
    Look,
    Fixed,
    Know,
}

/// Every note, with its weight and what it says to a person.
pub const NOTES: &[(&str, Weight, &str)] = &[
    ("conflict", Weight::Look, "There is more than one label for this. Choose one, or keep them all."),
    ("later", Weight::Look, "Since you changed this, there is another label for it in your files. Choose one, or leave yours."),
    ("later-out", Weight::Look, "Since you left this out, there is another label for it in your files. Choose one to bring it back, or leave it out again."),
    ("two-wallets", Weight::Look, "There is more than one label for this, from different wallets or files. The new file has one place for it, so they are all there, with a / between them."),
    ("uneven", Weight::Look, "This row has more values than the table has columns, so the label may be cut off or be another value. Look at the row in your file. With quotation marks around the label there, it is read whole."),
    ("commas-look", Weight::Look, "This row has more values than the table has columns. What was left over went to the label, as if that had commas in it. Look whether it is right."),
    ("fewer", Weight::Look, "This row has fewer values than the table has columns, and the label looks more like the value that comes after it in the other rows. Look at the row in your file."),
    ("marks", Weight::Look, "One of the quotation marks around this label is missing, so the other was read as a part of it. Look whether it is right."),
    ("hiding", Weight::Look, "A value in this row goes over several lines, and one of them looks like a row of the table. If a quotation mark is missing in your file, there are other labels in it. Look at the row in your file."),
    ("twice", Weight::Look, "This one entry has two labels in your file. The last one counts, as it does in most programs. Look at the entry in your file."),
    ("odd-freeze", Weight::Look, "The file says something other than true or false about whether this coin can be spent. Look it up in your old wallet."),
    ("tag-frozen", Weight::Look, "If this file is from Nunchuk, the coin may never have been frozen: Nunchuk writes a coin that has only a tag or a collection that way. If it wasn't, unfreeze it in the new wallet after the import."),
    ("bad-tx", Weight::Look, "This isn't a transaction ID, which has 64 characters: digits and the letters a to f. No wallet will match it."),
    ("bad-output", Weight::Look, "This should be a transaction ID, a colon and a number. No wallet will match it."),
    ("bad-address", Weight::Look, "This address has a slip in it: its checksum is wrong. No wallet will match it."),
    ("odd-address", Weight::Look, "This isn't a kind of Bitcoin address that this tool knows. It is passed on as it stands."),
    ("bad-pubkey", Weight::Look, "This isn't a public key in the form that the standard has. No wallet will match it."),
    ("bad-xpub", Weight::Look, "This isn't a whole extended public key. No wallet will match it."),
    ("bad-spscan", Weight::Look, "This isn't a whole silent payments scan key. No wallet will match it."),
    ("odd-kind", Weight::Look, "The file doesn't say what this is, or says something that the standard doesn't have. Some wallets skip such an entry, and others refuse the whole file because of it. If an import fails, leave this out."),
    ("test-address", Weight::Look, "This address is for a test network, where coins have no value."),
    ("long", Weight::Look, "This label has more than 255 characters. A wallet may cut it off there."),
    ("commas", Weight::Fixed, "The label has commas in it, and the file had no quotation marks around it. Its parts are one label again."),
    ("outer", Weight::Fixed, "There are quotation marks in the label, which the file should have doubled and didn't. Those around the label are off, and those in it are still there."),
    ("breaks", Weight::Fixed, "The label had a line break or a tab in it. It is a space now, since a label has one line."),
    ("unseen", Weight::Fixed, "The label had characters in it that nobody can see. They are gone."),
    ("spaces", Weight::Fixed, "There were spaces around the ID or address, and a wallet wouldn't have matched it. They are gone."),
    ("capitals", Weight::Fixed, "The ID or address had capital letters, and a wallet may not have matched it. It is in small letters now."),
    ("renamed", Weight::Fixed, "The file had another word for what this is. It is the standard's word now."),
    ("not-text", Weight::Fixed, "The label was written as a number or a yes or no, which some wallets refuse. It is text now."),
    ("quoted", Weight::Fixed, "Whether the coin can be spent was written as text, which some wallets don't understand. It is a true or false value now."),
    ("repeat", Weight::Fixed, "The same label was there more than once. It is here once."),
    ("scan-key", Weight::Know, "This is a scan key. Whoever has this file can see every silent payment to that wallet, though they can't spend anything."),
    ("windows", Weight::Know, "Some letters in this file aren't saved as UTF-8. If letters with accents look wrong, save the file as UTF-8 and open it again."),
    ("tags", Weight::Know, "Nunchuk's tags and collections stand at the end of the label, as Nunchuk writes them itself."),
    ("guessed", Weight::Know, "Electrum's file doesn't say what each entry is. An ID with 64 characters is taken to be a transaction, though it can also be a Lightning payment."),
    ("list", Weight::Know, "This file is one long list in square brackets. The standard has one entry on each line, and the saved file does."),
    ("first-row", Weight::Know, "None of the columns has a name that this tool knows, so the first row was taken for the names. If it is a row with a label, write names above it, such as Txid and Label."),
    ("lengths", Weight::Know, "This list has no names of columns, and some of its rows have more values than others. A comma in a label without quotation marks makes a row longer, so look whether the labels are whole."),
    ("mended", Weight::Know, "This file is broken as a whole, so it was read line by line. The lines that couldn't be read are listed."),
    ("no-kind", Weight::Look, "Nobody can tell what this is: a transaction, an address or something else. The file for {wallet} has to say, so it stays behind."),
    ("no-tx", Weight::Look, "{wallet} doesn't take in labels on transactions."),
    ("no-addr", Weight::Look, "{wallet} doesn't take in labels on addresses."),
    ("no-output", Weight::Look, "{wallet} doesn't take in labels on coins."),
    ("no-input", Weight::Look, "{wallet} doesn't take in labels on inputs of transactions."),
    ("no-key", Weight::Look, "{wallet} doesn't take in labels on this kind of key."),
    ("hand-addr", Weight::Look, "{wallet} doesn't take in labels on addresses. You can type this one in there, where you receive."),
    ("hand-output", Weight::Look, "{wallet} doesn't take in labels on coins. You can type this one in there, under Coin Control."),
    ("no-account", Weight::Look, "{wallet} would take this for the new name of the account. In the old wallet it is the name of a key, which is often just the name of the device. So it stays behind."),
    ("no-odd-address", Weight::Look, "This isn't a kind of Bitcoin address that this tool knows, so it stays behind."),
    ("no-odd", Weight::Look, "{wallet} doesn't know this kind of label."),
    ("no-silent", Weight::Look, "{wallet} can't read a silent payment address, and would refuse the whole file because of it."),
    ("key-cut", Weight::Look, "{wallet} cuts the name of a key off after 16 characters, and leaves it out if another key has the same name."),
    ("never-freeze", Weight::Look, "This coin is frozen, and {wallet} has no way to freeze one. So nothing stops it from being spent there."),
    ("no-freeze", Weight::Look, "This coin is frozen, and {wallet} can't learn that from this file. Freeze it again there."),
    ("may-freeze", Weight::Look, "This coin is frozen, and the new file says so. Some wallets follow that and others ignore it, so look after the import whether it is frozen."),
    ("freeze-alone", Weight::Look, "This frozen coin has no label, and {wallet} would stop reading at it. Give it a label here, and it goes along."),
    ("too-long", Weight::Look, "{wallet} would stop reading at a label with more than 1,000 characters. Shorten it here, and it goes along."),
    ("cut", Weight::Look, "{wallet} cuts a label as long as this one off after 1,024 bytes, and doesn't say so."),
    ("hash", Weight::Look, "{wallet} takes what comes after the # for a category, and not for a part of the label."),
    ("freezes", Weight::Know, "{wallet} will freeze this coin, since your file says that it is frozen."),
    ("no-free", Weight::Know, "The old file says that this coin isn't frozen. That is left out, since it would unfreeze a coin that you froze in the new wallet."),
    ("electrum-coin", Weight::Know, "{wallet} doesn't show a label on a coin by itself. It is part of the description of the transaction that the coin is from, and of the one that spends it, if they have no label of their own."),
    ("hidden-coin", Weight::Know, "{wallet} keeps a label on a coin, but shows the one of its transaction."),
    ("specter-tx", Weight::Look, "{wallet} has labels on addresses only. If this payment came in, it puts this label on one of your addresses in it, also over a label that the address has there. If two payments came to the same address, one of their labels is lost. If the payment went out, its label is lost too."),
    ("skipped", Weight::Know, "You chose to leave this out."),
    ("other-wallet", Weight::Know, "It belongs to another wallet or account than the one that you chose."),
    ("unnamed-key", Weight::Know, "This is the public key of a wallet or an account, and the file doesn't say of which. Whoever has it can see every payment there, so it isn't in a file for one of several."),
    ("loose", Weight::Fixed, "The label of the other wallet is left out. This one doesn't say which wallet it is from, so it comes along."),
    ("no-origin", Weight::Know, "The note of which wallet it came from is left out, so that {wallet} can't skip the label because of it."),
    ("no-details", Weight::Know, "Details that the old wallet wrote beside the label, such as a date or a fee, are left out, since {wallet} has no use for them."),
];

pub fn weight_of(code: &str) -> Weight {
    for (known, weight, _) in NOTES {
        if *known == code {
            return *weight;
        }
    }
    Weight::Know
}

/// What a note says, with the name of the wallet that the labels go to in its place.
pub fn words_for(code: &str, wallet: &str) -> String {
    let words = words_of(code).replace("{wallet}", wallet);
    // A name such as "the BitBoxApp" can stand at the start of a sentence.
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => words,
    }
}

pub fn words_of(code: &str) -> &'static str {
    for (known, _, words) in NOTES {
        if *known == code {
            return words;
        }
    }
    ""
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const TXID: &str = "f91d0a8a78462bc59398f2c5d7a84fcff491c26ba54c4833478b202796c8aafd";
    pub const ADDRESS: &str = "bc1q34aq5drpuwy3wgl9lhup9892qp6svr8ldzyy7c";

    pub fn record(kind: Kind, reference: &str, label: &str) -> Record {
        let mut record = Record {
            kind,
            word: String::from(word_of(kind)),
            reference: String::from(reference),
            label: if label.is_empty() { None } else { Some(String::from(label)) },
            origin: String::new(),
            spendable: None,
            extra: Vec::new(),
            file: 0,
            place: 1,
            notes: Vec::new(),
        };
        clean_reference(&mut record);
        record
    }

    #[test]
    fn knows_the_words_of_the_standard_and_near_ones() {
        assert_eq!(kind_of("tx"), (Kind::Tx, true));
        assert_eq!(kind_of("Tx "), (Kind::Tx, false));
        assert_eq!(kind_of("Address"), (Kind::Addr, false));
        assert_eq!(kind_of("UTXO"), (Kind::Output, false));
        assert_eq!(kind_of("contact"), (Kind::Other, true));
        for (kind, word) in KINDS {
            assert_eq!(word_of(kind), word);
        }
        for (code, _, words) in NOTES {
            assert!(words.ends_with('.') && words_of(code) == *words, "{code}");
        }
        assert_eq!(words_for("no-tx", "the BitBoxApp"), "The BitBoxApp doesn't take in labels on transactions.");
    }

    #[test]
    fn guesses_what_a_reference_is() {
        assert_eq!(guess(TXID), Kind::Tx);
        assert_eq!(guess(&TXID.to_uppercase()), Kind::Tx);
        assert_eq!(guess(&format!("{TXID}:3")), Kind::Output);
        assert_eq!(guess(ADDRESS), Kind::Addr);
        assert_eq!(guess("bc1q34aq5drpuwy3wgl9lhup9892qp6svr8ldzyy7d"), Kind::Addr);
        assert_eq!(guess("0283409659355b6d1cc3c32decd5d561abaac86c37a353b52895a5e6c196d6f448"), Kind::Pubkey);
        assert_eq!(guess("groceries"), Kind::Other);
        assert_eq!(guess(""), Kind::Other);
    }

    #[test]
    fn puts_references_into_the_form_that_wallets_compare() {
        let loud = record(Kind::Tx, &format!(" {} ", TXID.to_uppercase()), "x");
        assert_eq!((loud.reference.as_str(), loud.notes.clone()), (TXID, vec!["spaces", "capitals"]));
        let address = record(Kind::Addr, &ADDRESS.to_uppercase(), "x");
        assert_eq!((address.reference.as_str(), address.notes.clone()), (ADDRESS, vec!["capitals"]));
        // In base58 a capital is another letter, so nothing is touched.
        let old = record(Kind::Addr, "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2", "x");
        assert_eq!((old.reference.as_str(), old.notes.len()), ("1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2", 0));
        // A phone puts a capital at the start of what is typed.
        let phone = record(Kind::Addr, &ADDRESS.replace("bc1", "Bc1"), "x");
        assert_eq!((phone.reference.as_str(), phone.notes.clone()), (ADDRESS, vec!["capitals"]));
        let slip = "Bc1q34aq5drpuwy3wgl9lhup9892qp6svr8ldzyy7d";
        assert_eq!((record(Kind::Addr, slip, "x").reference.as_str(), record(Kind::Addr, slip, "x").notes), (slip, vec!["bad-address"]));
        assert_eq!(record(Kind::Tx, &TXID[2..], "x").notes, vec!["bad-tx"]);
        assert_eq!(record(Kind::Output, TXID, "x").notes, vec!["bad-output"]);
        assert_eq!(record(Kind::Addr, "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx", "x").notes, vec!["test-address"]);
        assert_eq!(record(Kind::Other, "x", "x").notes, vec!["odd-kind"]);
        // An ID that has lost its end is still one to a reader, and is no transaction's.
        assert_eq!((guess(&TXID[1..]), guess(&format!("{TXID}0")), guess(&TXID[..40]), guess(&format!("02{TXID}"))), (Kind::Tx, Kind::Tx, Kind::Other, Kind::Pubkey));
    }

    #[test]
    fn a_label_has_one_line_and_nothing_unseen() {
        assert_eq!(clean_label("Rent, May"), (Some(String::from("Rent, May")), vec![]));
        assert_eq!(clean_label("a\r\nb\tc\u{2028}d\u{85}e"), (Some(String::from("a b c d e")), vec!["breaks"]));
        assert_eq!(clean_label("pay\u{202e}lla\0"), (Some(String::from("paylla")), vec!["unseen"]));
        assert_eq!(clean_label(" \n \u{200b}"), (None, vec![]));
        assert_eq!(clean_label(" \u{200d}\u{ad}"), (None, vec![]));
        assert_eq!(clean_label(&"é".repeat(255)).1.len(), 0);
        assert_eq!(clean_label(&"é".repeat(256)).1, vec!["long"]);
    }
}
