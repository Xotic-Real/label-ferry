//! JSON, read and written by hand. A number keeps the digits that it was written with, since a wallet's file may
//! have amounts and rates that a floating-point number would change.

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(String),
    Text(String),
    List(Vec<Value>),
    Object(Vec<(String, Value)>),
}

/// Why a text isn't JSON, and the byte that it was seen at.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub at: usize,
    pub why: &'static str,
}

/// How deep lists and objects may stand in one another. No wallet's file comes near it.
const DEEPEST: usize = 64;

struct Reader<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn space(&mut self) {
        while self.at < self.bytes.len() {
            let b = self.bytes[self.at];
            if b != b' ' && b != b'\t' && b != b'\n' && b != b'\r' {
                return;
            }
            self.at += 1;
        }
    }

    fn fail<T>(&self, why: &'static str) -> Result<T, Problem> {
        Err(Problem { at: self.at, why })
    }

    fn next(&self) -> u8 {
        if self.at < self.bytes.len() { self.bytes[self.at] } else { 0 }
    }

    fn word(&mut self, word: &str, value: Value) -> Result<Value, Problem> {
        if self.text[self.at..].starts_with(word) {
            self.at += word.len();
            return Ok(value);
        }
        self.fail("there is a word that needs quotation marks")
    }

    /// Goes over the digits that come next, and says how many there are.
    fn digits(&mut self) -> usize {
        let start = self.at;
        while self.next().is_ascii_digit() {
            self.at += 1;
        }
        self.at - start
    }

    /// A number, which is kept as it is written. So it has to be written as JSON has it, or a stricter program
    /// that gets it from us would refuse the whole file.
    fn number(&mut self) -> Result<Value, Problem> {
        let start = self.at;
        if self.next() == b'-' {
            self.at += 1;
        }
        let zero = self.next() == b'0';
        let whole = self.digits();
        if whole == 0 && self.at == start {
            return self.fail("there is a character that doesn't belong there");
        }
        let mut good = whole == 1 || (whole > 1 && !zero);
        if self.next() == b'.' {
            self.at += 1;
            good = self.digits() > 0 && good;
        }
        if self.next() == b'e' || self.next() == b'E' {
            self.at += 1;
            if self.next() == b'+' || self.next() == b'-' {
                self.at += 1;
            }
            good = self.digits() > 0 && good;
        }
        if !good {
            self.at = start;
            return self.fail("a number isn't written as it should be");
        }
        Ok(Value::Number(String::from(&self.text[start..self.at])))
    }

    /// The four digits of a `\u` escape.
    fn code(&mut self) -> Result<u32, Problem> {
        let mut code = 0;
        let mut i = 0;
        while i < 4 {
            let digit = match (self.next() as char).to_digit(16) {
                Some(digit) => digit,
                None => return self.fail("a \\u in a text should have four digits after it"),
            };
            code = code * 16 + digit;
            self.at += 1;
            i += 1;
        }
        Ok(code)
    }

    /// A text, from after its opening quotation mark to after its closing one.
    fn quoted(&mut self) -> Result<String, Problem> {
        let mut out = String::new();
        // What has been read and not yet copied starts here.
        let mut start = self.at;
        loop {
            if self.at >= self.bytes.len() {
                return self.fail("a text has no closing quotation mark");
            }
            let b = self.bytes[self.at];
            if b == b'"' {
                out.push_str(&self.text[start..self.at]);
                self.at += 1;
                return Ok(out);
            }
            if b != b'\\' {
                self.at += 1;
                continue;
            }
            out.push_str(&self.text[start..self.at]);
            self.at += 1;
            let escape = self.next();
            self.at += 1;
            match escape {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'b' => out.push('\u{8}'),
                b'f' => out.push('\u{c}'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'u' => {
                    let first = self.code()?;
                    let mut code = first;
                    if first >= 0xd800 && first < 0xdc00 && self.text[self.at..].starts_with("\\u") {
                        // Two escapes that stand for one character. If they don't belong together, the second
                        // one is read again by itself.
                        let back = self.at;
                        self.at += 2;
                        let second = self.code()?;
                        if second >= 0xdc00 && second < 0xe000 {
                            code = 0x10000 + (first - 0xd800) * 1024 + (second - 0xdc00);
                        } else {
                            self.at = back;
                        }
                    }
                    out.push(match char::from_u32(code) {
                        Some(c) => c,
                        None => '\u{fffd}',
                    });
                }
                _ => {
                    self.at -= 1;
                    return self.fail("a backslash in a text has a character after it that means nothing");
                }
            }
            start = self.at;
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, Problem> {
        self.space();
        if self.at >= self.bytes.len() {
            return self.fail("it ends too early");
        }
        if depth > DEEPEST {
            return self.fail("it has brackets inside brackets, too many to be a label file");
        }
        match self.bytes[self.at] {
            b'"' => {
                self.at += 1;
                Ok(Value::Text(self.quoted()?))
            }
            b'{' => self.object(depth),
            b'[' => self.list(depth),
            b't' => self.word("true", Value::Bool(true)),
            b'f' => self.word("false", Value::Bool(false)),
            b'n' => self.word("null", Value::Null),
            _ => self.number(),
        }
    }

    fn list(&mut self, depth: usize) -> Result<Value, Problem> {
        self.at += 1;
        let mut items: Vec<Value> = Vec::new();
        self.space();
        if self.next() == b']' {
            self.at += 1;
            return Ok(Value::List(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            self.space();
            match self.next() {
                b',' => self.at += 1,
                b']' => {
                    self.at += 1;
                    return Ok(Value::List(items));
                }
                _ => return self.fail(if self.at >= self.bytes.len() { "it ends too early" } else { "a comma or a closing bracket is missing" }),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, Problem> {
        self.at += 1;
        let mut members: Vec<(String, Value)> = Vec::new();
        self.space();
        if self.next() == b'}' {
            self.at += 1;
            return Ok(Value::Object(members));
        }
        loop {
            self.space();
            if self.next() != b'"' {
                return self.fail(if self.at >= self.bytes.len() { "it ends too early" } else { "a name should be in quotation marks" });
            }
            self.at += 1;
            let name = self.quoted()?;
            self.space();
            if self.next() != b':' {
                return self.fail("a colon is missing after a name");
            }
            self.at += 1;
            let value = self.value(depth + 1)?;
            members.push((name, value));
            self.space();
            match self.next() {
                b',' => self.at += 1,
                b'}' => {
                    self.at += 1;
                    return Ok(Value::Object(members));
                }
                _ => return self.fail(if self.at >= self.bytes.len() { "it ends too early" } else { "a comma or a closing bracket is missing" }),
            }
        }
    }
}

/// Reads a text that is one JSON value and nothing else.
pub fn parse(text: &str) -> Result<Value, Problem> {
    let mut reader = Reader { text, bytes: text.as_bytes(), at: 0 };
    let value = reader.value(0)?;
    reader.space();
    if reader.at < reader.bytes.len() {
        return reader.fail("there is more after its end");
    }
    Ok(value)
}

/// Reads a text that is several JSON values one after another, however they are laid out over its lines, or
/// gives nothing if it isn't that.
pub fn parse_many(text: &str) -> Option<Vec<Value>> {
    let mut reader = Reader { text, bytes: text.as_bytes(), at: 0 };
    let mut out: Vec<Value> = Vec::new();
    loop {
        reader.space();
        if reader.at >= reader.bytes.len() {
            return if out.is_empty() { None } else { Some(out) };
        }
        if reader.next() == b',' && !out.is_empty() {
            reader.at += 1;
            continue;
        }
        match reader.value(0) {
            Ok(value) => out.push(value),
            Err(_) => return None,
        }
    }
}

/// A text in which each escape is the character that it stands for, or a space. It is only for a look at what
/// the texts of a file say, and doesn't care where they start and end.
pub fn unescaped(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            i += 1;
            continue;
        }
        out.push_str(&text[start..i]);
        let mut code = 0;
        let mut digits = 0;
        if i + 1 < bytes.len() && bytes[i + 1] == b'u' {
            while digits < 4 && i + 2 + digits < bytes.len() {
                match (bytes[i + 2 + digits] as char).to_digit(16) {
                    Some(digit) => code = code * 16 + digit,
                    None => break,
                }
                digits += 1;
            }
            i += 2 + digits;
        } else {
            // The character after the backslash is a letter for a break, or a mark. A word can start after it.
            i += 1;
            if i < bytes.len() && bytes[i] < 0x80 {
                i += 1;
            }
        }
        out.push(match char::from_u32(code) {
            Some(c) if digits == 4 => c,
            _ => ' ',
        });
        start = i;
    }
    out.push_str(&text[start..]);
    out
}

/// Whether a character ends a line for some programs, though JSON lets it stand in a text as it is.
fn breaks_lines(code: u32) -> bool {
    (code >= 0x7f && code <= 0x9f) || code == 0x2028 || code == 0x2029
}

/// Adds a text in quotation marks. With `ascii`, every other character is an escape, as Python writes it.
pub fn quote(text: &str, ascii: bool, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        let code = c as u32;
        if c == '"' {
            out.push_str("\\\"");
        } else if c == '\\' {
            out.push_str("\\\\");
        } else if c == '\n' {
            out.push_str("\\n");
        } else if c == '\r' {
            out.push_str("\\r");
        } else if c == '\t' {
            out.push_str("\\t");
        } else if c == '\u{8}' {
            out.push_str("\\b");
        } else if c == '\u{c}' {
            out.push_str("\\f");
        } else if code < 0x20 || breaks_lines(code) || (ascii && code > 0x7e && code < 0x10000) {
            out.push_str(&format!("\\u{code:04x}"));
        } else if ascii && code >= 0x10000 {
            let rest = code - 0x10000;
            out.push_str(&format!("\\u{:04x}\\u{:04x}", 0xd800 + rest / 1024, 0xdc00 + rest % 1024));
        } else {
            out.push(c);
        }
    }
    out.push('"');
}

/// Adds a value on one line, with no spaces.
pub fn write(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(digits) => out.push_str(digits),
        Value::Text(text) => quote(text, false, out),
        Value::List(items) => {
            out.push('[');
            let mut i = 0;
            while i < items.len() {
                if i > 0 {
                    out.push(',');
                }
                write(&items[i], out);
                i += 1;
            }
            out.push(']');
        }
        Value::Object(members) => {
            out.push('{');
            let mut i = 0;
            while i < members.len() {
                if i > 0 {
                    out.push(',');
                }
                quote(&members[i].0, false, out);
                out.push(':');
                write(&members[i].1, out);
                i += 1;
            }
            out.push('}');
        }
    }
}

/// The member of an object that has a name. If the name stands twice, the last one counts, as in Python and
/// JavaScript.
pub fn member<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    let members = match value {
        Value::Object(members) => members,
        _ => return None,
    };
    let mut i = members.len();
    while i > 0 {
        i -= 1;
        if members[i].0 == name {
            return Some(&members[i].1);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn again(text: &str) -> String {
        let mut out = String::new();
        write(&parse(text).unwrap(), &mut out);
        out
    }

    #[test]
    fn reads_and_writes() {
        assert_eq!(again(" { \"a\" : [ 1 , -2.50 , 1e9 , true , false , null ] , \"b\" : { } } "), "{\"a\":[1,-2.50,1e9,true,false,null],\"b\":{}}");
        assert_eq!(parse("\"\\u00e9\\ud83d\\ude00\\n\\/\\\"\"").unwrap(), Value::Text(String::from("é😀\n/\"")));
        // Half of a pair is marked, and what follows it is kept.
        assert_eq!(parse("\"\\ud83dx\"").unwrap(), Value::Text(String::from("\u{fffd}x")));
        assert_eq!(parse("\"\\ud83d\\u0041\"").unwrap(), Value::Text(String::from("\u{fffd}A")));
        assert_eq!(again("\"tab\\tquote\\\"é\""), "\"tab\\tquote\\\"é\"");
        assert_eq!(member(&parse("{\"a\":1,\"a\":2}").unwrap(), "a"), Some(&Value::Number(String::from("2"))));
        assert_eq!(member(&Value::Null, "a"), None);
    }

    #[test]
    fn a_number_is_written_as_json_has_it() {
        for good in ["0", "-0", "5", "-12", "0.5", "105620.00", "1e5", "1E-5", "-1.50e+10"] {
            assert_eq!(parse(good), Ok(Value::Number(String::from(good))));
        }
        for bad in ["5.", ".5", "05", "-", "+1", "1e", "1e+", "1.e5", "--1", "0x1", "1..2", "NaN", "Infinity", "1_000", "٣"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn reads_values_that_stand_after_one_another() {
        let many = parse_many("{\n  \"a\": 1\n}\n{\"b\":2},\n[3]\n").unwrap();
        assert_eq!(many.len(), 3);
        assert_eq!(member(&many[1], "b"), Some(&Value::Number(String::from("2"))));
        assert!(parse_many("").is_none() && parse_many("{\"a\":1} x").is_none() && parse_many(",{}").is_none());
    }

    #[test]
    fn takes_escapes_out() {
        assert_eq!(unescaped("a\\nb\\u0063\\u00e9\\\"d\\\\e\\u12"), "a bcé d e ");
        assert_eq!(unescaped("é\\"), "é ");
        assert_eq!(unescaped("\\é"), " é");
    }

    #[test]
    fn writes_as_python_does() {
        let mut out = String::new();
        quote("Café 😀 \u{7f}\u{1}", true, &mut out);
        assert_eq!(out, "\"Caf\\u00e9 \\ud83d\\ude00 \\u007f\\u0001\"");
        // A file with one entry on each line has to have it for every program that counts lines.
        assert_eq!(again("\"é\u{85}\u{2028}\u{2029}\\u000b\""), "\"é\\u0085\\u2028\\u2029\\u000b\"");
    }

    #[test]
    fn says_what_is_wrong_and_where() {
        for (text, at, why) in [
            ("{\"a\":1", 6, "it ends too early"),
            ("{\"a\" 1}", 5, "a colon is missing after a name"),
            ("{\"a\":1 \"b\":2}", 7, "a comma or a closing bracket is missing"),
            ("{a:1}", 1, "a name should be in quotation marks"),
            ("{\"a\":\"b}", 8, "a text has no closing quotation mark"),
            ("{} {}", 3, "there is more after its end"),
            ("[1,]", 3, "there is a character that doesn't belong there"),
            ("\"\\x\"", 2, "a backslash in a text has a character after it that means nothing"),
            ("\"\\u12\"", 5, "a \\u in a text should have four digits after it"),
            ("nope", 0, "there is a word that needs quotation marks"),
            ("", 0, "it ends too early"),
        ] {
            assert_eq!(parse(text), Err(Problem { at, why }), "{text}");
        }
        let mut deep = String::new();
        for _ in 0..100 {
            deep.push('[');
        }
        assert!(parse(&deep).unwrap_err().why.contains("brackets inside brackets"));
    }
}
