---
title: "GitHub Readme Stats alternative for profile cards"
metaTitle: "GitHub Readme Stats alternative"
description: "The public GitHub Readme Stats server can be unreliable. Change one host name to get the same cards from gitdebt, or host your own copy."
updatedDate: "2026-12-30"
order: 5
faq:
  - question: "Why does my GitHub Readme Stats card not load?"
    answer: "Its README says that the public server is best effort and can be unreliable, because of rate limits and traffic peaks. It recommends that you run your own copy or use its GitHub Action."
  - question: "Do I have to change the parameters?"
    answer: "No. gitdebt accepts the same username, repo and theme parameters for the stats, top languages and pin cards. Change the host name and the path."
  - question: "Does gitdebt count private contributions?"
    answer: "No. gitdebt reads public repositories only. For private work, run your own copy of GitHub Readme Stats with your token."
  - question: "Does gitdebt have the WakaTime card?"
    answer: "No. The WakaTime and gist cards are only in GitHub Readme Stats."
related:
  - label: "How to add stats to a GitHub profile README"
    href: "/guides/github-profile-readme-stats"
  - label: "Fix the images in a README"
    href: "/fix"
  - label: "README templates"
    href: "/templates"
---

If a card from the public GitHub Readme Stats server does not load, change the host in the image address to `api.gitdebt.com`. The three common cards accept the same parameters there. To count private work or keep every option of the original, host your own copy.

## Change the address

| Card | Address on gitdebt |
| --- | --- |
| Stats | `https://api.gitdebt.com/api?username=LOGIN` |
| Top languages | `https://api.gitdebt.com/api/top-langs?username=LOGIN` |
| Pinned repository | `https://api.gitdebt.com/api/pin?username=OWNER&repo=REPO` |

`theme=dark` works as before. The cards look like gitdebt's own drawings, so check the result in both themes. For a profile with several dead images, the [README fixer](/fix) changes all of them in one step.

## What the cards count

GitHub Readme Stats shows commits, pull requests, issues, stars and a grade from GitHub's API. gitdebt's profile card shows the account's photo, the star history of its repositories and its languages. gitdebt gives no grade.

## Your own copy or a hosted card

| | GitHub Readme Stats, your own copy | gitdebt |
| --- | --- | --- |
| Setup | A Vercel project or a GitHub Action, and a GitHub token | None |
| Private contributions | Yes, with your token | No |
| Upkeep | You update it and renew the token | None |
| More cards | Gists and WakaTime | [Skyline, repository blocks and projects you helped build](/badges) |

## When GitHub Readme Stats is the better choice

- You want the grade, the WakaTime card or its large list of themes.
- You need private contributions in the numbers.
- You already run your own copy and it works.
