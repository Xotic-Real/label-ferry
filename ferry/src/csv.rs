//! Tables of comma-separated values, as spreadsheets and wallets write them.

use std::collections::BTreeMap;

use crate::text;

/// A row of a table.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Which one it is, as a spreadsheet counts: a value with line breaks in it is in one row.
    pub number: usize,
    pub cells: Vec<String>,
    /// Which of the first 64 values stood in quotation marks, one bit for each.
    pub enclosed: u64,
    /// Whether a value starts or ends with a quotation mark that encloses nothing, and was read as a part of the text.
    pub odd: bool,
    /// Whether a value goes over several lines, and one of them could be a row of its own.
    pub hiding: bool,
    /// Where it starts and ends in the text.
    pub start: usize,
    pub end: usize,
}

/// A row without values yet.
pub fn row(number: usize, start: usize) -> Row {
    Row { number, cells: Vec::new(), enclosed: 0, odd: false, hiding: false, start, end: start }
}

/// Where a value that starts with a quotation mark ends, and where the next one can start: at a mark with nothing but
/// spaces between it and the next separator, line break or the end. If other text comes after the mark, or none closes
/// it, the marks were never meant to enclose the value.
///
/// A search that finds no end stops at the next mark that stands alone, and that is at the latest the next value that
/// starts with one. So all of them together go over the text about once.
fn closing(bytes: &[u8], start: usize, separator: u8) -> Option<(usize, usize)> {
    let mut at = start + 1;
    while at < bytes.len() {
        if bytes[at] != b'"' {
            at += 1;
        } else if at + 1 < bytes.len() && bytes[at + 1] == b'"' {
            at += 2;
        } else {
            let mut next = at + 1;
            while next < bytes.len() && bytes[next] == b' ' {
                next += 1;
            }
            let ends = next == bytes.len() || bytes[next] == separator || bytes[next] == b'\n' || bytes[next] == b'\r';
            return if ends { Some((at, next)) } else { None };
        }
    }
    None
}

/// Whether rows of a table stand in a value.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hidden {
    None,
    Perhaps,
    Surely,
}

/// Looks for rows of the table in a value that goes over several lines. They are in it if a mark is missing somewhere,
/// and another one further on closes the value. A person can write a list of addresses into a label too.
fn hidden_rows(value: &str, separator: char, width: usize, is_id: fn(&str) -> bool) -> Hidden {
    if !value.contains(|c: char| c == '\n' || c == '\r') {
        return Hidden::None;
    }
    let lines = text::lines(value);
    // An ID with other text beside it. In a sentence, a space comes after a comma, so before the ID or after it.
    let is_row = |line: &str, least: usize| {
        let parts: Vec<&str> = line.split(separator).map(|part| part.trim_matches('"')).collect();
        let is_bare = |at: usize| at >= parts.len() || !parts[at].starts_with(' ');
        parts.len() >= least && parts.iter().any(|part| !part.is_empty() && !is_id(part)) && (0..parts.len()).any(|at| is_id(parts[at]) && is_bare(at) && is_bare(at + 1))
    };
    if !lines.iter().any(|line| is_row(line, 2)) {
        return Hidden::None;
    }
    // Nobody writes an ID and that many values into a line of a label.
    if width > 2 && lines.iter().any(|line| is_row(line, width)) {
        return Hidden::Surely;
    }
    let between = value.matches(separator).count();
    let inside = lines.len() > 2 && lines[1..lines.len() - 1].iter().any(|line| is_row(line, width.max(2)));
    if inside && between >= (lines.len() - 1) * (width.max(2) - 1) { Hidden::Surely } else { Hidden::Perhaps }
}

/// Reads a table. A value in quotation marks may hold separators, line breaks and doubled marks. Marks count only if
/// they enclose a whole value. Otherwise they are a part of its text, and it ends at the next separator or line break,
/// so that a mark without its partner spoils nothing but its own value.
///
/// `is_id` says of a text whether it is an ID or an address.
pub fn parse(text: &str, separator: char, is_id: fn(&str) -> bool) -> Vec<Row> {
    scan(text, separator, is_id, false)
}

/// The values of one row as they are written, with their marks and the spaces around them.
pub fn written(text: &str, separator: char) -> Vec<String> {
    match scan(text, separator, never, true).into_iter().next() {
        Some(row) => row.cells,
        None => Vec::new(),
    }
}

