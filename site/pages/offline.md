---
title: Use Label Ferry without the internet
short_title: Offline copy
description: The whole label tool as one file that works in a browser without an internet connection, which browsers it needs and where it was tried, and a program for the command line.
answer: Download the one file below, switch off your internet and open it in your browser. It is the whole tool. It has nothing to install and can't connect to anything.
updated: auto
---
{{offline}}

## Check the file

The hash above lets you see that the file on your computer is the one from this site.

- **Windows,** in PowerShell: `Get-FileHash label-ferry.html`
- **macOS,** in Terminal: `shasum -a 256 label-ferry.html`
- **Linux:** `sha256sum label-ferry.html`

It says nothing about whether this site can be trusted. For that, the source code is open, and the file itself is readable: open it in a text editor.

## Why it can't send anything

The file tells your browser, in its first lines, to refuse every connection: `connect-src 'none'`. The part that reads your labels is a WebAssembly module without any imports, which means that it can compute and do nothing else. The tool on the front page works the same way.

A browser add-on can still read what is on any page. If you have some that you don't know well, use a private window, where most of them are switched off.

## Which browsers, and on a phone

The tool needs a browser from 2022 or newer: Chrome, Edge, Firefox, Safari or one that is built on them. That goes for phones too. There it opens label files from the phone's own storage and saves the new one there, so a wallet on the same phone can import it, with no computer in between.

It was tried in Chromium on a computer, also with the screen and the touch of a phone. It wasn't tried on a phone itself, or in Firefox or Safari.

## A program for the command line

The same tool is there as a program for 64-bit Linux, in the folder `bin` of the source code. It does what the page does and writes the same files, byte for byte.

```text
label-ferry old-wallet.json
label-ferry old-wallet.json laptop.jsonl --to sparrow --out labels.jsonl --report report.txt
```

The first line says what is in a file and changes nothing. The second joins two files for Sparrow and writes a report of what became of each label.
