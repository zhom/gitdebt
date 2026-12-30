---
title: "Report new dependencies in a pull request"
metaTitle: "GitHub Action: report on new dependencies in a PR"
description: "A GitHub Action that comments on a pull request with the stars, commits, contributors and star history of each dependency that it adds."
updatedDate: "2026-12-30"
order: 2
faq:
  - question: "Which package managers does it read?"
    answer: "npm, PyPI, Cargo, Go, Maven, NuGet, RubyGems and GitHub Actions. The list of changes comes from GitHub's dependency graph."
  - question: "Does it report version updates?"
    answer: "No. It reports a dependency that the project did not have before. For updates, use the Renovate preset."
  - question: "Can it block a pull request?"
    answer: "No. It states figures and leaves the decision to the reviewer. The job does not fail because of a dependency."
  - question: "What happens with a pull request from a fork?"
    answer: "GitHub gives such a job a token that cannot write comments. The report is then in the summary of the job."
related:
  - label: "Repair README images with an action"
    href: "/integrations/readme-images"
  - label: "Check a dependency before you adopt it"
    href: "/use-cases/check-a-dependency"
  - label: "All integrations"
    href: "/integrations"
---

The action finds the dependencies that a pull request adds, looks up the GitHub repository of each one, and writes one comment with the figures. The reviewer sees who is behind the new package and how active it is, next to the code.

<img src="/screenshots/integration-github-actions.webp" width="1468" height="1700" alt="A pull request comment with the title 3 new dependencies: a table with the stars, commits, contributors and last commit of astro, serde and sharp, and the star history chart of astro." />

## Set it up

Save this as `.github/workflows/dependencies.yml`:

```yaml
name: Dependencies
on: pull_request
permissions:
  contents: read
  pull-requests: write
jobs:
  report:
    runs-on: ubuntu-latest
    steps:
      - uses: zhom/gitdebt-dependency-action@v1
```

The repository needs the dependency graph of GitHub: Settings, Advanced Security, Dependency graph.

## What the comment has

- The stars, and the stars gained in the last 30 days.
- The commits of the last 90 days, the contributors and the day of the last commit.
- The star history chart of each repository, in a fold.

The comment stays current when the pull request changes, and goes away when it adds no dependency any more. Packages that only a lockfile names are left out, because nobody chose them in the pull request.

The action sends the names of the new packages to gitdebt, and no token. Do not use it when your package names are private.

The action is in the [GitHub Marketplace](https://github.com/marketplace/actions/new-dependency-report). See [an example pull request](https://github.com/zhom/gitdebt-dependency-action/pull/1) or the [source and all inputs](https://github.com/zhom/gitdebt-dependency-action).
