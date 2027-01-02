---
title: "Star history of your dependencies in VS Code"
metaTitle: "VS Code extension: star history of dependencies"
description: "Point at a package in package.json, Cargo.toml, pyproject.toml or go.mod and see the star history, commits and contributors of its repository."
updatedDate: "2027-01-02"
order: 1
faq:
  - question: "Which files does it read?"
    answer: "package.json, Cargo.toml, pyproject.toml, requirements files, go.mod, Gemfile, .NET project files, and the uses lines of GitHub Actions workflows."
  - question: "Does it send my code?"
    answer: "No. It sends the name of the package that you point at, and then the name of its repository. It sends no code, no file names and no identifier."
  - question: "What about private packages?"
    answer: "Put the start of their names in the setting gitdebt.hover.exclude, for example @acme/. The extension never sends a name that starts with one of these texts."
  - question: "Does it work in the browser?"
    answer: "Yes. It also runs in vscode.dev and github.dev."
related:
  - label: "Report new dependencies in a pull request"
    href: "/integrations/github-actions"
  - label: "Check a dependency before you adopt it"
    href: "/use-cases/check-a-dependency"
  - label: "All integrations"
    href: "/integrations"
---

You add a package to a project, and the manifest shows only its name and version. With this extension, point at the name and you see the project behind it: its star history, the commits of the last 90 days, the contributors and the last commit.

<img src="/screenshots/integration-vscode.webp" width="1280" height="800" alt="VS Code with a package.json file. The pointer is on astro, and a box shows 65,018 stars, 497 commits in 90 days, 1,246 contributors and the star history chart." />

## Install it

Install it from the [Visual Studio Marketplace](https://marketplace.visualstudio.com/items?itemName=gitdebt.gitdebt), or search for "gitdebt" in the Extensions view. Cursor, Windsurf and VSCodium get it from [Open VSX](https://open-vsx.org/extension/gitdebt/gitdebt).

It needs no account and no key.

## Commands for your own repository

- **gitdebt: Open the Report of This Repository** opens the report of the folder that you work in.
- **gitdebt: Insert the Star History Chart** writes the chart of your repository into the open Markdown file, for light and dark themes.
- **gitdebt: Repair the README Images That No Longer Load** checks the images of your README and changes the addresses that gitdebt can replace. You check the change and save the file.

## What it needs

The package must name a public GitHub repository as its source. The first time somebody asks for a repository, gitdebt analyzes its commits. If that takes longer than a few seconds, the box says so: point at the name again after a minute.

To turn the box off, set `gitdebt.hover.enabled` to `false`. The [source](https://github.com/zhom/gitdebt-vscode) is on GitHub under the MIT license.
