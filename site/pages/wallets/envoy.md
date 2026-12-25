---
title: How do I export and import labels in Envoy?
short_title: Envoy
description: How to export tags and labels from Envoy as a BIP 329 file, what is missing from it, and why it can't be imported into Envoy again.
answer: Open the main menu, then Backups, then Advanced Backups, and choose Export Tags & Labels (BIP-329). There is no import: Envoy gets labels back only from its own encrypted backup.
applies: Envoy {{fact envoy}}
order: 13
updated: auto
source: envoy-labels
source: envoy-screen
related: /wallets/sparrow/
related: /guides/back-up-labels/
related: /guides/missing-from-export/
---
## Export

1. Open the main menu, then **Backups**, then **Advanced Backups**. It is there only if Envoy has a mobile wallet. With Passport accounts alone there is no way to it.
2. Choose **Export Tags & Labels (BIP-329)**.

One file has the names of accounts, the tags of coins and the notes on transactions, for all accounts.

- **Tags of coins that you have spent aren't in it,** and Envoy doesn't say so.
- **Every coin that isn't marked as not to be spent is written as free to spend.** In another wallet that can [unfreeze a coin](/guides/frozen-coins/).
- If the export fails, Envoy shows nothing. Look whether the file is there.

## Import

There is none for a label file. Envoy's own backup, which is encrypted with the recovery words of its mobile wallet, brings back notes, tags and the marks of coins not to be spent. It can only be opened in Envoy.

[The tool](/) turns Envoy's file into one for another wallet, without the marks that would unfreeze a coin.
