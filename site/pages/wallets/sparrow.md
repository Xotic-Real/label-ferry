---
title: How do I export and import labels in Sparrow?
short_title: Sparrow
description: The menus for exporting and importing labels in Sparrow, the lines of a file that its import skips without a message, and how an import can freeze or unfreeze coins (UTXOs).
answer: To export, open the wallet and choose File, Export Wallet, Labels. To import, choose File, Import Wallet, Labels. Sparrow uses the standard format, BIP 329, and skips what it can't use without telling you.
applies: Sparrow {{fact sparrow}}
order: 1
updated: auto
source: sparrow-labels
source: sparrow-window
source: sparrow-transactions
source: sparrow-coins
source: sparrow-addresses
source: sparrow-storage
source: sparrow-keys
source: electrum-window
related: /guides/electrum-to-sparrow/
related: /guides/import-did-nothing/
related: /wallets/electrum/
---
## Export

1. Open the wallet and choose **File**, then **Export Wallet**.
2. Find **Labels** in the list and choose **Export File**.

You get a file that ends in `.jsonl`. It has a line for every transaction, address and coin, also for those without a label, and the line says when it was, how much and what the fee was. The accounts of a wallet are all in the one file. So [the file shows a lot](/guides/what-a-label-file-shows/) to whoever gets it.

## Import

1. Open the wallet and wait until its transactions are there. A label for a transaction that isn't there yet is lost.
2. Save a copy of the wallet: **File**, then **Export Wallet**, then **Sparrow**.
3. Choose **File**, then **Import Wallet**. **Labels** is in the list only while a wallet is open and unlocked.
4. Choose **Import File** and pick the file.

The window closes, whether Sparrow took every label or none. A label that you had already is replaced.

Sparrow also takes a CSV file, if the first column has the transaction IDs and the second the labels. Only labels on transactions come in that way.

## What the import skips without a message

- A line whose note of where it comes from, called `origin`, names other keys or another kind of address. That happens if the old wallet was watch-only and didn't know the fingerprint of the key.
- A transaction ID or an address in capitals, or with a space in it.
- An address that isn't in the wallet's list of receive or change addresses.
- A label on a public key, or on a kind of thing that the standard doesn't have.
- Every line of [Electrum's history spreadsheet](/guides/electrum-to-sparrow/), and most lines of a file in Electrum's own format. The next part says what happens to the others.

[The tool](/) puts right what can be put right, and lists the rest before you import.

## What else the import does without a message

- **It can freeze a coin, or unfreeze one that you froze.** That is up to the file, and some wallets mark every coin as free to spend. See [frozen coins](/guides/frozen-coins/).
- **It takes a piece of some labels in Electrum's own label file.** If the label of a transaction has a comma in it, Sparrow takes only the piece after the first comma, and puts it over the label that you had. So never open Electrum's label file in Sparrow as it is.
- It cuts a label off after 255 characters, and the name of a wallet's key after 16. A name that another key in the wallet has already is left out.

## Sparrow's spreadsheets

Sparrow also saves its lists as CSV files: transactions, coins and addresses, each with a column of labels. It can't read them back, since their first column isn't a transaction ID. The tool can.
