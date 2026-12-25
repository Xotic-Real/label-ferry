//! A look for private keys and recovery words, which have no place in a label file. A file that has one is
//! refused as a whole, and nothing of it is shown. The look can miss some, and the page says so.

use crate::address;
use crate::json;
use crate::sha256;

/// The words that recovery phrases are made of, from BIP 39, one on a line and in order.
const WORDS: &str = include_str!("words.txt");

/// The words of the shares that a Shamir backup is made of, from SLIP 39. A share has 20 or 33 of them.
const SHAMIR: &str = include_str!("shamir.txt");

/// The words, ready to be looked up.
pub struct Words {
    list: Vec<&'static str>,
    shamir: Vec<&'static str>,
}

fn list_of(text: &'static str) -> Vec<&'static str> {
    let mut list: Vec<&'static str> = Vec::new();
    for word in text.split('\n') {
        if !word.is_empty() {
            list.push(word);
        }
    }
    list
}

/// What was found, in words that can be shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    /// `recovery words`, or what kind of key it is.
    pub what: &'static str,
    /// The line of the file that it starts on.
    pub line: usize,
    /// How many recovery words there are in a row, or 0 for a key.
    pub words: usize,
    /// Whether it is a secret for certain. An ordinary list of twelve things can have only words from the list too.
    pub sure: bool,
}

impl Found {
    /// What to say of the file, after its name, and what to do about it.
    pub fn words_for(&self) -> (String, String) {
        let kept = format!("on line {}, so nothing was kept of it.", self.line);
        let move_on = "If this file has been anywhere but on your own computer, such as in an email or a cloud folder, move your coins to a new wallet.";
        if self.words == 0 {
            return (format!("has what looks like {} in it, {kept}", self.what), format!("Keep that to yourself: whoever has it may be able to take what it belongs to. {move_on} Then take it out of the file."));
        }
        if self.sure {
            return (format!("has what looks like recovery words in it, {kept}"), format!("Whoever has those can take your bitcoin. {move_on} Then take the words out of the file."));
        }
        (
            format!("has {} words in a row that are all on the list that recovery words come from, {kept}", self.words),
            format!("If they are recovery words, whoever has them can take your bitcoin. {move_on} If they are ordinary words, put one between them that isn't on that list, such as “and”, and open the file again."),
        )
    }
}

/// How many words a phrase of BIP 39 can have.
const SIZES: [usize; 5] = [12, 15, 18, 21, 24];

/// How many other words from the list can stand before and after a phrase, such as `my wallet words`, for it to count as
/// one. In a long run some twelve words are a phrase by chance.
const STRAY: usize = 3;

/// Longer runs than this are looked at in parts.
const LONGEST_RUN: usize = 48;

/// Whether words with these numbers are a phrase by the rule of BIP 39. Its last bits are the start of a hash of the
/// others, which one in sixteen chance lists of twelve words fulfils, and one in 256 of those with 24.
fn is_phrase(numbers: &[usize]) -> bool {
    let bits = numbers.len() * 11;
    let check = bits / 33;
    let bit = |at: usize| (numbers[at / 11] >> (10 - at % 11)) & 1;
    let mut bytes: Vec<u8> = Vec::new();
    let mut at = 0;
    while at < bits - check {
        if at % 8 == 0 {
            bytes.push(0);
        }
        let last = bytes.len() - 1;
        bytes[last] = bytes[last] << 1 | bit(at) as u8;
        at += 1;
    }
    let hash = sha256::digest(&bytes);
    (0..check).all(|n| bit(bits - check + n) == (hash[n / 8] as usize >> (7 - n % 8)) & 1)
}

/// Words from the list that follow one another.
struct Run {
    numbers: Vec<usize>,
    line: usize,
}

impl Run {
    fn push(&mut self, number: usize, line: usize) {
        if self.numbers.is_empty() {
            self.line = line;
        }
        self.numbers.push(number);
    }

    /// Whether the run is a phrase, or was until its last word.
    fn is_phrase(&self) -> bool {
        let all = self.numbers.len();
        SIZES.iter().any(|size| *size <= all && all - size <= STRAY && (0..=all - size).any(|start| is_phrase(&self.numbers[start..start + size])))
    }

    fn found(&self, sure: bool) -> Option<Found> {
        Some(Found { what: "recovery words", line: self.line, words: self.numbers.len(), sure })
    }
}

impl Words {
    pub fn new() -> Words {
        Words { list: list_of(WORDS), shamir: list_of(SHAMIR) }
    }

    /// What a file's text gives away. The breaks inside a JSON text are written as escapes, so that text is looked at
    /// a second time without them.
    pub fn secret_in(&self, text: &str) -> Option<Found> {
        match self.secret_in_plain(text) {
            None if text.contains('\\') => self.secret_in_plain(&json::unescaped(text)),
            found => found,
        }
    }

