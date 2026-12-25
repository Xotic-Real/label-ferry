#!/usr/bin/env python3
"""Gives label-ferry made-up files of labels, whole ones and broken ones, and checks what can be checked without
knowing the right answer: it never crashes, its count adds up, what it writes it can read back unchanged, and
the browser module gives the same bytes as the program. Then it writes tables in the ways that people and careless
programs do, and holds label-ferry to one promise: a label comes through whole, or the report names its row or entry.
Of tables with nothing wrong in them every label has to come through as it is, without a false alarm.

Usage: python3 tools/random_check.py PROGRAM MODULE [ROUNDS] [SEED]

PROGRAM is label-ferry and MODULE is ferry.wasm. It needs Node.js for the module.
"""
import csv
import hashlib
import io
import json
import pathlib
import random
import re
import subprocess
import sys
import tempfile

PROGRAM, MODULE = (str(pathlib.Path(name).resolve()) for name in sys.argv[1:3])
ROUNDS = int(sys.argv[3]) if len(sys.argv) > 3 else 200
chance = random.Random(int(sys.argv[4]) if len(sys.argv) > 4 else 1)
ORIGINS = ["wpkh([d34db33f/84'/0'/0'])", "wpkh([D34DB33F/84h/0h/0h])", "pkh([00000000/44'/0'/0'])"]
TARGETS = ["sparrow", "electrum", "bitbox", "keeper", "safe", "bluewallet", "cove", "nunchuk", "specter", "trezor", "standard", "table"]

# The module, run without a page: it is given the same files and asked for the same thing.
RUNNER = r"""
const fs = require("fs");
const compiled = new WebAssembly.Module(fs.readFileSync(process.argv[2]));
const encoder = new TextEncoder(), decoder = new TextDecoder();
for (const line of fs.readFileSync(0, "utf8").split("\n").filter(Boolean)) {
  const { files, target, only } = JSON.parse(line);
  const ferry = new WebAssembly.Instance(compiled).exports;
  // Making room can move the memory, so it comes first.
  const give = (bytes) => {
    const at = ferry.room(bytes.length);
    new Uint8Array(ferry.memory.buffer, at, bytes.length).set(bytes);
  };
  const answer = () => decoder.decode(new Uint8Array(ferry.memory.buffer, ferry.answer_at(), ferry.answer_size()));
  for (const file of files) {
    const name = encoder.encode(file);
    give(Buffer.concat([name, fs.readFileSync(file)]));
    ferry.open(name.length);
  }
  give(encoder.encode(JSON.stringify({ do: "save", target, only })));
  ferry.ask();
  console.log(answer());
}
"""

BECH32 = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
BASE58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"


def polymod(values):
    check = 1
    for value in values:
        top = check >> 25
        check = (check & 0x1FFFFFF) << 5 ^ value
        for bit, generator in enumerate((0x3B6A57B2, 0x26508E6D, 0x1EA119FA, 0x3D4233DD, 0x2A1462B3)):
            check ^= generator if top >> bit & 1 else 0
    return check


def segwit(version, program):
    """An address of a random program, which no key belongs to."""
    bits = "".join(f"{byte:08b}" for byte in program)
    bits += "0" * (-len(bits) % 5)
    data = [version] + [int(bits[at : at + 5], 2) for at in range(0, len(bits), 5)]
    mark = 1 if version == 0 else 0x2BC830A3
    check = polymod([3, 3, 0, 2, 3] + data + [0] * 6) ^ mark
    return "bc1" + "".join(BECH32[value] for value in data + [check >> 5 * (5 - at) & 31 for at in range(6)])


def base58(payload):
    raw = payload + hashlib.sha256(hashlib.sha256(payload).digest()).digest()[:4]
    number, text = int.from_bytes(raw, "big"), ""
    while number:
        number, rest = divmod(number, 58)
        text = BASE58[rest] + text
    return "1" * (len(raw) - len(raw.lstrip(b"\0"))) + text


def reference(kind):
    some = chance.randbytes
    if kind == "tx":
        return some(32).hex()
    if kind in ("output", "input"):
        return f"{some(32).hex()}:{chance.choice([0, 1, 7, 4294967295])}"
    if kind == "pubkey":
        return chance.choice(["02", "03"]) + some(32).hex()
    if kind == "addr":
        return chance.choice([lambda: segwit(0, some(20)), lambda: segwit(1, some(32)), lambda: base58(b"\0" + some(20)), lambda: base58(b"\5" + some(20))])()
    return "thing"


