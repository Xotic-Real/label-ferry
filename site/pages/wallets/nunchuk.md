---
title: How do I export and import labels in Nunchuk?
short_title: Nunchuk
description: The way to the export and import of labels in Nunchuk on Android, where its import stops reading, and why its file can freeze coins that you never locked.
answer: On Android, open the wallet, then View wallet config, then the More menu: Export labels and Import labels are there, each with a choice of Nunchuk's own format or BIP 329. The import of BIP 329 takes labels on transactions and coins.
applies: Nunchuk {{fact nunchuk}} for Android. The other versions weren't read.
order: 7
updated: auto
source: nunchuk-labels
source: nunchuk-screen
source: nunchuk-words
source: nunchuk-sheet
source: nunchuk-sync
source: nunchuk-assisted
related: /guides/import-did-nothing/
related: /guides/frozen-coins/
related: /wallets/bluewallet/
---
## Export

1. Open the wallet, then its menu, then **View wallet config**.
2. In the **More** menu, choose **Export labels**, then **Nunchuk** or **BIP329**.

Nunchuk's own format keeps tags and collections. In the BIP 329 file they become words at the end of the label, such as `#collection_savings`.

For a spreadsheet, choose **Export transaction invoices** in the **More** menu, then **Export as CSV**. It has the notes on transactions, in the column `memo`. [The tool](/) reads it.

**The BIP 329 file can call a coin frozen that you never locked.** That happens to a coin that has a tag or is in a collection, and has no note of its own. A coin with a note that isn't locked is marked as free to spend. Either can surprise you in [a wallet that follows the mark](/guides/frozen-coins/), so look at your frozen coins there after the import.

## Import

1. In the same menu, choose **Import labels**, then the format of your file.
2. Nunchuk warns that labels may be replaced, and asks for the file.

If it gets to the end of the file, it says that the import is complete, however much it took.

## What to look out for

- **The import stops at an empty line,** and says that it is complete. At a transaction or a coin without a label it stops with an error. Either way, what came before is in, and what comes after isn't.
- **A BIP 329 file can lock a coin, or unlock one that you locked,** without a message.
- Labels on addresses, inputs and keys are skipped.
- A label on a coin is kept, but Nunchuk shows the one of its transaction in its place.
- **Importing Nunchuk's own format replaces everything:** all notes, tags, collections and locks of the wallet, not only those in the file.
- A transaction ID in capitals is stored and never found again.

[The tool](/) writes a file without empty lines, with only what Nunchuk uses.

## Do notes come back when you restore the wallet?

Those of an **assisted wallet** do, once you sign in: the app keeps them on Nunchuk's server too. Those of any other wallet are only on the phone, so export them.
