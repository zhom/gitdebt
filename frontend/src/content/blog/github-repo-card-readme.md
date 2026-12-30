---
description: How do you add a GitHub repo card for README? Paste one image URL inside a Markdown link with your owner/repo slug. Get the snippet and the dark variant.
faq:
  - answer: "Paste a Markdown image inside a link, using https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg as the image and your public slug in place of OWNER/REPO. GitHub renders it as a plain image, so no account, token, API key, build step or GitHub Action is needed. Add theme=dark for the dark variant."
    question: How do I add a GitHub repo card to a README?
  - answer: Private repositories do not work, because they are never analyzed or counted and the card covers public repositories only. A token is not needed either, since the card requires no sign-in or API key and works from the owner/repo slug alone.
    question: Do private repositories work, and do I need a token?
  - answer: A repository card covers one owner/repo, while a profile stats card summarizes a person or organization across many repositories. The repository card shows stars, forks, contributors, languages and a 90-day sparkline. A project README wants the repository card because it describes that one owner/repo.
    question: How is a repository card different from a profile stats card?
publishDate: "2026-12-29"
tags:
  - github readme
  - repo card
  - markdown
  - dark mode
  - repository health
title: How to add a GitHub repo card to your README in one line
updatedDate: "2026-12-30"
---

A GitHub repo card for README files is one image URL inside a Markdown link: use `https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg` as the image source and replace OWNER/REPO with your own slug.

The card suits a maintainer who wants one image that shows a public repository's stars, forks, contributors and languages. The gitdebt card draws those four readings plus a 90-day sparkline for a single owner/repo.

You will be able to paste a working snippet, add a dark variant, and see which questions the card leaves open, such as whether the project is still maintained.

> **Key Takeaways**
> - One `<picture>` element serves the dark or light card to each viewer from the same `card.svg` URL.
> - Popularity and upkeep need separate checks, so read commit-based [health readings](https://gitdebt.com/blog/github-repo-health-dashboard) for maintenance.

## How do you add a GitHub repo card for README files?

Adding a repo card to a README takes one Markdown line: an image wrapped in a link. The only input is the public repository's owner/repo slug.

1. Copy the slug from the repository URL (`github.com/OWNER/REPO`).
2. Paste this into your `README.md`:

```html
[![GitHub repo card for OWNER/REPO](https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg)](https://gitdebt.com/OWNER/REPO?ref=readme)
```

3. Replace both `OWNER/REPO` pairs with your slug, and keep `?ref=readme` on the link.
4. Commit, then open the repository page on GitHub.

The card is a plain image, so it uses the syntax [GitHub's formatting syntax docs](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax) describe: "You can display an image by adding! and wrapping the alt text in [ ]. Then wrap the link for the image in parentheses ()."

For `vitejs/vite`, the image source becomes `https://api.gitdebt.com/api/repos/vitejs/vite/card.svg` and the link becomes `https://gitdebt.com/vitejs/vite?ref=readme`.

When it works, the card appears on the repository page. A repository nobody has analyzed yet shows a placeholder.

You can also [chart any repository's star history](https://gitdebt.com/) first.

## How do you show a light and dark repo card in a README?

Wrap the card in a `<picture>` element so GitHub picks the dark or light drawing for each viewer. [GitHub Docs on image themes](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax) says you can set the theme an image is shown for "by using the HTML &lt;picture> element in combination with the prefers-color-scheme media feature."

1. Replace `vitejs/vite` with your own `owner/repo` slug in the link and in all three image URLs.
2. Paste the block into your README in place of the single Markdown image.

```html
<a href="https://gitdebt.com/vitejs/vite?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/vitejs/vite/card.svg?theme=dark">
    <source media="(prefers-color-scheme: light)" srcset="https://api.gitdebt.com/api/repos/vitejs/vite/card.svg?theme=light">
    <img alt="vitejs/vite repository card" src="https://api.gitdebt.com/api/repos/vitejs/vite/card.svg?theme=light">
  </picture>
</a>
```

3. Keep the `<picture>` inside the `<a>` tag, so the whole card stays clickable.
4. Switch GitHub between light and dark appearance in your settings and reload.

When it works, you see a dark card on a dark page and a light card on a light page. Both use the same `card.svg` URL; only `theme=dark` and `theme=light` differ.

The fallback `<img>` covers viewers whose client ignores the `<source>` tags. For more on the pattern, see our [guide to the README picture element](https://gitdebt.com/blog/github-readme-picture-element).

## What can a GitHub repo card for README not tell you?

A repository card can't tell you whether anyone is still working on the project, because stars and forks measure popularity, not upkeep.

For `vitejs/vite` or `facebook/react`, open the card, the [star-history chart](https://gitdebt.com/blog/read-star-history-chart) and the health reading from the same badges page. The card shows size and popularity, and the chart shows when attention arrived. Whether people are working on the project now comes from the health reading, through maintenance, ownership, repair load and debt markers.

Stars record what the crowd did. The health readings come from commits, which record what the maintainers did, and gitdebt never blends the two sources. Each is a directional signal rather than a verdict.

Our [repository health dashboard guide](https://gitdebt.com/blog/github-repo-health-dashboard) covers the four readings, and the [seven checks for an abandoned repo](https://gitdebt.com/blog/abandoned-github-repo) put them in order.

## Frequently asked questions

### How do I add a GitHub repo card to a README?

Paste a Markdown image inside a link, with `https://api.gitdebt.com/api/repos/OWNER/REPO/card.svg` as the image and your public slug in place of OWNER/REPO. Add `theme=dark` for the dark variant.

### Do I need a sign-in or a token to use the card?

According to [gitdebt's embed docs](https://gitdebt.com/badges), it needs no sign-in, token or API key, only the owner/repo slug.

### How is a repository card different from a profile stats card?

A repository card shows stars, forks, contributors, languages and a 90-day sparkline for one owner/repo. A profile stats card summarizes a person or organization across many repositories, so a project README wants the repository card.

## Paste the card, then check the commits behind it

Paste the card snippet into your README, replace `OWNER/REPO` with your slug, and commit. Then open the repository's [report on gitdebt](https://gitdebt.com/report) and read the star history and the commit-based health readings beside it.

Stars show a repository is popular; its commits show whether it is alive. To see both for another project, [chart any repository's star history](https://gitdebt.com/) and compare the two.

## Sources

[README badges and embeds | gitdebt](https://gitdebt.com/badges) · [Basic writing and formatting syntax - GitHub Docs](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax)

Facts checked on 26 December 2026 against 2 sources.
