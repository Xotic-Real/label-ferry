---
title: How do I back up my wallet labels?
short_title: Backing up labels
description: How to keep a copy of your Bitcoin wallet labels, since the seed phrase hardly ever brings them back: which file to keep, how to store it, and how to check it.
answer: Export the labels to a file now and then, and keep that file encrypted. A BIP 329 file or a spreadsheet can be read by other programs later. In nearly every wallet, the recovery words, or seed phrase, don't bring labels back by themselves.
order: 9
updated: auto
source: bip-329
source: electrum-wallet
source: envoy-screen
related: /guides/labels-after-restoring/
related: /guides/what-a-label-file-shows/
related: /guides/missing-from-export/
---
## The steps

1. Export the labels from your wallet. [The page for each wallet](/wallets/) has the menus and what each export leaves out.
2. Open the file in [the tool](/) and look whether what you know is there.
3. Keep the file that the wallet made, since it has everything that the wallet gave out.
4. If that file isn't BIP 329, keep a second one that other wallets read: choose **Another wallet that reads BIP 329** and save. The tool says what stays behind in it.
5. Put them where only you can open them: in an encrypted folder or archive, or as attachments in a password manager.
6. Open the encrypted copies once to see that they work. Then delete the ones that aren't encrypted.

Do it again after you have labelled a lot, and before you update or move the wallet.

## Where not to keep it

- **Not with your recovery words.** Whoever finds both has your bitcoin and its history. The words belong on paper or metal, and a label file belongs on a computer.
- **Not in a cloud folder or an email** without encryption. [It shows which coins are yours](/guides/what-a-label-file-shows/).

## Is the wallet's own file enough?

It has the labels in it, so a copy of it is a backup too. But in most wallets it also has your keys, locked only with your password, and it can be opened only in the wallet that made it. Keep it if you like, and the label file as well.
