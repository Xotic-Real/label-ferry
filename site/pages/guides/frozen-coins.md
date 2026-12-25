---
title: Can importing labels freeze or unfreeze my coins?
short_title: Frozen coins
description: How a label file can freeze coins (UTXOs) or unfreeze those that you had frozen, which wallets write and follow the mark, and how to move labels without it.
answer: Yes. A BIP 329 file can say of each coin whether it may be spent. Sparrow, Nunchuk, Cove and Specter Desktop follow it: they freeze a coin, or unfreeze one that you had frozen, along with the labels. Other wallets ignore it.
order: 8
updated: auto
source: bip-329
source: sparrow-labels
source: nunchuk-labels
source: cove-labels
source: specter-labels
source: trezor-export
source: bluewallet-export
source: envoy-labels
source: safe-labels
related: /guides/import-did-nothing/
related: /wallets/trezor-suite/
related: /wallets/bluewallet/
---
## How a coin gets unfrozen

A coin here is what many wallets call a UTXO. A line for one can have the word `spendable` with true or false. In a wallet that follows this mark, true unfreezes the coin. These wallets write it:

- **Trezor Suite** writes true for every coin in its file, since it has no such setting. The file has the coins that have a label.
- **BlueWallet** and **Envoy** write true for a coin that isn't frozen in them.
- **Nunchuk** writes true for a coin with a note that isn't locked. A coin with only a tag or a collection is written as frozen, though nobody locked it. [The tool](/) points such coins out.
- **Cove** writes false for a coin that you locked, and true for one that you unlocked again.
- **Bitcoin Safe** passes on what another wallet's file once told it.
- **Sparrow** and **Specter Desktop** write only false, for a frozen coin.

So if you froze a coin in Sparrow and then import labels from Trezor Suite, the coin is free to spend again if it has a label there. Sparrow doesn't mention it. After an import, look at your frozen coins.

## Which wallets follow the mark

Sparrow, Nunchuk, Cove and, for coins that aren't spent yet, Specter Desktop. Bitcoin Safe stores it and does nothing with it. Trezor Suite, BlueWallet, the BitBoxApp and Bitcoin Keeper ignore it, and Electrum's format has no place for it.

## What the tool does

In a file for a wallet, the tool writes the mark only for a coin that is frozen, and only if the wallet follows it. It never writes there that a coin may be spent, so an import can't unfreeze anything. Where the new wallet can't learn that a coin is frozen, the tool lists the coin, so that you can freeze it there by hand.

## Why it matters

People freeze a coin so as not to spend it by mistake, for example because it came from an exchange that knows their name, or because it is dust that somebody sent to track them. Once it is spent together with others, that can't be undone.
