---
title: "Show repository activity in Renovate pull requests"
metaTitle: "Renovate preset: commits and star history in PRs"
description: "Add one line to renovate.json, and each update pull request shows a badge with the recent commits of the dependency and a link to its star history."
updatedDate: "2026-12-30"
order: 3
faq:
  - question: "Do I need to install an app?"
    answer: "No. The preset is a file in a public GitHub repository. Renovate reads it when your configuration names it."
  - question: "What does a repository without recent commits show?"
    answer: "Its stars and forks. The badge with the commit count is only for a repository with commits in the last 30 days."
  - question: "Does it work with dependencies that are not on GitHub?"
    answer: "They keep an empty cell. gitdebt reads public GitHub repositories only."
  - question: "Does it change how Renovate updates my dependencies?"
    answer: "No. It only adds a column to the table in the pull request. Schedules, groups and automerge stay as they are."
related:
  - label: "New dependencies in a pull request"
    href: "/integrations/github-actions"
  - label: "Check a dependency before you adopt it"
    href: "/use-cases/check-a-dependency"
  - label: "All integrations"
    href: "/integrations"
---

[Renovate](https://docs.renovatebot.com) opens a pull request when a dependency has a new version. This preset adds one column to the table in it: a badge with the commits of the last 30 days, which links to the star history and health of the repository.

<img src="/screenshots/integration-renovate.webp" width="1468" height="380" alt="The update table of a Renovate pull request. The last column has the badge of withastro/astro: actively maintained, 148 commits in 30 days." />

## Add the preset

Put it in `renovate.json`, after `config:recommended`:

```json
{
  "$schema": "https://docs.renovatebot.com/renovate-schema.json",
  "extends": ["config:recommended", "github>zhom/renovate-config-gitdebt"]
}
```

The next pull request has the new column.

## Add the star chart for major updates

A second preset puts the star history chart under the table, in a fold that opens with a click. It does this only for major updates, where you read more before you merge:

```json
"extends": [
  "config:recommended",
  "github>zhom/renovate-config-gitdebt",
  "github>zhom/renovate-config-gitdebt:chart"
]
```

If your configuration sets `prBodyColumns` itself, add `"Repository"` to that list.

See [an example pull request](https://github.com/zhom/renovate-config-gitdebt/pull/2) or the [source of the preset](https://github.com/zhom/renovate-config-gitdebt).
