---
description: Need a GitHub contributor grid in your README? Paste one linked tile per person under Contributors. Add a text link to the contributors graph. Get the snippet.
faq:
  - answer: According to GitHub Docs, the List repository contributors endpoint groups commit author email addresses by account and links only the first 500 per repository. If you request anonymous contributors, the remaining addresses can appear without a linked account. The limit counts addresses, not people in your grid.
    question: "Why does GitHub's contributors API return anonymous contributors?"
  - answer: "When you request a repository's contributors through the GitHub REST API, the results can be a few hours old. According to GitHub Docs, this delay occurs because the API caches the contributor data it returns for the List repository contributors endpoint."
    question: How current is a contributors API response?
  - answer: "Use the contributor's displayed name or handle as the alternative text for their tile. In a README contributor grid, the image identifies a specific contributor. GitHub Docs describes alt text as a short text equivalent of what an image conveys."
    question: "What should a contributor tile's alternative text say?"
publishDate: "2027-01-02"
tags:
  - github
  - readme
  - contributors
  - github actions
title: How to add a GitHub README contributor grid without a token
---

**Use a GitHub contributor grid README snippet with [one tile per person](https://github.com/marketplace/actions/readme-contributors) to credit contributors in a public repository. Give each tile its own link and include a text link for readers who browse without images.**

With hosted tiles, you don’t need a token for a public repository. Paste the GitHub contributor grid README snippet into `README.md`. Add a text link for readers who don’t load images.

Decide who gets a tile before you commit. [GitHub’s contributors graph](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-a-projects-contributors) shows who contributed commits. To recognize people who triage issues, thank them by name outside the generated block.

> **Key Takeaways**
>
> - Try generating [gitdebt contributor tiles](https://gitdebt.com/badges) for a public repository without an account, token, API credentials or a GitHub Action.
> - Save a copy of the snippet so you can compare it with `README.md` if a tile goes missing.
> - If pushes to `main` trigger your workflow, reserve write access for the job that commits and pushes README edits.

## How do I add a GitHub contributor grid to my README?

Place the contributor grid under `## Contributors` in `README.md` and link to [GitHub’s contributors graph](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-a-projects-contributors) on a separate line beneath the tiles.

![Illustration for How do I add a GitHub contributor grid to my README?](https://api.birchseek.com/m/6vtkPTVd_x6zEBYY_xKHx7qjlWeuvveu.webp)

1. Start with a public repository’s `owner/repo` slug and an editable `README.md`. If you need a starting file, choose a [library or application README template](https://gitdebt.com/templates). For Vite, enter `vitejs/vite` in [gitdebt README images](https://gitdebt.com/badges) and verify the repository name.

2. Choose contributor tiles. Check that each tile has its own link and that the `href` points to the intended page.

3. Copy and paste the full snippet, keeping `?ref=readme` on every link that includes it. For Vite, label the text link `View Vite contributors on GitHub` and check that its path is `vitejs/vite/graphs/contributors`.

4. In the `README.md` preview, open two tiles separately and compare their destinations with the links in the snippet. Reload the preview with images turned off. Tab to the text link and press Enter to confirm it opens Vite’s contributors graph.

Use [GitHub’s link and image syntax](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax) to correct any formatting errors. Before you commit, check the diff for unrelated edits. If you’re replacing a grid, make sure the names you added by hand are still there.

## Should I use hosted tiles, a GitHub Action or an Insights link?

If you’re keeping the README text-only, link to Insights. Otherwise, choose hosted tiles to manage links by hand or a GitHub Action to set rules for who gets credit.

| Method | Contributor source | What to commit | Automated write access | Membership controls |
| --- | --- | --- | --- | --- |
| [gitdebt tiles](https://gitdebt.com/badges) | Selected snippet | README links to hosted images | None | Edit individual links |
| [Contribute List](https://github.com/marketplace/actions/contribute-list) | GitHub API | Workflow and generated README table | For workflow pushes | Collaborators, bots, named users |
| [README contributors](https://github.com/marketplace/actions/readme-contributors) | Contributors API and merged PRs | Workflow, marked README, optional SVGs | For a separate push step | Bots omitted; `exclude` |
| [Insights](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-a-projects-contributors) | GitHub’s graph | README text link | None | Commit attribution |

To credit a release bot under `Contributors`, set Contribute List to include bots.

Choose README contributors for co-author credit. Its Marketplace listing says that when GitHub’s contributors API lags, the Action adds authors of merged pull requests and co-authors named in `Co-authored-by` trailers.

README contributors uses HTML markers to identify the block it writes in `README.md`. If you use the Action to generate SVG layouts for Pages, commit those files in a separate workflow step.

## How do I fix a broken GitHub contributor grid README snippet?

Search the committed `README.md` for the person’s name or handle. 

1. If the link exists but the image is blank, open the image URL (`src`) directly. If it fails there too, follow the [gitdebt README repair instructions](https://gitdebt.com/fix) and retest the image.

2. For a tile that opens the wrong page, compare the surrounding link’s `href` with the person’s link in [gitdebt’s contributor tile snippet](https://gitdebt.com/badges). Include `?ref=readme` in the comparison.

3. If the link’s missing, search your saved snippet for the person’s handle. If it’s there, copy the full tile into `README.md` and preview the change. Otherwise, review your contributor list before generating a fresh snippet.

4. If an Action generates the grid, compare its source list and filters with the generated README block. [README contributors](https://github.com/marketplace/actions/readme-contributors) reads GitHub’s contributors API, omits bots and honors `exclude` when set.

Use these checks from [GitHub’s contributors graph documentation](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-a-projects-contributors) only for the graph in Insights:

- Identify which of the person’s commits reached the default branch.
- Exclude merge commits and empty commits, then check whether the author ranks in the top 100 by commit count.
- Compare each commit’s author email with the addresses linked to the intended GitHub account.
- If someone rewrote the repository’s history, follow GitHub’s guidance on when to recheck the graph and what to do if old entries remain.

## Frequently asked questions

GitHub’s [List repository contributors endpoint](https://docs.github.com/en/rest/repos/repos#list-repository-contributors) applies its account-linking limit to email addresses, not to the number of people in your grid.

### Why does GitHub's contributors API return anonymous contributors?

GitHub groups commit author email addresses by account and links only the first 500 addresses per repository. If you request anonymous contributors, the remaining addresses can appear without a linked account.

### How current is a contributors API response?

GitHub Docs says the REST API caches contributor data, so results can be a few hours old.

### What should a contributor tile's alternative text say?

Use the contributor’s displayed name or handle. [GitHub’s formatting guide](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax) describes alt text as a short text equivalent of what an image conveys.

## Sources

[README contributors · Actions · GitHub Marketplace · GitHub](https://github.com/marketplace/actions/readme-contributors) · [Viewing a project's contributors](https://docs.github.com/en/repositories/viewing-activity-and-data-for-your-repository/viewing-a-projects-contributors) · [REST API endpoints for repositories: List repository…](https://docs.github.com/en/rest/repos/repos#list-repository-contributors) · [Basic writing and formatting syntax](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax)

Facts checked on 30 December 2026 against 4 sources.
