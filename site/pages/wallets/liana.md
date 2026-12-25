---
title: How do I export and import labels in Liana?
short_title: Liana
description: How to export labels from Liana as a BIP 329 file or a spreadsheet, and why Liana can't import the labels of another wallet.
answer: Choose Settings, Import/export, and under Other formats choose BIP 329 labels. That is an export only. Liana takes labels in from its own backup file and from nowhere else.
applies: Liana {{fact liana}}
order: 12
updated: auto
source: liana-screen
source: liana-export
related: /wallets/sparrow/
related: /guides/back-up-labels/
related: /guides/missing-from-export/
---
## Export

1. Choose **Settings**, then **Import/export**.
2. Under **Other formats**, choose **BIP 329 labels**.

The file has the labels that you typed on transactions, addresses and coins. A label that Liana only shows because something related to it has one isn't there. Nor are the names of keys.

**Transactions table** in the same place saves a spreadsheet. Only the label of the transaction itself is in it, so a payment whose label is on its address has an empty cell there.

## Import

Liana can't read a label file from another wallet. **Import wallet** takes only a backup that Liana made, for the same wallet, and that brings its labels.

If labels in the backup differ from yours, Liana asks whether to overwrite them. **Ignore** then leaves out all labels of the backup, not only the ones that differ.
