---
title: How do I move labels from one Bitcoin wallet to another?
short_title: Moving labels between wallets
description: The steps for moving labels between any two Bitcoin wallets, what each pair of wallets loses on the way, and when labels have nothing to stick to in the new wallet.
answer: Export the labels from the old wallet, open that file in the tool, choose the new wallet and save. Then import the saved file there. If you import the old file as it is, most wallets skip what they can't use and don't say so.
order: 0
updated: auto
source: bip-329
source: sparrow-labels
source: trezor-import
source: bluewallet-import
source: nunchuk-labels
source: core-addresses
source: bluewallet-export
source: specter-labels
source: specter-transactions
related: /wallets/
related: /guides/import-did-nothing/
related: /guides/back-up-labels/
---
## The steps

1. **Export.** [The page of your old wallet](/wallets/) has the menus, and says what its export leaves out. If it has none, [make a list of your own](/guides/edit-in-a-spreadsheet/).
2. **Open the file in [the tool](/).** You see every label, and can change or leave out any of them.
3. **Choose the new wallet.** The tool says which labels it has no place for. Save the file.
4. **Copy the new wallet's file,** in case you want to go back. Then import. The tool shows the steps for the wallet that you chose.
5. **Look for a few labels that you know.** Half of the wallets don't say how many they took.

## What the new wallet has a place for

| Labels on | Wallets that take them in |
| --- | --- |
| transactions | Sparrow, Electrum, BitBoxApp, BlueWallet, Nunchuk, Bitcoin Safe, Bitcoin Keeper, Cove |
| addresses | Sparrow, Electrum, Trezor Suite, Specter Desktop, Bitcoin Safe, Bitcoin Keeper, Cove |
| coins | Sparrow, Electrum, Trezor Suite, Nunchuk, Bitcoin Keeper, Cove |

The tool lists the labels that the new wallet has no place for, and its report keeps the list.

Specter Desktop is a case of its own. It has labels on addresses only, but it puts the label of a payment that you received on one of your addresses in it. The tool makes use of that.

## Some pairs

- **[Electrum to Sparrow](/guides/electrum-to-sparrow/)** and **[Sparrow to Electrum](/guides/sparrow-to-electrum/)** have a guide each.
- **Sparrow to Trezor Suite:** labels on transactions stay behind. Those on addresses and coins come along, with a file for each account.
- **Trezor Suite to Sparrow:** everything comes along. Suite's own file would also [unfreeze each coin in it](/guides/frozen-coins/) that you froze in Sparrow, and the tool's doesn't.
- **BlueWallet to Nunchuk:** labels on transactions and coins come along, and those on addresses stay behind. **The other way,** only those on transactions do, since BlueWallet takes nothing else.
- **BlueWallet to Trezor Suite:** labels on addresses and coins come along, and those on transactions stay behind. **The other way,** nothing does, since BlueWallet's import takes only notes on transactions.
- **Bitcoin Core to another wallet:** open its two lists of addresses in the tool. The labels are on addresses, so choose a wallet that takes those.
- **Ledger Wallet, formerly Ledger Live:** [it has no labels](/wallets/ledger-wallet/) to move.

## When the labels have nothing to stick to

A label belongs to one transaction, address or coin, by its ID. So it shows up only in a wallet that has the same ones, which means the same keys and the same kind of address. Opening your recovery words or your hardware wallet in the new program does that.

If you sent your coins to a wallet with new keys instead, the new wallet has other transactions. The old labels are still right for the old wallet, so [keep the file](/guides/back-up-labels/) as a record.
