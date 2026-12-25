---
title: How do I edit wallet labels in a spreadsheet?
short_title: Editing labels in a spreadsheet
description: How to turn a Bitcoin wallet's label file into a spreadsheet, change many labels at once and turn it back, or start from a list of your own.
answer: Open your label file in the tool and save it as a spreadsheet. Change the label column, save it as CSV, open that in the tool again and save it for your wallet. A list of your own with two columns works too.
order: 10
updated: auto
related: /guides/join-label-files/
related: /guides/back-up-labels/
related: /wallets/bitcoin-core/
---
## Change the labels of a wallet

1. Open the label file in [the tool](/), choose **A spreadsheet** and save `labels.csv`.
2. Open it in Excel, LibreOffice or Numbers. Change the column **label** and leave the others alone.
3. Save it as CSV, not as an Excel file.
4. Open it in the tool again, choose your wallet and save.

The other columns say what each label belongs to. The column **other** has details that the old wallet wrote, such as a date or a fee.

For a few labels you don't need a spreadsheet. In the tool you can type over any label.

## Start from a list of your own

A table with two columns is enough: a transaction ID or an address, and the label. Names above them help, such as **Txid** and **Label**. The tool finds out which column is which, and asks you if it can't tell. More columns do no harm.

## What to look out for

- **A `'` at the start of a label** is there on purpose. Without it a spreadsheet could take a label that starts with =, +, - or @ for a formula. The tool takes it off again.
- **Some spreadsheets change long numbers.** An ID with only digits and one "e" can turn into a number. If the tool says that an ID isn't one, look there first.
- **Commas or semicolons** between the columns are both fine.
- **A label with a comma in it** needs quotation marks around it. A spreadsheet program puts them there. If you type the file yourself, do it too.