WORDS = ["Rent", "May", "Dave", "Süß", "日本", "😀", "=1+1", "+61", "-", "@x", "'q'", '"two"', ",", ";", "|", "#3", "a/b", "\\", "<b>", "{}", "null", "0", "e\u0301", "\u200d", "\u202e", "\t", "\n", "\u2028", "\x85"]


def label():
    if chance.random() < 0.02:
        return "x" * chance.choice([255, 256, 1000, 1001, 1025])
    return " ".join(chance.choice(WORDS) for _ in range(chance.randint(1, 6)))


def entries(pool):
    for _ in range(chance.randint(0, 40)):
        if pool and chance.random() < 0.2:
            kind, ref = chance.choice(pool)
        else:
            kind = chance.choices(["tx", "addr", "output", "input", "pubkey", "strange"], [30, 25, 20, 6, 3, 2])[0]
            ref = reference(kind)
            pool.append((kind, ref))
        shown = ref.upper() if chance.random() < 0.08 else f" {ref}\t" if chance.random() < 0.05 else ref[:-1] if chance.random() < 0.03 else ref
        yield kind, shown, label() if chance.random() < 0.9 else chance.choice(["", " ", None])


def made_up(pool):
    """A file of labels in one of the forms that wallets write, and sometimes damaged."""
    form = chance.choice(["lines", "lines", "lines", "electrum", "csv", "sheet", "nunchuk"])
    if form == "lines":
        out = ""
        # As a program for people would lay it out.
        indent = 2 if chance.random() < 0.15 else None
        for kind, ref, text in entries(pool):
            line = {"type": kind, "ref": ref, "label": text}
            if chance.random() < 0.4:
                line["origin"] = chance.choice(ORIGINS)
            if chance.random() < (0.5 if kind == "output" else 0.05):
                line["spendable"] = chance.choice([True, False, True, False, "false", "true", None, 0, "no"])
            if chance.random() < 0.02:
                line["label"] = chance.choice([["a"], {"b": 1}, 5, True])
            if chance.random() < 0.2:
                line |= {"height": 800000, "rate": {"USD": 5.5}, "x y": [1, None, "=z"]}
            out += json.dumps(line, ensure_ascii=chance.random() < 0.5, indent=indent) + chance.choice(["\n", "\r\n", "\n\n"])
        data = out.encode()
    elif form == "electrum":
        data = json.dumps({ref: text for _, ref, text in entries(pool)}, indent=4, sort_keys=True, ensure_ascii=chance.random() < 0.8).encode()
    elif form == "nunchuk":
        coins = [(ref, text) for _, ref, text in entries(pool)]
        some = lambda name: [{"name": name + label(), "coins": [ref for ref, _ in coins if chance.random() < 0.3]} for _ in range(chance.randint(0, 2))]
        data = json.dumps({"tags": some("#"), "collections": some(""), "coininfo": [{"coin": ref, "memo": text, "locked": chance.choice([0, 0, 1])} for ref, text in coins if chance.random() < 0.7]}).encode()
    else:
        between = chance.choice([",", ";", "\t"])
        # Some people and some old programs put no quotation marks round a text.
        plain = chance.random() < 0.2
        cell = lambda text: (text or "").replace("\n", " ") if plain else '"' + (text or "").replace('"', '""') + '"'
        head = {"csv": ["Transaction ID", "Label"], "sheet": ["When", "What", "Label", "Amount"]}[form]
        rows = [[ref, text] if form == "csv" else ["2026", ref, text, "1"] for _, ref, text in entries(pool)]
        data = "\r\n".join(between.join(cell(text) for text in row) for row in [head] + rows).encode(chance.choice(["utf-8", "utf-8-sig", "utf-16"]))
    if chance.random() < 0.15 and data:
        damaged = bytearray(data)
        for _ in range(chance.randint(1, 6)):
            at = chance.randrange(len(damaged) + 1)
            damaged[at : at + chance.randint(0, 3)] = chance.randbytes(chance.randint(0, 3))
        data = bytes(damaged[: chance.randint(1, len(damaged) + 1)] if chance.random() < 0.5 else damaged)
    return data


