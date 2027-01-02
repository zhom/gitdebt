---
title: "GitHub star history and milestones in n8n"
metaTitle: "n8n node: GitHub stars, milestones and health"
description: "n8n nodes that read the star history and health of a public GitHub repository, and start a workflow when it passes a star milestone. No key."
updatedDate: "2027-01-02"
order: 4
faq:
  - question: "Do I need a credential?"
    answer: "No. The gitdebt API is public. The nodes send only the name of the repository or package."
  - question: "How often does the trigger look?"
    answer: "As often as you set in Poll Times. Once an hour is enough, because the star counts change within a few hours."
  - question: "Does a milestone start the workflow twice when stars are lost and come back?"
    answer: "No. Each milestone starts the workflow once."
  - question: "Can an AI agent use the node?"
    answer: "Yes. Connect it to an AI Agent node as a tool. The Get Report operation gives the whole report as Markdown."
related:
  - label: "Repository stats API"
    href: "/guides/repository-stats-api"
  - label: "Star history in the terminal"
    href: "/integrations/github-cli"
  - label: "All integrations"
    href: "/integrations"
---

`n8n-nodes-gitdebt` adds two nodes to [n8n](https://n8n.io). One reads repositories and leaderboards. The other starts a workflow when a repository reaches a number of stars.

<img src="/screenshots/integration-n8n.webp" width="1440" height="900" alt="An n8n workflow with every operation of the gitdebt node, the gitdebt Trigger, and an AI agent that has gitdebt as a tool." />

## Install it

In n8n, open **Settings**, **Community nodes**, **Install**, and enter:

```text
n8n-nodes-gitdebt
```

It works with n8n 1.123 and later. n8n 3 accepts a node that n8n has not verified yet only with this environment variable:

```text
N8N_UNVERIFIED_PACKAGES_ENABLED=true
```

The verification of this node by n8n is in progress.

## Post a star milestone to Slack

1. Add **gitdebt Trigger**. Enter your repository, choose the event **Star Milestone** and set **Every** to 1000.
2. Add **Slack**, Send a Message, with this text:

```text
{{ $json.repo }} has {{ $json.milestone }} stars! {{ $json.url }}
```

The same trigger works with Discord, Telegram, email or a post on social media.

## What the nodes can do

| Node | Operation or event | Result |
| --- | --- | --- |
| gitdebt | Get Health | Stars, commits of the last 90 days, contributors, last commit day |
| gitdebt | Get Star History | One item for each day, with the total and the stars gained |
| gitdebt | Get Report | The report as Markdown, for an AI model or a message |
| gitdebt | Find by Package | The GitHub repository of an npm, PyPI, Cargo, Go, Maven, NuGet or RubyGems package |
| gitdebt | Leaderboard: Get Many | The repositories with the most stars, or the most stars gained in 1 to 365 days |
| gitdebt Trigger | Star Milestone | The stars pass the next step |
| gitdebt Trigger | Strong Day | One day gained at least your number of stars |

The first time somebody asks for a repository, gitdebt reads its star history from GitHub and analyzes its commits. That takes a few seconds for most repositories, and the node waits for up to 90.

The package is on [npm](https://www.npmjs.com/package/n8n-nodes-gitdebt), and its [source](https://github.com/zhom/n8n-nodes-gitdebt) is on GitHub under the MIT license.
