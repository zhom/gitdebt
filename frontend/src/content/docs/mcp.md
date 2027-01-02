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
| `get_repository_report` | Stars, growth records, milestones and health of one repository |
| `get_star_history` | The star series of one repository, by day, week, month or year |
| `compare_repositories` | Stars and growth of two to eight repositories, and one chart of all |
| `get_profile` | Totals over the public repositories of a user or an organization |
| `get_leaderboard` | Repositories by stars or by stars gained, by language and age |
| `get_readme_images` | Snippets of the charts, cards and badges for a README |
| `check_readme` | Images in a README that no longer load, and the command that replaces them |

Try: "Compare the star growth of vite and webpack" or "Is this dependency still maintained?".

## A repository that is not read yet

The first call reads its star history from GitHub and returns it, usually within three seconds. The health figures need an analysis of the commits. When it is not done, the report says so and tells the agent after how many seconds to call again.

## Without MCP

The [API reference](/docs/api) has an address for the data of each tool. For the star history of `get_star_history`, add `interval=month` to `stars.json`.
