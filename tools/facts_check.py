#!/usr/bin/env python3
"""Holds the pages to the tool: what they say of each wallet has to be what the tool does for it.

The tool's rules for each wallet stand in ferry/src/wallets.rs, and the pages' facts in site/facts.conf,
site/data/wallets.csv and the pages themselves. This script reads all of them and compares:

  - the version of each wallet;
  - what the table says that an import takes, with the kinds that the tool writes for that wallet;
  - the wallets that the tool offers on its page, with those in the rules, and that each has its own steps;
  - the wallets that the front page and the guide on moving labels name for each kind of label, with the table;
  - the numbers that the pages give in words, such as "seventeen wallets", with the table;
  - that every wallet of the table has a page.

Usage: python3 tools/facts_check.py
"""
import csv
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
WORDS = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty".split()
# What the table calls each kind of the rules.
KINDS = {"Tx": "transactions", "Addr": "addresses", "Input": "inputs", "Output": "coins", "Xpub": "keys"}
# The wallet's name in the table for each key of the rules, and what its fact is called.
NAMES = {
    "sparrow": ("Sparrow", "sparrow"),
    "electrum": ("Electrum", "electrum"),
    "bitbox": ("BitBoxApp", "bitbox"),
    "keeper": ("Bitcoin Keeper", "keeper"),
    "safe": ("Bitcoin Safe", "safe"),
    "bluewallet": ("BlueWallet", "bluewallet"),
    "cove": ("Cove", "cove"),
    "nunchuk": ("Nunchuk", "nunchuk"),
    "specter": ("Specter Desktop", "specter"),
    "trezor": ("Trezor Suite", "trezor"),
}


def main():
    problems = []
    rules = (ROOT / "ferry/src/wallets.rs").read_text()
    facts = dict(line.split(": ", 1) for line in (ROOT / "site/facts.conf").read_text().splitlines() if ": " in line and not line.startswith("#"))
    with open(ROOT / "site/data/wallets.csv", newline="") as file:
        table = {row["Wallet"]: row for row in csv.DictReader(file)}
    markup = (ROOT / "site/tool/tool.html").read_text()
    pages = {path.stem: path.read_text() for path in (ROOT / "site/pages/wallets").glob("*.md")}

    keys = re.findall(r'(?m)^        key: (?:"(\w+)"|(ANY|TABLE)),', rules)
    keys = [word or {"ANY": "standard", "TABLE": "table"}[name] for word, name in keys]
    if re.findall(r'name="target" value="(\w+)"', markup) != keys:
        problems.append("the wallets on the tool's page aren't those of the rules, in the same order")
    if re.findall(r'data-to="(\w+)"', markup) != keys:
        problems.append("the tool's page doesn't have the next steps for each wallet of the rules")
    for block in re.findall(r"Wallet \{\n(.*?)\n    \}", rules, re.S):
        key = re.search(r'key: "(\w+)"', block)
        if not key:
            continue
        name, fact = NAMES[key[1]]
        version = re.search(r'version: "([^"]*)"', block)[1]
        if facts.get(fact) != version or version not in table[name]["Version"]:
            problems.append(f"{name}: the tool follows version {version}, and the pages have {facts.get(fact)} and '{table[name]['Version']}'")
        taken = table[name]["Takes"]
        used = {KINDS[kind] for kind in re.findall(r"Kind::(\w+)", re.search(r"uses: &\[(.*?)\]", block, re.S)[1]) if kind in KINDS}
        said = {word for word in KINDS.values() if re.search(rf"\b{word}\b", taken)}
        # The BitBoxApp takes the label of a wallet's key as the name of the account. Specter puts a transaction's on its addresses.
        said |= {"keys"} if "accounts" in taken else set()
        used -= {"transactions"} if key[1] == "specter" else set()
        if used != said:
            problems.append(f"{name}: the tool writes labels on {sorted(used)}, and the table says '{taken}'")

    # A wallet without a page, or a page without a row.
    slug = lambda name: name.lower().replace(" ", "-")
    paged = {stem for stem in pages if stem != "index"}
    rows = {{"wasabi-wallet": "wasabi"}.get(slug(name), slug(name)) for name in table}
    if paged != rows:
        problems.append(f"the table and the pages differ by {sorted(paged ^ rows)}")

    # The numbers in words.
    exports = sum("BIP 329" in row["Export"] for row in table.values())
    imports = sum("BIP 329" in row["Import"] for row in table.values())
    front, listing, guide = (ROOT / "site/pages/index.md").read_text(), pages["index"], (ROOT / "site/pages/guides/bip-329.md").read_text()
    for where, text, wanted in [
        ("index.md", front, f"A table of {WORDS[len(table)]}"),
        ("wallets/index.md", listing, f"Of the {WORDS[len(table)]} wallets here, {WORDS[exports]} can export labels as a BIP 329 file, and {WORDS[imports]} can import one."),
        ("wallets/index.md", listing, f"A table of {WORDS[len(table)]} Bitcoin wallets"),
        ("README.md", (ROOT / "README.md").read_text().replace("\n", " "), f"a page for each of {WORDS[len(table)]} wallets"),
        ("guides/bip-329.md", guide, f"Of the {WORDS[len(table)]} wallets that were read for this site, these {WORDS[imports]} can both write and read such a file: "),
        ("guides/join-label-files.md", (ROOT / "site/pages/guides/join-label-files.md").read_text(), f"Of the {WORDS[exports]} wallets that write such files"),
    ]:
        if wanted not in text:
            problems.append(f"{where}: by the table it should say '{wanted}'")

    # The guide on the format names the wallets that use it.
    names = lambda text: {name.removeprefix("the ") for name in re.split(r", | and ", text)}
    both, only = re.search(r"such a file: ([^.]+)\. ([^.]+) can write one, but not read one\.", guide).groups()
    for said, wanted in [
        (names(both), {name for name, row in table.items() if "BIP 329" in row["Export"] and "BIP 329" in row["Import"]}),
        (names(only), {name for name, row in table.items() if "BIP 329" in row["Export"] and "BIP 329" not in row["Import"]}),
    ]:
        if said != wanted:
            problems.append(f"guides/bip-329.md: the wallets that use the format differ from the table by {sorted(said ^ wanted)}")

    # The front page names every wallet that the tool makes a file for, and the guide names those for each kind.
    offered = front[front.index("- It makes the file for the wallet") :].split("\n")[0]
    guide = (ROOT / "site/pages/guides/move-labels.md").read_text()
    for name, _ in NAMES.values():
        if name not in offered:
            problems.append(f"index.md doesn't say that the tool makes a file for {name}")
    for kind in ("transactions", "addresses", "coins"):
        said = set(re.search(rf"(?m)^\| {kind} \| (.*) \|$", guide)[1].split(", "))
        wanted = {name for name, _ in NAMES.values() if re.search(rf"\b{kind}\b", table[name]["Takes"])}
        if said != wanted:
            problems.append(f"guides/move-labels.md: labels on {kind} differ from the table by {sorted(said ^ wanted)}")

    for problem in problems:
        print("PROBLEM:", problem)
    print(f"{len(table)} wallets compared with the tool's rules; {len(problems)} problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
