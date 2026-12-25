//! Turns the bytes of a file into text, whatever a spreadsheet or a terminal saved it as.

/// A file's text, and a word on how it was read when that wasn't as plain UTF-8.
pub struct Decoded {
    pub text: String,
    /// The code of a note, or nothing.
    pub note: &'static str,
}

/// What the bytes 0x80 to 0x9f stand for in Windows-1252. The five that it leaves out keep their own number.
const WINDOWS: [u32; 32] = [
    0x20ac, 0x81, 0x201a, 0x0192, 0x201e, 0x2026, 0x2020, 0x2021, 0x02c6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8d, 0x017d, 0x8f, 0x90, 0x2018,
    0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x02dc, 0x2122, 0x0161, 0x203a, 0x0153, 0x9d, 0x017e, 0x0178,
];

fn character(code: u32) -> char {
    match char::from_u32(code) {
        Some(c) => c,
        None => '\u{fffd}',
    }
}

/// UTF-16, which some spreadsheets and Windows terminals write, with the low byte first or last.
fn wide(bytes: &[u8], low_first: bool) -> String {
    let mut units: Vec<u32> = Vec::new();
    let mut i = 0;
    while i + 1 < bytes.len() {
        let (low, high) = if low_first { (bytes[i], bytes[i + 1]) } else { (bytes[i + 1], bytes[i]) };
        units.push((high as u32) * 256 + low as u32);
        i += 2;
    }
    let mut out = String::new();
    let mut i = 0;
    while i < units.len() {
        let unit = units[i];
        if unit >= 0xd800 && unit < 0xdc00 && i + 1 < units.len() && units[i + 1] >= 0xdc00 && units[i + 1] < 0xe000 {
            out.push(character(0x10000 + (unit - 0xd800) * 1024 + (units[i + 1] - 0xdc00)));
            i += 2;
        } else {
            out.push(character(unit));
            i += 1;
        }
    }
    out
}

/// Reads bytes as UTF-8, or as UTF-16 if they start with its mark. A byte that UTF-8 doesn't have is read as
/// Windows-1252, in which every byte is some character: that is what an older program would have written.
pub fn decode(bytes: &[u8]) -> Decoded {
    if bytes.len() >= 2 && bytes[0] == 0xff && bytes[1] == 0xfe {
        return Decoded { text: wide(&bytes[2..], true), note: "" };
    }
    if bytes.len() >= 2 && bytes[0] == 0xfe && bytes[1] == 0xff {
        return Decoded { text: wide(&bytes[2..], false), note: "" };
    }
    let start = if bytes.len() >= 3 && bytes[0] == 0xef && bytes[1] == 0xbb && bytes[2] == 0xbf { 3 } else { 0 };
    let mut rest = &bytes[start..];
    let mut text = String::new();
    let mut note = "";
    loop {
        let good = match std::str::from_utf8(rest) {
            Ok(good) => {
                text.push_str(good);
                return Decoded { text, note };
            }
            Err(why) => why.valid_up_to(),
        };
        if let Ok(part) = std::str::from_utf8(&rest[..good]) {
            text.push_str(part);
        }
        let byte = rest[good] as u32;
        text.push(character(if byte >= 0x80 && byte < 0xa0 { WINDOWS[(byte - 0x80) as usize] } else { byte }));
        note = "windows";
        rest = &rest[good + 1..];
    }
}

/// The lines of a text without their breaks, which may be `\n`, `\r\n` or, from an old Mac, `\r`. A break at the
/// very end doesn't make one more line.
pub fn lines(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out: Vec<&str> = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' || bytes[i] == b'\r' {
            out.push(&text[start..i]);
            if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    if start < bytes.len() {
        out.push(&text[start..]);
    }
    out
}

/// A text from a file as it can stand on one line of a report or of a page, where nothing in it can pass for a
/// line of ours: without breaks, and without marks that turn text round.
pub fn shown(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_whitespace() {
            out.push(' ');
        } else if !is_unseen(c) {
            out.push(c);
        }
    }
    out
}

/// Whether a character shows nothing and has no business in a label: a control character, or a mark that turns
/// text round or joins nothing, which can make a label look like something else.
pub fn is_unseen(c: char) -> bool {
    let code = c as u32;
    code < 0x20
        || (code >= 0x7f && code < 0xa0)
        || (code >= 0x202a && code <= 0x202e)
        || (code >= 0x2066 && code <= 0x2069)
        || code == 0x200b
        || code == 0x2060
        || code == 0xfeff
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_usual_encoding() {
        assert_eq!(decode("Café ☕".as_bytes()).text, "Café ☕");
        assert_eq!(decode(b"\xef\xbb\xbfplain").text, "plain");
        assert_eq!(decode(b"\xff\xfeA\x00\xe9\x00\x3d\xd8\x00\xde").text, "Aé😀");
        assert_eq!(decode(b"\xfe\xff\x00A\x00\xe9").text, "Aé");
        let old = decode(b"Caf\xe9 \x80 5 \x93ok\x94");
        assert_eq!((old.text.as_str(), old.note), ("Café € 5 “ok”", "windows"));
        // One bad byte in a file that is UTF-8 changes nothing but itself.
        let mixed = decode(b"Caf\xe9 \xe2\x82\xac \xc3\xbc\xff");
        assert_eq!((mixed.text.as_str(), mixed.note), ("Café € üÿ", "windows"));
        assert_eq!(decode(b"").text, "");
        // Half of a pair, and an odd byte at the end, are marked and lose nothing else.
        assert_eq!(decode(b"\xff\xfe\x3d\xd8A\x00\x00").text, "\u{fffd}A");
    }

    #[test]
    fn splits_lines_whatever_ends_them() {
        assert_eq!(lines("a\nb\r\nc\rd"), vec!["a", "b", "c", "d"]);
        assert_eq!(lines("a\n\nb\n"), vec!["a", "", "b"]);
        assert_eq!(lines("é\r\n☕"), vec!["é", "☕"]);
        assert!(lines("").is_empty());
        assert_eq!(shown("a\u{202e}b\n\nTHE COUNT\u{2028}\0"), "ab  THE COUNT ");
        assert!(is_unseen('\u{202e}') && is_unseen('\0') && !is_unseen(' ') && !is_unseen('é') && !is_unseen('\u{200d}'));
    }
}
