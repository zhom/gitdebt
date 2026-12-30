---
title: "Repair README images with a GitHub Action"
metaTitle: "GitHub Action: fix broken README images"
description: "A GitHub Action that checks each week if the images in your README load, and opens a pull request that replaces the ones that do not."
updatedDate: "2026-12-30"
order: 5
faq:
  - question: "Which images can it replace?"
    answer: "Star history charts, profile stats cards, top languages, pinned repositories, trophies and contributor images from services that stopped or refuse to answer. It reports the others and leaves them."
  - question: "Does it work for a profile README?"
    answer: "Yes. Put the workflow into the repository that has the same name as your account."
  - question: "What if I do not want the change?"
    answer: "Close the pull request. The action does not open another one for the same images."
  - question: "Can I use it without a workflow?"
    answer: "Yes. Open gitdebt.com/fix and enter the repository, or run gh gitdebt fix in a checkout."
related:
  - label: "Fix a README in the browser"
    href: "/fix"
  - label: "How to fix a star history chart that stopped working"
    href: "/guides/fix-star-history-chart"
  - label: "All integrations"
    href: "/integrations"
---

Many README images come from free services, and some of those services stopped. The reader then sees a broken image, and the owner often does not know. This action asks for each image once a week and opens a pull request when one does not load.

<img src="/screenshots/integration-readme-images.webp" width="1468" height="560" alt="The pull request of the action: 3 images in README.md do not load. A table lists the line, the address and the replacement of each one." />

## Set it up

Save this as `.github/workflows/readme.yml`:

```yaml
name: README images
on:
  schedule:
    - cron: "23 5 * * 1"
  workflow_dispatch:
permissions:
  contents: write
  pull-requests: write
jobs:
  fix:
    runs-on: ubuntu-latest
    steps:
      - uses: zhom/gitdebt-readme-action@v1
```

Then allow the pull request in Settings, Actions, General: "Allow GitHub Actions to create and approve pull requests".

To start the first check now, open the workflow in the Actions tab and choose "Run workflow".

## Only check

With `mode: check`, the action changes nothing. The job fails when an image does not load, and its summary lists the images:

```yaml
      - uses: zhom/gitdebt-readme-action@v1
        with:
          mode: check
```

Only the address of an image changes. Your sizes, links and order stay. The repository must be public, because gitdebt reads the README from GitHub without a token.

The action is in the [GitHub Marketplace](https://github.com/marketplace/actions/fix-broken-readme-images), with its source and all outputs.
