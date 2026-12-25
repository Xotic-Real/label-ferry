// Some of what the program and the page share is only used by the page.
#![allow(dead_code)]

mod address;
mod csv;
mod json;
mod merge;
mod read;
mod record;
mod secrets;
mod session;
mod sha256;
mod table;
mod text;
mod wallets;
mod write;

use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;

use read::Choice;

/// The usage, up to the list of wallets and after it.
const USAGE: [&str; 2] = [
    "label-ferry: move, mend and join Bitcoin wallet labels

usage:
  label-ferry FILE...
      Says what is in each file, and changes nothing.
  label-ferry FILE... --to WALLET --out FILE [--report FILE] [--origin keep|drop] [--only NOTE]
      Joins the labels of all the files and writes them as a file for WALLET, which is one of
",
    "
options:
  --report FILE     write what became of every label, with the reason for each that isn't in the file
  --origin WHAT     keep or drop the note of which wallet each label came from. Sparrow skips a label that
                    names a wallet with other keys, so the note is only kept if there are several wallets
  --only NOTE       write only the labels of one wallet or account, by that note as it stands in the file, such as
                    wpkh([d34db33f/84h/0h/1h]). A label without a note comes along, since nobody can tell
  --columns L,R     in a spreadsheet, the labels are in column L and what they belong to in column R,
                    counted from 1; R can be left out
  --replace         write over a file that is there already

It reads the label files and the spreadsheets of the usual wallets, every file that follows BIP 329, and your
own spreadsheets. A file with recovery words or a private key in it is refused. Nothing is sent anywhere.
",
];

fn usage() -> String {
    let mut out = String::from(USAGE[0]);
    for wallet in wallets::WALLETS {
        let what = match wallet.key {
            wallets::ANY => String::from("any other wallet that reads the standard format (BIP 329)"),
            wallets::TABLE => String::from("a spreadsheet, which label-ferry can read back"),
            _ => format!("{}, by the rules of version {}", wallet.name.trim_start_matches("the "), wallet.version),
        };
        out.push_str(&format!("        {:<11}{what}\n", wallet.key));
    }
    out.push_str(USAGE[1]);
    out
}

/// What the command line asks for.
struct Asked {
    files: Vec<String>,
    to: String,
    out: String,
    report: String,
    /// Whether to keep the note of which wallet a label came from, if that was said.
    origin: Option<bool>,
    /// The wallet whose labels are wanted, or nothing for all.
    only: String,
    replace: bool,
    choice: Choice,
}

fn columns_of(text: &str) -> Option<Choice> {
    let mut parts = text.split(',');
    let label = parts.next().unwrap_or("").trim().parse::<usize>().ok()?;
    let reference = match parts.next() {
        Some(part) => Some(part.trim().parse::<usize>().ok()?.checked_sub(1)?),
        None => None,
    };
    Some(Choice { label: Some(label.checked_sub(1)?), reference })
}

fn asked(args: &[String]) -> Result<Asked, String> {
    let mut asked = Asked {
        files: Vec::new(),
        to: String::new(),
        out: String::new(),
        report: String::new(),
        origin: None,
        only: String::new(),
        replace: false,
        choice: read::NO_CHOICE,
    };
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--replace" => asked.replace = true,
            "--to" | "--out" | "--report" | "--columns" | "--origin" | "--only" => {
                if i + 1 >= args.len() {
                    return Err(format!("{arg} needs a value after it"));
                }
                i += 1;
                let value = args[i].clone();
                match arg {
                    "--to" => asked.to = value,
                    "--out" => asked.out = value,
                    "--report" => asked.report = value,
                    "--only" => asked.only = value,
                    "--origin" if value == "keep" || value == "drop" => asked.origin = Some(value == "keep"),
                    "--origin" => return Err(format!("--origin takes keep or drop, not '{value}'")),
                    _ => match columns_of(&value) {
                        Some(choice) => asked.choice = choice,
                        None => return Err(format!("--columns takes one or two numbers from 1 up, like 4,7, not '{value}'")),
                    },
                }
            }
            _ if arg.starts_with("--") => return Err(format!("'{arg}' isn't an option")),
            _ => asked.files.push(args[i].clone()),
        }
        i += 1;
    }
    if asked.files.is_empty() {
        return Err(String::from("name a file of labels"));
    }
    if asked.to.is_empty() != asked.out.is_empty() {
        return Err(String::from("--to and --out go together"));
    }
    if asked.to.is_empty() && !asked.report.is_empty() {
        return Err(String::from("--report needs --to and --out"));
    }
    if !asked.to.is_empty() && wallets::find(&asked.to).is_none() {
        let known: Vec<&str> = wallets::WALLETS.iter().map(|wallet| wallet.key).collect();
        return Err(format!("'{}' isn't one of {}", asked.to, known.join(", ")));
    }
    Ok(asked)
}

/// Says something. Whoever reads it may have stopped, as `head` does, and that is no reason to fail.
fn say(words: &str) {
    let _ = std::io::stdout().write_all(words.as_bytes());
}

/// Where a path leads, so that two ways of writing the same place can be compared. A file that isn't there yet
/// is taken by its folder.
fn place_of(path: &str) -> PathBuf {
    let whole = Path::new(path);
    if let Ok(place) = std::fs::canonicalize(whole) {
        return place;
    }
    let folder = match whole.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    match (std::fs::canonicalize(folder), whole.file_name()) {
        (Ok(folder), Some(name)) => folder.join(name),
        _ => PathBuf::from(path),
    }
}