    /// Recovery words are 12 or more from the list with nothing between them but signs and numbers, also ones that
    /// stick to a word, as in `1legal 2winner`. An ordinary sentence soon has a word that isn't on the list, which
    /// has no "the", "and", "to" or "for".
    ///
    /// With something short between the words, such as `No. 1 legal, No. 2 winner`, they count only if they are a
    /// phrase by its checksum. Otherwise a list such as `bread and milk and rice` would be refused.
    fn secret_in_plain(&self, text: &str) -> Option<Found> {
        let mut row = Run { numbers: Vec::new(), line: 0 };
        let mut spaced = Run { numbers: Vec::new(), line: 0 };
        let mut shares = Run { numbers: Vec::new(), line: 0 };
        let mut line = 0;
        for part_of_text in text.split('\n') {
            line += 1;
            for part in part_of_text.split(|c: char| !c.is_alphanumeric()) {
                if part.len() > 50 {
                    if let Some(what) = address::private_key(part) {
                        return Some(Found { what, line, words: 0, sure: true });
                    }
                }
                let bare = part.trim_matches(|c: char| c.is_ascii_digit());
                if bare.is_empty() {
                    continue;
                }
                let word = if bare.len() >= 3 && bare.len() <= 8 { bare.to_ascii_lowercase() } else { String::new() };
                match self.shamir.binary_search(&word.as_str()) {
                    Ok(number) => {
                        shares.push(number, line);
                        if shares.numbers.len() >= 20 {
                            return shares.found(true);
                        }
                    }
                    Err(_) => shares.numbers.clear(),
                }
                match self.list.binary_search(&word.as_str()) {
                    Ok(number) => {
                        row.push(number, line);
                        spaced.push(number, line);
                        // With nothing between them, the run goes on to its end, so that the number of words is right.
                        if spaced.numbers.len() > row.numbers.len() && spaced.is_phrase() {
                            return spaced.found(true);
                        }
                        if row.numbers.len() >= LONGEST_RUN {
                            return row.found(false);
                        }
                    }
                    Err(_) => {
                        // `1st`, `22nd` and `1º` are numbers.
                        let is_number = bare.len() < part.len() && bare.chars().count() <= 2 && part.len() <= 5;
                        if !is_number {
                            if row.numbers.len() >= 12 {
                                return row.found(row.is_phrase());
                            }
                            row.numbers.clear();
                        }
                        if part.chars().count() > 5 || bare.chars().count() > 4 {
                            spaced.numbers.clear();
                        }
                    }
                }
            }
        }
        if row.numbers.len() >= 12 { row.found(row.is_phrase()) } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_published_recovery_words_and_keys() {
        let words = Words::new();
        assert_eq!((words.list.len(), words.shamir.len()), (2048, 1024));
        let has = |word: &str| words.list.binary_search(&word).is_ok();
        assert!(has("abandon") && has("zoo") && !has("the") && !has("and") && !has("for"));
        for list in [&words.list, &words.shamir] {
            assert!(list.windows(2).all(|pair| pair[0] < pair[1]), "the list has to be in order");
        }
        // Test vectors of BIP 39, in the ways that people write such words down.
        let phrase = "legal winner thank year wave sausage worth useful legal winner thank yellow";
        for text in [
            String::from(phrase),
            phrase.to_ascii_uppercase(),
            phrase.replace(' ', ", "),
            phrase.replace(' ', "\n"),
            // As a JSON text has breaks, tabs and other spaces.
            phrase.replace(' ', "\\n"),
            phrase.replace(' ', "\\r\\n"),
            phrase.replace(' ', "\\t"),
            phrase.replace(' ', "\\u00a0"),
            format!("Dave: {phrase} (24.3.)"),
        ] {
            assert_eq!(words.secret_in(&text), Some(Found { what: "recovery words", line: 1, words: 12, sure: true }), "{text}");
        }
        // With a number or a short word at each of them.
        for (before, after) in [("N. ", ""), ("N.", ""), ("#N ", ""), ("N", ""), ("", "N"), ("Word N: ", ""), ("wordN: ", ""), ("Nst ", ""), ("No.N ", ""), ("Nº ", ""), ("aN) ", ","), ("(N) ", ";"), ("", " and")] {
            let mut text = String::from("\n");
            let mut number = 0;
            for word in phrase.split(' ') {
                number += 1;
                text.push_str(&format!("{}{word}{} ", before.replace('N', &number.to_string()), after.replace('N', &number.to_string())));
            }
            let found = words.secret_in(&text);
            // "Word" is on the list too, so then nobody can tell for certain.
            assert!(matches!(found, Some(Found { line: 2, sure, .. }) if sure || before.starts_with(['W', 'w'])), "{text}: {found:?}");
        }
        // One of 24 words, and one with words before it.
        let long = "void come effort suffer camp survey warrior heavy shoot primary clutch crush open amazing screen patrol group space point ten exist slush involve unfold";
        assert_eq!(words.secret_in(long).map(|found| (found.words, found.sure)), Some((24, true)));
        assert_eq!(words.secret_in(&format!("market list {phrase}")).map(|found| (found.words, found.sure)), Some((14, true)));
        let key = |line: usize| Some(Found { what: "a private key", line, words: 0, sure: true });
        assert_eq!(words.secret_in("sweep of 5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ, paper wallet"), key(1));
        assert_eq!(words.secret_in("one\ntwo\nkey\\n5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ"), key(3));
        // The first test vector of SLIP 39.
        let share = "duckling enlarge academic academic agency result length solution fridge kidney coal piece deal husband erode duke ajar critical decision keyboard";
        assert_eq!(words.secret_in(share).map(|found| (found.words, found.sure)), Some((20, true)));
        assert_eq!(words.secret_in(&share.replace("keyboard", "")), None);
    }

    #[test]
    fn knows_a_phrase_by_its_checksum() {
        let words = Words::new();
        let numbers = |text: &str| -> Vec<usize> { text.split(' ').map(|word| words.list.binary_search(&word).unwrap()).collect() };
        // Test vectors of BIP 39 with 12, 18 and 24 words.
        for phrase in [
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
            "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong",
            "gravity machine north sort system female filter attitude volume fold club stay feature office ecology stable narrow fog",
            "hamster diagram private dutch cause delay private meat slide toddler razor book happy fancy gospel tennis maple dilemma loan word shrug inflict delay length",
        ] {
            let numbers = numbers(phrase);
            assert!(is_phrase(&numbers), "{phrase}");
            let mut other = numbers.clone();
            other.swap(0, numbers.len() - 1);
            assert!(numbers[0] == numbers[numbers.len() - 1] || !is_phrase(&other), "{phrase}");
        }
    }

    #[test]
    fn an_ordinary_list_is_refused_in_other_words() {
        let words = Words::new();
        let found = words.secret_in("a,For the week: rice; bread; milk; cheese; butter; egg; sugar; salt; onion; garlic; tomato; potato").unwrap();
        assert_eq!((found.words, found.sure), (12, false));
        let (what, todo) = found.words_for();
        assert!(what.starts_with("has 12 words in a row that are all on the list") && todo.contains("If they are ordinary words, put one between them"));
        // With one that isn't on the list between them, it is left alone.
        assert_eq!(words.secret_in("rice, bread, milk, cheese, butter, eggs, sugar, salt, onion, garlic, tomato, potato, and apples"), None);
        let sure = Found { what: "recovery words", line: 7, words: 12, sure: true }.words_for();
        assert!(sure.0.ends_with("on line 7, so nothing was kept of it.") && sure.1.starts_with("Whoever has those can take your bitcoin."));
        // Thousands of them don't hold it up.
        assert!(words.secret_in(&"abandon ".repeat(300_000)).is_some() && words.secret_in(&"abandon of ".repeat(300_000)).is_none());
    }

    #[test]
    fn a_table_of_one_word_labels_is_no_phrase() {
        let words = Words::new();
        let all = ["rent", "food", "gift", "travel", "hotel", "family", "music", "ticket", "dinner", "summer", "holiday", "train", "coffee", "book"];
        for row in ["{date},{id},{label}", "{id};{label};0.5 BTC", "{label},bc1q34aq5drpuwy3wgl9lhup9892qp6svr8ldzyy7c", "{date} 0.5 BTC for {label}"] {
            let mut table = String::from("Date,Txid,Label\n");
            for n in 0..400 {
                let id = sha256::hex(&sha256::digest(&[n as u8, (n / 256) as u8]));
                table.push_str(&row.replace("{date}", &format!("2026-01-{}", n % 28 + 1)).replace("{id}", &id).replace("{label}", all[n * 7 % 14]));
                table.push('\n');
            }
            assert!(words.secret_in(&table).is_none_or(|found| row.contains("for") && !found.sure), "{row}: {:?}", words.secret_in(&table));
        }
    }

    #[test]
    fn leaves_ordinary_labels_alone() {
        let words = Words::new();
        for text in [
            "",
            "Rent for May, paid to Dave the landlord with the last of the coins from the old wallet",
            "from Kraken, 0.05 BTC, bought 12 March 2024 at 71,400 USD for the holiday fund",
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
            "change of f91d0a8a78462bc59398f2c5d7a84fcff491c26ba54c4833478b202796c8aafd:1",
            // Eleven words from the list.
            "legal winner thank year wave sausage worth useful legal winner thank",
        ] {
            assert_eq!(words.secret_in(text), None, "{text}");
        }
    }
}