def run(folder, files, target, out, *more):
    done = subprocess.run([PROGRAM, *files, "--to", target, "--out", out, "--report", out + ".txt", "--replace", *more], cwd=folder, capture_output=True, text=True)
    assert done.returncode in (0, 1) and "panic" not in done.stderr, f"{files} {target}: {done.returncode} {done.stderr}"
    return done


def careless(folder, rounds):
    """Tables with commas in the labels and no quotation marks, with stray marks, short rows and odd ends."""
    checked = told = 0
    for turn in range(rounds):
        between = chance.choice([",", ",", ",", ";", "\t"])
        named = chance.random() < 0.7
        # Without names, the columns are chosen by what is seen of them, and an amount like 0,5 would be two.
        others = chance.sample([("Date", lambda: "2026-01-02"), ("Amount", lambda: chance.choice(["0.1", "-0.25", "", "0,5" if named else "7"])), ("Type", lambda: chance.choice(["sent", "received"])), ("Height", lambda: str(chance.randint(1, 900000)))], chance.randint(0, 3))
        columns = [("Txid", None), ("Label", None)] + others
        chance.shuffle(columns)
        # Without names and marks, nobody can tell a comma in a label from one between columns, unless there are two.
        quotes = chance.choice(["none", "none", "proper", "outer"] if named or len(columns) == 2 else ["proper"])
        rows, lines = [], [between.join(name for name, _ in columns)] if named else []
        plain_rows = 0 if named else 2
        for at in range(chance.randint(1, 12) + plain_rows):
            ref = reference(chance.choice(["tx", "output"]))
            text = "".join(chance.choice(["Rent", "May", "Dave", "3", "a b", '"big"', "x\"", "to", "=1", "Süß"]) + chance.choice(["", " ", between, between + " ", " and "]) for _ in range(chance.randint(1, 5))).strip(" " + between)
            # Most labels in a list have no separator in them, and that shows how many columns it has.
            text = "Rent" if at < plain_rows else text
            shown = {"none": text, "proper": '"' + text.replace('"', '""') + '"', "outer": '"' + text + '"'}[quotes]
            values = [ref if name == "Txid" else shown if name == "Label" else make() for name, make in columns]
            lacks = False
            forgotten = [at for at, (name, _) in enumerate(columns) if name not in ("Txid", "Label")]
            if chance.random() < 0.05 and forgotten:
                values.pop(chance.choice(forgotten))
                lacks = True
                # With one value too few and a separator in another, the row is as long as it should be. A label like 3
                # could be a value of the column that it stands in.
                if any(between in value for value in values if value is not shown) or (between in text and quotes != "proper") or text[0].isdigit():
                    ref = None
            # A value too few and a separator too many make a row that looks as it should.
            lines.append(between.join(values) + between * (not lacks and chance.random() < 0.05))
            if ref:
                rows.append((ref, text, len(lines), lacks))
        name = f"table-{turn}"
        (folder / name).write_text("\n".join(lines) + "\n", newline="")
        more = [] if named else ["--columns", f"{[n for n, _ in columns].index('Label') + 1},{[n for n, _ in columns].index('Txid') + 1}"]
        done = run(folder, [name], "standard", f"{name}.out", *more)
        if not (folder / f"{name}.out").exists():
            # Refused, or nothing in it that could be read: that is said too.
            assert done.returncode == 1 and (done.stderr or done.stdout), name
            continue
        report = (folder / f"{name}.out.txt").read_text()
        saved = {}
        for line in (folder / f"{name}.out").read_text().splitlines():
            saved.setdefault(json.loads(line)["ref"], []).append(json.loads(line)["label"])
        # All that the report asks a person to look at.
        look = report.split("\n\nTHE COUNT")[1].split("\nIN THE NEW FILE, AND DIFFERENT")[0]
        # Marks that enclose a part of a label can be taken for those of the table. The words are what counts.
        plain = lambda text: " ".join(text.replace('"', "").split())
        for ref, text, line, lacks in rows:
            checked += 1
            if not plain(text) or any(plain(text) == plain(label) for label in saved.get(ref, [])):
                continue
            told += 1
            marked = "some of its rows have more values than others" in report or (lacks and re.search(r"Rows? [0-9, and more]*ends? before the column of the labels", report) is not None)
            assert ref in look or plain(text)[:40] in plain(look) or f"row {line}:" in report or marked or "first row was taken" in report, f"{name}, row {line}: '{text}' came out as {saved.get(ref)}, and nothing says so"
    print(f"{rounds} careless tables with {checked} labels: {checked - told} came through whole, and the report names the other {told}")


