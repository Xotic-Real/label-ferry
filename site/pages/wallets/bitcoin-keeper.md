---
title: How do I export and import labels in Bitcoin Keeper?
short_title: Bitcoin Keeper
description: The way to the export and import of labels in Bitcoin Keeper, which labels its import skips, and why an imported label can stand beside the old one unseen.
answer: Open the wallet, choose its settings button, then Import/Export Wallet Labels. Both ways use BIP 329. Keeper takes a label only if the file says that it belongs to this wallet, or doesn't say at all.
applies: Bitcoin Keeper {{fact keeper}}
order: 10
updated: auto
source: keeper-labels
source: keeper-storage
source: keeper-transaction
related: /guides/import-did-nothing/
related: /wallets/nunchuk/
related: /guides/join-label-files/
---
## Export

1. Open the wallet and choose its settings button.
2. Choose **Import/Export Wallet Labels**, then **Export Labels**.

The file doesn't say which coins you marked as not to be spent. Write those down.

## Import

1. Get the file onto your phone in a way that you trust, such as a cable.
2. Choose **Import/Export Wallet Labels**, then **Import Labels**, and pick the file.

## What to look out for

- **A label whose `origin` names another wallet is skipped.** Keeper tells you only how many labels fitted. If none did, it says that there are no labels for this wallet.
- Keeper says that the import worked before it has stored anything. A line without a label spoils the rest, and the message stays the same.
- **An old label isn't replaced.** The new one is stored beside it, and for a transaction only the first one is shown.
- A transaction ID in capitals is stored and never found again.

If your files name one wallet, [the tool](/) leaves the `origin` out, so that Keeper can't skip a label because of it. If they name several, it keeps it, and Keeper takes only the labels of the wallet that is open.
