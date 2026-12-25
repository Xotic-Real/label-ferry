//! What a label can be attached to, checked by its own rules: addresses, transaction IDs, inputs and outputs,
//! public keys. Each check follows the format's specification, and works out its checksum again.

use crate::sha256;

const BASE58: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
const BECH32: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

fn base58_value(character: u8) -> Option<u32> {
    let mut i = 0;
    while i < 58 {
        if BASE58[i] == character {
            return Some(i as u32);
        }
        i += 1;
    }
    None
}

/// Bitcoin's base58: one big number in base 58, where each leading `1` stands for a zero byte.
fn base58_decode(text: &str) -> Option<Vec<u8>> {
    let characters = text.as_bytes();
    // Nothing in Bitcoin that is written this way has more than 112 characters, and the time it takes grows with
    // the square of the length.
    if characters.is_empty() || characters.len() > 120 {
        return None;
    }
    // The number's bytes, least significant first.
    let mut number: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < characters.len() {
        let mut carry = match base58_value(characters[i]) {
            Some(value) => value,
            None => return None,
        };
        let mut j = 0;
        while j < number.len() {
            carry += (number[j] as u32) * 58;
            number[j] = (carry & 0xff) as u8;
            carry >>= 8;
            j += 1;
        }
        while carry > 0 {
            number.push((carry & 0xff) as u8);
            carry >>= 8;
        }
        i += 1;
    }
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < characters.len() && characters[i] == b'1' {
        out.push(0);
        i += 1;
    }
    let mut j = number.len();
    while j > 0 {
        j -= 1;
        out.push(number[j]);
    }
    Some(out)
}

/// Decodes base58 with its four-byte checksum, and gives the version byte and what follows it.
pub fn base58check_decode(text: &str) -> Option<Vec<u8>> {
    let bytes = match base58_decode(text) {
        Some(bytes) => bytes,
        None => return None,
    };
    if bytes.len() < 5 {
        return None;
    }
    let split = bytes.len() - 4;
    let once = sha256::digest(&bytes[..split]);
    let twice = sha256::digest(&once);
    let mut i = 0;
    while i < 4 {
        if twice[i] != bytes[split + i] {
            return None;
        }
        i += 1;
    }
    let mut payload: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < split {
        payload.push(bytes[i]);
        i += 1;
    }
    Some(payload)
}

/// Which checksum a Bech32 string has.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Variant {
    Bech32,
    Bech32m,
}

fn bech32_polymod(values: &[u8]) -> u32 {
    let generators: [u32; 5] = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];
    let mut check: u32 = 1;
    let mut i = 0;
    while i < values.len() {
        let top = check >> 25;
        check = ((check & 0x01ff_ffff) << 5) ^ (values[i] as u32);
        let mut bit = 0;
        while bit < 5 {
            if (top >> bit) & 1 == 1 {
                check ^= generators[bit];
            }
            bit += 1;
        }
        i += 1;
    }
    check
}

