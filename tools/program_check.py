#!/usr/bin/env python3
"""Checks what the command-line program does with files and paths, where a slip could cost someone their labels.

Usage: tools/program_check.py PROGRAM
"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile

PROGRAM = os.path.abspath(sys.argv[1])
TXID = "f91d0a8a78462bc59398f2c5d7a84fcff491c26ba54c4833478b202796c8aafd"
LINES = "".join(json.dumps({"type": "tx", "ref": TXID[:-1] + end, "label": label}) + "\n" for end, label in [("a", "Rent"), ("b", "Food")])


def run(folder, *args):
    done = subprocess.run([PROGRAM, *args], cwd=folder, capture_output=True, timeout=60)
    return done.returncode, done.stdout.decode(), done.stderr.decode()


def fresh():
    folder = pathlib.Path(tempfile.mkdtemp(prefix="ferry-"))
    (folder / "in.jsonl").write_text(LINES)
    return folder


def refused(folder, words, *args):
    """The program says why it won't, and leaves everything as it was."""
    before = {path.name: path.read_bytes() for path in folder.iterdir() if path.is_file()}
    code, out, error = run(folder, *args)
    after = {path.name: path.read_bytes() for path in folder.iterdir() if path.is_file()}
    assert code == 1 and words in error, (args, code, out, error)
    assert before == after, (args, "a file has changed")


# It never writes over a file that it reads, however the path is written.
folder = fresh()
(folder / "sub").mkdir()
os.symlink("in.jsonl", folder / "link.jsonl")
for path in ["in.jsonl", "./in.jsonl", "sub/../in.jsonl", str(folder / "in.jsonl"), "link.jsonl"]:
    refused(folder, "is one of the files being read", "in.jsonl", "--to", "electrum", "--out", path, "--replace")
    refused(folder, "is one of the files being read", "in.jsonl", "--to", "electrum", "--out", "new", "--report", path, "--replace")
refused(folder, "is one of the files being read", "link.jsonl", "--to", "electrum", "--out", "in.jsonl", "--replace")

# Nor two files in one place, nor over anything without being told to. It looks at both before it writes either.
refused(folder, "are the same file", "in.jsonl", "--to", "electrum", "--out", "same", "--report", "same")
refused(folder, "are the same file", "in.jsonl", "--to", "electrum", "--out", "same", "--report", "sub/../same", "--replace")
(folder / "there").write_text("mine")
refused(folder, "there is there already", "in.jsonl", "--to", "electrum", "--out", "there")
refused(folder, "there is there already", "in.jsonl", "--to", "electrum", "--out", "new", "--report", "there")
refused(folder, "no-such-folder", "in.jsonl", "--to", "electrum", "--out", "no-such-folder/new")

# A second name of a file that is read is another matter: the file keeps its contents under the first one.
os.link(folder / "in.jsonl", folder / "hard.jsonl")
code, out, error = run(folder, "in.jsonl", "--to", "electrum", "--out", "hard.jsonl", "--replace")
assert code == 0 and (folder / "in.jsonl").read_text() == LINES and json.loads((folder / "hard.jsonl").read_text()), (code, out, error)
assert not list(folder.glob("*.part")), "something is left over"

# And it does what it is asked for.
code, out, error = run(folder, "in.jsonl", "--to", "electrum", "--out", "there", "--report", "report", "--replace")
assert code == 0 and "there: 2 entries of the 2 that were read" in out, (code, out, error)
assert json.loads((folder / "there").read_text()) == {TXID[:-1] + "a": "Rent", TXID[:-1] + "b": "Food"}
assert (folder / "report").read_text().startswith("What became of your labels\nThe file there, for Electrum")

# What there is to know about a file is said, and is in the report.
folder = fresh()
(folder / "old.jsonl").write_bytes(LINES.encode().replace(b"Food", "Café €".encode() + b"\xe9"))
code, out, error = run(folder, "old.jsonl", "--to", "standard", "--out", "new", "--report", "report")
assert code == 0 and "aren't saved as UTF-8" in out and "aren't saved as UTF-8" in (folder / "report").read_text(), (out, error)
assert "Café €é" in (folder / "new").read_text()

# A file with recovery words is refused, and so is everything with it.
(folder / "secret.txt").write_text("legal winner thank year wave sausage worth useful legal winner thank yellow")
code, out, error = run(folder, "in.jsonl", "secret.txt", "--to", "standard", "--out", "new2")
assert code == 1 and "recovery words in it, on line 1" in out + error and "Nothing was written" in error and not (folder / "new2").exists() and "sausage" not in out + error, (code, out, error)
(folder / "market.csv").write_text(f"Txid,Label\n{TXID},rice; bread; milk; cheese; butter; egg; sugar; salt; onion; garlic; tomato; potato\n")
code, out, error = run(folder, "market.csv")
assert code == 1 and "12 words in a row" in error and "on line 2" in error and "garlic" not in out + error, (code, out, error)

# A name that isn't UTF-8, and a reader that stops early, are no reason to break down.
if sys.platform == "linux":
    name = os.fsencode(str(folder)) + b"/caf\xe9.jsonl"
    with open(name, "w") as file:
        file.write(LINES)
    code, out, error = run(folder, name)
    assert code == 1 and "isn't UTF-8" in error, (code, out, error)
for n in range(300):
    (folder / f"many-{n}.jsonl").write_text(LINES)
names = [f"many-{n}.jsonl" for n in range(300)]
reader, writer = os.pipe()
os.close(reader)
done = subprocess.run([PROGRAM, *names], cwd=folder, stdout=writer, stderr=subprocess.PIPE, timeout=60)
os.close(writer)
assert done.returncode in (0, 1) and b"panicked" not in done.stderr, (done.returncode, done.stderr)

code, out, error = run(folder, "--help")
assert code == 0 and "--only NOTE" in out and max(map(len, out.splitlines())) <= 120, out
print("the program guards the files that it reads, and says what it does")
