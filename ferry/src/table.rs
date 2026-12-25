//! Reads tables: the spreadsheets that wallets write, and the lists that people keep themselves.
//!
//! In a table that a person or a simple program wrote, some rows don't fit: a label has commas and no quotation marks,
//! a mark has no partner, a value was left out. The ID or address in a row tells most about what went wrong there. What
//! nobody can tell isn't guessed without a word: the entry gets a note, or the row is listed as one that can't be read.

use std::collections::BTreeMap;
use std::collections::BTreeSet;

use crate::csv;
use crate::csv::Row;
use crate::json;
use crate::json::Value;
use crate::read;
use crate::read::Choice;
use crate::read::Columns;
use crate::read::Contents;
use crate::record;
use crate::record::Kind;
use crate::text;

/// The names that wallets and people give to a column, in small letters and without spaces or signs. The names in other
/// languages are what Bitcoin Core calls it there.
const LABELS: &[&str] = &[
    "label", "labels", "note", "notes", "memo", "comment", "comments", "description", "tag", "tags", "bezeichnung", "etiqueta", "étiquette", "etichetta",
    "rótulo", "etikett", "etikette", "etykieta", "etiket", "etichetă", "etiketë", "etikedo", "označení", "oznaka", "popis", "címke", "beskrivelse", "mærkat",
    "merki", "nhãn", "метка", "мітка", "етикет", "етикета", "ознака", "ετικέτα", "ラベル", "라벨", "标签", "標記", "וסם", "لیبل", "برچسب",
];
const TRANSACTIONS: &[&str] = &["octransactionhash", "txid", "transactionid", "transactionhash", "txhash", "txnid", "txnhash", "tx", "transaction", "id"];
/// What is in the names that people make of these, such as `Blockchain TXID`.
const IN_TRANSACTIONS: &[&str] = &["txid", "transactionid", "transactionhash", "txhash"];
const ADDRESSES: &[&str] = &["address", "paymentaddress", "bitcoinaddress", "btcaddress", "addr"];
const OUTPUTS: &[&str] = &["output", "outpoint", "utxo", "coin"];
/// The number of a transaction's output, in a column of its own.
const NUMBERS: &[&str] = &["vout", "voutindex", "outputindex", "outputnumber", "outputno", "outputn", "txpos"];
/// What is in the name of a column with dates, amounts or other numbers.
const FIGURES: &[&str] = &["date", "datum", "fecha", "time", "amount", "betrag", "importe", "montant", "value", "fee", "height", "block", "balance", "price", "count", "confirmations"];

/// What the labels of a table belong to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Belongs {
    ToTransactions,
    ToAddresses,
    ToOutputs,
    /// To the address of a payment that came in. An address that money went to is somebody else's, and no other
    /// wallet would find it, so there the label goes to the transaction.
    ByAmount,
    /// To Lightning payments, for which label files have no place.
    ToLightning,
    /// It isn't known, so the names of the columns decide.
    Unknown,
}

/// The spreadsheets of wallets by the names of their columns, as each wallet's own source has them.
const SHEETS: &[(&str, &[&str], Belongs)] = &[
    ("Electrum history (spreadsheet)", &["oc_transaction_hash", "label"], Belongs::ToTransactions),
    // Until version 4.5.8.
    ("Electrum history (spreadsheet)", &["transaction_hash", "label", "confirmations", "fiat_fee"], Belongs::ToTransactions),
    ("Sparrow transactions (spreadsheet)", &["date (utc)", "txid"], Belongs::ToTransactions),
    ("Sparrow coins (spreadsheet)", &["date (utc)", "output"], Belongs::ToOutputs),
    ("Sparrow addresses (spreadsheet)", &["payment address", "derivation"], Belongs::ToAddresses),
    ("Bitcoin Core transactions (spreadsheet)", &["confirmed", "type", "address", "id"], Belongs::ByAmount),
    ("Trezor Suite transactions (spreadsheet)", &["transaction id", "amount unit"], Belongs::ToTransactions),
    ("BitBoxApp transactions (spreadsheet)", &["transaction id", "fee unit", "note"], Belongs::ToTransactions),
    ("BlueWallet accounting (spreadsheet)", &["transaction id", "memo", "block hash"], Belongs::ToTransactions),
    // Until 2025. It has no quotation marks around a memo, whatever is in it.
    ("BlueWallet transactions (spreadsheet)", &["date", "transaction id", "amount (btc)", "memo"], Belongs::ToTransactions),
    ("Cove transactions (spreadsheet)", &["transaction id", "label", "transaction direction"], Belongs::ToTransactions),
    ("Nunchuk transactions (spreadsheet)", &["txid", "fee", "amount", "height", "memo"], Belongs::ToTransactions),
    ("Zeus transactions (spreadsheet)", &["transaction hash", "note", "timestamp"], Belongs::ToTransactions),
    ("Lightning payments (spreadsheet)", &["payment request", "payment hash", "note", "creation date"], Belongs::ToLightning),
    ("Liana transactions (spreadsheet)", &["date", "label", "txid", "block"], Belongs::ToTransactions),
    ("Blockstream App transactions (spreadsheet)", &["txhash", "memo", "account_id"], Belongs::ToTransactions),
    ("Specter transactions (spreadsheet)", &["txid", "category", "block height"], Belongs::ByAmount),
    ("Specter addresses (spreadsheet)", &["index", "address", "type", "utxo"], Belongs::ToAddresses),
];

/// The name of a column in small letters, and nothing but letters and digits.
fn plain_name(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn column(header: &[String], names: &[&str]) -> Option<usize> {
    for name in names {
        let mut i = 0;
        while i < header.len() {
            if header[i] == *name {
                return Some(i);
            }
            i += 1;
        }
    }
    None
}

fn has_part(name: &str, parts: &[&str]) -> bool {
    parts.iter().any(|part| name.contains(part))
}

/// Whether the name of a column says that it has labels in it: it is a word for them, or has the word label in it.
fn says_labels(name: &str) -> bool {
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    LABELS.contains(&plain_name(name).as_str()) || (words.len() < 4 && words.iter().any(|word| *word == "label" || *word == "labels"))
}

/// The column of the labels, by its name. If several say it, a word for labels counts more than a longer name.
fn label_column(header: &[String]) -> Option<usize> {
    let names: Vec<String> = header.iter().map(|name| plain_name(name)).collect();
    let by_word = column(&names, LABELS);
    if by_word.is_some() {
        return by_word;
    }
    let mut found = (0..header.len()).filter(|at| says_labels(&header[*at]));
    match (found.next(), found.next()) {
        (Some(at), None) => Some(at),
        _ => None,
    }
}

/// The column of the transaction IDs, by its name.
fn transaction_column(names: &[String]) -> Option<usize> {
    let by_word = column(names, TRANSACTIONS);
    // Bitcoin Core calls them `ID`, as many other tables call a column of row numbers.
    let by_part = names.iter().position(|name| has_part(name, IN_TRANSACTIONS));
    match by_word {
        Some(at) if names[at] != "id" => Some(at),
        _ => by_part.or(by_word),
    }
}

fn cell(cells: &[String], at: Option<usize>) -> &str {
    match at {
        Some(at) if at < cells.len() => cells[at].as_str(),
        _ => "",
    }
}

/// Whether a value is an ID or an address, and not only a short text that looks like one.
fn is_id(value: &str) -> bool {
    value.len() > 20 && record::guess(value) != Kind::Other
}

fn has_id(row: &Row) -> bool {
    row.cells.iter().any(|cell| record::guess(cell) != Kind::Other)
}

/// How many values a row has, without empty ones at its end.
fn size_of(row: &Row) -> usize {
    let mut size = row.cells.len();
    while size > 0 && row.cells[size - 1].trim().is_empty() {
        size -= 1;
    }
    size
}

/// Whether the rows with so many values have a column of numbers or dates in them, or one with a few words that come again
/// and again, such as `sent` and `received`. One such row by itself says nothing.
fn has_more_columns(rows: &[&Row], width: usize) -> bool {
    let whole: Vec<&Row> = rows.iter().copied().filter(|row| row.cells.len() == width && size_of(row) == width).collect();
    if width < 3 || whole.len() < 2 {
        return false;
    }
    (0..width).any(|at| {
        let mut words: BTreeSet<&str> = BTreeSet::new();
        words.extend(whole.iter().map(|row| row.cells[at].trim()));
        let same = whole.len() > 3 && words.len() * 2 <= whole.len();
        whole.iter().all(|row| looks(&row.cells[at]) == Looks::LikeFigures) || (same && whole.iter().all(|row| looks(&row.cells[at]) != Looks::LikeId))
    })
}

/// How many columns a list without names has. A label with a comma in it, and no quotation marks around it, makes a
/// row longer. A comma of that kind has a space after it, unless the whole table is written like that.
fn width_without_names(rows: &[&Row]) -> usize {
    let mut spaced = 0;
    let mut all = 0;
    for row in rows {
        all += row.cells.len().saturating_sub(1);
        spaced += row.cells.iter().skip(1).filter(|cell| cell.starts_with(' ')).count();
    }
    let by_space = spaced * 10 < all * 9;
    let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
    let mut first = true;
    let mut last = true;
    let mut most = 2;
    for row in rows {
        let parts = if by_space { row.cells.iter().skip(1).filter(|cell| cell.starts_with(' ')).count() } else { 0 };
        let size = row.cells.len() - parts;
        if size >= 2 {
            let count = counts.get(&size).copied().unwrap_or(0);
            counts.insert(size, count + 1);
        }
        most = most.max(size_of(row).saturating_sub(parts));
        first = first && record::guess(cell(&row.cells, Some(0))) != Kind::Other;
        last = last && record::guess(cell(&row.cells, Some(size_of(row).max(1) - 1))) != Kind::Other;
    }
    let mut best = (0, 0);
    for (size, count) in counts.iter() {
        if *count > best.1 {
            best = (*size, *count);
        }
    }
    // With the IDs at one end and nothing else in some of the rows but a label, the rest is the label in all of them,
    // unless it makes up columns.
    match counts.get(&2) {
        Some(short) if (first || last) && *short * 10 >= rows.len() && !has_more_columns(rows, best.0) => 2,
        // A last column that is empty in every row is none.
        _ => best.0.min(most),
    }
}

/// How many of the rows have, in each column, something that a label can belong to. In a row with too many values, one
/// further on can be meant, and those are counted apart.
fn known_in(rows: &[&Row], width: usize) -> (Vec<usize>, Vec<usize>) {
    let mut known = vec![0; width];
    let mut further = vec![0; width];
    for row in rows {
        let more = row.cells.len().saturating_sub(width);
        let mut at = 0;
        while at < width && at < row.cells.len() {
            if more == 0 && record::guess(&row.cells[at]) != Kind::Other {
                known[at] += 1;
            } else if row.cells[at..=at + more].iter().any(|cell| record::guess(cell) != Kind::Other) {
                further[at] += 1;
            }
            at += 1;
        }
    }
    (known, further)
}

/// How many values of a row are too many. Somebody wrote a label with a comma and no quotation marks. The empty values at
/// the end of a row say nothing, unless there is a space after a comma in the label, which other values don't start
/// with.
fn too_many(cells: &[String], width: usize, label: usize) -> usize {
    let more = cells.len().saturating_sub(width);
    let spaced = cells.iter().skip(label + 1).take_while(|cell| cell.starts_with(' ')).count();
    let mut size = cells.len();
    while size > width && cells[size - 1].trim().is_empty() {
        size -= 1;
    }
    let left = size.saturating_sub(width);
    if spaced > left && spaced <= more { spaced } else { left }
}

/// The same with a look at the other columns: with the right number of them, the ID is where it should be, and the values
/// after the label look like the others in their columns.
fn too_many_by_looks(cells: &[String], width: usize, label: usize, reference: Option<usize>, columns: &[Looks]) -> usize {
    let least = too_many(cells, width, label);
    let all = cells.len().saturating_sub(width);
    let is_known = |at: usize| at < cells.len() && record::guess(&cells[at]) != Kind::Other;
    let has_id = |more: usize| match reference {
        Some(at) if at > label => is_known(at + more),
        Some(at) => (0..=more).any(|more| is_known(at + more)),
        None => true,
    };
    let fits = |more: usize| {
        (label + 1..width).all(|at| {
            let is = cells.get(at + more).map_or(Looks::LikeNothing, |cell| looks(cell));
            is == Looks::LikeNothing || columns[at] == Looks::LikeNothing || is == columns[at]
        })
    };
    let first = (least..=all).find(|more| has_id(*more) && fits(*more)).or((least..=all).find(|more| has_id(*more)));
    // An ID after the label shows where the label ends. What is too many behind it isn't a part of the label, such as the
    // second half of an amount like 0,5.
    let before_id = if reference.is_some_and(|at| at > label) { (0..least).rev().find(|more| has_id(*more)) } else { None };
    first.or(before_id).unwrap_or(least)
}

/// Whether the ID of a row stands where the other rows have something else, and something else where they have theirs.
fn is_displaced(cells: &[String], columns: &[Looks], reference: Option<usize>) -> bool {
    let is_id = |at: usize| looks(&cells[at]) == Looks::LikeId;
    match reference {
        Some(at) if at < cells.len() && !cells[at].trim().is_empty() && !is_id(at) => (0..cells.len()).any(|other| is_id(other) && (other >= columns.len() || columns[other] != Looks::LikeId)),
        _ => false,
    }
}

/// Gives values that are too many to the label, if the ID is then where it should be, and says what became of the row.
///
/// `written` has the values as they are in the file. If a label is put together, the marks in it are its own.
fn settle(cells: &[String], written: &[String], width: usize, label: usize, reference: Option<usize>, more: usize, separator: char, sure: bool) -> (Vec<String>, &'static str) {
    let whole = |from: &[String]| -> Vec<String> { from.iter().take(width).cloned().collect() };
    if more == 0 || label >= width {
        return (whole(cells), "");
    }
    let is_known = |at: usize| at < cells.len() && record::guess(&cells[at]) != Kind::Other;
    // How many of them stand before an ID that comes before the label, such as the parts of an amount like 0,5.
    let before = match reference {
        Some(at) if at < label => (0..=more).find(|more| is_known(at + more)),
        Some(at) if at > label && is_known(at + more) => Some(0),
        _ => None,
    };
    let before = match before {
        Some(before) => before,
        None => return (cells.to_vec(), "uneven"),
    };
    let mut out: Vec<String> = Vec::new();
    if let Some(at) = reference {
        if before > 0 {
            out.extend(cells[..at].iter().cloned());
        }
        out.extend(cells[if before > 0 { at + before } else { 0 }..=label + before].iter().cloned());
    }
    let mut spaced = true;
    if more > before {
        out[label] = written[label + before].clone();
    }
    for part in &written[label + before + 1..=label + more] {
        spaced = spaced && part.starts_with(' ');
        out[label].push(separator);
        out[label].push_str(part);
    }
    out.extend(cells[label + more + 1..].iter().cloned());
    (whole(&out), if before == more { "" } else if sure || spaced { "commas" } else { "commas-look" })
}

/// Whether a value is a number, an amount or a date, such as `1 000`, `-0.1 BTC` or `2026-01-02T10:00:00Z`.
fn is_figure(value: &str) -> bool {
    let parts: Vec<&str> = value.split(|c: char| !c.is_alphabetic()).filter(|part| !part.is_empty()).collect();
    let units = ["btc", "mbtc", "sat", "sats", "eur", "usd", "aud", "am", "pm"];
    let is_unit = |part: &&str| part.len() < 5 && (part.chars().all(|c| c.is_uppercase()) || units.contains(&part.to_lowercase().as_str()));
    value.starts_with(|c: char| c.is_ascii_digit() || "+-−.$€£₿".contains(c))
        && value.chars().all(|c| c.is_alphanumeric() || " .,:/-+−'’$€£₿%()".contains(c))
        && parts.len() < 3
        && parts.iter().all(is_unit)
}

/// What a value looks like, as far as that tells one column from another.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Looks {
    LikeNothing,
    LikeWords,
    /// A number, a date or an amount.
    LikeFigures,
    /// An ID or an address.
    LikeId,
}

