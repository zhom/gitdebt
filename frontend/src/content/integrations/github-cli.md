---
title: "Star history in the terminal with the GitHub CLI"
metaTitle: "GitHub star history in the terminal (gh CLI)"
description: "Install the gh gitdebt extension to draw the star history of any public repository in the terminal, get it as JSON, or repair README images."
updatedDate: "2027-01-02"
order: 5
faq:
  - question: "Does the extension send my GitHub token?"
    answer: "No. It sends only the name of the repository to the gitdebt API, which needs no key."
  - question: "Does it work on Windows?"
    answer: "Yes. It is a bash script, and Git for Windows has the bash, curl and awk that it needs."
  - question: "Can an AI agent use it?"
    answer: "Yes. No command asks a question, --json gives the data as JSON, and gh gitdebt instructions prints short guidance for agents."
  - question: "Why can the first call for a repository take longer?"
    answer: "The star history comes within a few seconds. The commit figures need an analysis, and the command waits for it for up to 90 seconds. After that, the answer comes at once."
related:
  - label: "Repository stats API"
    href: "/guides/repository-stats-api"
  - label: "New dependencies in a pull request"
    href: "/integrations/github-actions"
  - label: "All integrations"
    href: "/integrations"
---

`gh gitdebt` is an extension for the [GitHub CLI](https://cli.github.com). Install it once:

```bash
gh extension install zhom/gh-gitdebt
```

Then give it a repository, or run it in a checkout with no name:

```text
$ gh gitdebt withastro/astro
withastro/astro

    65k                                           ▁▂▄▅▇█
                                             ▁▂▃▅▇██████
                                      ▁▂▃▅▆▇████████████
                                ▁▂▄▅▆▇██████████████████
                            ▂▃▅▇████████████████████████
                        ▂▃▅▆████████████████████████████
                    ▁▃▅█████████████████████████████████
                   ▆████████████████████████████████████
            ▁▂▄▄▅▆▇█████████████████████████████████████
      0 ▁▄▇█████████████████████████████████████████████
        2021-04-09                            2026-12-29

  Stars          65,018
  Commits        497 in the last 90 days, 464 in the 90 before
  Last commit    2026-12-29
  Contributors   1,246
  https://gitdebt.com/withastro/astro
```

## Commands

| Command | Result |
| --- | --- |
| `gh gitdebt OWNER/REPO` | Star history, commits, contributors and last commit day |
| `gh gitdebt OWNER/REPO --json` | The daily star series and the health data as JSON |
| `gh gitdebt OWNER/REPO --json --interval month` | The same with one row for each month |
| `gh gitdebt web` | The full report in the browser |
| `gh gitdebt readme` | The README block of the star chart, for light and dark themes |
| `gh gitdebt fix` | New addresses for the README images that no longer load |

`fix` changes the README in your checkout and does not commit, so `git diff` shows you each change.

## Use it in a script

`--json` prints one object. This line prints the stars of the last day in the series:

```bash
gh gitdebt cli/cli --json | jq '.stars.series[-1]'
```

The command ends with 0 when it worked, 1 when it failed, 2 for a wrong command and 3 when GitHub did not give the star history yet.

The code is on GitHub: [zhom/gh-gitdebt](https://github.com/zhom/gh-gitdebt).
