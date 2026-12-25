---
title: How do I export and import labels in Trezor Suite?
short_title: Trezor Suite
description: The way to the export and import of labels in Trezor Suite, how to get older labels back from Dropbox or Google Drive, and why one line makes it refuse a whole file.
answer: In Trezor Suite, open an account and choose Details. Under Transaction labels there is Export and, with Suite Sync switched on, Import. Both use BIP 329. Suite has labels on addresses and coins only, and refuses a whole file if one line has no label.
applies: Trezor Suite {{fact trezor}}, a version in development, on a computer or in a browser. What is said about phones was read in the same source code.
order: 4
updated: auto
source: trezor-rules
source: trezor-import
source: trezor-export
source: trezor-words
source: trezor-labeling
source: trezor-sheet
source: trezor-legacy
source: trezor-migration
source: trezor-phone
related: /guides/frozen-coins/
related: /guides/import-did-nothing/
related: /wallets/bitboxapp/
---
## Export

1. Open the account and choose **Details**.
2. Under **Transaction labels**, choose **Export**.

You get a file ending in `.jsonl` for that account. Do it for each account: a file has the labels of one. What Suite calls a transaction label is a label on a coin, which is one output of the transaction.

The names of the account and of the wallet aren't in the file, but the account's name is in the name of the file. Rename the file if that matters.

## Import

1. In the settings, under **Labeling**, choose **Suite Sync**. Without it there is no import. It works with the Trezor Safe 3, 5 and 7 only.
2. Open the account, choose **Details**, and under **Transaction labels** choose **Import**.

Suite puts every label of the file into the account that is open, whichever account it belongs to. So import a file that has the labels of that account only. If your file has several accounts, as Sparrow's can, [the tool](/) saves one file for each.

## Labels from before Suite Sync

Suite used to keep labels in Dropbox, in Google Drive or in a folder on the computer, and calls those **Legacy** now. They aren't lost. In the settings, set **Labeling** to **Legacy** with your Trezor connected, and Suite shows and exports them.

To move them into Suite Sync, set **Labeling** to **Suite Sync** and connect your Trezor. **Migrate legacy labels to Suite Sync** is there then.

If your Trezor is an older model that Suite Sync doesn't support, Legacy is the setting to use. You can export labels there, but not import any.

## On a phone

Suite's app for phones has labels too, but only with Suite Sync, which is a switch in its settings. **Transaction labels**, with **Import** and **Export**, is in the settings of the account.

## What to look out for

- **Labels on transactions are thrown away.** Suite says that the import worked. Sparrow, Electrum and most others have many of those. Suite has a place for labels on addresses and on coins.
- **One line can spoil the file.** A line without a label, or one of a kind that Suite doesn't know, makes it refuse everything. Sparrow's export has many lines without a label.
- A label with more than 1,000 characters stops the import where it stands.
- An empty label in the file deletes the one that is there.
- **The export marks every coin in it as free to spend,** since Suite has no such setting. In another wallet that can [unfreeze a coin](/guides/frozen-coins/).

[The tool](/) makes a file that Suite accepts, and says which labels can't come along.

## The spreadsheet

The list of transactions can be saved as CSV, with a column of labels. The tool reads that too. Suite puts a `'` before a label that starts like a formula, and the tool takes it off again.
