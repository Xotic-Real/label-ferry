---
title: How do I export and import labels in Electrum?
short_title: Electrum
description: The menus for exporting and importing labels in Electrum, what its label export leaves out, and how to get labels out of Electrum on an Android phone.
answer: To export, choose Wallet, Labels, Export. To import, choose Wallet, Labels, Import. The file is in Electrum's own JSON format, not BIP 329, and it leaves out descriptions of payment requests and of invoices that you paid on the chain.
applies: Electrum {{fact electrum}} on a computer
order: 2
updated: auto
source: electrum-wallet
source: electrum-window
source: electrum-history
source: electrum-coins
source: electrum-old-sheet
source: electrum-new-sheet
source: electrum-phone
source: electrum-sync
source: electrum-sync-menu
related: /guides/electrum-to-sparrow/
related: /guides/missing-from-export/
related: /wallets/sparrow/
---
## Export

1. Choose **Wallet**, then **Labels**, then **Export**.
2. For the rest, open the **History** tab, choose the **Tools** button, then **Export**, and save it as CSV.

The label file has the labels that you typed, and the descriptions of Lightning invoices that you paid. The history also has descriptions that Electrum takes from your payment requests and other invoices, or makes itself. It lacks payments that aren't confirmed yet. Open both files in [the tool](/) and you have them all.

Neither file says which coins are frozen.

## Import

1. Copy your wallet file first: **File**, then **Save backup**.
2. Choose **Wallet**, then **Labels**, then **Import**, and pick a file in Electrum's own format.

Electrum refuses a BIP 329 file with more than one line. [The tool](/) turns one into Electrum's format.

## What to look out for

- Electrum says that the labels were imported even if they belong to another wallet or have a slip in them.
- A label that is there already is replaced. An empty one in the file deletes it.
- A label on a coin isn't shown by itself. It becomes the description of the transaction that the coin is from, and with the word "sweep" before it, of the one that spends it. Both only if the transaction has no label of its own.
- Electrum's file doesn't say what each entry is. An ID with 64 characters can be a transaction or a Lightning payment.

## On an Android phone

The app for Android has no export or import of labels. It has a switch in its preferences, **Synchronize labels**, and Electrum on a computer has a plugin called **LabelSync**. With both on and the same wallet open, the computer gets the labels from the phone and can export them.

**That goes only for labels that you type or change after the switch is on.** Older ones stay on the phone, and the app has no button to send them. Change each one and change it back, or type them again on the computer.

The computer doesn't fetch new labels while the wallet is open. So choose **Wallet** there, then **LabelSync**, then **Force download**. Look whether they are all there before you give up the phone.

The labels go through a server of Electrum's, encrypted with a key that is made from the wallet's public key. Whoever has that public key can get them from the server and read them.

## The columns of the history

Since version 4.6.0 the spreadsheet starts with `oc_transaction_hash`, `ln_payment_hash`, `label`. In 4.5.8 it still started with `transaction_hash`, `label`. Programs that count columns, [Sparrow among them](/guides/electrum-to-sparrow/), still expect the old order.