def sound(folder, rounds):
    """Tables with nothing wrong in them, as spreadsheet programs save them."""
    words = ["Rent", "May", "Dave", "a b", '"big"', "27\"", "to", "=1", "Süß", "Bought, sold", "x; y", "one\ttwo", "50 EUR", "sent", "Joe's", "😀", "two\nlines", "- 5"]
    lonely = ["2024", "21", "3-4", "2026-01-02", "0.5", "-", "TRUE", "?"]
    people = ["Dave", "Ann", "Kim & Co", "", "Lee, Bo", "the shop"]
    count = 0
    for turn in range(rounds):
        between = chance.choice([",", ",", ";", "\t"])
        kinds = [
            ("Date", lambda: chance.choice(["2026-01-02", "02.01.2026", "1/2/26 10:00", "2026-01-02T10:00:00Z"])), ("Amount", lambda: chance.choice(["0.1", "-0,25", "", "1 000", "0.1 BTC"])),
            ("Type", lambda: chance.choice(["sent", "sent", "received", "swap"])), ("Height", lambda: chance.choice([str(chance.randint(1, 900000)), "unconfirmed"])), ("Counterparty", lambda: chance.choice(people)),
            ("Purpose", lambda: " ".join(chance.sample(words[:8], chance.randint(0, 3)))), ("Fee", lambda: chance.choice(["", "0.0001"])), ("Done", lambda: chance.choice(["TRUE", "FALSE", ""])),
        ]
        columns = [("Txid", None), ("Label", None)] + chance.sample(kinds, chance.randint(0, 5))
        chance.shuffle(columns)
        names = [{"Txid": chance.choice(["Txid", "Tx ID", "Transaction ID", "transaction_hash", "Blockchain TXID"]), "Label": chance.choice(["Label", "Note", "Memo", "My label", "Bezeichnung", "Comment"])}.get(name, name) for name, _ in columns]
        headless = chance.random() < 0.2
        empty = chance.random()
        wanted, rows = [], [] if headless else [names]
        for at in range(chance.randint(1, 40)):
            ref = reference(chance.choice(["tx", "tx", "output"]))
            text = chance.choice(lonely) if chance.random() < 0.1 else " ".join(chance.sample(words, chance.randint(1, 4)))
            # One label in words shows which column has them.
            text = "Rent" if at == 0 else "" if chance.random() < empty else text
            wanted.append((ref, re.sub(r"[\n\t]", " ", text)))
            rows.append([ref if name == "Txid" else text if name == "Label" else make() for name, make in columns])
        out = io.StringIO(newline="")
        writer = csv.writer(out, delimiter=between, quoting=chance.choice([csv.QUOTE_MINIMAL, csv.QUOTE_MINIMAL, csv.QUOTE_ALL]), lineterminator=chance.choice(["\n", "\r\n"]))
        # Excel leaves out the separators at the end of a block of rows that has nothing in the last columns.
        excel = chance.random() < 0.3 and not headless
        for at in range(0, len(rows), 16):
            block = rows[at : at + 16]
            width = max((n + 1 for row in block for n, cell in enumerate(row) if cell), default=1) if excel else len(columns)
            writer.writerows(row[:width] for row in block)
        above = "" if headless else chance.choice(["", "", "", "", f"sep={between}\n", "My labels\n", "My labels\n\n"])
        name = f"sound-{turn}"
        (folder / name).write_text(chance.choice(["", "\ufeff"]) + above + out.getvalue(), encoding="utf-8", newline="")
        at = [n for n, _ in columns]
        done = run(folder, [name], "table", f"{name}.out", *(["--columns", f"{at.index('Label') + 1},{at.index('Txid') + 1}"] if headless else []))
        assert (folder / f"{name}.out").exists(), f"{name}: {done.stdout}{done.stderr}"
        report = (folder / f"{name}.out.txt").read_text()
        saved = [(row["ref"], row["label"].removeprefix("'") if re.match(r"'['\s]*[=+@-]", row["label"]) else row["label"]) for row in csv.DictReader(io.StringIO((folder / f"{name}.out").read_text(encoding="utf-8-sig"), newline=""))]
        assert saved == [(ref, text) for ref, text in wanted if text], f"{name}: the labels differ"
        # In a row that Excel cut short, a label like a number could be the number after it, and is worth a look.
        doubts = report.split("WORTH A LOOK")[1].split("\nIN THE NEW FILE")[0] if "WORTH A LOOK" in report else ""
        assert not doubts or (excel and doubts.count("\n      ") == 2 * doubts.count("This row has fewer values")), f"{name}: a false alarm, {doubts}"
        for alarm in ("COULDN'T BE READ", "NOT IN THE NEW FILE"):
            assert alarm not in report, f"{name}: a false alarm, {alarm}"
        count += len(wanted)
    print(f"{rounds} sound tables with {count} rows: each label came through as it was, without a false alarm")


