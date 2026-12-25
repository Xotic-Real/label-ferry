# Label Ferry

A tool that moves labels between Bitcoin wallets. It reads the label files and spreadsheets of the usual wallets,
checks and joins them, and makes a file for the new wallet that has only what that wallet takes in. It says what became
of every label. It works inside a browser page that can't connect to anything, or as a program on the command line.

The site also has a page for each of seventeen wallets on how labels get out and in, and what is left out without a
message. All of that was read from the wallets' source code.

## The program

`bin/label-ferry` runs on 64-bit Linux with a processor that has AVX2.

```sh
label-ferry old-wallet.json                                              # says what is in the file
label-ferry old-wallet.json laptop.jsonl --to sparrow --out labels.jsonl # joins two files for Sparrow
label-ferry --help
```

It looks for recovery words and private keys before it opens a file, and refuses the file if it finds any, though it can
miss some. It never writes over a file unless you ask for that.

## What is here

- `ferry/`: the tool. `ferry/src/wallets.rs` has the rules for each wallet, and `ferry/src/web.rs` is the door for the page.
- `site/tool/`: the page's own part of the tool, and `ferry.wasm`, which is `ferry/` compiled for a browser.
- `site/pages/`, `site/data/`, `site/facts.conf`, `site/sources.csv`: the pages and what they rest on.
- `ssg/`: the program that makes the site from those.
- `bin/`: both programs, compiled, with the hashes of all three compiled files in `bin/SHA256SUMS`.
- `tools/`: the programs that check the result. They share no code with the others.

## The language

Both programs are written in the Rust dialect of [Rattle](https://github.com/anthropics/rattle), a research-preview
language from Anthropic, and the files in `bin/` are compiled by the Rattle compiler. This project is not affiliated
with or endorsed by Anthropic.

Rattle's authors describe it as a research preview that is not maintained, has not had a security audit, has known holes
and is not for production use. It can check proofs about a program, and **these programs have none**. So nothing here
rests on the language: the same source is compiled again by the Rust compiler, and the site is published only if both
builds write the same files. The browser module is made by the Rust compiler, since Rattle has no WebAssembly output.

## Building and checking

You need Python 3.13 with the pinned packages in `tools/requirements.txt`, Node.js, and a Rust toolchain.

```sh
python3 -m pip install --require-hashes --no-deps -r tools/requirements.txt
tools/check_all.sh
```

That builds the site twice into `_site`, compares the two, and runs every check. One more check uses the page in a real
browser, and needs Playwright:

```sh
node tools/browser_check.js _site bin/label-ferry
```

To compile the files in `bin/` and `site/tool/ferry.wasm` again:

```sh
tools/rattle_build.sh ferry ../rattle/rattle/build/rattle ../rattle/rattle ../work    # and the same with ssg
tools/web_build.sh ../work                                                            # with rustc 1.97.0
```

`site/pages.lock` records what each page said when it was last accepted. A build refuses a page that has changed since,
until the change is accepted with today's date, which then stands on the page:

```sh
bin/ssg build site _site --accept YYYY-MM-DD
```

## When a wallet changes

`tools/read_source.py check` says which of the recorded files read differently in the newest source. Read those again,
change the rules in `ferry/src/wallets.rs` and the wallet's page together, and record the reading with
`tools/read_source.py add`. `tools/facts_check.py` holds the pages and the rules to the same versions.

## The way to pay

The site can show one Bitcoin address, which starts with `bc1`, or no way to pay at all. The address stands alone in
`site/bitcoin-address.txt`. A wrong checksum stops the build, and `tools/support_check.py` reads the QR code back and
searches every file for any other address. No check can tell whose address it is.

Never put recovery words, a private key or an extended public key into this repository.

## Reporting a mistake

Open an issue. Leave out your own labels, addresses and transaction IDs: anyone can read it. A made-up file that shows
the same problem is best.

## Licence

The code is under the Apache License 2.0 (`LICENSE`, `NOTICE`), and the text and tables of the site are under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
