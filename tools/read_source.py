#!/usr/bin/env python3
"""Keeps the record of sources, site/sources.csv.

Nearly every source of this site is a file of a wallet's own source code, at one commit, so that anyone can
see the very lines that a page rests on. A page is published only once each of its sources has a day and a hash
in the record.

  python3 tools/read_source.py add KEY OWNER/REPOSITORY COMMIT PATH --title TITLE --publisher NAME --covers TEXT --again YYYY-MM-DD [--date YYYY-MM-DD]
      Gets the file at that commit, keeps a copy in .sources/, which isn't committed, and writes the day of
      the reading, the hash and the day of the next one into the record. Do it once the file has been read
      and compared with the pages.

  python3 tools/read_source.py check
      Gets every file of the record again. It refuses one whose hash has changed, which can't happen to a
      file at a commit, and says which files read differently in the newest source: those are the ones to
      read again. A source whose title ends in ", version X" is an old one on purpose, and isn't compared.

Nothing here decides whether a page agrees with a source. A person or an assistant does that.
"""
import argparse
import csv
import datetime
import hashlib
import pathlib
import re
import sys
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RECORD = ROOT / "site" / "sources.csv"
COPIES = ROOT / ".sources"
FIELDS = ["key", "publisher", "title", "address", "document", "read", "again", "sha256", "covers"]


def fetch(url):
    with urllib.request.urlopen(url, timeout=60) as answer:
        return answer.read()


def load():
    if not RECORD.exists():
        return []
    with RECORD.open(encoding="utf-8", newline="") as file:
        return list(csv.DictReader(file))


def save(rows):
    with RECORD.open("w", encoding="utf-8", newline="") as file:
        writer = csv.DictWriter(file, FIELDS, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def add(args):
    today = datetime.datetime.now(datetime.timezone.utc).date()
    date = datetime.date.fromisoformat(args.date) if args.date else today
    again = datetime.date.fromisoformat(args.again)
    if date > today or again <= date:
        sys.exit("the day of the reading can't be in the future, and the next one has to be after it")
    if not re.fullmatch(r"[0-9a-f]{40}", args.commit):
        sys.exit("give the whole commit, so that the file can never change")
    raw = f"https://raw.githubusercontent.com/{args.repository}/{args.commit}/{args.path}"
    data = fetch(raw)
    COPIES.mkdir(exist_ok=True)
    (COPIES / args.key).write_bytes(data)
    row = {
        "key": args.key,
        "publisher": args.publisher,
        "title": args.title,
        "address": f"https://github.com/{args.repository}/blob/{args.commit}/{args.path}",
        "document": raw,
        "read": date.isoformat(),
        "again": again.isoformat(),
        "sha256": hashlib.sha256(data).hexdigest(),
        "covers": args.covers,
    }
    rows = [other for other in load() if other["key"] != args.key] + [row]
    save(rows)
    print(f"{args.key}: {len(data)} bytes, {row['sha256']}")


def check():
    failed = False
    for row in load():
        kept = hashlib.sha256(fetch(row["document"])).hexdigest()
        if kept != row["sha256"]:
            failed = True
            print(f"{row['key']}: the file at that commit isn't the one that was read")
            continue
        if re.search(r", version [0-9.]+$", row["title"]):
            print(f"{row['key']}: an old version, and still as it was read")
            continue
        newest = re.sub(r"(githubusercontent\.com/[^/]+/[^/]+)/[0-9a-f]{40}/", r"\1/HEAD/", row["document"])
        try:
            same = hashlib.sha256(fetch(newest)).hexdigest() == row["sha256"]
        except urllib.error.HTTPError as error:
            print(f"{row['key']}: not at its place any more in the newest source ({error.code})")
            continue
        due = datetime.date.today().isoformat() > row["again"]
        print(f"{row['key']}: {'the same in the newest source' if same else 'CHANGED since it was read'}{', and due to be read again' if due else ''}")
    sys.exit(1 if failed else 0)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    adding = commands.add_parser("add")
    for name in ["key", "repository", "commit", "path"]:
        adding.add_argument(name)
    for name in ["title", "publisher", "covers", "again"]:
        adding.add_argument(f"--{name}", required=True)
    adding.add_argument("--date")
    commands.add_parser("check")
    args = parser.parse_args()
    add(args) if args.command == "add" else check()


if __name__ == "__main__":
    main()