def main():
    folder = pathlib.Path(tempfile.mkdtemp(prefix="ferry-random-"))
    sound(folder, ROUNDS)
    careless(folder, ROUNDS)
    asked, wanted, written, nothing = [], [], 0, 0
    for turn in range(ROUNDS):
        pool, files = [], []
        for number in range(chance.randint(1, 3)):
            name = f"{turn}-{number}"
            (folder / name).write_bytes(made_up(pool))
            files.append(name)
        for target in chance.sample(TARGETS, 3) + ["standard", "table"]:
            out = f"{turn}.{target}"
            only = chance.choice(ORIGINS) if chance.random() < 0.15 else ""
            done = run(folder, files, target, out, *(["--only", only] if only else []))
            if "no labels to write" in done.stderr:
                nothing += 1
                continue
            assert done.returncode == 0 or (folder / out).exists(), done.stderr
            written += 1
            text = (folder / out).read_bytes().decode()
            asked.append({"files": files, "target": target, "only": only})
            wanted.append(text)
            # The count in the report adds up, and is the number of entries in the file.
            lines = re.search(r"THE COUNT\n(.*?)\n\n|THE COUNT\n(.*)\Z", (folder / f"{out}.txt").read_text(), re.S)
            numbers = [int(number) for number in re.findall(r"^\s*(?:[-=] )?(\d+)  ", (lines[1] or lines[2]), re.M)]
            assert numbers[0] == sum(numbers[1:]), f"{out}: {numbers}"
            if target in ("electrum", "specter"):
                assert len(json.loads(text, object_pairs_hook=list)) == numbers[-1], out
            elif target == "table":
                assert len(list(csv.reader(io.StringIO(text.lstrip("\ufeff"), newline="")))) - 1 == numbers[-1], out
            else:
                rows = [json.loads(line) for line in text.splitlines()]
                assert len(rows) == numbers[-1], out
                assert all(row["type"] and row["ref"].strip() == row["ref"] and row.get("spendable") is not True and not re.search(r"[\n\t\u202e]", row.get("label", "")) for row in rows), out
                assert all("spendable" not in row or row["type"] == "output" for row in rows), out
                # One line for each thing, unless each line says which wallet it is from.
                things = [(row["type"], row["ref"], row.get("origin", "").replace("'", "h").lower()) for row in rows]
                assert len(set(things)) == len(things), f"{out} has two lines for one thing"
                assert target in ("sparrow", "keeper", "bluewallet", "standard") or not any(origin for _, _, origin in things), out
            # Written, read and written again, nothing changes. Whether to keep the note of the wallet depends on
            # how many wallets there are, and that can change with an entry that stays behind.
            if target in ("standard", "electrum", "table") and numbers[-1]:
                done = run(folder, [out], target, f"{out}.again", "--origin", "keep")
                if target == "electrum" and "nothing in it is a transaction ID" in done.stdout:
                    # Not one of its names is an ID or an address, so nobody could tell what the file is.
                    continue
                assert (folder / f"{out}.again").read_bytes().decode() == text, f"{out} changes when it is read back"
    (folder / "runner.cjs").write_text(RUNNER)
    answers = subprocess.run(["node", str(folder / "runner.cjs"), MODULE], cwd=folder, input="\n".join(json.dumps(one) for one in asked), capture_output=True, text=True, check=True).stdout.splitlines()
    assert len(answers) == len(wanted)
    for one, answer, text in zip(asked, answers, wanted):
        assert json.loads(answer)["text"] == text, f"the module and the program differ: {one}"
    print(f"{ROUNDS} rounds, {written} files written, {nothing} times there was nothing to write, no problems; the module gave the same {len(answers)} files")


main()