/// Decodes a Bech32 or Bech32m string into its prefix, its 5-bit values without the checksum, and the kind of checksum.
/// `limit` is the longest string allowed, which is 90 for an address.
fn bech32_decode(text: &str, limit: usize) -> Option<(String, Vec<u8>, Variant)> {
    let characters = text.as_bytes();
    if characters.len() < 8 || characters.len() > limit {
        return None;
    }
    let mut has_lower = false;
    let mut has_upper = false;
    let mut separator = characters.len();
    let mut i = 0;
    while i < characters.len() {
        let c = characters[i];
        if c < 33 || c > 126 {
            return None;
        }
        if c >= b'a' && c <= b'z' {
            has_lower = true;
        }
        if c >= b'A' && c <= b'Z' {
            has_upper = true;
        }
        if c == b'1' {
            separator = i;
        }
        i += 1;
    }
    if has_lower && has_upper {
        return None;
    }
    if separator == characters.len() || separator == 0 || separator + 7 > characters.len() {
        return None;
    }
    let mut prefix = String::new();
    let mut values: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < separator {
        values.push(characters[i].to_ascii_lowercase() >> 5);
        prefix.push(characters[i].to_ascii_lowercase() as char);
        i += 1;
    }
    values.push(0);
    let mut i = 0;
    while i < separator {
        values.push(characters[i].to_ascii_lowercase() & 31);
        i += 1;
    }
    let mut data: Vec<u8> = Vec::new();
    let mut i = separator + 1;
    while i < characters.len() {
        let c = characters[i].to_ascii_lowercase();
        let mut value = 32;
        let mut j = 0;
        while j < 32 {
            if BECH32[j] == c {
                value = j;
            }
            j += 1;
        }
        if value == 32 {
            return None;
        }
        data.push(value as u8);
        values.push(value as u8);
        i += 1;
    }
    let variant = match bech32_polymod(&values) {
        1 => Variant::Bech32,
        0x2bc8_30a3 => Variant::Bech32m,
        _ => return None,
    };
    data.truncate(data.len() - 6);
    Some((prefix, data, variant))
}

/// Regroups 5-bit values into bytes, as a witness program is. Any bits left over must be zero, and fewer than five.
fn bytes_of_fives(fives: &[u8]) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    let mut held: u32 = 0;
    let mut bits: u32 = 0;
    let mut i = 0;
    while i < fives.len() {
        held = ((held << 5) | (fives[i] as u32)) & 0x0fff;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((held >> bits) & 0xff) as u8);
        }
        i += 1;
    }
    if bits >= 5 || ((held << (8 - bits)) & 0xff) != 0 {
        return None;
    }
    Some(out)
}

/// The witness version and program of a native SegWit address with the given prefix, by BIP-173 and BIP-350.
fn segwit_decode(prefix: &str, text: &str) -> Option<(u8, Vec<u8>)> {
    let (found, data, variant) = match bech32_decode(text, 90) {
        Some(parts) => parts,
        None => return None,
    };
    if found != prefix || data.is_empty() {
        return None;
    }
    let version = data[0];
    if version > 16 {
        return None;
    }
    let program = match bytes_of_fives(&data[1..]) {
        Some(program) => program,
        None => return None,
    };
    if program.len() < 2 || program.len() > 40 {
        return None;
    }
    if version == 0 {
        if variant != Variant::Bech32 || (program.len() != 20 && program.len() != 32) {
            return None;
        }
    } else if variant != Variant::Bech32m {
        return None;
    }
    Some((version, program))
}

/// What a text is as an address.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    /// An address where bitcoin can be received.
    Main,
    /// An address on a test network, where coins have no value.
    Test,
    /// It is written like an address, and its checksum or its capitals are wrong.
    Slip,
    /// Something else, or an address of another coin.
    Unknown,
}

fn starts_with(text: &str, start: &str) -> bool {
    text.len() >= start.len() && text.as_bytes()[..start.len()].eq_ignore_ascii_case(start.as_bytes())
}

/// Checks an address: the two kinds in base58, native SegWit by BIP 173 and BIP 350, and silent payment
/// addresses by BIP 352.
pub fn address(text: &str) -> Place {
    for (start, prefix, place) in [("bc1", "bc", Place::Main), ("bcrt1", "bcrt", Place::Test), ("tb1", "tb", Place::Test)] {
        if starts_with(text, start) {
            return if segwit_decode(prefix, text).is_some() { place } else { Place::Slip };
        }
    }
    for (start, prefix, place) in [("sp1", "sp", Place::Main), ("tsp1", "tsp", Place::Test)] {
        if starts_with(text, start) && text.len() > 60 {
            return match bech32_decode(text, 1023) {
                Some((found, _, Variant::Bech32m)) if found == prefix => place,
                _ => Place::Slip,
            };
        }
    }
    let size = text.len();
    if size < 25 || size > 36 {
        return Place::Unknown;
    }
    let first = text.as_bytes()[0];
    match base58check_decode(text) {
        Some(payload) if payload.len() == 21 => match payload[0] {
            0x00 | 0x05 => Place::Main,
            0x6f | 0xc4 => Place::Test,
            _ => Place::Unknown,
        },
        Some(_) => Place::Unknown,
        None => {
            let looks = first == b'1' || first == b'3' || first == b'm' || first == b'n' || first == b'2';
            if looks && text.bytes().all(|b| b.is_ascii_alphanumeric()) { Place::Slip } else { Place::Unknown }
        }
    }
}

