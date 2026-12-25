---
title: How do I export and import labels in BlueWallet?
short_title: BlueWallet
description: The way to the export and import of notes in BlueWallet, and why its own label file has more in it than BlueWallet can take back.
answer: In BlueWallet, open the wallet's details, and in the Transactions box choose the button with three dots. Wallet Labels exports a BIP 329 file, and Import Notes takes one in. Only notes on transactions come back in, not labels on addresses or coins.
applies: BlueWallet {{fact bluewallet}}
order: 6
updated: auto
source: bluewallet-import
source: bluewallet-export
source: bluewallet-words
related: /guides/import-did-nothing/
related: /guides/frozen-coins/
related: /wallets/nunchuk/
---
## Export

1. Open the wallet and then its details.
2. In the **Transactions** box, choose the button with three dots.
3. Choose **Wallet Labels** for a BIP 329 file, or **Accounting** for a spreadsheet.

The label file has a line for each transaction, input and coin, also without a label. The spreadsheet has notes on transactions only.

## Import

1. Get the file onto your phone in a way that you trust, such as a cable.
2. Choose the same button with three dots, then **Import Notes**, and pick the file.
3. If a note is there already, BlueWallet asks which one to keep. All the new ones are ticked to begin with.

## What to look out for

- **Only notes on transactions are imported.** BlueWallet says so itself. Its own export has labels on addresses, labels on coins and the marks of frozen coins, and none of those come back in.
- A note for a transaction that the wallet doesn't have is dropped, and not counted.
- A line whose `origin` names other keys or another kind of address is skipped. BlueWallet says how many.
- **A spreadsheet has to look as BlueWallet expects.** It needs at least four columns. The one with your notes has to be called Memo or Note, or BlueWallet takes the fourth, whatever is in it. The one with the IDs has to be called Transaction ID or TxID, or it takes the second. [The tool](/) makes a label file instead, which has none of these rules.
