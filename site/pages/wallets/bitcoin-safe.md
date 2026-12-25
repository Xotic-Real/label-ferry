---
title: How do I export and import labels in Bitcoin Safe?
short_title: Bitcoin Safe
description: The way to the export and import of labels in Bitcoin Safe, how it splits a label at a hash sign, and what its snapshot can and can't bring back.
answer: In Bitcoin Safe, open the gear menu of the Addresses list. Export labels and categories and Import labels and categories are there. Exchange format (BIP329) is the one that other wallets read. The import also takes Electrum's own format.
applies: Bitcoin Safe {{fact safe}}, a version in development
order: 9
updated: auto
source: safe-labels
source: safe-screen
source: safe-window
source: safe-list
related: /guides/import-did-nothing/
related: /wallets/electrum/
related: /guides/join-label-files/
---
## Export

1. Open the wallet and choose **Addresses**.
2. In the gear menu, choose **Export labels and categories**, then **Exchange format (BIP329)**.

Bitcoin Safe has categories beside its labels, and writes them at the end of the label: `Rent #Household`. An address that you never named can be in the file too, with only its category.

**Export as CSV** in the same menu saves the list as a spreadsheet.

## Import

1. Copy your wallet file first.
2. In the same menu, choose **Import labels and categories**, then **Exchange format (BIP329)** or **Electrum Wallet**.
3. If something looks wrong, **Restore labels and categories snapshot** brings back the labels that the import replaced. Labels that it added stay, and only your copy of the wallet file is without them.

After the import, Bitcoin Safe says how many labels it updated. It counts those on coins, inputs and keys too, which it never shows.

## What to look out for

- **A space and a `#` in a label split it.** "Lunch #3" becomes the label "Lunch" in a category called "3".
- One line of a kind that it doesn't know stops the whole import, with an error. In Electrum's format, so does a label on a coin. [The tool](/) leaves such lines out and tells you.
- Labels on coins, inputs and keys are stored and never shown. The list of coins shows the label of the transaction.
- The mark of a frozen coin is stored too, and freezes nothing.
- A label that is there already is replaced, and its category is lost if the file has none.

## Labels on a second computer

Bitcoin Safe can keep labels in step between computers, and bring them back on a new one, with a sync key. The key is in its **Sync** tab. Keep it as well as your recovery words, since they don't replace it, and keep it private: it opens your labels.
