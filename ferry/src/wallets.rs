//! What each wallet does with a file of labels, as its own source code shows it. Most of them skip what they have
//! no place for without a word, and some refuse a whole file for one line of it. So a file is made for the wallet
//! that it goes to, with only what that wallet can use, and the rest is told to the person.

use crate::record::Kind;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    /// BIP 329: an object on each line.
    Lines,
    /// Electrum's own: one object with an ID or address for each label.
    Electrum,
    Table,
}

/// Whether a wallet freezes the coins that a file says are frozen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Freeze {
    /// It has no way to freeze a coin at all.
    Never,
    /// A person can freeze a coin there, and a file can't.
    ByHand,
    /// Only if the entry has a label too.
    WithLabel,
    Always,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wallet {
    /// The word for it on the command line and in the page.
    pub key: &'static str,
    pub name: &'static str,
    /// The version whose source was read.
    pub version: &'static str,
    pub format: Format,
    /// What it has a place for a label on.
    pub uses: &'static [Kind],
    pub freeze: Freeze,
    /// Whether it compares the note of which wallet a label came from with itself, and skips the label if they
    /// differ. The others don't look at the note, so it isn't written for them.
    pub compares_origin: bool,
    /// Whether the details that go with a label in a file, such as dates and fees, have any use there.
    pub details: bool,
    /// The most characters that a label may have, if more would stop the import, or 0.
    pub longest: usize,
}

const ALL: &[Kind] = &[Kind::Tx, Kind::Addr, Kind::Pubkey, Kind::Input, Kind::Output, Kind::Xpub, Kind::Spscan, Kind::Other];

/// The targets that aren't one wallet.
pub const ANY: &str = "standard";
pub const TABLE: &str = "table";

pub const WALLETS: &[Wallet] = &[
    Wallet {
        key: "sparrow",
        name: "Sparrow",
        version: "2.5.8",
        format: Format::Lines,
        uses: &[Kind::Tx, Kind::Addr, Kind::Input, Kind::Output, Kind::Xpub, Kind::Spscan],
        freeze: Freeze::Always,
        compares_origin: true,
        details: true,
        longest: 0,
    },
    Wallet {
        key: "electrum",
        name: "Electrum",
        version: "4.9.0",
        format: Format::Electrum,
        // Electrum's own file has entries that nobody can name, and takes them back.
        uses: &[Kind::Tx, Kind::Addr, Kind::Output, Kind::Other],
        freeze: Freeze::ByHand,
        compares_origin: false,
        details: false,
        longest: 0,
    },
    Wallet {
        key: "bitbox",
        name: "the BitBoxApp",
        version: "4.53.2",
        format: Format::Lines,
        uses: &[Kind::Tx, Kind::Xpub],
        freeze: Freeze::Never,
        compares_origin: false,
        details: false,
        longest: 0,
    },
    Wallet {
        key: "keeper",
        name: "Bitcoin Keeper",
        version: "2.5.13",
        format: Format::Lines,
        uses: &[Kind::Tx, Kind::Addr, Kind::Output],
        freeze: Freeze::ByHand,
        compares_origin: true,
        details: false,
        longest: 0,
    },
    Wallet {
        key: "safe",
        name: "Bitcoin Safe",
        version: "2.5.0a0",
        format: Format::Lines,
        uses: &[Kind::Tx, Kind::Addr],
        freeze: Freeze::Never,
        compares_origin: false,
        details: false,
        longest: 0,
    },
    Wallet {
        key: "bluewallet",
        name: "BlueWallet",
        version: "8.0.6",
        format: Format::Lines,
        uses: &[Kind::Tx],
        freeze: Freeze::ByHand,
        compares_origin: true,
        details: false,
        longest: 0,
    },
    Wallet {
        key: "cove",
        name: "Cove",
        version: "1.4.0",
        format: Format::Lines,
        uses: &[Kind::Tx, Kind::Addr, Kind::Input, Kind::Output],
        freeze: Freeze::Always,
        compares_origin: false,
        details: false,
        longest: 0,
    },
    Wallet {
        key: "nunchuk",
        name: "Nunchuk",
        version: "2.9.8",
        format: Format::Lines,
        uses: &[Kind::Tx, Kind::Output],
        // It stops at an entry that has no label.
        freeze: Freeze::WithLabel,
        compares_origin: false,
        details: false,
        longest: 0,
    },
    Wallet {
        key: "specter",
        name: "Specter Desktop",
        version: "2.5.0",
        // It reads both formats. From Electrum's it also takes the labels of transactions.
        format: Format::Electrum,
        uses: &[Kind::Tx, Kind::Addr],
        freeze: Freeze::ByHand,
        compares_origin: false,
        details: false,
        longest: 0,
    },
    Wallet {
        key: "trezor",
        name: "Trezor Suite",
        version: "27.1.0",
        format: Format::Lines,
        uses: &[Kind::Addr, Kind::Output],
        freeze: Freeze::Never,
        compares_origin: false,
        details: false,
        longest: 1000,
    },
    Wallet {
        key: ANY,
        name: "your wallet",
        version: "",
        format: Format::Lines,
        uses: ALL,
        freeze: Freeze::Always,
        compares_origin: true,
        details: true,
        longest: 0,
    },
    Wallet {
        key: TABLE,
        name: "a spreadsheet",
        version: "",
        format: Format::Table,
        uses: ALL,
        freeze: Freeze::Always,
        compares_origin: false,
        details: true,
        longest: 0,
    },
];

pub fn find(key: &str) -> Option<&'static Wallet> {
    WALLETS.iter().find(|wallet| wallet.key == key)
}

impl Wallet {
    /// Whether a file can freeze a coin there.
    pub fn follows_freeze(&self) -> bool {
        self.freeze == Freeze::WithLabel || self.freeze == Freeze::Always
    }

    /// Whether it is one wallet, whose rules are known, and not a format.
    pub fn is_named(&self) -> bool {
        self.key != ANY && self.key != TABLE
    }

    /// The name for the file, with the ending that the wallet looks for.
    pub fn file_name(&self) -> &'static str {
        match self.format {
            Format::Lines => "labels.jsonl",
            Format::Electrum => "labels.json",
            Format::Table => "labels.csv",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wallet_has_a_word_of_its_own() {
        for (at, wallet) in WALLETS.iter().enumerate() {
            assert_eq!(WALLETS.iter().position(|other| other.key == wallet.key), Some(at));
            assert_eq!(find(wallet.key), Some(wallet));
            assert_eq!(wallet.is_named(), !wallet.version.is_empty());
            assert!(!wallet.uses.is_empty());
        }
        assert_eq!(find("wasabi"), None);
    }
}
