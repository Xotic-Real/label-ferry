---
title: Does Ledger Live have labels for transactions?
short_title: Ledger Wallet
description: Why there are no labels or notes to export from Ledger Wallet, the app that was called Ledger Live, and how to label transactions if you use a Ledger device.
answer: No. Ledger Wallet, the app that was called Ledger Live, has names for accounts, but no labels or notes on transactions or coins, so there are none to export. To have them, use your Ledger with a wallet that has labels, such as Sparrow or Electrum.
applies: Ledger Wallet {{fact ledger}} for computers and phones
order: 17
updated: auto
source: ledger-operation
source: ledger-sheet
source: ledger-words
source: ledger-contacts
source: ledger-contacts-coins
related: /guides/edit-in-a-spreadsheet/
related: /wallets/sparrow/
related: /guides/move-labels/
---
## What the app has

- **Names of accounts.**
- **A history to export,** as a spreadsheet: the date, the kind of payment, the amount, the fee, the ID, and the name and public key of the account. There is no column for a label or a note.
- **Contacts,** in the newest source code: names for addresses that you send to. This part is still being built, so your app may not have it. In that code it is for Ethereum-like networks and Tron, and not for bitcoin.

The spreadsheet has the public key of each account in the column `Account xpub`. Whoever gets that can see [every payment of the account](/guides/what-a-label-file-shows/), past and to come, so delete the column before you pass the file on.

## How to have labels with a Ledger

The device holds the keys, and other wallets can work with it. The labels are then in that wallet, and not on the device.

1. In Ledger's app on a computer, open **Transaction history** and choose **Export**. Under **Accounts to include**, tick only your Bitcoin accounts.
2. Open the file in a spreadsheet. Add a column called **Label**, and type what each payment was for.
3. Save it as CSV and open it in [the tool](/). It finds the IDs in the column `Operation Hash`.
4. Choose the wallet that you use the Ledger with, save the file, and import it there.
