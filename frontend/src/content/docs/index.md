---
title: Quickstart
metaTitle: Docs and quickstart
description: Read a repository, put its chart in a README, and connect a coding agent. No account and no API key.
order: 1
---

In each address, replace `OWNER/REPO` with a public GitHub repository, for example `facebook/react`.

## Read a repository

In a browser, open `https://gitdebt.com/OWNER/REPO`. In a terminal or an agent, ask for Markdown or JSON:

```bash
curl https://api.gitdebt.com/api/repos/facebook/react/report.md
curl https://api.gitdebt.com/api/repos/facebook/react/health.json
curl "https://api.gitdebt.com/api/repos/facebook/react/stars.json?from=2026-01-01"
```

`report.md` answers 200 with the report. For a repository that nobody opened before, it answers 202, puts the repository in a queue and tells you when to ask again.

The [command line](/docs/cli) has the same data for people and coding agents.

## Put a chart in a README

Paste this into `README.md` and replace `OWNER/REPO`:

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&ground=1" />
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark&animate=1" />
    <img alt="OWNER/REPO star history" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light&animate=1" />
  </picture>
</a>
```

The chart follows the light or dark theme of the reader. A reader who asks for reduced motion gets a still image.

The [badge studio](/badges) has every image with a preview. Its Markdown copy, [badges.md](https://gitdebt.com/badges.md), has every snippet and parameter in one file, for an agent.

## Repair a README

Find the images that no longer load, then replace them in your checkout:

```bash
curl https://api.gitdebt.com/api/md/fix/OWNER/REPO
curl -fsSL https://api.gitdebt.com/api/readme/OWNER/REPO/fix.patch | git apply --allow-empty
```

Read the diff before you commit. Two images of the same service can get the same replacement.

## Connect an agent

The MCP server needs no key. In Claude Code:

```bash
claude mcp add --transport http gitdebt https://api.gitdebt.com/mcp
```

[MCP server](/docs/mcp) has the setup for other clients and the list of tools.

An agent with a shell and no MCP client can install the skill, which sends it to the CLI and to these docs:

```bash
npx skills add zhom/gitdebt
```

## Read these pages as Markdown

Add `.md` to the address of a page: `https://gitdebt.com/facebook/react.md`, `https://gitdebt.com/pricing.md`, `https://gitdebt.com/docs/api.md`. [llms.txt](https://gitdebt.com/llms.txt) lists the pages to start from.