/// Whether an address is one for silent payments, which are newer than what some wallets know.
pub fn is_silent(text: &str) -> bool {
    starts_with(text, "sp1") || starts_with(text, "tsp1")
}

/// Whether capitals make no difference to an address, so that it can be written in small letters.
pub fn is_caseless(text: &str) -> bool {
    starts_with(text, "bc1") || starts_with(text, "tb1") || starts_with(text, "bcrt1") || starts_with(text, "sp1") || starts_with(text, "tsp1")
}

pub fn is_hex(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A transaction ID: 32 bytes in hexadecimal.
pub fn is_txid(text: &str) -> bool {
    text.len() == 64 && is_hex(text)
}

/// An input or an output: a transaction ID, a colon and a number that has no needless zero before it.
pub fn is_outpoint(text: &str) -> bool {
    match text.split_once(':') {
        Some((txid, index)) => {
            let plain = !index.is_empty() && index.len() <= 10 && index.bytes().all(|b| b.is_ascii_digit()) && (index == "0" || !index.starts_with('0'));
            is_txid(txid) && plain && index.parse::<u64>().unwrap_or(u64::MAX) <= 0xffff_ffff
        }
        None => false,
    }
}

/// A public key in hexadecimal: 32 bytes for Taproot, 33 with 02 or 03 before it, or 65 with 04.
pub fn is_pubkey(text: &str) -> bool {
    is_hex(text)
        && (text.len() == 64 || (text.len() == 66 && (text.starts_with("02") || text.starts_with("03"))) || (text.len() == 130 && text.starts_with("04")))
}

/// An extended public key: `xpub`, or one of the other first letters that say which addresses it is for.
pub fn is_xpub(text: &str) -> bool {
    if text.len() < 100 || text.len() > 120 || &text.as_bytes()[1..4] != b"pub" {
        return false;
    }
    match base58check_decode(text) {
        Some(payload) => payload.len() == 78 && (payload[45] == 2 || payload[45] == 3),
        None => false,
    }
}

/// A silent payments scan key by BIP 392. It has a private key in it, which shows every payment to the wallet.
pub fn is_spscan(text: &str) -> bool {
    match bech32_decode(text, 1023) {
        Some((prefix, _, Variant::Bech32m)) => prefix == "spscan" || prefix == "tspscan",
        _ => false,
    }
}

/// Whether a run of letters and digits is a private key of some kind, and which.
pub fn private_key(part: &str) -> Option<&'static str> {
    let bytes = part.as_bytes();
    let size = bytes.len();
    // Extended private keys. One that has lost its end is still most of a secret.
    if size > 80 && &bytes[1..4] == b"prv" {
        return Some("an extended private key");
    }
    if starts_with(part, "spspend1") || starts_with(part, "tspspend1") {
        return Some("a silent payments spend key");
    }
    if starts_with(part, "nsec1") && size > 50 {
        return Some("a Nostr private key");
    }
    if size == 58 && bytes[0] == b'6' && bytes[1] == b'P' && base58check_decode(part).is_some() {
        return Some("a private key locked with a password");
    }
    if (size == 51 || size == 52) && b"59KLc".contains(&bytes[0]) {
        if let Some(payload) = base58check_decode(part) {
            if (payload[0] == 0x80 || payload[0] == 0xef) && (payload.len() == 33 || payload.len() == 34) {
                return Some("a private key");
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_addresses_from_the_specifications() {
        // From BIP 173, BIP 350, BIP 329 and Bitcoin's own documentation.
        for good in [
            "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2",
            "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy",
            "BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4",
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
            "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0",
            "bc1q34aq5drpuwy3wgl9lhup9892qp6svr8ldzyy7c",
        ] {
            assert_eq!(address(good), Place::Main, "{good}");
        }
        for test in ["tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx", "mipcBbFg9gMiCh81Kj8tqqdgoZub1ZJRfn", "2MzQwSSnBHWHqSAqtTVQ6v47XtaisrJa1Vc"] {
            assert_eq!(address(test), Place::Test, "{test}");
        }
        for slip in [
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5",
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3T4",
            "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN3",
            // Taproot with the older checksum, from BIP 350's list of addresses to refuse.
            "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqh2y7hd",
        ] {
            assert_eq!(address(slip), Place::Slip, "{slip}");
        }
        // Litecoin's, whose checksum is right, and things that aren't addresses.
        for other in ["LM2WMpR1Rp6j3Sa59cMXMs1SPzj9eXpGc1", "", "Rent for May 2027 to the landlord", "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed"] {
            assert_eq!(address(other), Place::Unknown, "{other}");
        }
    }

    #[test]
    fn knows_the_other_references_of_the_standard() {
        let txid = "f91d0a8a78462bc59398f2c5d7a84fcff491c26ba54c4833478b202796c8aafd";
        assert!(is_txid(txid) && !is_txid(&txid[1..]) && !is_txid(&txid.replace('f', "g")));
        assert!(is_outpoint(&format!("{txid}:0")) && is_outpoint(&format!("{txid}:4294967295")));
        for bad in ["", ":", ":01", ":-1", ":4294967296", ":1:2", ":x"] {
            assert!(!is_outpoint(&format!("{txid}{bad}")), "{bad}");
        }
        assert!(is_pubkey("0283409659355b6d1cc3c32decd5d561abaac86c37a353b52895a5e6c196d6f448"));
        assert!(!is_pubkey("0583409659355b6d1cc3c32decd5d561abaac86c37a353b52895a5e6c196d6f448"));
        let xpub = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
        assert!(is_xpub(xpub) && !is_xpub(&xpub.replace("cet8", "cet9")) && !is_xpub(&xpub[..100]));
        let scan = "spscan1q5zs2pg9q5zs2pg9q5zs2pg9q5zs2pg9q5zs2pg9q5zs2pg9q5zsq9q6qjevn2kmdrnpuxt0v6h2kr2a2epkr0g6nk55ftf0xcxtddazgkrth3e";
        assert!(is_spscan(scan) && !is_spscan(&scan.replace("th3e", "th3f")));
    }

    #[test]
    fn knows_private_keys_from_the_specifications() {
        // Published examples, from BIP 32, BIP 38, BIP 380 and the Bitcoin wiki. Nobody's money rests on them.
        let xprv = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
        assert_eq!(private_key(xprv), Some("an extended private key"));
        assert_eq!(private_key(&xprv[..90]), Some("an extended private key"));
        assert_eq!(private_key("5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ"), Some("a private key"));
        assert_eq!(private_key("L4rK1yDtCWekvXuE6oXD9jCYfFNV2cWRpVuPLBcCU2z8TrisoyY1"), Some("a private key"));
        assert_eq!(private_key("6PRVWUbkzzsbcVac2qwfssoUJAN1Xhrg6bNk8J7Nzm5H7kxEbn2Nh2ZoGg"), Some("a private key locked with a password"));
        for harmless in ["bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4", "f91d0a8a78462bc59398f2c5d7a84fcff491c26ba54c4833478b202796c8aafd", "Kitchen", ""] {
            assert_eq!(private_key(harmless), None, "{harmless}");
        }
    }
}
