---
title: Privacy: your labels stay in your browser
short_title: Privacy
description: What happens to a label file that you open here, what this site and its host can see, and what they can't.
answer: A file that you open stays in your browser, and the page tells the browser to refuse every connection. The site sets no cookies, has no analytics or advertising, and loads nothing from any other site.
updated: auto
---
## Your label files

The tool works inside the page. When you open a file, your browser reads it from your disk, and the page works on it in memory. Nothing is stored, and when you close or reload the page, it is gone.

Each page has a line in its source, called a Content-Security-Policy, that the browser has to follow. On the page with the tool it allows no connection at all, not even to this site. [How to check that, and a copy to use without the internet](/offline/).

What the page can't prevent: a browser add-on or a program on your computer that reads what is on your screen.

## This site

There are no cookies, no analytics, no advertising, no forms and no sign-up. Only the page with the tool has a script. The site keeps no record of visits.

A search engine may tell the owner of a site how often its pages were shown or chosen in that engine's results. Those figures come from the search engine and name no reader.

## The host

The files are served by GitHub Pages. As with any web host, its servers receive each request, with the address it came from and the name of the browser. So GitHub can see that somebody at your address opened this page, but not that you opened a file here, or what is in it. GitHub says how it handles requests in its own privacy statement. This site's maker has no access to those logs.

If even that is too much, use [the offline copy](/offline/).
