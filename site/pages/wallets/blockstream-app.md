---
title: Can I export notes from the Blockstream App, formerly Blockstream Green?
short_title: Blockstream App
description: How to save the notes of the Blockstream App, formerly Blockstream Green, as a spreadsheet, what is missing from it, and whether notes come back when you restore the wallet.
answer: The Blockstream App, formerly Blockstream Green, saves notes as a spreadsheet on a computer: choose Transactions, then Export, and they are in the column memo. The Android app has notes on transactions, but no way to get them out. Neither has an import.
applies: Blockstream App {{fact blockstream-desktop}} for desktop and {{fact blockstream-android}} for Android. The iPhone app wasn't read.
order: 16
updated: auto
source: blockstream-desktop
source: blockstream-phone
source: blockstream-notes
source: blockstream-server
source: blockstream-network
source: blockstream-changes
related: /guides/edit-in-a-spreadsheet/
related: /guides/back-up-labels/
related: /wallets/
---
## Export on a computer

1. Choose **Transactions** in the side bar, then the tab **Transactions**.
2. Clear the search box and every filter. The file has only the rows that you see.
3. Choose **Export**.

The column `memo` has your notes and `txhash` the transaction. Transactions that aren't confirmed yet are missing, and so are Lightning payments. [The tool](/) reads this file.

## On a phone

The Android app has a note for each transaction, up to 200 characters, and nothing that saves them to a file. They have to be copied by hand.

## Import

There is none in either app. Notes can only be typed in, one at a time.

## Do notes come back when you restore the wallet?

That depends on the kind of wallet, by the newest source code of the library that both apps use:

- **A wallet with one key (singlesig):** no. The notes are only in the app's own storage on that computer or phone.
- **A multisig wallet that Blockstream signs with you:** yes. The notes are kept on Blockstream's server too, encrypted with a key that comes from your recovery words.
