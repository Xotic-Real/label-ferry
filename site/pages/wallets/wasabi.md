---
title: Can I export labels from Wasabi Wallet?
short_title: Wasabi Wallet
description: Why Wasabi Wallet has no export of labels in its menus, where it keeps them, and how to get them out with its commands gethistory and listkeys.
answer: Not from its menus: Wasabi has neither an export nor an import for labels there. Its commands gethistory and listkeys do answer with them. Labels of addresses are in the wallet's file and labels of transactions in separate files, and both stay behind when you recover the wallet from its recovery words.
applies: Wasabi Wallet's source code of {{read-day wasabi-keys}}
order: 14
updated: auto
source: wasabi-keys
source: wasabi-storage
source: wasabi-files
source: wasabi-commands
source: wasabi-settings
source: wasabi-received
related: /guides/labels-after-restoring/
related: /guides/back-up-labels/
related: /wallets/
---
## Where the labels are

- **Labels of addresses** are in the wallet's file, whose name ends in `.json`. The file also has the encrypted secret of the wallet and its extended public keys, so it isn't one to hand to anybody or to open in a tool.
- **Labels of transactions** are in two files, both called `Transactions.sqlite`. The one in the folder `ConfirmedTransactions` has nearly all of them. The one in the folder `Mempool` has those of payments that aren't confirmed yet.

## What this means for you

- A copy of the wallet's file and of both files called `Transactions.sqlite` is the only backup of your labels. Recovering a wallet from its recovery words brings none of them back.
- Moving the wallet's file alone to another computer loses the labels of payments that you sent. A payment that you received gets the label of its address again.
- To move to another wallet, make a spreadsheet with two columns, the transaction ID or address and the label. For a few labels, type them. [The tool](/) turns it into [a file for your new wallet](/guides/edit-in-a-spreadsheet/).

## With commands

Wasabi has a server for commands, called RPC, for those who are used to a command line. It is off until you switch it on. `gethistory` answers with the ID (`tx`) and the label of each transaction, and `listkeys` with each address and its label. Copy those into the spreadsheet, and switch the server off again.

The command `setlabel` puts a label on one address of the wallet at a time. That is the only way to bring labels in, apart from typing them.

## Labels that aren't yours

Wasabi mixes labels: change gets the labels of the coins that were spent and of the person you paid. It also takes a comma or a colon as the start of another label, and puts them in alphabetical order. So a label there can differ from what you typed.
