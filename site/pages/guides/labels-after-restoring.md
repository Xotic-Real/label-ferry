---
title: Do my labels come back when I restore a wallet from its seed phrase?
short_title: Labels after restoring a wallet
description: Why a seed phrase, or recovery words, doesn't bring back wallet labels, where labels may still be on an old computer or phone, and how to get them into the restored wallet.
answer: In nearly every wallet, not from the words alone. The seed phrase, or recovery words, brings back your keys, and with them your coins. Labels are in the old wallet's file, in a file that you exported, or in a sync or backup that you had switched on.
order: 5
updated: auto
source: bip-329
source: electrum-wallet
source: sparrow-folder
source: wasabi-storage
source: envoy-screen
source: cove-backup
source: safe-screen
source: trezor-legacy
source: trezor-words
source: blockstream-server
source: nunchuk-sync
source: nunchuk-assisted
related: /guides/back-up-labels/
related: /guides/import-did-nothing/
related: /wallets/wasabi/
---
## Where the labels may still be

1. **On the old computer or phone.** If the wallet still opens there, export its labels now, before you do anything else. [The page for each wallet](/wallets/) has the menus.
2. **In an old wallet file.** Electrum keeps its files in a folder called `.electrum`, and on Windows in `Electrum` in the AppData folder. Sparrow uses `.sparrow`, and `Sparrow` on Windows. Each has a folder `wallets` inside. Look in backups of the computer too.
3. **In a sync or a backup of the wallet's own,** if you had switched it on. Electrum has a plugin called LabelSync, Trezor Suite has Suite Sync, and Bitcoin Safe has a sync key in its **Sync** tab. Cove has Cloud Backup, and Bitcoin Keeper and Envoy have backups of their own. Switch it on in the restored wallet too, or restore from it.
4. **In Dropbox, Google Drive or a folder,** if you used Trezor Suite before it had Suite Sync. [How to get those back](/wallets/trezor-suite/).
5. **On the server of a company that signs with you.** A multisig wallet that Blockstream signs with you [brings its notes back by itself](/wallets/blockstream-app/), and so does an [assisted wallet in Nunchuk](/wallets/nunchuk/), once you sign in.
6. **In a spreadsheet** that you once saved for your tax return.

Open an old wallet file in the wallet that made it, and nowhere else. It can have your keys in it. Never type your recovery words into a page or a tool that promises to find your labels.

## How to bring them in

1. Export the labels from the old wallet.
2. Open the file in [the tool](/), choose your new wallet and save it.
3. Wait until the restored wallet has loaded its transactions, then import the file.

If the restored wallet has another kind of address than the old one, it has other addresses and other transactions. Then the labels are fine and have nothing to stick to. Restore the wallet once more, and choose the kind of address that the old one had.

## If nothing is left

Labels can't be worked out from the chain, which knows nothing of them. What you can do is start again with the few that matter, in [a spreadsheet with two columns](/guides/edit-in-a-spreadsheet/), and [keep a copy](/guides/back-up-labels/) this time.
