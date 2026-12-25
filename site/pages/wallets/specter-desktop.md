---
title: How do I export and import labels in Specter Desktop?
short_title: Specter Desktop
description: The way to the export and import of labels in Specter Desktop, the four formats that it reads, and why Electrum's format brings more into Specter than BIP 329.
answer: Open the wallet and choose Settings. Export has Wallet labels (BIP-329), and Advanced has the import, which reads BIP 329, Electrum's format, Specter's own and a spreadsheet. Specter has labels on addresses only.
applies: Specter Desktop after {{fact specter}}, read from its newest source code
order: 8
updated: auto
source: specter-labels
source: specter-screen
source: specter-transactions
source: specter-addresses
related: /guides/import-did-nothing/
related: /wallets/sparrow/
related: /wallets/bitcoin-core/
---
## Export

1. Open the wallet and choose **Settings**, then **Export**.
2. Choose **Wallet labels (BIP-329)**, or **Specter wallet backup** for the labels with the wallet.

Specter leaves out the names that it gives by itself, such as "Address #4". It writes the label of an address on each coin at that address too.

The list of addresses can be saved as a spreadsheet, under **Export addresses to CSV**. Clear the box above **Export** first: while it is ticked, the file has only your receive addresses or only your change addresses, whichever list you see. [The tool](/) reads that file too.

## Import

1. Open the wallet and choose **Settings**, then **Advanced**.
2. Under **Import wallet labels**, paste or upload the file and choose **Import**.

## Which format brings the most

Specter has labels on addresses only. What it does with a label on a transaction depends on the format:

- **BIP 329:** labels on transactions are left out. Specter counts them, and doesn't say which.
- **Electrum's format:** the label of a payment that you received goes to one of your addresses in it, unless the file has a label for that address. If two payments came to the same address, only one of their labels is kept. The label of a payment that you sent is lost. None of that comes with a message.

So Electrum's format keeps more of your labels on transactions, though not all. [The tool](/) writes that format for Specter, and lists each of those labels before you save.

## What to look out for

- In Specter's own format, a label that is on several addresses is put on the first of them only.
- In a spreadsheet, a label that starts with "Address #" is skipped, since it looks like a name that Specter gave.
- **A label that is there already is replaced,** also by one that comes from a transaction. Export the labels that Specter has first.
- **A BIP 329 file can freeze a coin, or [unfreeze one that you froze](/guides/frozen-coins/).** Specter says how many it changed. Electrum's format doesn't say which coins are frozen, so freeze those again by hand.
