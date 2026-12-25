---
title: How do I export and import labels in Bitcoin Core?
short_title: Bitcoin Core
description: How to save the labels of Bitcoin Core as spreadsheets and open them for another wallet, and why there is no way to import a label file into Bitcoin Core.
answer: Bitcoin Core saves labels as spreadsheets: Window, Receiving addresses, Export, and the same for Sending addresses. It has no import for a label file. A label goes in by hand or with the command setlabel, one address at a time.
applies: Bitcoin Core {{fact core}}, a version in development
order: 3
updated: auto
source: core-addresses
source: core-transactions
source: core-setlabel
related: /guides/import-did-nothing/
related: /wallets/sparrow/
related: /guides/back-up-labels/
---
## Export

1. Choose **Window**, then **Receiving addresses**, then **Export**.
2. Do the same with **Sending addresses**. They are two lists and two files.
3. Clear the search box first. The file has only the rows that you see.

The **Transactions** tab has an **Export** button too. Its label column has the label of the address in each row, so the same label is there for each payment to that address. This file too has only the rows that you see, so clear the filters above the list.

[The tool](/) reads all three files. In the list of transactions it takes a label for the address if the money came in, and for the transaction if it went out, since no other wallet would know the address that you paid.

## Import

There is none, neither in the windows nor among the commands. These are the ways that are left:

- **By hand:** right-click an address in the list, then choose **Edit**.
- **By command:** `setlabel "ADDRESS" "LABEL"` in the console sets the label of one address. It answers nothing. An address that isn't yours becomes a sending address, without a warning.

Bitcoin Core has labels on addresses only. A label on a transaction or on a coin from another wallet has no place there.

## A copy of the whole wallet

**File**, then **Backup Wallet** saves everything, labels too. It can only be opened in Bitcoin Core again, and it has your keys in it, so it isn't a file to hand to a tool.