fn looks(value: &str) -> Looks {
    let value = value.trim();
    if value.is_empty() {
        Looks::LikeNothing
    } else if record::guess(value) != Kind::Other {
        Looks::LikeId
    } else if is_figure(value) {
        Looks::LikeFigures
    } else {
        Looks::LikeWords
    }
}

/// What the values of each column look like, in the rows that have them all, and no other thing in the place of the ID.
fn looks_of_columns(rows: &[&Row], width: usize, reference: Option<usize>) -> Vec<Looks> {
    let kinds = [Looks::LikeWords, Looks::LikeFigures, Looks::LikeId];
    let mut counts = vec![[0; 3]; width];
    let has_place = |row: &Row| [Looks::LikeId, Looks::LikeNothing].contains(&looks(cell(&row.cells, reference)));
    for row in rows.iter().filter(|row| row.cells.len() == width && has_place(row)) {
        let mut at = 0;
        while at < width {
            if let Some(kind) = kinds.iter().position(|kind| *kind == looks(&row.cells[at])) {
                counts[at][kind] += 1;
            }
            at += 1;
        }
    }
    let mut out: Vec<Looks> = Vec::new();
    for count in counts {
        let most = (0..3).max_by_key(|kind| count[*kind]).unwrap_or(0);
        out.push(if count[most] == 0 { Looks::LikeNothing } else { kinds[most] });
    }
    out
}

/// How a table looks where its rows are whole.
struct Shape {
    looks: Vec<Looks>,
    /// The words that stand in each column but that of the labels, such as `sent`, or `unconfirmed` among numbers.
    words: BTreeSet<(usize, String)>,
    /// The columns whose words differ from row to row, as names and remarks do. From three rows nobody can tell.
    free: Vec<bool>,
    /// The columns that have numbers in them, if only beside words such as `unconfirmed`.
    figures: Vec<bool>,
    /// The columns that are empty in one of the whole rows.
    empty: Vec<bool>,
}

fn shape_of(body: &[&Row], header: &[String], width: usize, label: Option<usize>, reference: Option<usize>) -> Shape {
    let mut looks = looks_of_columns(body, width, reference);
    if let Some(at) = reference {
        looks[at] = Looks::LikeId;
    }
    let mut words: BTreeSet<(usize, String)> = BTreeSet::new();
    let mut free = vec![false; width];
    let mut figures = vec![false; width];
    let mut empty = vec![false; width];
    let whole: Vec<&Row> = body.iter().copied().filter(|row| row.cells.len() == width).collect();
    // They are asked for only if a row lacks a value.
    let lacks = body.iter().any(|row| row.cells.len() < width);
    let mut at = 0;
    while at < width {
        // Where no row shows it, the name of a column can.
        if looks[at] == Looks::LikeNothing && at < header.len() && has_part(&header[at], FIGURES) {
            looks[at] = Looks::LikeFigures;
        }
        figures[at] = looks[at] == Looks::LikeFigures;
        if lacks && Some(at) != label {
            let had = words.len();
            let texts: Vec<&str> = whole.iter().map(|row| row.cells[at].trim()).filter(|text| self::looks(text) == Looks::LikeWords).collect();
            words.extend(texts.iter().map(|text| (at, String::from(*text))));
            free[at] = looks[at] == Looks::LikeWords && (texts.len() < 4 || (words.len() - had) * 2 > texts.len());
            let count = whole.iter().filter(|row| self::looks(&row.cells[at]) == Looks::LikeFigures).count();
            figures[at] = figures[at] || count * 10 > texts.len();
            empty[at] = whole.iter().any(|row| row.cells[at].trim().is_empty());
        }
        at += 1;
    }
    Shape { looks, words, free, figures, empty }
}

/// Where a row that has fewer values than the others lacks one.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Lacks {
    /// At its end, or after the label. The label is where it should be, or there is none.
    Behind,
    /// At its end, it seems, so that it has no label. But the last text that it has could be one just as well.
    BehindOrNot,
    /// At its end, it seems, but its label looks more like the value that comes after it in the other rows.
    BeforeOrNot,
    /// Before the label or in its place, or nobody can tell.
    Before,
}

/// Finds where a value is missing in a row. Many programs leave out the empty values at the end of a row, and then the
/// rest is where it should be. Each other place for the gap is tried too, and the one counts in which the values fit
/// their columns best.
fn lacks_where(cells: &[String], shape: &Shape, label: usize) -> Lacks {
    let width = shape.looks.len();
    let fit = |from: usize, at: usize| -> i64 {
        let is = looks(&cells[from]);
        match (is, shape.looks[at]) {
            (Looks::LikeNothing, _) => 0,
            (Looks::LikeId, Looks::LikeId) if at != label => 2,
            (Looks::LikeId, _) => -2,
            _ if at == label => 0,
            (Looks::LikeFigures, _) if shape.figures[at] => 2,
            (Looks::LikeWords, _) if shape.words.contains(&(at, String::from(cells[from].trim()))) => 2,
            (_, Looks::LikeWords) if shape.free[at] => 0,
            (_, Looks::LikeNothing) => 0,
            // A new word among a few that come again is odd, and so is a number for a word. A word for a number is
            // odder still.
            (Looks::LikeWords, Looks::LikeWords) | (Looks::LikeFigures, Looks::LikeWords) => -1,
            _ => -2,
        }
    };
    let in_place: i64 = (0..cells.len()).map(|at| fit(at, at)).sum();
    // A new word among a few that come again can be one more name, so it alone is no reason to call a row unreadable.
    let new_words: i64 = (0..cells.len()).filter(|at| fit(*at, *at) == -1 && looks(&cells[*at]) == Looks::LikeWords).count() as i64;
    let mut before = i64::MIN;
    let mut behind = i64::MIN;
    // Some of the values at the end can be there and empty, and count as missing ones or not.
    let least = width - cells.len();
    let mut size = cells.len();
    while size > 0 && cells[size - 1].trim().is_empty() {
        size -= 1;
    }
    for gap in [least, least + 1, width - size] {
        if gap <= width - size {
            let count = width - gap;
            let mut score: i64 = (0..count).map(|at| fit(at, at + gap)).sum();
            let mut at = 0;
            while at < count {
                if at <= label {
                    before = before.max(score);
                } else {
                    behind = behind.max(score);
                }
                score += fit(at, at) - fit(at, at + gap);
                at += 1;
            }
        }
    }
    let has_label = !cell(cells, Some(label)).trim().is_empty();
    if before < behind || before < in_place || (before == in_place && has_label) {
        Lacks::Behind
    } else if has_label && !(0..cells.len()).any(|at| fit(at, at) < 0) && (cells.len()..width).all(|at| shape.empty[at]) {
        Lacks::BeforeOrNot
    } else if before > in_place + if has_label { 0 } else { new_words } {
        Lacks::Before
    } else {
        Lacks::BehindOrNot
    }
}

