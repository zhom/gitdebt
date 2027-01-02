---
title: MCP server
metaTitle: MCP server for GitHub repository data
description: Connect Claude, Cursor, VS Code or Codex to star history and repository health. Remote server, no API key.
order: 4
---

The server is at `https://api.gitdebt.com/mcp`. It uses the Streamable HTTP transport, needs no key and only reads data.

## Set it up

Claude Code:

```bash
claude mcp add --transport http gitdebt https://api.gitdebt.com/mcp
```

Codex:

```bash
codex mcp add gitdebt --url https://api.gitdebt.com/mcp
```

Cursor, in `.cursor/mcp.json`:

```json
{ "mcpServers": { "gitdebt": { "url": "https://api.gitdebt.com/mcp" } } }
```

VS Code, in `.vscode/mcp.json`:

```json
{ "servers": { "gitdebt": { "type": "http", "url": "https://api.gitdebt.com/mcp" } } }
```

In another client, add a remote or HTTP server with the same address and no authentication.

## Tools

| Tool | What it returns |
| --- | --- |
| `get_repository_report` | Stars, recent growth, milestones, commits, last commit and contributors of one repository |
| `get_star_history` | The stars of one repository by day, week, month or year, or on one date |
| `compare_repositories` | Stars now or on a past date, growth, commits and contributors of two to eight repositories, and one chart of all |
| `get_profile` | The stars and the most starred repositories of a user or an organization |
| `get_leaderboard` | Repositories by stars or by stars gained, by language, owner and age |
| `get_readme_images` | Snippets of the charts, cards and badges for a README |
| `check_readme` | Images in a README that no longer load, and the command that replaces them |

Try: "Compare the star growth of vite and webpack" or "Is this dependency still maintained?".

## What you can name

A repository can be `OWNER/REPO`, its GitHub address or a package: `npm:react`, `pypi:requests`, `cargo:tokio`, `go:github.com/gin-gonic/gin`, `maven:GROUP:ARTIFACT`, `nuget:NAME` or `rubygems:NAME`. A date can be a day (`2026-02-01`), a month (`2026-02`) or a year (`2026`).

When GitHub has a repository under a new name, the report gives that name. A name that does not exist gets an answer with the closest ones.

The server has no issues, pull requests, releases, licenses or download counts, and it does not say who starred a repository.

## A repository that is not read yet

The first call reads its star history from GitHub and returns it, usually within three seconds. The commit figures need an analysis of the repository, and the call waits up to 20 seconds for it. When it takes longer, the answer has the stars and tells the agent after how many seconds to call again.

## Without MCP

The [API reference](/docs/api) has an address for the data of each tool. For the star history of `get_star_history`, add `interval=month` to `stars.json`.
