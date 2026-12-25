---
title: How do I join two label files?
short_title: Joining two label files
description: How to join the label files of two wallets or two computers, what happens when they have different labels for the same thing, and why pasting one file after the other goes wrong.
answer: Open both files in the tool. Labels for the same transaction, address or coin become one, and where the files differ you choose one or keep both. The standard, BIP 329, has no rule for which label wins.
order: 6
updated: auto
source: bip-329
source: sparrow-labels
source: electrum-wallet
source: bluewallet-import
source: keeper-storage
source: keeper-labels
source: keeper-transaction
source: safe-labels
source: bluewallet-export
source: liana-export
related: /guides/import-did-nothing/
related: /guides/edit-in-a-spreadsheet/
related: /guides/bip-329/
---
## The steps

1. Open both files in [the tool](/). They can be in different formats.
2. Choose **Worth a look**. Each thing that has two labels is there, with the file that each one is from.
3. Choose one label, or keep both. Until you do, both are kept, with a / between them.
4. Choose your wallet and save.

## When two entries are the same

Two entries belong together if they are about the same transaction, address or coin. Capitals and spaces don't matter. A transaction between two of your own wallets can have a label in each: if the files say which wallet a label is from, the two stay apart.

If one file says that a coin is frozen, it stays frozen.

## Why not paste one file after the other

- **BIP 329 files** can be put one after the other only if each ends with a line break. Of the eleven wallets that write such files, only Sparrow, Nunchuk, Specter Desktop and the BitBoxApp end them with one. With the others, the last line of one file and the first of the next become one broken line, and both labels are lost. And then the wallet decides which label wins: in Sparrow it is the last line. Bitcoin Keeper stores both, and shows only the first for a transaction. Neither tells you.
- **Electrum's files** can't. Each is a single JSON object, and two of them in one file are broken JSON.
- **Spreadsheets** need the same columns in the same order.
