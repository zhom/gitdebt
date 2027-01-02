---
title: Command line
metaTitle: Command line for GitHub star history
description: Star history, repository health and README repair in a terminal, with the GitHub CLI. No key and no prompt.
order: 3
---

`gh gitdebt` is an extension of the [GitHub CLI](https://cli.github.com). It sends no GitHub token to gitdebt.

```bash
gh extension install zhom/gh-gitdebt
gh gitdebt facebook/react
```

| Command | What it does |
| --- | --- |
| `gh gitdebt OWNER/REPO` | Star history, commits, contributors and last commit day |
| `gh gitdebt OWNER/REPO --json` | The daily star series and the health data as JSON |
| `gh gitdebt OWNER/REPO --json --from YYYY-MM-DD` | The same, with a star series that starts on that day |
| `gh gitdebt OWNER/REPO --json --interval month` | The same, with one row for each `week`, `month` or `year` |
| `gh gitdebt readme OWNER/REPO` | Prints the README block of the star chart |
| `gh gitdebt fix` | Repairs broken README images in this checkout. It does not commit |
| `gh gitdebt web OWNER/REPO` | Opens the report in the browser |
| `gh gitdebt instructions` | Guidance for coding agents |

Without `OWNER/REPO`, a command uses the repository of the current directory. No command asks a question.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Done |
| 1 | Failed. The message says what to do |
| 2 | Wrong command or flag |
| 3 | GitHub did not give the star history yet. Run the command again after a minute |

Without `--from` and `--interval`, `--json` prints each day since the first star, which is long for an old repository.