fn scan(text: &str, separator: char, is_id: fn(&str) -> bool, as_written: bool) -> Vec<Row> {
    let bytes = text.as_bytes();
    let between = separator as u8;
    let mut rows: Vec<Row> = Vec::new();
    let mut this = row(1, 0);
    let mut at = 0;
    let mut open = false;
    while at < bytes.len() || open {
        let mut start = at;
        while start < bytes.len() && bytes[start] == b' ' {
            start += 1;
        }
        let marked = start < bytes.len() && bytes[start] == b'"';
        let mut end = if marked { closing(bytes, start, between) } else { None };
        if let Some((mark, _)) = end {
            let width = rows.first().map_or(0, |row| row.cells.len());
            match hidden_rows(&text[start + 1..mark], separator, width, is_id) {
                Hidden::None => {}
                Hidden::Perhaps => this.hiding = true,
                Hidden::Surely => end = None,
            }
        }
        let next = match end {
            Some((mark, next)) => {
                if this.cells.len() < 64 {
                    this.enclosed |= 1 << this.cells.len();
                }
                this.cells.push(if as_written { String::from(&text[at..next]) } else { text[start + 1..mark].replace("\"\"", "\"") });
                next
            }
            None => {
                let mut next = at;
                while next < bytes.len() && bytes[next] != between && bytes[next] != b'\n' && bytes[next] != b'\r' {
                    next += 1;
                }
                this.cells.push(String::from(&text[at..next]));
                this.odd = this.odd || marked || text[at..next].trim_end().ends_with('"');
                next
            }
        };
        open = next < bytes.len() && bytes[next] == between;
        at = next + 1;
        if !open {
            if next + 1 < bytes.len() && bytes[next] == b'\r' && bytes[next + 1] == b'\n' {
                at += 1;
            }
            let number = this.number + 1;
            this.end = next;
            rows.push(this);
            this = row(number, at);
        }
    }
    rows
}

fn never(_: &str) -> bool {
    false
}

/// The values of one line.
pub fn values(line: &str, separator: char) -> Vec<String> {
    match parse(line, separator, never).into_iter().next() {
        Some(row) => row.cells,
        None => vec![String::new()],
    }
}

/// Which character sets the values of a table apart. The first rows are read with each. An ID or address that stands
/// alone in a value is the best sign, and after that the most rows of one length, of two values or more.
pub fn separator(text: &str, is_id: fn(&str) -> bool) -> char {
    let end = match text.char_indices().nth(4000) {
        Some((at, _)) => at,
        None => text.len(),
    };
    let mut best = (false, 0, 0);
    let mut found = ',';
    for candidate in [',', ';', '\t', '|'] {
        let rows = parse(&text[..end], candidate, never);
        let mut lengths: BTreeMap<usize, usize> = BTreeMap::new();
        let mut ids = false;
        for row in &rows {
            if row.cells.len() > 1 {
                let count = lengths.get(&row.cells.len()).copied().unwrap_or(0);
                lengths.insert(row.cells.len(), count + 1);
                ids = ids || row.cells.iter().any(|cell| is_id(cell.trim()));
            }
        }
        for (width, count) in lengths.iter() {
            if (ids, *count, *width) > best {
                best = (ids, *count, *width);
                found = candidate;
            }
        }
    }
    found
}

/// Adds a value, in quotation marks if it needs them.
fn field(value: &str, out: &mut String) {
    let special = value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') || value.contains(';') || value.contains('\t');
    if !special && !value.starts_with(' ') && !value.ends_with(' ') {
        out.push_str(value);
        return;
    }
    out.push('"');
    out.push_str(&value.replace('"', "\"\""));
    out.push('"');
}

/// Adds a row, and the line break that RFC 4180 has after each.
pub fn write_row(cells: &[&str], out: &mut String) {
    let mut i = 0;
    while i < cells.len() {
        if i > 0 {
            out.push(',');
        }
        field(cells[i], out);
        i += 1;
    }
    out.push_str("\r\n");
}

