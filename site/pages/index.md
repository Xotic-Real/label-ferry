---
title: Move your Bitcoin wallet labels
short_title: Home
description: Move labels between Sparrow, Electrum, Trezor Suite, BlueWallet and other Bitcoin wallets. Open the old label files, check them and save a file made for the new wallet, all in your browser.
answer: Open the label files of your old wallets, check them, and save a file made for your new one. The tool says what became of every label, and nothing leaves this page.
updated: auto
---
{{tool}}

## What it does

- It reads the label files of Sparrow, Electrum, Specter, Nunchuk and every wallet that follows [BIP 329](/guides/bip-329/), and spreadsheets from those, Bitcoin Core, Trezor Suite, the BitBoxApp and others.
- It makes the file for the wallet that you choose: Sparrow, Electrum, the BitBoxApp, Bitcoin Keeper, Bitcoin Safe, BlueWallet, Cove, Nunchuk, Specter Desktop or Trezor Suite, or any other that reads BIP 329. It can make a spreadsheet too.
- It tells you first what can't come along. Each wallet takes in something different, and most skip the rest without a word.
- It [joins several files](/guides/join-label-files/). Where they have different labels for the same thing, you choose.
- It puts right what would make a wallet skip a label, such as capitals in an address, stray spaces or a line break.
- It never writes anything into a wallet's file that would [unfreeze a coin](/guides/frozen-coins/).
- It is made for the browser of a computer or a phone, and works [without the internet](/offline/).
- It looks for recovery words and private keys before it opens a file, and refuses the file if it finds any. It [can miss some](/about/).

## Questions that people ask

- [How do I move labels from one wallet to another?](/guides/move-labels/) Export them, open the file here, choose the new wallet, and import what you saved.
- [How do I move my labels from Electrum to Sparrow?](/guides/electrum-to-sparrow/) Not with Electrum's spreadsheet: Sparrow reads the wrong column of it.
- [Why did my label import do nothing?](/guides/import-did-nothing/) Most wallets skip what they can't use, and don't say so.
- [Why are labels missing from my export?](/guides/missing-from-export/) Some of what a wallet shows isn't a label to it.
- [Do labels come back when I restore a wallet from its seed phrase?](/guides/labels-after-restoring/) In nearly every wallet, not from the words alone. They are in the wallet's file, in what you exported, or in a sync or backup that you had switched on.
- [Who can see my labels, and what does a label file give away?](/guides/what-a-label-file-shows/) A label isn't on the blockchain, and nobody you pay sees it. A label file shows which coins are yours, but has nothing that can spend them.
- [Which Bitcoin wallets can export and import labels?](/wallets/) A table of seventeen, read from their source code.
