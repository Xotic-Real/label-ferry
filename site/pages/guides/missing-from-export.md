---
title: Why are labels missing from my export?
short_title: Labels missing from the export
description: What Bitcoin wallets leave out of their export of labels without saying so, wallet by wallet, and where to find what is missing.
answer: Some of what a wallet shows as a label isn't stored as one, and some exports follow a filter or an account. Electrum leaves out descriptions of payment requests and of invoices paid on the chain, and Bitcoin Core writes only the rows that you see.
order: 4
updated: auto
source: electrum-wallet
source: sparrow-labels
source: bluewallet-export
source: nunchuk-labels
source: safe-labels
source: wasabi-commands
source: core-addresses
source: core-transactions
source: trezor-export
source: trezor-legacy
source: trezor-words
source: bitbox-notes
source: liana-export
source: envoy-labels
source: cove-labels
source: keeper-labels
source: specter-labels
source: zeus-sheet
source: blockstream-desktop
related: /wallets/electrum/
related: /guides/back-up-labels/
related: /guides/import-did-nothing/
---
## What is missing, and where to find it

- **Electrum:** the label file has the labels that you typed, and the descriptions of Lightning invoices that you paid. Descriptions of payment requests and other invoices are in the history: open the **History** tab, choose **Tools**, then **Export**. [The tool](/) joins the two files.
- **Bitcoin Core:** receiving and sending addresses are two lists with an export each. They have only the rows that you see, and so has the list of transactions. Clear the search and the filters first.
- **Trezor Suite:** a file has one account. Export each. The names of accounts and of the wallet aren't in any of them. Labels from before Suite Sync are in it only if **Labeling** is set to **Legacy**: [how to get them](/wallets/trezor-suite/).
- **BitBoxApp:** accounts that aren't loaded are left out. Connect the BitBox first.
- **Liana:** a label that is shown because something related has one isn't in the file, and the names of keys aren't either.
- **Envoy:** tags of coins that you have spent are gone from the export, and from its backup too.
- **Cove:** its spreadsheet lacks transactions that aren't confirmed. The label file has them.
- **Bitcoin Keeper:** the file doesn't say which coins you marked as not to be spent.
- **Specter Desktop:** names that Specter gave by itself, such as "Address #4", are left out.
- **Zeus:** labels on coins aren't in its spreadsheets, and without **Download Complete Data** you get one month only.
- **Blockstream App:** the spreadsheet has only the rows that you see, and no transactions that aren't confirmed yet. On Android there is no export.
- **Wasabi Wallet** has no export in its menus. [Two commands](/wallets/wasabi/) list the labels.
- **Ledger Wallet,** once called Ledger Live, [has no labels](/wallets/ledger-wallet/) that could be exported.
- **Sparrow, BlueWallet, Nunchuk and Bitcoin Safe** put every label of the wallet into their BIP 329 file. If one is missing there, look in your other wallets and accounts.

## How to check an export

1. Open the file in [the tool](/). It says how many labels there are, and how many entries without one.
2. Search it for three labels that you know: an old one, a new one, and one on an address.
3. If one is missing, look at the list above for your wallet, and at [its page](/wallets/).
