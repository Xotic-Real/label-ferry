---
title: How do I move my labels from Sparrow to Electrum?
short_title: Sparrow to Electrum
description: The steps for moving labels from Sparrow to Electrum, why Electrum refuses Sparrow's label file, and which labels have no place in Electrum.
answer: In Sparrow, choose File, Export Wallet, Labels. Electrum can't read that file, so open it in the tool and save it for Electrum. Then in Electrum choose Wallet, Labels, Import.
applies: Sparrow {{fact sparrow}} and Electrum {{fact electrum}}
order: 2
updated: auto
source: sparrow-labels
source: sparrow-window
source: electrum-wallet
source: electrum-window
source: electrum-coins
related: /wallets/sparrow/
related: /wallets/electrum/
related: /guides/frozen-coins/
---
## The steps

1. In Sparrow, choose **File**, then **Export Wallet**, then **Labels**, then **Export File**.
2. Open the file in [the tool](/), choose **Electrum** and save it.
3. In Electrum, choose **File**, then **Save backup**, in case you want to go back.
4. Choose **Wallet**, then **Labels**, then **Import**, and pick the file.

## Why Electrum refuses Sparrow's file

Sparrow writes BIP 329, with one entry on each line. Electrum expects a single JSON object with an ID or an address for each label. A file with more than one line isn't that, so Electrum refuses it as broken.

## What stays behind

- **Labels on inputs and on wallet keys.** Electrum has no place for them.
- **Which coins are frozen.** Electrum doesn't read that from a file. Freeze them again in its list of coins.
- **The place of labels on coins.** Electrum takes them in and doesn't show them by themselves. One becomes the description of the transaction that the coin is from, and of the one that spends it, if those have no label of their own. So a payment can be called "sweep Rent (received)" in Electrum: that is the label of the coin that it spent.

The tool lists each of them before you save.

## Labels that Sparrow made

When you label an address or a transaction, Sparrow labels what belongs to it as well, with words such as "(received)" or "(change)" added. Its export doesn't tell them apart from yours, so they come along. In the tool you can search for them and leave them out.
