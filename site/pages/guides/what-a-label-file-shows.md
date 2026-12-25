---
title: What does a label file give away?
short_title: What a label file shows
description: What somebody can learn from a Bitcoin wallet's label file, line by line, why it can't spend your bitcoin, and how to keep and delete it.
answer: Whoever has your label file can't spend your bitcoin. They can see which transactions, addresses and coins are yours, and what you wrote about them. If the file has a wallet's public key in it, they can see every payment, past and to come.
order: 7
updated: auto
source: bip-329
source: sparrow-labels
source: bluewallet-import
related: /guides/back-up-labels/
related: /privacy/
related: /guides/bip-329/
---
## Who can see a label

A label is a note that your wallet keeps for you about a transaction, an address or a coin. Some wallets call it a memo or a description. It isn't sent with a payment and isn't on the blockchain, so neither the person you pay nor anybody else can see it there.

Others can read your labels only if they get your wallet's file, a label file or spreadsheet that you exported, or a sync or backup that has them. So those are what to look after.

## What each kind of entry shows

- **Transaction (tx), coin (output) or input:** that you had a part in it. With the chain, which is public, that leads to amounts, dates and other addresses of yours.
- **Address (addr):** that it is yours, and everything that was ever paid to it.
- **Wallet key (xpub):** all addresses of that account, so its whole past and future.
- **Scan key of a silent payments wallet (spscan):** every silent payment to that wallet. It has a private key in it, though one that can't spend.
- **Origin:** a fingerprint of your key and the kind of wallet. By itself it leads nowhere, but it ties several files together.
- **The labels themselves:** names of people, shops and employers, in your own words.

Sparrow's file also has dates, amounts, fees and prices, and a line for every transaction and address, labelled or not.

## What it doesn't have

A label file has no recovery words and no key that can spend. If somebody asks you for "the file with the 12 or 24 words", that isn't a label file, and they want your bitcoin.

People do type such things into labels. [The tool](/) looks for recovery words and private keys before it opens a file, and refuses it if it finds any. It can miss some.

## How to handle it

- Delete the file once the import is done. The standard says the same: "Unencrypted exports should be deleted as soon as possible."
- If you keep it, [keep it encrypted](/guides/back-up-labels/).
- Don't send it by email or put it in a cloud folder as it is.
- Before you hand it to somebody, such as an accountant, leave out what they don't need.

## How to leave things out

- **Single labels:** open the file in [the tool](/) and choose **Leave out** beside each.
- **Dates, amounts, addresses and keys:** save it for **BlueWallet**. That file has only transactions and their labels. If the tool offers to keep the note of which wallet they came from, untick it.
- **For somebody who wants a spreadsheet:** save it as **A spreadsheet**. That one keeps everything, so delete the columns `origin` and `other`, and the rows of type `xpub` and `spscan`, before you pass it on.