/// Refuses to write where one of the files comes from, where the other new file goes, or over a file that is
/// there, unless that last one was asked for. It looks at both places before anything is written.
fn check_places(asked: &Asked) -> Result<(), String> {
    let read: Vec<PathBuf> = asked.files.iter().map(|path| place_of(path)).collect();
    for path in [&asked.out, &asked.report] {
        if path.is_empty() {
            continue;
        }
        if read.contains(&place_of(path)) {
            return Err(format!("{path} is one of the files being read: choose another name"));
        }
        if !asked.replace && Path::new(path.as_str()).exists() {
            return Err(format!("{path} is there already: choose another name, or add --replace to write over it"));
        }
    }
    if !asked.report.is_empty() && place_of(&asked.out) == place_of(&asked.report) {
        return Err(String::from("--out and --report are the same file: give the report another name"));
    }
    Ok(())
}

/// Writes a file. The text goes into a new file beside it, which then takes the name. So nothing is lost if the disk is
/// full, and a file that has a second name somewhere else keeps its contents under that one.
fn put(path: &str, text: &str) -> Result<(), String> {
    let part = format!("{path}.part");
    let written = match std::fs::OpenOptions::new().write(true).create_new(true).open(&part) {
        Ok(mut file) => file.write_all(text.as_bytes()),
        Err(why) => return Err(format!("{part} can't be written: {why}")),
    };
    let done = match written {
        Ok(()) => std::fs::rename(&part, path),
        Err(why) => Err(why),
    };
    match done {
        Ok(()) => Ok(()),
        Err(why) => {
            let _ = std::fs::remove_file(&part);
            Err(format!("{path} can't be written: {why}"))
        }
    }
}

fn run(asked: &Asked) -> Result<bool, String> {
    let mut session = session::Session::new();
    let mut all_read = true;
    for path in &asked.files {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(why) => return Err(format!("{path} can't be read: {why}")),
        };
        let contents = session.open(path, bytes, asked.choice);
        if let Some(found) = &contents.secret {
            let (what, todo) = found.words_for();
            return Err(format!("{path} {what} Nothing was written.\n{todo}"));
        }
        all_read = all_read && contents.refused.is_empty();
    }
    for (name, sentence, notes) in session.sentences() {
        say(&format!("{name}: {sentence}\n"));
        for note in notes {
            say(&format!("  {note}\n"));
        }
    }
    if !asked.to.is_empty() {
        if session.is_empty() {
            return Err(String::from("there are no labels to write"));
        }
        if let Some(wallet) = wallets::find(&asked.to) {
            check_places(asked)?;
            let wish = session.wish(wallet, asked.origin, &asked.only);
            let outcome = session.outcome(&wish);
            put(&asked.out, &outcome.written.text)?;
            if !asked.report.is_empty() {
                put(&asked.report, &session.report(&wish, &asked.out))?;
            }
            say(&format!("{}: {} of the {} that were read\n", asked.out, session::counted(outcome.count.saved, "entry", "entries"), outcome.count.read));
            for (code, number) in outcome.behind.iter().chain(outcome.changed.iter()) {
                say(&format!("  {number}: {}\n", record::words_for(code, wallet.name)));
            }
        }
    }
    Ok(all_read)
}

fn main() -> ExitCode {
    let mut args: Vec<String> = Vec::new();
    for arg in std::env::args_os() {
        match arg.into_string() {
            Ok(arg) => args.push(arg),
            Err(arg) => {
                eprintln!("{} has a character in its name that isn't UTF-8: give the file another name first", arg.to_string_lossy());
                return ExitCode::FAILURE;
            }
        }
    }
    let rest = &args[1..];
    if rest.is_empty() || rest.iter().any(|arg| arg == "--help" || arg == "-h") {
        say(&usage());
        return if rest.is_empty() { ExitCode::FAILURE } else { ExitCode::SUCCESS };
    }
    let asked = match asked(rest) {
        Ok(asked) => asked,
        Err(why) => {
            eprintln!("{why}\n\n{}", usage());
            return ExitCode::FAILURE;
        }
    };
    match run(&asked) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(line: &str) -> Result<Asked, String> {
        let args: Vec<String> = line.split_whitespace().map(String::from).collect();
        asked(&args)
    }

    #[test]
    fn understands_the_command_line() {
        let full = ask("a.json b.csv --to electrum --out c.json --report r.txt --origin drop --columns 4,7 --replace").ok().unwrap();
        assert_eq!((full.files.len(), full.to.as_str(), full.out.as_str(), full.report.as_str(), full.origin, full.replace), (2, "electrum", "c.json", "r.txt", Some(false), true));
        assert_eq!(full.choice, Choice { label: Some(3), reference: Some(6) });
        assert_eq!(columns_of("2"), Some(Choice { label: Some(1), reference: None }));
        assert_eq!((columns_of("0"), columns_of("x"), columns_of("1,0"), columns_of("")), (None, None, None, None));
        for (line, why) in [
            ("", "name a file"),
            ("a --to electrum", "go together"),
            ("a --out b", "go together"),
            ("a --report b", "needs --to"),
            ("a --to wallet --out b", "isn't one of sparrow, electrum,"),
            ("a --fast", "isn't an option"),
            ("a --out", "needs a value"),
            ("a --columns 0", "numbers from 1"),
            ("a --origin maybe", "keep or drop"),
        ] {
            assert!(ask(line).err().unwrap().contains(why), "{line}");
        }
    }
}
