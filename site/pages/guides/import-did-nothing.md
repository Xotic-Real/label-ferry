---
title: Why did my label import do nothing?
short_title: The import did nothing
description: The usual reasons why a Bitcoin wallet imports a label file and shows no labels, the most likely first, and how to tell which one it is.
answer: Most wallets skip what they can't use and don't say so. The usual reasons are a file in another wallet's format, a note in the file that names another wallet, and labels on things that the new wallet has no place for.
order: 3
updated: auto
source: bip-329
source: sparrow-labels
source: electrum-wallet
source: trezor-rules
source: trezor-import
source: bitbox-notes
source: nunchuk-labels
source: cove-labels
source: keeper-labels
source: bluewallet-import
source: safe-labels
related: /guides/electrum-to-sparrow/
related: /guides/missing-from-export/
related: /wallets/
---
## The reasons, the most likely first

1. **The file is in another format.** Electrum's label file isn't BIP 329, and most other wallets expect that. Sparrow skips nearly every line of Electrum's file and closes the window as if all were well. Look at your labels all the same: from a label with a comma in it, it takes [a piece, and overwrites yours](/guides/electrum-to-sparrow/).
2. **It is a spreadsheet with the columns in another order.** [Electrum's history in Sparrow](/guides/electrum-to-sparrow/) is the best-known case.
3. **The file says that the labels belong to another wallet.** A line can have a note called `origin`, with the fingerprint of the key and the kind of address. Sparrow, Bitcoin Keeper and BlueWallet skip a line whose note differs from the open wallet, and only BlueWallet says how many. A wallet that was watch-only often doesn't know its real fingerprint, so the same wallet with its keys looks like another one.
4. **The labels are on something that the wallet has no place for.** Trezor Suite throws away labels on transactions, and the BitBoxApp those on addresses. [The table of wallets](/wallets/) says who takes what.
5. **The wallet hadn't loaded yet.** Sparrow puts a label only on a transaction that it already has.
6. **An ID is written differently.** Capitals in a transaction ID or a space beside it are enough for most wallets not to match it.
7. **One line spoiled the rest.** Nunchuk stops at an empty line and says that the import is complete. Bitcoin Keeper stops storing at a line without a label, after it has said that the import worked. Trezor Suite, Cove and Bitcoin Safe refuse the whole file for one line that they don't know, though they do say so.

## How to find out which one it is

Open the file in [the tool](/) and choose your new wallet. It says what the file is, puts right what it can, and lists every label that this wallet would skip, with the reason. Then save the file that it makes and import that.

If nothing helps, look whether one label is there at all: search the new wallet for a transaction whose label you know.

## What the standard says

BIP 329 lets a wallet ignore entries that it doesn't store. It suggests a warning only for a label that is cut off. So a wallet can follow the standard and still leave you guessing.
