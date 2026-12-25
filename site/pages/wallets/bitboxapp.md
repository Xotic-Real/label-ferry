---
title: How do I export and import notes in the BitBoxApp?
short_title: BitBoxApp
description: The way to the export and import of notes in the BitBoxApp, which labels from other wallets it takes in, and which it drops without counting them.
answer: In the BitBoxApp, choose Settings, General, and under Manage notes choose Export notes or Import notes. The file is in BIP 329 format. The app takes in notes on transactions and names of accounts, and drops labels on addresses and coins.
applies: BitBoxApp {{fact bitbox}}
order: 5
updated: auto
source: bitbox-notes
source: bitbox-sheet
source: bitbox-words
related: /guides/import-did-nothing/
related: /wallets/trezor-suite/
related: /guides/back-up-labels/
---
## Export

1. Connect your BitBox, or have its accounts in view. Notes of accounts that aren't loaded are left out, and the app doesn't say so.
2. Choose **Settings**, then **General**. Under **Manage notes**, choose **Export notes**.

One file has the notes of all accounts and their names. To get the history of one account as a spreadsheet, open the account, then **Account info**, then **Export transaction history**. Its last column has the notes.

## Import

1. Have the accounts loaded: a note for a transaction in an account that isn't there is skipped.
2. Choose **Settings**, then **General**, then **Import notes**.

The app says how many notes it changed. It doesn't count or name the ones that it skipped.

## What to look out for

- **The name of a key becomes the name of an account.** Sparrow's file has names of keys, which are often just the name of the device, and the BitBoxApp would call your accounts that. [The tool](/) leaves them out, unless the file is from the BitBoxApp itself.
- Labels on addresses, coins and inputs have no place in the BitBoxApp.
- A transaction ID has to be in small letters.
- A label is cut off after 1,024 bytes, without a message. Letters with accents take two bytes or more.
- A note that is there already is replaced.
- An empty label in the file is skipped, so an import can't clear a note.