/// Whether a spreadsheet could take a value for a formula once the marks and spaces at its start are off. The
/// last four signs are the wide ones of East Asian text, which some spreadsheets take for the others.
fn is_formula(value: &str) -> bool {
    match value.trim_start_matches(|c: char| c == '\'' || c.is_whitespace() || c == '\u{feff}').chars().next() {
        Some(c) => "=+-@＝＋－＠".contains(c),
        None => false,
    }
}

/// A value that a spreadsheet shows and doesn't run: one that starts like a formula gets a `'` before it.
pub fn protect(value: &str) -> String {
    if is_formula(value) { format!("'{value}") } else { String::from(value) }
}

/// The value that `protect` was given.
pub fn unprotect(value: &str) -> String {
    match value.strip_prefix('\'') {
        Some(rest) if is_formula(rest) => String::from(rest),
        _ => String::from(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Long enough for an ID, and all of one letter.
    fn is_id(text: &str) -> bool {
        text.len() == 24 && text.bytes().all(|b| b == text.as_bytes()[0])
    }

    fn cells(text: &str, separator: char) -> Vec<Vec<String>> {
        parse(text, separator, is_id).into_iter().map(|row| row.cells).collect()
    }

    #[test]
    fn reads_what_spreadsheets_write() {
        assert_eq!(cells("a,b\r\nc,d", ','), vec![vec!["a", "b"], vec!["c", "d"]]);
        assert_eq!(cells("\"a, \"\"b\"\"\",\"two\nlines\"\nx,", ','), vec![vec!["a, \"b\"", "two\nlines"], vec!["x", ""]]);
        assert_eq!(cells("\"\"\n", ','), vec![vec![""]]);
        assert_eq!(cells("a, \"b, c\" , d\n", ','), vec![vec!["a", "b, c", " d"]]);
        assert_eq!(cells("a\rb\r\nc\n\n", ','), vec![vec!["a"], vec!["b"], vec!["c"], vec![""]]);
        assert!(cells("", ',').is_empty());
        assert_eq!(cells(",", ','), vec![vec!["", ""]]);
        // Rows are counted as a spreadsheet does, with the empty ones.
        let rows = parse("a,\"1\n2\n3\"\nb,c\n\nd,\"e\"", ',', is_id);
        assert_eq!(rows.iter().map(|row| (row.number, row.enclosed, row.odd)).collect::<Vec<_>>(), vec![(1, 2, false), (2, 0, false), (3, 0, false), (4, 2, false)]);
        let text = "a, \"b\"\"c\" ,d\r\n\"x\",\n";
        assert_eq!(parse(text, ',', is_id).iter().map(|row| written(&text[row.start..row.end], ',')).collect::<Vec<_>>(), vec![vec!["a", " \"b\"\"c\" ", "d"], vec!["\"x\"", ""]]);
    }

    #[test]
    fn a_mark_that_encloses_nothing_is_a_part_of_the_value() {
        let of = |line: &str| values(line, ',');
        assert_eq!(of("a,\"b, \"\"c\"\"\",d"), vec!["a", "b, \"c\"", "d"]);
        assert_eq!(of("1,\"Big\" Dave,x"), vec!["1", "\"Big\" Dave", "x"]);
        assert_eq!(of("1,\"Joe's, rent"), vec!["1", "\"Joe's", " rent"]);
        assert_eq!(of("5\" pipe,\"q\"z"), vec!["5\" pipe", "\"q\"z"]);
        assert_eq!(of("\"27\"\"\",\"\",\"é\""), vec!["27\"", "", "é"]);
        assert_eq!((of(""), of(","), of("a,"), of("\"a\",")), (vec![String::new()], vec![String::new(), String::new()], vec![String::from("a"), String::new()], vec![String::from("a"), String::new()]));
        // It spoils nothing but its own value, and a value with line breaks after it is still whole.
        let rows = parse("a,\"b\r\nc,\"d\ne\"\nf,g \"\n", ',', is_id);
        assert_eq!(rows.iter().map(|row| (row.cells[1].as_str(), row.odd)).collect::<Vec<_>>(), vec![("\"b", true), ("d\ne", false), ("g \"", true)]);
    }

    #[test]
    fn a_missing_mark_hides_no_rows() {
        let id = |letter: &str| letter.repeat(24);
        // The mark before Rent has no partner, and the one after Car closes the value by chance.
        let odd = format!("Txid,Label\n{},\"Rent\n{},Food\n{},Car\"\n", id("a"), id("b"), id("c"));
        let rows = parse(&odd, ',', is_id);
        assert_eq!(rows.iter().map(|row| row.cells[1].as_str()).collect::<Vec<_>>(), vec!["Label", "\"Rent", "Food", "Car\""]);
        assert!(rows[1].odd && !rows[1].hiding);
        // With more columns, one line is enough, whatever the label has in it.
        let own = parse(&format!("Height,Label,Txid,Type\n1,\"x, y,z\"\",{},sent\n2,\"\"big\", a\",{},sent\n", id("a"), id("b")), ',', is_id);
        assert_eq!(own.iter().map(|row| (row.cells.len(), row.hiding)).collect::<Vec<_>>(), vec![(4, false), (6, false), (5, false)]);
        let next = parse(&format!("Txid,Amount,Label\n{},\"x\"\"\n{},,\"\"big\", \"big\" and Rent\"\n", id("a"), id("b")), ',', is_id);
        assert_eq!(next.iter().map(|row| row.cells.len()).collect::<Vec<_>>(), vec![3, 2, 4]);
        // With two columns, nobody can tell from two lines.
        let two = parse(&format!("Txid,Label\n{},\"Rent\n{},Food\"\n", id("a"), id("b")), ',', is_id);
        assert_eq!((two.len(), two[1].hiding, two[1].odd), (2, true, false));
        // A list of addresses in a label is a part of it.
        for inside in [format!("Paid to\n{},\n{}", id("b"), id("c")), format!("Paid to\n{}, Ann\n{}, Bob\n{}, Kim", id("b"), id("c"), id("d")), format!("Paid,\n{},\n{},", id("b"), id("c"))] {
            let rows = parse(&format!("Txid,Label\n{},\"{inside}\"\n{},\"Rent\nMay\"\n", id("a"), id("e")), ',', is_id);
            assert_eq!((rows[1].cells[1].as_str(), rows[1].hiding, rows[2].cells[1].as_str()), (inside.as_str(), false, "Rent\nMay"));
        }
    }

    #[test]
    fn finds_the_separator() {
        let of = |text: &str| separator(text, is_id);
        assert_eq!(of("Txid,Label\nx,\"a; b; c\"\ny,z\n"), ',');
        assert_eq!(of("Timestamp;Transaction ID;Label\n1;2;a, b\n3;4;c\n"), ';');
        assert_eq!(of("ref\tlabel\na\tb, c\n"), '\t');
        assert_eq!(of("one word"), ',');
        // Commas in the labels say less than an ID that stands alone.
        let id = "a".repeat(24);
        assert_eq!((of(&format!("{id};Rent, May")), of(&format!("Rent, May\t{id}\nFood, June\t{id}\n"))), (';', '\t'));
        // A title above the names has no separator in it.
        assert_eq!(of("My labels\n\nTxid;Label\nx;y\n"), ';');
    }

    #[test]
    fn many_marks_without_a_partner_are_no_trap() {
        let rows = parse(&"\"a\n".repeat(200_000), ',', is_id);
        assert_eq!((rows.len(), rows[0].odd), (200_000, true));
        let rows = parse(&format!("{}x", "\"\"\"\n".repeat(100_000)), ',', is_id);
        assert!(rows.len() > 1);
    }

    #[test]
    fn a_formula_is_made_harmless_and_comes_back() {
        for text in ["=1+1", "+61 400", "-5 from Dave", "@dave", "'=x", "''=x", "plain", "'plain", "'", "", " =x", "＝x"] {
            let held = protect(text);
            assert_eq!(unprotect(&held), text, "{text}");
            assert!(held.starts_with('\'') || !is_formula(&held), "{held}");
        }
        assert_eq!(protect("plain"), "plain");
    }

    #[test]
    fn writes_what_it_can_read() {
        let mut out = String::new();
        write_row(&["a,b", "say \"hi\"", " x", "", "two\nlines", "p;q"], &mut out);
        assert_eq!(out, "\"a,b\",\"say \"\"hi\"\"\",\" x\",,\"two\nlines\",\"p;q\"\r\n");
        assert_eq!(cells(&out, ',')[0], vec!["a,b", "say \"hi\"", " x", "", "two\nlines", "p;q"]);
    }
}
