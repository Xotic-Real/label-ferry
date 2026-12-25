---
title: Which Bitcoin wallets can export and import labels?
short_title: Wallets
description: A table of seventeen Bitcoin wallets, read from their source code, with the ways that labels get out and in, and what the import of each has a place for.
answer: Of the seventeen wallets here, eleven can export labels as a BIP 329 file, and nine can import one. Electrum has a format of its own. Bitcoin Core, Liana, Envoy, Wasabi, Zeus and the Blockstream App (formerly Green) can't take in a label file from another wallet, and Ledger's app has no labels to export.
updated: auto
source: bip-329
source: sparrow-labels
source: electrum-wallet
source: core-addresses
source: trezor-import
source: bitbox-notes
source: bluewallet-import
source: nunchuk-labels
source: specter-labels
source: safe-labels
source: safe-window
source: keeper-labels
source: cove-labels
source: liana-screen
source: envoy-labels
source: wasabi-keys
source: ledger-operation
source: zeus-sheet
source: blockstream-desktop
---
"BIP 329" is [the standard format for labels](/guides/bip-329/). Two wallets that both use it can still lose labels between them, since each import takes only some kinds of label. The last column says which. A coin there is what many wallets call a UTXO: one output of a transaction, which you can spend.

{{data wallets Wallet Export Import Takes}}

The page of each wallet names the version that was read, and the files to download have it too.

## What to take from it

- **Some pairs have nothing in common.** Trezor Suite's labels are on addresses and coins, and BlueWallet's import takes those on transactions only. So nothing goes from Suite to BlueWallet, though [some of it goes the other way](/guides/move-labels/).
- **An import that takes in only part says so in few wallets.** BlueWallet says beforehand that it takes only notes on transactions, and Specter counts what it left out. The BitBoxApp, Bitcoin Keeper and Bitcoin Safe say how many they took, and not what they left out. The rest say nothing, or say that the import worked.
- **One line can spoil a file.** Trezor Suite, Cove and Bitcoin Safe refuse a whole file if it has a kind of label that they don't know, which the example in the standard itself has. In Bitcoin Keeper a line without a label spoils the rest, while the app says that the import worked.

[The tool](/) makes a file for one wallet at a time, so that these don't happen to you.

## If your wallet isn't here

This site hasn't read it. Try this:

1. Look for an export called **Labels**, **BIP 329** or **CSV**, in the settings of the wallet or beside its list of transactions. If there is none, type [a list with two columns](/guides/edit-in-a-spreadsheet/): the ID or address, and the label.
2. Open the file in [the tool](/). It reads every BIP 329 file, and every table that has an ID or an address in one column and the label in another.
3. To bring labels in, save for **Another wallet that reads BIP 329**, and look for a few of them after the import. If the new wallet has no import, type in the few that matter, and [keep the file](/guides/back-up-labels/).

**With a hardware wallet,** such as a Ledger, a Coldcard or a Jade, the labels are as a rule in the program that you use it with, and not on the device. So look up that program. If you open the same device in a second program, your coins are there and your labels aren't, until you [move them](/guides/move-labels/).

## Each wallet

{{pages wallets}}
