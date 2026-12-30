---
title: "contrib.rocks alternatives for a contributor image"
metaTitle: "contrib.rocks alternatives"
description: "contrib.rocks shows contributor avatars in a README. gitdebt orders contributors by commits, has a dark version, and also shows each person's share."
updatedDate: "2026-12-30"
order: 4
faq:
  - question: "Is contrib.rocks free?"
    answer: "Yes. You need no account. You put the repository name into an image address."
  - question: "Can people click their own avatar in the image?"
    answer: "No. GitHub shows a README image as a picture, so links inside it do not work. The whole image can link to one page. all-contributors writes one link for each person into the README instead."
  - question: "Where does gitdebt get the contributors?"
    answer: "From the authors in the repository's git log. A person who only opens issues is not in it."
  - question: "Do bots appear in the image?"
    answer: "gitdebt leaves out bot accounts such as dependabot and renovate."
related:
  - label: "How to show contributors in a README"
    href: "/guides/show-contributors-in-readme"
  - label: "How to make a repository ready for contributors"
    href: "/guides/contributor-ready-repository"
  - label: "What a bus factor is"
    href: "/glossary#bus-factor"
---

contrib.rocks and gitdebt both give you a contributor image from the repository name, free and without an account. Choose contrib.rocks for a plain grid of avatars. Choose gitdebt when the image must follow a dark theme, or when you also want to show how the work is divided.

## Three ways to thank contributors

| Tool | What you add to the README | Order | Updates |
| --- | --- | --- | --- |
| contrib.rocks | One image address | Avatars in a grid, `max` and `columns` set the size | On its own |
| gitdebt | One image address for each theme | Most commits first | On its own |
| all-contributors | A table that its bot writes into the file | As you add people, also for work that is not code | A commit for each person |

all-contributors is the one that credits design, documentation or support work, because a person says who did what.

## Use the gitdebt image

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg?theme=dark" />
    <img alt="Contributors of OWNER/REPO" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg?theme=light" />
  </picture>
</a>
```

For the share of each top contributor, change `contributors.svg` to `bus-factor.svg`.

## When contrib.rocks is the better choice

- You want avatars only, in a grid with a fixed number of columns.
- You already use it and it looks right in your README. A working image needs no change.
