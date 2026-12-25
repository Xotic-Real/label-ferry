---
title: How do I export and import labels in Cove?
short_title: Cove
description: The way to the export and import of labels in Cove, why one line can make it refuse a whole file, and how an import can lock or unlock a coin (UTXO).
answer: Open the wallet and the menu at the top right. Export Labels and Import Labels are there, and both use BIP 329. Cove takes labels on transactions, addresses, inputs and coins. One line that it can't read makes it refuse the whole file.
applies: Cove {{fact cove}}, a version in development
order: 11
updated: auto
source: cove-labels
source: cove-screen
source: cove-backup
source: cove-start
related: /guides/import-did-nothing/
related: /guides/frozen-coins/
related: /wallets/bluewallet/
---
## Export

1. Open the wallet, then the menu at the top right.
2. Choose **Export Labels**, then **QR Code** or **Share**.

The same menu has **Export Transactions**, which saves a spreadsheet with the labels of confirmed transactions.

When you label a transaction, Cove also labels its inputs, its coins and its address, with words such as "(change)" added. Those are in the file, and look as if you had typed them.

## Import

1. Get the file onto your phone in a way that you trust, such as a cable.
2. In the same menu, choose **Import Labels** and pick the file. A label file as a QR code can be scanned.

## What to look out for

- **One line can spoil the file.** An empty line in the middle, an address with a slip in it, a silent payment address (one that starts with `sp1`) or the scan key of a silent payments wallet makes Cove refuse all of it.
- Labels on keys are dropped without a message.
- Cove doesn't check that the labels belong to the wallet that is open.
- A label that is there already is replaced.
- **A coin that the file marks as frozen is locked in Cove, and one that it marks as free to spend is unlocked,** even if you had locked it. See [frozen coins](/guides/frozen-coins/).

## After losing the phone

Cove's own **Cloud Backup** has the labels in it too, if you had switched it on, when you set up the wallet or later in the settings. It can only be opened in Cove.
