---
title: How Label Ferry was made, and what was tested
short_title: About
description: Who made Label Ferry, how the tool and its pages are built, what was tested and what wasn't, and how to check a tool that is written in an experimental language.
updated: auto
source: bip-329
source: bip-39-words
source: slip-39-words
related: /offline/
related: /sources/
related: /privacy/
---
## What it is

A tool that moves labels between Bitcoin wallets, and pages about how each wallet handles them. No wallet made it, asked for it or checked it.

One person runs the site and prefers not to be named. An AI assistant wrote the tool and the pages, and read the wallets' source code.

## What was tested

- **The tool's own tests** cover the examples in the standards for labels, addresses, keys and recovery words, and each spreadsheet and format that it reads.
- **Random files, whole and damaged:** tens of thousands of them. The tool never crashed, its count always added up, and what it wrote it could read back unchanged.
- **Spreadsheets, sound and careless:** tens of thousands of each. From the sound ones every label came through as it was, and the tool raised no false alarm. The careless ones had commas in the labels, stray quotation marks and values left out. There each label came through whole, or the report says where to look.
- **Any order of doing things:** opening and closing files, typing, leaving out and undoing, in hundreds of thousands of random steps. No label was lost, and none ended up on another entry.
- **Two builds against each other:** the program and the tool on the page come from the same source, by two different compilers. They wrote the same files, byte for byte.
- **Files made to do harm:** ones that would take minutes to read, that hide recovery words behind line breaks, or that try to pass text off as the tool's own.
- **The page in a real browser,** as a person would use it, with a second computer's part played by a server that listened for anything sent. Nothing arrived.

## What was not tested

- **The import in the wallets themselves.** What each wallet takes in comes from reading its source code. An AI assistant read it, and a second reading by another one checked it. For seven of the ten wallets that the tool makes files for, their own import code was also run, on one example file each that an earlier version of the tool had made: Electrum, Specter Desktop, BlueWallet, Trezor Suite, Nunchuk, Cove and the BitBoxApp.
- **Older and newer versions.** The page of each wallet names the version that was read. Wallets change.
- **Every spreadsheet.** If the tool can't tell which column has the labels, it asks you.

So copy your wallet file before you import anything, and look for a few labels that you know afterwards.

## How it is built

The tool, the program and the generator of these pages are written in the Rust dialect of Rattle, a research-preview language from Anthropic. This site is not affiliated with or endorsed by Anthropic. The language's authors say that it has known holes, hasn't had a security audit and isn't for production use.

So nothing rests on the language alone. The generator runs only when the site is built, and its pages are published only if the Rust compiler's build of the same source writes the same files. The tool on the page is made by the Rust compiler, since Rattle can't make WebAssembly.

## Recovery words and keys

Before the tool looks at a file, it searches it for twelve or more recovery words in a row and for private keys in the usual forms. If it finds any, it refuses the file and keeps nothing of it. The words are those of BIP 39, in English, and those of SLIP 39, which Trezor uses for a backup in several parts. It can miss a phrase in another language, a shorter one, or words that are spread over several labels. It doesn't know the words that Electrum used before its version 2.0, or a private key that is written as 64 characters, since a transaction ID looks the same.

## Mistakes

If the tool does something wrong with a file, the report that it can save helps to find out why. Don't publish it as it is: it has your labels in it.

{{report}}
