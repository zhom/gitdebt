---
title: "Star history on GitHub with a browser extension"
metaTitle: "GitHub star history extension: Chrome and Firefox"
description: "A free Chrome and Firefox extension that adds the star history of a public repository to its GitHub page, under About. No account and no token."
updatedDate: "2026-12-30"
order: 8
faq:
  - question: "Which pages does the extension change?"
    answer: "Only the front page of a public repository on github.com. Issues, pull requests, files and profiles stay as they are."
  - question: "Does it work with private repositories?"
    answer: "No. It contacts gitdebt only for repositories that GitHub marks as public."
  - question: "What does it send to gitdebt?"
    answer: "The owner, the name and the visible star count of each public repository that you open. It sends no cookie, account or identifier."
  - question: "Can I turn it off?"
    answer: "Yes. The switch in the toolbar popup turns off the section and the requests."
related:
  - label: "Star history in the terminal"
    href: "/integrations/github-cli"
  - label: "How to read a star history chart"
    href: "/blog/read-star-history-chart"
  - label: "All integrations"
    href: "/integrations"
---

The extension adds one section to the side of a repository page on GitHub, under About. You see how the stars grew without leaving the page.

Install it from the [Chrome Web Store](https://chromewebstore.google.com/detail/gitdebt-github-star-history/amklcgeemgpjacfhdhcekhnekmlhjibl) or from [Firefox Add-ons](https://addons.mozilla.org/firefox/addon/gitdebt-github-star-history/). Browsers that install from the Chrome Web Store, such as Brave, use the Chrome version.

<img src="/screenshots/integration-browser-extension.webp" width="1280" height="1146" alt="The GitHub page of facebook/react with a Star history section under About: a line from May 2013 to December 2026 and the stars of the last 7 and 30 days." />

## What it shows

- The whole star history as a small line. Point at it to read the exact count on a day.
- The stars of the last 7 and 30 days.
- Links to the full report and to a comparison with other repositories.

The section uses GitHub's own colors, so it follows your light, dark or high-contrast theme.

## Data

The [privacy text of the extension](https://github.com/zhom/gitdebt/blob/main/extension/PRIVACY.md) lists each field that it sends. The [source](https://github.com/zhom/gitdebt/tree/main/extension) has no build step, so you can read what runs in your browser.