const MOST_COLUMNS: usize = 300;

/// Nunchuk writes a quotation mark inside a value, and a backslash, with a backslash before it.
fn without_backslashes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('"') => out.push_str("\"\""),
            Some(other) => out.push(other),
            None => out.push(c),
        }
    }
    out
}

/// Liana's table. It puts quotation marks around a label and leaves those inside it as they are, so the label is what
/// stands between the first comma and the fourth from the end.
fn liana_rows(text: &str) -> Option<Vec<Row>> {
    let lines = text::lines(text);
    if lines.is_empty() || !lines[0].trim().eq_ignore_ascii_case("date,label,value,fee,txid,block") {
        return None;
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut number = 0;
    for part in lines {
        number += 1;
        let mut cells: Vec<String> = Vec::new();
        let ends: Vec<&str> = part.rsplitn(5, ',').collect();
        if number > 1 && ends.len() == 5 {
            if let Some((date, label)) = ends[4].split_once(',') {
                let alone = csv::values(label, ',');
                let inside = label.strip_prefix('"').and_then(|rest| rest.strip_suffix('"'));
                cells.push(String::from(date));
                cells.push(match inside {
                    // A spreadsheet that saved it again has doubled the marks.
                    Some(inside) if alone.len() > 1 || inside.replace("\"\"", "").contains('"') => String::from(inside),
                    Some(inside) => inside.replace("\"\"", "\""),
                    None => String::from(label),
                });
                for end in ends[..4].iter().rev() {
                    cells.push(String::from(*end));
                }
            }
        }
        let mut row = csv::row(number, 0);
        row.cells = if cells.is_empty() { csv::values(part, ',') } else { cells };
        rows.push(row);
    }
    Some(rows)
}

/// Whether a label is only the name that Specter gives to every address, such as `Address #12`.
fn is_given_name(label: &str) -> bool {
    match label.strip_prefix("Address #").or(label.strip_prefix("Change #")) {
        Some(number) => !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    }
}

/// The first line that some programs write for Excel, such as `sep=;`: the character that it names, and what follows.
/// Excel doesn't show that line, or count it.
fn told_separator(text: &str) -> Option<(char, &str)> {
    let end = text.find(|c: char| c == '\n' || c == '\r')?;
    let line = text[..end].trim_matches(|c: char| c == '"' || c == ' ');
    let rest = if line.to_ascii_lowercase().starts_with("sep=") { &line[4..] } else { return None };
    let mut signs = rest.chars();
    match (signs.next(), signs.next()) {
        (Some(sign), None) if [',', ';', '\t', '|'].contains(&sign) => {
            let after = &text[end..];
            Some((sign, after.strip_prefix("\r\n").unwrap_or(&after[1..])))
        }
        _ => None,
    }
}

/// How many rows stand above the names of the columns, such as one with a title.
fn rows_above(filled: &[&Row]) -> usize {
    let mut at = 0;
    while at < filled.len() && at < 10 && !has_id(filled[at]) {
        let header: Vec<String> = filled[at].cells.iter().map(|cell| cell.trim().to_lowercase()).collect();
        let names: Vec<String> = header.iter().map(|name| plain_name(name)).collect();
        let belongs = transaction_column(&names).or(column(&names, ADDRESSES)).or(column(&names, OUTPUTS));
        if belongs.is_some() && label_column(&header).is_some_and(|label| Some(label) != belongs) {
            return at;
        }
        at += 1;
    }
    0
}

/// Whether a table is Bitcoin Core's list of transactions, whose names of columns are in the language of the program:
/// confirmed, date, type, label, address, amount with its unit, and ID.
fn is_core(header: &[String], body: &[&Row]) -> bool {
    header.len() == 7 && header[5].ends_with(')') && body.iter().any(|row| row.cells.len() == 7 && record::guess(&row.cells[6]) == Kind::Tx && record::guess(&row.cells[4]) == Kind::Addr)
}

/// Whether a column has nothing but numbers or dates in it.
fn is_figures(body: &[&Row], at: usize) -> bool {
    let mut any = false;
    for row in body {
        match looks(cell(&row.cells, Some(at))) {
            Looks::LikeNothing => {}
            Looks::LikeFigures => any = true,
            _ => return false,
        }
    }
    any
}

/// Whether the labels stand in quotation marks, whatever is in them. The rows without a stray mark show it, or the name
/// of the column if there are none.
fn labels_in_marks(body: &[&Row], header: Option<&Row>, width: usize, label: usize) -> bool {
    if label > 63 {
        return false;
    }
    let bit = 1 << label;
    let mut sound = 0;
    let mut marked = 0;
    for row in body {
        if row.cells.len() == width && !row.odd && !row.cells[label].trim().is_empty() {
            sound += 1;
            marked += if row.enclosed & bit != 0 { 1 } else { 0 };
        }
    }
    if sound == 0 { header.is_some_and(|row| row.enclosed & bit != 0) } else { marked * 2 > sound }
}

/// Finds the label in a row with too many values, if the labels stand in quotation marks: it is the only one there that
/// does. What is too many has to be something else then, such as the second half of an amount like 0,5, and no words.
fn marked_label(row: &Row, shape: &Shape, label: usize, reference: Option<usize>) -> Option<Vec<String>> {
    let width = shape.looks.len();
    let more = row.cells.len() - width;
    let mut marked = (label..=label + more).filter(|at| *at < 64 && row.enclosed & (1 << *at) != 0);
    let (found, id) = match (marked.next(), marked.next(), reference) {
        (Some(found), None, Some(at)) if at < label => (found, (at..=at + more).find(|at| *at < found && is_id(row.cells[*at].trim()))),
        (Some(found), None, Some(at)) if at > label => (found, (at..=at + more).find(|at| *at > found && is_id(row.cells[*at].trim()))),
        _ => return None,
    };
    if (label..=label + more).any(|at| at != found && looks(&row.cells[at]) == Looks::LikeWords) {
        return None;
    }
    // There has to be a column of numbers for it: before the label, between the label and an ID after it, or at the end.
    let has_figures = |from: usize, to: usize| (from..to).any(|at| shape.figures[at]);
    let (at, id) = (reference?, id?);
    let between = if at > label { (id - found) - (at - label) } else { 0 };
    let behind = more - (found - label) - between;
    if (found > label && !has_figures(0, label)) || (between > 0 && !has_figures(label + 1, at)) || (behind > 0 && !has_figures(label.max(at) + 1, width)) {
        return None;
    }
    // Those after the label are counted from the end.
    let mut out: Vec<String> = (0..width).map(|at| row.cells[if at < label { at } else { at + more }].clone()).collect();
    out[label] = row.cells[found].clone();
    out[at] = row.cells[id].clone();
    Some(out)
}

const HIDING: &str = "a value in it goes over several lines, and one of them looks like a row of the table. If a quotation mark is missing in your file, there are labels in here";
const DISPLACED: &str = "the ID or address isn't in the column where the other rows have theirs, so nobody can tell which value is the label";
const LACKING: &str = "the row has fewer values than the table has columns, so nobody can tell which of them is the label";
const TOO_LONG: &str = "the row has more values than the table has columns, and no ID or address where it should be";
const ALONE: &str = "the row has a label and nothing that it could belong to";

/// Reads a table, which may be any wallet's or a person's own.
pub fn from_table(text: &str, file: usize, choice: &Choice) -> Contents {
    let mended = if text.starts_with("txid,fee,amount,height,memo") { without_backslashes(text) } else { String::new() };
    let text = if mended.is_empty() { text } else { mended.as_str() };
    let (separator, text) = match told_separator(text) {
        Some((sign, rest)) => (sign, rest),
        None => (csv::separator(text, is_id), text),
    };
    let rows = match liana_rows(text) {
        Some(rows) => rows,
        None => csv::parse(text, separator, is_id),
    };
    let filled: Vec<&Row> = rows.iter().filter(|row| row.cells.iter().any(|cell| !cell.trim().is_empty())).collect();
    if filled.is_empty() {
        return read::refused("An empty file", "There is nothing in this file.");
    }
    let filled: &[&Row] = &filled[rows_above(&filled)..];
    if filled[0].cells.len() > MOST_COLUMNS {
        return read::refused("Something else", "This is a table with more than 300 columns, so it isn't a list of labels.");
    }
    // A first row that has an ID or an address in it is a row like any other.
    let headless = has_id(filled[0]);
    let header: Vec<String> = if headless { Vec::new() } else { filled[0].cells.iter().map(|cell| cell.trim().to_lowercase()).collect() };
    let names: Vec<String> = header.iter().map(|name| plain_name(name)).collect();
    let body: &[&Row] = if headless { filled } else { &filled[1..] };
    let mut width = if headless { width_without_names(filled) } else { filled[0].cells.len() };
    // Who chooses a column has seen that there is one.
    let chosen = choice.label.max(choice.reference).map_or(0, |at| at + 1);
    if chosen > width && filled.iter().any(|row| row.cells.len() >= chosen) {
        width = chosen;
    }
    if width < 2 {
        return read::refused("Something else", UNKNOWN);
    }
    if chosen > width {
        return read::refused("Something else", &format!("There is no column {chosen} in this table. It has {width}."));
    }
    let mut labels = label_column(&header);
    // The table that this tool writes says of each row what it is.
    if let (Some(kinds), Some(references), Some(labels)) = (column(&header, &["type"]), column(&header, &["ref"]), labels) {
        return from_own_table(body, file, kinds, references, labels, &header, separator);
    }
    let mut title = "A spreadsheet";
    let mut belongs = Belongs::Unknown;
    for (name, needed, to) in SHEETS {
        if belongs == Belongs::Unknown && needed.iter().all(|needed| header.iter().any(|known| known == needed)) {
            title = name;
            belongs = *to;
        }
    }
    let mut transactions = transaction_column(&names);
    let mut addresses = column(&names, ADDRESSES);
    let mut amounts = header.iter().position(|name| name.starts_with("amount"));
    if belongs == Belongs::Unknown && is_core(&header, body) {
        title = "Bitcoin Core transactions (spreadsheet)";
        belongs = Belongs::ByAmount;
        labels = Some(3);
        addresses = Some(4);
        amounts = Some(5);
        transactions = Some(6);
    }
    let lightning = column(&names, &["lnpaymenthash", "paymenthash"]);
    let count_ids = |rows: &[&Row]| {
        let (mut known, mut further) = known_in(rows, width);
        if let Some(at) = lightning {
            known[at] = 0;
            further[at] = 0;
        }
        (known, further)
    };
    let (known, further) = if belongs == Belongs::Unknown || belongs == Belongs::ByAmount { count_ids(body) } else { (vec![0; width], vec![0; width]) };
    if let Some(at) = transactions {
        if names[at] == "id" && !body.is_empty() && known[at] + further[at] == 0 {
            transactions = None;
        }
    }
    let has_any = |at: usize| known[at] + further[at] > 0;
    let mut reference = match belongs {
        Belongs::ToOutputs => column(&names, OUTPUTS),
        Belongs::ToAddresses => addresses,
        Belongs::ToTransactions => transactions,
        Belongs::ByAmount | Belongs::ToLightning => None,
        // The first of them that has an ID or an address in it.
        Belongs::Unknown => {
            let named = [column(&names, OUTPUTS), transactions, addresses];
            named.iter().copied().find(|at| at.is_some_and(has_any)).unwrap_or(named[0].or(named[1]).or(named[2]))
        }
    };
    let named = labels.is_some() || transactions.is_some() || addresses.is_some() || reference.is_some();
    // Names that say nothing: the column with the most IDs and addresses in it.
    // A column with the right name is the one if an ID could be in it, and otherwise the most IDs decide.
    if belongs == Belongs::Unknown && choice.reference.is_none() && !reference.is_some_and(has_any) {
        // In a row that lacks a value, an ID can have slipped into the column before its own.
        let rows: Vec<&Row> = body.iter().copied().filter(|row| row.cells.len() >= width || reference.is_none_or(|at| at < row.cells.len() && row.cells[at].trim().is_empty())).collect();
        let (known, further) = count_ids(&rows);
        let known = if known.iter().all(|count| *count == 0) { &further } else { &known };
        let mut most = 0;
        let mut at = 0;
        while at < width {
            // Neither the labels nor dates and numbers are the IDs, even if a missing value has put one there.
            let of_figures = at < names.len() && has_part(&names[at], FIGURES) && {
                let filled = rows.iter().filter(|row| !cell(&row.cells, Some(at)).trim().is_empty()).count();
                known[at] < 2 || known[at] * 2 < filled
            };
            if known[at] > most && !of_figures && (labels != Some(at) || choice.label.is_some()) {
                most = known[at];
                reference = Some(at);
            }
            at += 1;
        }
        if most == 0 && !(body.is_empty() && reference.is_some()) {
            return read::refused("Something else", if labels.is_some() { NOTHING_TO_BELONG_TO } else { UNKNOWN });
        }
    }
    let mut label = choice.label.or(labels);
    if label.is_none() && width == 2 {
        // With two columns, the labels are in the other one, unless it has a number for each, such as a balance.
        let other = if reference == Some(0) { 1 } else { 0 };
        if !(other < names.len() && has_part(&names[other], FIGURES)) && !is_figures(body, other) {
            label = Some(other);
        }
    }
    if choice.reference.is_some() {
        reference = choice.reference;
        belongs = Belongs::Unknown;
    }
    let numbers = if belongs == Belongs::Unknown { column(&names, NUMBERS) } else { None };
    let shape = shape_of(body, &names, width, label, reference);
    // In a row where the one that was chosen is empty, any other column with IDs or addresses will do.
    let mut others: Vec<usize> = (0..width).filter(|at| known[*at] > 0 && shape.looks[*at] == Looks::LikeId && Some(*at) != label).collect();
    others.sort_by(|a, b| known[*b].cmp(&known[*a]));
    // Some programs end each row with an empty value more than there are names, and a list can end with columns that are
    // empty in every row.
    let extra = body.iter().map(|row| row.cells.len().saturating_sub(width)).min().unwrap_or(0);
    let is_usual = (headless || body.len() > 1) && body.iter().all(|row| row.cells[row.cells.len() - extra..].iter().all(|cell| cell.trim().is_empty()));
    let usual = if is_usual { extra } else { 0 };
    let mut out = read::contents(if headless && width == 2 { "A list of IDs or addresses with their labels" } else { title }, "row");
    if !headless && !named {
        out.notes.push("first-row");
    }
    if headless && body.iter().any(|row| row.cells.len() > width + usual) {
        out.notes.push("lengths");
    }
    let mut shown: Vec<String> = Vec::new();
    let mut at = 0;
    while at < width {
        let name = if headless { "" } else { cell(&filled[0].cells, Some(at)).trim() };
        shown.push(if name.is_empty() { format!("Column {}", at + 1) } else { read::start_of(name) });
        at += 1;
    }
    // Another column whose name says that it can have labels in it too. Of a wallet's own table it is known which one has.
    let second = (0..header.len().min(width)).find(|at| Some(*at) != label && says_labels(&header[*at]) && body.iter().any(|row| !cell(&row.cells, Some(*at)).trim().is_empty()));
    if let (Some(second), Some(label), "A spreadsheet") = (second, label, title) {
        out.remark = format!("The column “{}” has texts in it too. The labels are only those from “{}”.", shown[second], shown[label]);
    }
    out.columns = Some(Columns { names: shown, label, reference });
    let labels = match label {
        Some(at) => at,
        None => {
            out.refused = String::from("This spreadsheet has no column called “Label”. Choose the column that your labels are in.");
            return out;
        }
    };
    // These put a mark before a label that a spreadsheet could take for a formula.
    let guarded = ["Trezor", "BlueWallet", "Zeus", "Blockstream"].iter().any(|name| title.starts_with(name));
    let gives_names = title.starts_with("Specter");
    // Nothing but the label stands before the ID, or after it.
    let exact = reference.is_some_and(|at| (labels == 0 && at == 1) || (at + 1 == labels && labels + 1 == width));
    let sure = title.starts_with("BlueWallet transactions") || (exact && !headless);
    // A person can choose a column that has no IDs in any row.
    let has_ids = body.iter().any(|row| looks(cell(&row.cells, reference)) == Looks::LikeId);
    let in_marks = labels_in_marks(body, if headless { None } else { Some(filled[0]) }, width, labels);
    let mut short: Vec<usize> = Vec::new();
    for row in body {
        let marked = if in_marks && !row.odd && row.cells.len() > width { marked_label(row, &shape, labels, reference) } else { None };
        let is_marked = marked.is_some();
        let more = too_many_by_looks(&row.cells, width, labels, reference, &shape.looks);
        let (cells, mut uneven) = match marked {
            Some(cells) => (cells, ""),
            None => {
                let mut written = if more > 0 && row.enclosed != 0 { csv::written(&text[row.start..row.end], separator) } else { Vec::new() };
                if written.len() != row.cells.len() {
                    written = row.cells.clone();
                }
                settle(&row.cells, &written, width, labels, reference, more, separator, sure)
            }
        };
        // A value more than that at the end can be another part of the label, unless the ID is between them.
        if !is_marked && row.cells.len() > width + more + usual && labels + 1 < width && !exact && !reference.is_some_and(|at| at > labels && is_id(cell(&cells, reference).trim())) {
            uneven = if more == 0 { "uneven" } else { "commas-look" };
        }
        let mut label = String::from(cell(&cells, Some(labels)));
        let mut fewer = "";
        if belongs == Belongs::Unknown {
            label = String::from(label.trim());
            let mut why = if has_ids && uneven != "uneven" && is_displaced(&cells, &shape.looks, reference) { DISPLACED } else { "" };
            if why.is_empty() && row.cells.len() < width {
                match lacks_where(&cells, &shape, labels) {
                    Lacks::Before => why = LACKING,
                    Lacks::BehindOrNot => short.push(row.number),
                    Lacks::BeforeOrNot => fewer = "fewer",
                    Lacks::Behind => {}
                }
            }
            if !why.is_empty() {
                out.problem(row.number, why, &cells.join(&separator.to_string()));
                continue;
            }
        }
        // A program that doubles no marks has written those around the label and those in it alike.
        let mut marks = "";
        if row.odd && in_marks && label.contains('"') {
            let bare = label.trim();
            marks = if bare.len() > 1 && bare.starts_with('"') && bare.ends_with('"') { "outer" } else { "marks" };
            if marks == "outer" {
                label = String::from(&bare[1..bare.len() - 1]);
            }
        }
        if guarded {
            label = csv::unprotect(label.trim_start_matches('\t'));
        }
        if label.trim().is_empty() || (gives_names && is_given_name(&label)) {
            if row.hiding {
                out.problem(row.number, HIDING, &cells.join(&separator.to_string()));
                continue;
            }
            out.count += 1;
            out.blank += 1;
            continue;
        }
        let mut from = reference;
        if belongs == Belongs::ByAmount {
            let amount = cell(&cells, amounts).trim();
            let sent = amount.starts_with('-') || amount.starts_with('−');
            from = if sent || record::guess(cell(&cells, addresses)) != Kind::Addr { transactions } else { addresses };
        }
        if belongs == Belongs::Unknown && cell(&cells, from).trim().is_empty() {
            from = others.iter().copied().find(|at| record::guess(cell(&cells, Some(*at))) != Kind::Other).or(from);
        }
        let mut reference = String::from(cell(&cells, from));
        let number = cell(&cells, numbers).trim();
        if !number.is_empty() && number.len() < 11 && number.bytes().all(|b| b.is_ascii_digit()) && record::guess(&reference) == Kind::Tx {
            // Together they say which coin it is.
            reference = format!("{}:{number}", reference.trim());
        }
        let payment = cell(&cells, lightning).trim();
        let is_payment = belongs == Belongs::ToLightning || (!payment.is_empty() && (reference.trim().is_empty() || reference.trim().eq_ignore_ascii_case(payment)));
        if is_payment {
            out.problem(row.number, read::LIGHTNING, &label);
        } else if !reference.trim().is_empty() && (uneven != "uneven" || record::guess(&reference) != Kind::Other) {
            let mut record = read::new_record(record::guess(&reference), &reference, file, row.number);
            for note in [uneven, fewer, marks, if row.hiding { "hiding" } else { "" }] {
                if !note.is_empty() {
                    record.note(note);
                }
            }
            out.entry(record, Some(&label));
        } else if !uneven.is_empty() {
            out.problem(row.number, TOO_LONG, &cells.join(&separator.to_string()));
        } else {
            out.problem(row.number, ALONE, &label);
        }
    }
    if !short.is_empty() {
        let first: Vec<String> = short.iter().take(6).map(|number| number.to_string()).collect();
        let rows = match short.len() {
            1 => format!("Row {} ends before the column of the labels, so it was read as having none. If it has one", first[0]),
            count if count > first.len() => format!("Rows {} and {} more end before the column of the labels, so they were read as having none. If one of them has a label", first.join(", "), count - first.len()),
            _ => format!("Rows {} and {} end before the column of the labels, so they were read as having none. If one of them has a label", first[..first.len() - 1].join(", "), first[first.len() - 1]),
        };
        let gap = if out.remark.is_empty() { "" } else { " " };
        out.remark.push_str(&format!("{gap}{rows}, look at that row in your file."));
    }
    out
}

const UNKNOWN: &str = "This isn't a file of labels that this tool knows. If it is a spreadsheet, it needs a column with your labels, and one with transaction IDs, addresses or coins.";
const NOTHING_TO_BELONG_TO: &str = "It has a column of labels, and none with transaction IDs or addresses that they could belong to.";

/// Reads back the table that `write` makes.
fn from_own_table(body: &[&Row], file: usize, kinds: usize, references: usize, labels: usize, header: &[String], separator: char) -> Contents {
    let mut out = read::contents("A spreadsheet of labels", "row");
    let origins = column(header, &["origin"]);
    let spendables = column(header, &["spendable"]);
    let others = column(header, &["other"]);
    for row in body {
        let width = header.len();
        let mut cells: Vec<String> = Vec::new();
        let mut uneven = "uneven";
        for more in [too_many(&row.cells, width, labels), row.cells.len().saturating_sub(width)] {
            let (settled, note) = settle(&row.cells, &row.cells, width, labels, Some(references), more, separator, false);
            // The other columns can have commas in them too, so it has to make sense in all of them.
            let mark = cell(&settled, spendables).trim().to_ascii_lowercase();
            let other = cell(&settled, others).trim();
            let origin = cell(&settled, origins).trim();
            let fits = ["", "true", "false"].contains(&mark.as_str()) && (other.is_empty() || other.starts_with('{')) && (origin.is_empty() || (origin.contains('[') && origin.matches('(').count() == origin.matches(')').count()));
            if uneven == "uneven" && note != "uneven" && (fits || row.cells.len() <= width) {
                cells = settled;
                uneven = note;
            }
        }
        if uneven == "uneven" {
            // Only the label's own place is sure, and nothing after it.
            cells = row.cells.clone();
            cells.truncate(labels.max(references).max(kinds) + 1);
        }
        let reference = csv::unprotect(cell(&cells, Some(references)));
        let reference = reference.as_str();
        let word = csv::unprotect(cell(&cells, Some(kinds)).trim());
        let word = word.as_str();
        if reference.trim().is_empty() {
            out.problem(row.number, "the row doesn't say which one the label is for", cell(&cells, Some(labels)));
            continue;
        }
        let (kind, own) = if word.is_empty() { (record::guess(reference), true) } else { record::kind_of(word) };
        let mut record = read::new_record(kind, reference, file, row.number);
        if kind == Kind::Other && !word.is_empty() {
            record.word = String::from(word);
        } else if !own {
            record.note("renamed");
        }
        if !uneven.is_empty() {
            record.note(uneven);
        }
        record.origin = csv::unprotect(cell(&cells, origins).trim());
        // A spreadsheet writes these words in capitals.
        match cell(&cells, spendables).trim().to_ascii_lowercase().as_str() {
            "true" => record.spendable = Some(true),
            "false" => record.spendable = Some(false),
            "" => {}
            _ if kind == Kind::Output => record.note("odd-freeze"),
            _ => {}
        }
        if let Ok(Value::Object(members)) = json::parse(&csv::unprotect(cell(&cells, others))) {
            record.extra = members;
        }
        let label = csv::unprotect(cell(&cells, Some(labels)));
        out.entry(record, Some(&label));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read::tests::found;
    use crate::read::tests::open;
    use crate::read::NO_CHOICE;
    use crate::record::tests::ADDRESS;
    use crate::record::tests::TXID;
    use crate::secrets::Words;

    #[test]
    fn a_comma_in_a_label_without_quotation_marks() {
        // BlueWallet's older files, and lists that people type.
        let blue = open(&format!("Date,Transaction ID,Amount (BTC),Memo\n2023-01-01,{TXID},0.1,Rent, May and June\n2023-01-01,{TXID},0.1,Plain,,\n"));
        assert_eq!(found(&blue), vec![(Kind::Tx, "Rent, May and June"), (Kind::Tx, "Plain")]);
        assert_eq!((blue.records[0].notes.clone(), blue.records[1].notes.len()), (vec!["commas"], 0));
        let list = open(&format!("{TXID},Rent, May\n{ADDRESS},Dave\n{ADDRESS},Sam\n"));
        assert_eq!((found(&list)[0], list.records[0].notes.clone()), ((Kind::Tx, "Rent, May"), vec!["commas"]));
        // With other columns, it is where the ID is then in its place, and a person is asked to look unless there is
        // a space after the comma, which other values don't have.
        let one = |text: String| {
            let out = open(&text);
            assert_eq!((out.count, out.records.len()), (1, 1), "{text}");
            (out.records[0].reference.clone(), out.records[0].label.clone().unwrap_or(String::new()), out.records[0].notes.clone())
        };
        let id = String::from(TXID);
        assert_eq!(one(format!("Transaction ID,Label,Amount\n{TXID},Rent, May,0.1\n")), (id.clone(), String::from("Rent, May"), vec!["commas"]));
        assert_eq!(one(format!("Date,Label,Transaction ID\n2025-01-04,Rent, January, and food,{TXID}\n")), (id.clone(), String::from("Rent, January, and food"), vec!["commas"]));
        assert_eq!(one(format!("Date,Txid,Amount,Label\n2023-01-01,{TXID},0,1,Rent\n")), (id.clone(), String::from("1,Rent"), vec!["commas-look"]));
        assert_eq!(one(format!("Txid,Label\n{TXID},Rent,May\n")), (id.clone(), String::from("Rent,May"), vec!["commas"]));
        // An empty value at the end doesn't hide that there was one too many.
        assert_eq!(one(format!("Date,Txid,Label,Amount\n1,{TXID},Rent, May,\n")), (id.clone(), String::from("Rent, May"), vec!["commas"]));
        let ends = open(&format!("Date,Txid,Label,Amount\n1,{TXID},Food,2\n1,{TXID},Rent,May,\n1,{TXID},Car,2\n"));
        assert_eq!((ends.records[1].label.as_deref(), ends.records[1].notes.clone(), ends.records[2].notes.len()), (Some("Rent,May"), vec!["commas-look"], 0));
        let all = open(&format!("Date,Txid,Label,Amount\n1,{TXID},Food,2,\n1,{TXID},Rent,3,\n"));
        assert!(all.records.iter().all(|record| record.notes.is_empty()));
        // A comma before the ID moves both by as much.
        assert_eq!(one(format!("Amount,Txid,Label\n0,1,{TXID},Rent\n")), (id.clone(), String::from("Rent"), vec![]));
        assert_eq!(one(format!("Amount,Txid,Label\n0,1,{TXID},Rent, May\n")), (id.clone(), String::from("Rent, May"), vec!["commas"]));
        // An ID after the label shows where the label ends, whatever comes behind it.
        let ended = open(&format!("Label,Txid,Amount\nRent,May,June,{TXID},0,1\nFood,{TXID},2\nCar,{TXID},0,1\n"));
        assert_eq!(found(&ended), vec![(Kind::Tx, "Rent,May,June"), (Kind::Tx, "Food"), (Kind::Tx, "Car")]);
        assert_eq!(ended.records.iter().map(|record| record.notes.clone()).collect::<Vec<_>>(), vec![vec!["commas"], vec![], vec![]]);
        // An ID in the column of something else, and something else in the column of the IDs.
        let lost = open(&format!("Type,Txid,Date,Label\nsent,{TXID},2026-01-02,Food\n{TXID},2026-01-02,Rent, May\n"));
        assert_eq!((found(&lost), lost.unreadable), (vec![(Kind::Tx, "Food")], 1));
        assert!(lost.problems[0].why.contains("isn't in the column") && lost.problems[0].text.contains("Rent"));
        // A person chose a column with no IDs in it. Each entry is there, for them to see that it's the wrong one.
        let wrong = from_table(&format!("When,Reference,Who\n2026,{TXID},Dave\n2027,{TXID},Sam\n"), 0, &Choice { label: Some(2), reference: Some(0) });
        assert_eq!((found(&wrong), wrong.unreadable), (vec![(Kind::Other, "Dave"), (Kind::Other, "Sam")], 0));
        // A column that isn't there, and one that only some of the rows have.
        let choose = |label: usize, reference: usize| Choice { label: Some(label), reference: Some(reference) };
        let list = format!("Rent,2026-01-02,{TXID}\nFood,2026-01-03,{TXID}\nCar,{TXID}\n");
        assert_eq!(from_table(&list, 0, &choose(0, 4)).refused, "There is no column 5 in this table. It has 3.");
        assert_eq!((found(&from_table(&list, 0, &choose(0, 2))), from_table(&list, 0, &choose(0, 2)).unreadable), (vec![(Kind::Tx, "Rent"), (Kind::Tx, "Food")], 1));
        // The label itself is missing, or something before it, and another value slips into its place.
        let slips = open(&format!("Txid,Type,Label,Height\n{TXID},sent,Food,5\n{TXID},received,Car,6\n{TXID},sent,7\n{TXID},Rent,8\n{TXID},sent,Tea\n"));
        assert_eq!((found(&slips), slips.unreadable), (vec![(Kind::Tx, "Food"), (Kind::Tx, "Car"), (Kind::Tx, "Tea")], 2));
        // A single row, where only the names say what belongs in each column.
        let alone = |text: String| { let out = open(&text); (out.records.first().and_then(|record| record.label.clone()).unwrap_or_default(), out.unreadable, out.refused.is_empty()) };
        assert_eq!(alone(format!("Txid,Date,Amount,Label,Height\n{TXID},2026-01-02,Rent,35513\n")), (String::new(), 1, true));
        assert_eq!(alone(format!("Txid,Height,Date,Label,Amount\n{TXID},5,2026-01-02,Rent,May,\n")), (String::from("Rent,May"), 0, true));
        assert_eq!(alone(format!("Date,Txid,Label,Type,Amount\n{TXID},Rent,sent,-0.25\n")), (String::new(), 0, false));
        assert_eq!(alone(format!("Type,Date,Label,Height,Txid\nsent,Rent,576023,{TXID}\n")), (String::new(), 0, false));
        // One other row doesn't show all the words that a column can have.
        let few = open(&format!("Date,Txid,Height,Label,Type\n2026-01-02,{TXID},7,Food,sent\n2026-01-02,{TXID},Rent,received\n"));
        assert_eq!((found(&few), few.unreadable), (vec![(Kind::Tx, "Food")], 1));
        // A word for a number says more than a new word in a column of a few that come again.
        let known: String = (0..5).map(|at| format!("{at},{TXID},0.1,Food,sent\n")).collect();
        let weighed = open(&format!("Height,Txid,Amount,Label,Type\n{known}9,{TXID},Rent,received\n8,{TXID},0.1,Car,swap\n"));
        assert_eq!((weighed.records.len(), weighed.records[5].label.as_deref(), weighed.unreadable), (6, Some("Car"), 1));
        // One value is missing, and an empty one is there after the label.
        let other = "a".repeat(64);
        let both = open(&format!("Txid,Height,Label,Amount\n{TXID},5,Food,0.1\n{other},Rent,\n{other},6,,\n"));
        assert_eq!((found(&both), both.unreadable, both.blank), (vec![(Kind::Tx, "Food")], 1, 1));
        // Every row lacks a value, and the IDs stand in the column before their own.
        let all = open(&format!("Height,Label,Type,Date,Txid\n5,Rent,2026-01-02,{TXID}\nFood,sent,2026-01-02,{TXID}\n"));
        assert_eq!((all.records.len(), all.refused.contains("none with transaction IDs")), (0, true));
        // The last column can be left out in every row, and another one with a name for it has the addresses.
        let addresses = open(&format!("Address,Label,Txid\n{ADDRESS},Rent\n{ADDRESS},Food\n"));
        assert_eq!((found(&addresses), addresses.unreadable), (vec![(Kind::Addr, "Rent"), (Kind::Addr, "Food")], 0));
        let unknown = open(&format!("When,Reference,Label,Remark\n2026,{TXID},Rent\n2026,{TXID},Food\n"));
        assert_eq!((found(&unknown), unknown.unreadable), (vec![(Kind::Tx, "Rent"), (Kind::Tx, "Food")], 0));
        // With a value missing before it, the only ID can stand in the column of the labels.
        let one = open(&format!("Date,Type,Label,Txid\n2026-01-02,Rent,{TXID}\n"));
        assert_eq!((one.records.len(), one.refused.contains("none with transaction IDs")), (0, true));
        // Two columns with IDs or addresses, of which a row can have one or the other.
        let either = open(&format!("Txid,Address,Label\n{TXID},,Food\n,bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq,Rent\n"));
        assert_eq!((found(&either), either.unreadable), (vec![(Kind::Tx, "Food"), (Kind::Addr, "Rent")], 0));
    }

    #[test]
    fn a_list_without_names_is_as_wide_as_its_ids_and_labels() {
        let other = "a".repeat(64);
        let third = "b".repeat(64);
        let list = open(&format!("{TXID},Rent, January\n{other},Rent, February\n{third},Flowers\n"));
        assert_eq!(found(&list), vec![(Kind::Tx, "Rent, January"), (Kind::Tx, "Rent, February"), (Kind::Tx, "Flowers")]);
        assert_eq!((list.records[0].notes.clone(), list.records[2].notes.len()), (vec!["commas"], 0));
        // Without a space after the comma, somebody should look.
        let close = open(&format!("{TXID},Rent,January\n{other},Rent,February\n{third},Flowers\n"));
        assert_eq!((found(&close)[0], close.records[0].notes.clone()), ((Kind::Tx, "Rent,January"), vec!["commas-look"]));
        assert_eq!((list.notes.clone(), close.notes.clone()), (vec!["lengths"], vec!["lengths"]));
        // The label first, and the ID after it.
        let before = open(&format!("Rent, January,{TXID}\nFlowers,{other}\n"));
        assert_eq!(found(&before), vec![(Kind::Tx, "Rent, January"), (Kind::Tx, "Flowers")]);
        // An ID with a character in it that nobody can see is still the ID.
        let hidden = open(&format!("{{\"\\u200b{TXID}\":\"Rent\",\"{other}\\n\":\"Food\"}}"));
        assert_eq!((found(&hidden), hidden.records[0].reference.as_str()), (vec![(Kind::Tx, "Rent"), (Kind::Tx, "Food")], TXID));
        // A table that is written with a space after every comma has as many columns as it seems to.
        let spaced = open(&format!("{TXID}, Rent\n{other}, Flowers\n"));
        assert_eq!(found(&spaced), vec![(Kind::Tx, "Rent"), (Kind::Tx, "Flowers")]);
        // One short row doesn't make two columns of three.
        let mut three = String::new();
        for n in 0..30 {
            three.push_str(&format!("2026-01-{n},{},Label {n}\n", format!("{n:064x}")));
        }
        three.push_str(&format!("2026-02-01,{TXID}\n"));
        assert_eq!(open(&three).columns.unwrap().names.len(), 3);
        // The first line of a list isn't lost if its ID has a slip.
        let slip = open(&format!("{},Rent for May\n{other},Food\n{third},Car\n", &TXID[..63]));
        assert_eq!((found(&slip)[0], slip.records[0].notes.clone(), slip.count), ((Kind::Tx, "Rent for May"), vec!["bad-tx"], 3));
        let names = open(&format!("What,Which\nFood,{other}\n"));
        assert_eq!((names.notes.clone(), found(&names)), (vec!["first-row"], vec![(Kind::Tx, "Food")]));
    }

    #[test]
    fn a_row_with_a_value_too_few_is_not_one_without_a_label() {
        let out = open(&format!("Date,Txid,Amount,Label\n2025-01-01,{TXID},Rent\n2025-01-01,{TXID},0.1\n2025-01-01,{TXID},,Food\n"));
        assert_eq!((out.unreadable, out.blank, found(&out)), (1, 1, vec![(Kind::Tx, "Food")]));
        assert!(out.problems[0].why.contains("fewer values") && out.problems[0].text.contains("Rent"));
        // With a value missing before it, another one stands in its place, such as the date here.
        let other = "a".repeat(64);
        let shifted = open(&format!("Height,Type,Label,Date,Txid\n5,sent,Rent,2026-01-02,{TXID}\n6,Food,2026-01-02,{other}\n7,sent,Car,2026-01-03,{other}\n"));
        assert_eq!((found(&shifted), shifted.unreadable), (vec![(Kind::Tx, "Rent"), (Kind::Tx, "Car")], 1));
        // From one other row nobody can tell whether a word is a label in the wrong place. The file gets a remark.
        let kinds = open(&format!("Txid,Type,Label\n{TXID},Dave\n{other},sent,Rent\n"));
        assert_eq!((found(&kinds), kinds.unreadable, kinds.blank), (vec![(Kind::Tx, "Rent")], 0, 1));
        assert_eq!(kinds.remark, "Row 2 ends before the column of the labels, so it was read as having none. If it has one, look at that row in your file.");
        // From several it shows which words come again. Those are where they should be.
        let whole = format!("{other},sent,Rent\n").repeat(4);
        let kinds = open(&format!("Txid,Type,Label\n{TXID},Dave\n{other},sent\n{whole}{TXID},swap\n"));
        assert_eq!((kinds.records.len(), kinds.unreadable, kinds.blank), (4, 0, 3));
        assert!(kinds.remark.starts_with("Rows 2 and 8 end before"));
        // With a number after it, it is a label in the wrong place.
        let whole = format!("{other},sent,Rent,5\n").repeat(4);
        let kinds = open(&format!("Txid,Type,Label,Height\n{TXID},Dave,7\n{whole}"));
        assert_eq!((kinds.records.len(), kinds.unreadable, kinds.remark.as_str()), (4, 1, ""));
        // An empty value at the end doesn't hide it.
        let ended = open(&format!("Date,Height,Txid,Label\n2026-01-02,5,{TXID},Rent\n2026-01-02,{other},Food,\n2026-01-02,7,{other},\n"));
        assert_eq!((found(&ended), ended.unreadable, ended.blank), (vec![(Kind::Tx, "Rent")], 1, 1));
        // Empty values that are left out at the end change nothing.
        let ends = open(&format!("Txid,Date,Label,Amount\n{TXID},2026-01-02,Rent,0.1\n{other},2026-01-02,Food\n"));
        assert_eq!((found(&ends), ends.unreadable), (vec![(Kind::Tx, "Rent"), (Kind::Tx, "Food")], 0));
    }

    #[test]
    fn a_sound_row_is_never_called_unreadable() {
        let rows = |head: &str, lines: &[&str]| -> Contents {
            let all: Vec<String> = lines.iter().map(|line| line.replace("ID", TXID)).collect();
            open(&format!("{head}\n{}\n", all.join("\n")))
        };
        let sure = |out: &Contents| out.unreadable == 0 && out.notes.is_empty() && out.records.iter().all(|record| record.notes.is_empty());
        // Names and remarks before an empty label.
        let own = rows("Date,Txid,Counterparty,Label", &["2025-01-01,ID,Dave,", "2025-01-02,ID,Ann,Rent", "2025-01-03,ID,Kim,", "2025-01-04,ID,Lee,", "2025-01-05,ID,Bo,Food", "2025-01-06,ID,Jo,Car", "2025-01-07,ID,Al,Tea"]);
        assert!(sure(&own) && (own.records.len(), own.blank) == (4, 3));
        for (value, is) in [("2024", true), ("-0,25", true), ("1 000", true), ("0.1 BTC", true), ("$5", true), ("2026-01-02T10:00:00Z", true), ("1/2/26 10:00 pm", true), ("-", true), ("3 and 4", false), ("3to", false), ("27\"", false), ("2 rooms", false), ("Rent", false), ("=1", false), ("5 May", false)] {
            assert_eq!(is_figure(value), is, "{value}");
        }
        // Numbers and dates as labels, with an empty value after them.
        let numbers = rows("Txid,Label,Amount", &["ID,2024,", "ID,21,", "ID,3-4,", "ID,50 EUR,", "ID,-,", "ID,Rent,1"]);
        assert!(sure(&numbers) && numbers.records.len() == 6);
        // A word that is new in its column, and one where numbers are.
        let kinds = rows("Height,Txid,Type,Label", &["1,ID,sent,Rent", "2,ID,sent,Food", "3,ID,sent,Car", "4,ID,sent,Tea", "unconfirmed,ID,swap,", "unconfirmed,ID,swap,Bus"]);
        assert!(sure(&kinds) && (kinds.records.len(), kinds.blank) == (5, 1));
        // The same words among the numbers, in rows that Excel cut short.
        let cut = rows("Done,Txid,Height,Label", &["TRUE,ID,1,Rent", "TRUE,ID,2,Food", "TRUE,ID,unconfirmed,", "FALSE,ID,3,", "TRUE,ID,unconfirmed", "FALSE,ID,4"]);
        assert!(sure(&cut) && (cut.records.len(), cut.blank) == (2, 4));
        // A label like a number in such a row could be the number after it.
        let doubt = rows("Txid,Label,Fee", &["ID,Rent,0.1", "ID,Food,", "ID,Car", "ID,-"]);
        assert_eq!((found(&doubt).len(), doubt.unreadable, doubt.records[2].notes.len(), doubt.records[3].notes.clone()), (4, 0, 0, vec!["fewer"]));
        // Excel leaves out the separators at the end of a row where a whole block of rows has nothing after them.
        let excel = rows("Date,Txid,Counterparty,Label", &["2025-01-01,ID,Dave,Rent", "2025-01-02,ID", "2025-01-03,ID"]);
        assert!(sure(&excel) && (excel.records.len(), excel.blank) == (1, 2));
        // There nobody can tell whether the last text is a label. It isn't taken for one, and the file says so.
        let short = rows("Date,Txid,Counterparty,Label", &["2025-01-01,ID,Dave,Rent"].iter().copied().chain(["2025-01-02,ID,Ann"; 8]).collect::<Vec<_>>().as_slice());
        assert_eq!((short.unreadable, short.blank, short.remark.starts_with("Rows 3, 4, 5, 6, 7, 8 and 2 more end before")), (0, 8, true));
        // Columns at the end that are empty in every row.
        let choose = Choice { label: Some(2), reference: Some(1) };
        let ends = from_table(&format!("sent,{TXID},Rent,,Dave,,\n"), 0, &choose);
        assert!(sure(&ends) && ends.records.len() == 1);
        // One row with a number in it makes no column.
        let few = open(&format!("{TXID},Rent\n{TXID},Rent,\n{},3,May\n", "a".repeat(64)));
        assert_eq!((found(&few)[2], few.records[2].notes.clone()), ((Kind::Tx, "3,May"), vec!["commas-look"]));
        // Empty labels in a list without names.
        let list = open(&format!("{TXID},Rent\n{},\n{},Food\n", "a".repeat(64), "b".repeat(64)));
        assert!(sure(&list) && (list.records.len(), list.blank) == (2, 1));
    }

    #[test]
    fn knows_the_columns_by_their_names() {
        let label = |head: &str, row: &str| { let out = open(&format!("{head}\n{}\n", row.replace("ID", TXID).replace("ADDR", ADDRESS))); (out.records.iter().map(|record| (record.kind, record.label.clone().unwrap_or_default())).collect::<Vec<_>>(), out.refused.is_empty()) };
        let rent = |kind: Kind| (vec![(kind, String::from("Rent"))], true);
        for head in ["Date,Tx ID,Address,Label", "Date,Blockchain TXID,Address,Label", "Date,Transaction-ID,Address,My label", "Date,Sent TxID,Address,Label (optional)"] {
            assert_eq!(label(head, "2026,ID,ADDR,Rent"), rent(Kind::Tx), "{head}");
        }
        assert_eq!(label("Date,Blockchain reference,Label", "2026,ID,Rent"), (vec![], false));
        // The number of an output beside the ID says which coin it is.
        let coins = open(&format!("Txid,Vout,Label\n{TXID},0,Rent\n{TXID},1,Food\n{TXID},,Car\n"));
        assert_eq!(coins.records.iter().map(|record| record.reference.clone()).collect::<Vec<_>>(), vec![format!("{TXID}:0"), format!("{TXID}:1"), String::from(TXID)]);
        // A number for each address is no label.
        for head in ["Address,Balance", "address,tx_count", "Address,Total"] {
            assert_eq!(label(head, "ADDR,3"), (vec![], false), "{head}");
        }
        assert!(open(&format!("{ADDRESS},0.3\n")).refused.contains("Choose the column"));
        // Another column that could have labels in it is named.
        let two = open(&format!("Txid,Label,Comment\n{TXID},Rent,for May\n{},,Bought from Dave\n", "a".repeat(64)));
        assert_eq!(two.remark, "The column “Comment” has texts in it too. The labels are only those from “Label”.");
        assert_eq!(open(&format!("Txid,Label,Comment\n{TXID},Rent,\n")).remark, "");
    }

    #[test]
    fn starts_at_the_names() {
        let rows = |separator: &str| format!("Date{separator}Label{separator}Txid{separator}Amount\n2026-01-02{separator}Rent{separator}{TXID}{separator}1\n");
        let rent = vec![(Kind::Tx, "Rent")];
        for (before, separator) in [("sep=;\n", ";"), ("sep=,\r\n", ","), ("\"sep=;\"\n", ";"), ("SEP=\t\n", "\t"), ("My labels\n", ";"), ("My labels\n\n", "\t"), ("Labels,,,\nfrom the old laptop,,,\n", ","), ("", ";")] {
            let out = open(&format!("{before}{}", rows(separator)));
            assert_eq!((found(&out), out.notes.len(), out.unreadable), (rent.clone(), 0, 0), "{before}");
        }
        // The row that a report names is the one that a spreadsheet shows.
        let out = open(&format!("Txid,Label\n{TXID},\"a\nb\nc\"\n{TXID},Rent\n,Food\n"));
        assert_eq!((out.problems[0].place, out.unit), (4, "row"));
    }

    #[test]
    fn each_row_can_have_its_own_kind_of_id() {
        let out = open(&format!("Txid,Address,Label\n{TXID},,Rent\n,{ADDRESS},Dave\n,,Nobody\n"));
        assert_eq!((found(&out), out.unreadable), (vec![(Kind::Tx, "Rent"), (Kind::Addr, "Dave")], 1));
    }

    #[test]
    fn one_quotation_mark_does_not_swallow_the_rows_after_it() {
        let id = |n: usize| format!("{n:064x}");
        let file = format!("Date,Transaction ID,Amount (BTC),Memo\n2023-01-01,{},0.1,\"Big\" Dave\n2023-01-02,{},0.1,\"Joe's, rent\n2023-01-03,{},0.1,Car\n2023-01-04,{},0.1,\"Sam\" and co\n", id(1), id(2), id(3), id(4));
        let out = open(&file);
        assert_eq!(found(&out), vec![(Kind::Tx, "\"Big\" Dave"), (Kind::Tx, "\"Joe's, rent"), (Kind::Tx, "Car"), (Kind::Tx, "\"Sam\" and co")]);
        assert_eq!((out.title.as_str(), out.notes.clone(), out.count), ("BlueWallet transactions (spreadsheet)", vec![], 4));
        assert!(out.records.iter().all(|record| !record.notes.contains(&"marks")));
        // One that never closes isn't a reason to refuse the file.
        let open_end = open(&format!("Txid,Label\n{TXID},\"Rent\n{},Food\n", id(1)));
        assert_eq!((found(&open_end), open_end.notes.clone()), (vec![(Kind::Tx, "\"Rent"), (Kind::Tx, "Food")], vec![]));
        // A mark at the end of a label, with the mark that encloses it.
        let twice = open(&format!("Label,Txid\n\"May, x\"\",{}\n\"Rent, June\",{}\n", id(1), id(2)));
        assert_eq!((found(&twice), twice.records[0].notes.clone()), (vec![(Kind::Tx, "May, x\""), (Kind::Tx, "Rent, June")], vec!["commas", "outer"]));
        // Where the labels stand in marks, those show which value is one.
        let halves = open(&format!("Amount,Label,Txid,Fee\n0.1,\"Food\",{},1\n0,5,\"Rent, May\",{},0,1\n0,5,\"Car\",{},2\n", id(1), id(2), id(3)));
        assert_eq!((found(&halves), halves.records[1].notes.len()), (vec![(Kind::Tx, "Food"), (Kind::Tx, "Rent, May"), (Kind::Tx, "Car")], 0));
        let words = open(&format!("Label,Txid\n\"big\",{}\n\"big\",a b,{}\na b,\"big\",{}\n", id(1), id(2), id(3)));
        assert_eq!(found(&words), vec![(Kind::Tx, "big"), (Kind::Tx, "\"big\",a b"), (Kind::Tx, "a b,\"big\"")]);
        // A number has to have a column that it can belong to.
        let three = open(&format!("Type,Label,Txid\nsent,\"big\",{}\nsent,\"big\",3,{}\n", id(1), id(2)));
        assert_eq!(found(&three), vec![(Kind::Tx, "big"), (Kind::Tx, "\"big\",3")]);
        // Where they don't, the marks in a label that is put together are its own.
        let own = open(&format!("Txid,Label\n{},Food\n{},a b, \"big\"\n{},\"x\", y\n", id(1), id(2), id(3)));
        assert_eq!(found(&own), vec![(Kind::Tx, "Food"), (Kind::Tx, "a b, \"big\""), (Kind::Tx, "\"x\", y")]);
        // A program that puts marks around every value and doubles none.
        let all = open(&format!("\"Txid\",\"Note\",\"Date\"\n\"{}\",\"Monitor 27\"\",\"2025-01-01\"\n\"{}\",\"the \"big\" one\",\"2025-01-01\"\n\"{}\",\"Food\",\"\"\n", id(1), id(2), id(3)));
        assert_eq!((found(&all), all.records[1].notes.clone()), (vec![(Kind::Tx, "Monitor 27\""), (Kind::Tx, "the \"big\" one"), (Kind::Tx, "Food")], vec!["outer"]));
        let last = open(&format!("\"Txid\",\"Label\"\n\"{}\",\"Monitor 27\"\"\n\"{}\",\"Food\"\n\"{}\",\"Car\n", id(1), id(2), id(3)));
        assert_eq!((found(&last), last.records[2].notes.clone()), (vec![(Kind::Tx, "Monitor 27\""), (Kind::Tx, "Food"), (Kind::Tx, "\"Car")], vec!["marks"]));
        // Two marks far apart that belong to two labels, with a whole row between them, or none.
        let far = open(&format!("Txid,Label\n{},\"Rent\n{},Food\n{},Car\"\n", id(1), id(2), id(3)));
        assert_eq!(found(&far), vec![(Kind::Tx, "\"Rent"), (Kind::Tx, "Food"), (Kind::Tx, "Car\"")]);
        let near = open(&format!("Txid,Label\n{},\"Rent\n{},Food\"\n{},Car\n", id(1), id(2), id(3)));
        assert_eq!((near.records.len(), near.records[0].notes.clone()), (2, vec!["hiding", "breaks"]));
        // Addresses in a label, one on each line.
        let list = open(&format!("Txid,Label\n{TXID},\"Paid to\n{ADDRESS},\n{ADDRESS}\"\n{},\"Rent\nMay\"\n", id(1)));
        assert_eq!((found(&list), list.records[0].notes.clone()), (vec![(Kind::Tx, format!("Paid to {ADDRESS}, {ADDRESS}").as_str()), (Kind::Tx, "Rent May")], vec!["breaks"]));
        // A real line break in a label is still one, also with an address after it.
        let address = open(&format!("Txid,Label\n{TXID},\"Rent\nto {ADDRESS}\"\n{},Food\n", id(1)));
        assert_eq!((found(&address), address.notes.len()), (vec![(Kind::Tx, format!("Rent to {ADDRESS}").as_str()), (Kind::Tx, "Food")], 0));
        let real = open(&format!("Txid,Label\n{TXID},\"Rent\nfor May\"\n{},Food\n", id(1)));
        assert_eq!((found(&real), real.notes.len()), (vec![(Kind::Tx, "Rent for May"), (Kind::Tx, "Food")], 0));
    }

    #[test]
    fn nunchuks_and_lianas_own_marks() {
        let other = "a".repeat(64);
        // Nunchuk writes a backslash before a quotation mark and before a backslash.
        let nunchuk = open(&format!("txid,fee,amount,height,memo\n{TXID},1,2,3,\"backup in C:\\\\\"\n{other},1,2,3,\"the \\\"big\\\" one, \\\\\"\n"));
        assert_eq!(found(&nunchuk), vec![(Kind::Tx, "backup in C:\\"), (Kind::Tx, "the \"big\" one, \\")]);
        let line = |label: &str, id: &str| format!("2025-01-01 10:00:00,{label},-0.01,0.00001,{id},800000\n");
        for (written, label) in [
            ("\"monitor 27\"\"", "monitor 27\""),
            ("\"the \"big\" one\"", "the \"big\" one"),
            ("\"27\" monitor\"", "27\" monitor"),
            ("\"Rent, May\"", "Rent, May"),
            ("\"\"quoted\"\"", "\"quoted\""),
            ("\"a, \"b\", c\"", "a, \"b\", c"),
            // Saved again by a spreadsheet.
            ("Rent", "Rent"),
            ("\"say \"\"hi\"\" now\"", "say \"hi\" now"),
        ] {
            let liana = open(&format!("Date,Label,Value,Fee,Txid,Block\n{}{}{}", line(written, TXID), line("", &"b".repeat(64)), line("\"Food\"", &other)));
            assert_eq!((found(&liana), liana.blank, liana.count), (vec![(Kind::Tx, label), (Kind::Tx, "Food")], 1, 3), "{written}");
            assert_eq!((liana.title.as_str(), liana.notes.len()), ("Liana transactions (spreadsheet)", 0));
        }
    }

    #[test]
    fn the_tools_own_table_after_somebody_took_the_marks_out() {
        let out = open(&format!("type,ref,label\ntx,{TXID},Rent, May and June\n"));
        assert_eq!((found(&out), out.records[0].notes.clone()), (vec![(Kind::Tx, "Rent, May and June")], vec!["commas"]));
        let whole = open(&format!("type,ref,label,origin,spendable,other\noutput,{TXID}:0,Rent, May,,false,\noutput,{TXID}:1,Rent,May,\"wpkh([d34db33f/84h/0h/0h])\",false,\n"));
        assert_eq!((whole.records[0].label.as_deref(), whole.records[0].spendable, whole.records[0].notes.clone()), (Some("Rent, May"), Some(false), vec!["commas"]));
        assert_eq!((whole.records[1].label.as_deref(), whole.records[1].spendable, whole.records[1].notes.clone()), (Some("Rent,May"), Some(false), vec!["commas-look"]));
        // With a comma in another column, only the label's own place is sure.
        let other = open(&format!("type,ref,label,origin,spendable,other\noutput,{TXID}:0,Rent,wsh(sortedmulti(2,[aaaaaaaa/48h],[bbbbbbbb/48h])),false,\n"));
        assert_eq!((other.records[0].label.as_deref(), other.records[0].spendable, other.records[0].notes.clone()), (Some("Rent"), None, vec!["uneven"]));
    }

    #[test]
    fn a_table_that_is_too_wide_or_too_long_is_no_trap() {
        let wide = format!("a{}\n{}", ",".repeat(99_999), "b\n".repeat(100_000));
        assert!(open(&wide).refused.contains("more than 300 columns"));
        let mut many = String::new();
        for n in 0..8000 {
            many.push_str(&format!("{{\"type\":\"tx\",\"ref\":\"{TXID}\",\"label\":\"x\""));
            for k in 0..58 {
                many.push_str(&format!(",\"d{n}-{k}\":1"));
            }
            many.push_str("}\n");
        }
        assert_eq!(crate::merge::merge(&open(&many).records)[0].record.extra.len(), 64);
        assert!(open("\u{0}").refused.contains("isn't a text file"));
        assert!(read::read(b"\xd0\xcf\x11\xe0\xa1\xb1", 0, &NO_CHOICE, &Words::new()).refused.contains("older Excel"));
    }

    #[test]
    fn reads_the_spreadsheets_of_wallets() {
        let electrum = open(&format!(
            "oc_transaction_hash,ln_payment_hash,label,confirmations,amount_chain_bc,amount_lightning_bc,fiat_value,network_fee_bc,fiat_fee,timestamp\n{TXID},,\"Rent, May\",120,-0.01,0,,0.00001,,2026-05-01 10:00\n,{TXID},Zap,1,0,0.0001,,0,,2026-05-02 10:00\n{TXID},,,5,0.1,0,,0,,2026-05-03 10:00\n"
        ));
        assert_eq!((electrum.title.as_str(), electrum.blank, found(&electrum)), ("Electrum history (spreadsheet)", 1, vec![(Kind::Tx, "Rent, May")]));
        assert_eq!(electrum.problems.iter().map(|problem| problem.why.as_str()).collect::<Vec<&str>>(), vec![read::LIGHTNING]);
        let sparrow = open(&format!("Date (UTC),Label,Value,Balance,Fee,Txid\n2026-05-01 10:00:00,Dave,0.1,0.1,,{TXID}\n"));
        assert_eq!((sparrow.title.as_str(), found(&sparrow)), ("Sparrow transactions (spreadsheet)", vec![(Kind::Tx, "Dave")]));
        let coins = open(&format!("Date (UTC),Output,Address,Label,Value\n2026-05-01,{TXID}:1,{ADDRESS},change,0.2\n"));
        assert_eq!((coins.title.as_str(), found(&coins)), ("Sparrow coins (spreadsheet)", vec![(Kind::Output, "change")]));
        let addresses = open(&format!("Index,Payment Address,Derivation,Label\n0,{ADDRESS},m/84'/0'/0'/0/0,Dave\n1,{ADDRESS},m/84'/0'/0'/0/1,\n"));
        assert_eq!((addresses.title.as_str(), found(&addresses), addresses.blank), ("Sparrow addresses (spreadsheet)", vec![(Kind::Addr, "Dave")], 1));
        let trezor = open(&format!(
            "Timestamp,Date,Time,Type,Transaction ID,Fee,Fee unit,Address,Label,Amount,Amount unit,Fiat (USD),Other\n1,5/1/2026,10:00,SENT,{TXID},0.1,BTC,{ADDRESS},'+61 for Dave,1,BTC,1,\n"
        ));
        assert_eq!((trezor.title.as_str(), found(&trezor)), ("Trezor Suite transactions (spreadsheet)", vec![(Kind::Tx, "+61 for Dave")]));
        let bitbox = open(&format!(
            "Time,Type,Amount,Unit,Fee,Fee Unit,Address,Transaction ID,Historical value,Historical value currency,Note\n2026-05-01T10:00:00Z,sent,1000,satoshi,10,satoshi,{ADDRESS},{TXID},,,Dave\n"
        ));
        assert_eq!((bitbox.title.as_str(), found(&bitbox)), ("BitBoxApp transactions (spreadsheet)", vec![(Kind::Tx, "Dave")]));
        let nunchuk = open(&format!("txid,fee,amount,height,memo\n{TXID},5,100,800000,\"the \\\"big\\\" one, May\"\n"));
        assert_eq!((nunchuk.title.as_str(), found(&nunchuk)), ("Nunchuk transactions (spreadsheet)", vec![(Kind::Tx, "the \"big\" one, May")]));
        let blue = open(&format!("Date,Transaction ID,Type,Amount (BTC),Memo,Status,Block Hash,Description\n2026-05-01,{TXID},sent,-0.1,'=1+1,ok,00,x\n"));
        assert_eq!((blue.title.as_str(), found(&blue)), ("BlueWallet accounting (spreadsheet)", vec![(Kind::Tx, "=1+1")]));
        let blockstream = open(&format!("\"time\",\"account\",\"account_id\",\"description\",\"txhash\",\"memo\"\n\"1\",\"a\",\"b\",\"c\",\"{TXID}\",\"\t'+61\"\n"));
        assert_eq!((blockstream.title.as_str(), found(&blockstream)), ("Blockstream App transactions (spreadsheet)", vec![(Kind::Tx, "+61")]));
        let zeus = open(&format!("Transaction Hash,Amount (sat),Total Fees (sat),Note,Timestamp\n\"{TXID}\",\"5\",\"1\",\"Dave\",\"x\"\n"));
        assert_eq!((zeus.title.as_str(), found(&zeus)), ("Zeus transactions (spreadsheet)", vec![(Kind::Tx, "Dave")]));
        let specter = open(&format!("Index,Address,Type,Label,Used,UTXO,Amount (BTC)\n0,{ADDRESS},receive,Address #0,No,0,0\n1,{ADDRESS},receive,Dave,No,0,0\n"));
        assert_eq!((specter.title.as_str(), found(&specter), specter.blank), ("Specter addresses (spreadsheet)", vec![(Kind::Addr, "Dave")], 1));
    }

    #[test]
    fn a_label_in_bitcoin_core_goes_with_an_address_only_if_money_came_in() {
        let text = format!(
            "\"Confirmed\",\"Date\",\"Type\",\"Label\",\"Address\",\"Amount (BTC)\",\"ID\"\n\"true\",\"2026-05-01T10:00:00\",\"Received with\",\"Dave\",\"{ADDRESS}\",\"0.1\",\"{TXID}\"\n\"true\",\"2026-05-02T10:00:00\",\"Sent to\",\"Rent\",\"{ADDRESS}\",\"-0.1\",\"{TXID}\"\n\"true\",\"2026-05-02T10:00:00\",\"Sent to\",\"Old\",\"(n/a)\",\"0.1\",\"{TXID}\"\n"
        );
        let core = open(&text);
        assert_eq!((core.title.as_str(), found(&core)), ("Bitcoin Core transactions (spreadsheet)", vec![(Kind::Addr, "Dave"), (Kind::Tx, "Rent"), (Kind::Tx, "Old")]));
        assert_eq!(core.columns.as_ref().map(|columns| (columns.label, columns.reference, columns.names.len())), Some((Some(3), None, 7)));
        // Somebody can choose, and then every row does the same.
        let chosen = read::read(text.as_bytes(), 0, &Choice { label: None, reference: Some(6) }, &Words::new());
        assert_eq!(found(&chosen), vec![(Kind::Tx, "Dave"), (Kind::Tx, "Rent"), (Kind::Tx, "Old")]);
    }

    #[test]
    fn reads_other_tables() {
        let book = open(&format!("\"Label\",\"Address\"\n\"Dave\",\"{ADDRESS}\"\n\"\",\"{ADDRESS}\"\n"));
        assert_eq!((book.records.len(), book.blank, book.records[0].kind), (1, 1, Kind::Addr));
        let bare = open(&format!("{TXID},Coffee\n{ADDRESS},Dave\n"));
        assert_eq!((bare.title.as_str(), found(&bare)), ("A list of IDs or addresses with their labels", vec![(Kind::Tx, "Coffee"), (Kind::Addr, "Dave")]));
        // Bitcoin Core in German. What the columns hold says whose table it is.
        let german = open(&format!("Bestätigt;Datum;Typ;Bezeichnung;Adresse;Betrag (BTC);ID\ntrue;2026-05-01;Empfangen;Miete;{ADDRESS};0,1;{TXID}\n"));
        assert_eq!((found(&german), german.title.as_str()), (vec![(Kind::Addr, "Miete")], "Bitcoin Core transactions (spreadsheet)"));
        // No name that is known: a person says which column has the labels.
        let odd = format!("When,Reference,Who\n2026,{TXID},Dave\n");
        let asked = open(&odd);
        assert!(asked.refused.contains("Choose the column") && asked.records.is_empty());
        assert_eq!(asked.columns.map(|columns| (columns.names, columns.label, columns.reference)), Some((vec![String::from("When"), String::from("Reference"), String::from("Who")], None, Some(1))));
        let told = read::read(odd.as_bytes(), 0, &Choice { label: Some(2), reference: None }, &Words::new());
        assert_eq!((told.refused.as_str(), found(&told)), ("", vec![(Kind::Tx, "Dave")]));
    }
}
