---
title: How do I move my labels from Electrum to Sparrow?
short_title: Electrum to Sparrow
description: The steps for moving labels from Electrum to Sparrow, why Electrum's history spreadsheet no longer works in Sparrow, and what comes along.
answer: In Electrum, choose Wallet, Labels, Export. Open that file in the tool and save it for Sparrow, then in Sparrow choose File, Import Wallet, Labels. Don't open Electrum's own files in Sparrow: it reads the wrong column of the history spreadsheet, and takes only pieces of some labels from the label file.
applies: Electrum {{fact electrum}} and Sparrow {{fact sparrow}}
order: 1
updated: auto
source: electrum-wallet
source: electrum-window
source: electrum-old-sheet
source: electrum-new-sheet
source: sparrow-labels
source: sparrow-window
related: /wallets/electrum/
related: /wallets/sparrow/
related: /guides/import-did-nothing/
---
## The steps

1. In Electrum, choose **Wallet**, then **Labels**, then **Export**.
2. Still in Electrum, open the **History** tab, choose **Tools**, then **Export**, and save it as CSV. It has descriptions that the label file lacks.
3. Open both files in [the tool](/). A label that is in both is joined into one.
4. Choose **Sparrow** and save the file.
5. In Sparrow, open the wallet and wait until its transactions are there. Save a copy of it: **File**, then **Export Wallet**, then **Sparrow**.
6. Choose **File**, then **Import Wallet**, then **Labels**, then **Import File**.
7. Sparrow doesn't say how many labels it took. Look for a few that you know.

## Why Electrum's spreadsheet doesn't work

Sparrow's own window says that it takes "Electrum history CSV". Its code takes the transaction ID from the first column and the label from the second. That was still right for Electrum 4.5.8.

Since version 4.6.0, Electrum has the ID of the Lightning payment in the second column and the label in the third. For an ordinary transaction the second column is empty, so Sparrow finds no label, skips the line and says nothing.

This comes from reading the source code of both, not from a trial with the two wallets.

## Why Electrum's label file doesn't work either

It isn't BIP 329, and Sparrow skips most of its lines. But if the label of a transaction has a comma in it, Sparrow reads the line as a row of a spreadsheet, takes the piece after the first comma, and puts it over the label that you had. "Rent, May" becomes `May"`. So a file that seems to do nothing can still spoil a few labels.

## Without the tool

Open the CSV file in a spreadsheet and delete every column but `oc_transaction_hash` and `label`. Save it as CSV and import that into Sparrow. Only labels on transactions come along that way, not those on addresses.

## What comes along

- Labels on transactions and on addresses that belong to the wallet.
- Labels on coins.

What doesn't: which coins were frozen, since neither of Electrum's files says so, and labels on Lightning payments, which Sparrow doesn't have.
