---
description: How do you find the most revisited files in a git repo? Run one git log pipeline that counts commits per file, then check renames. Get the exact command.
faq:
  - answer: "Run git log --follow --oneline -- path/to/file and count the lines. Each line the command prints is one commit, so the number of lines is the number of commits that touched the file. The --follow flag continues history across renames, but git documents it as working for a single file only, so it can't rank a whole repository."
    question: How do I count the commits that touched one file?
  - answer: Add the directory as a pathspec after -- in the same command. The directory takes the place of the file path that follows the double dash, so the log covers commits that touched files in that directory rather than a single file.
    question: How do I limit the ranking to one directory?
  - answer: The git-extras package provides a ready-made command for this, git effort, which reports commits and active days per file. Both figures come back for every file from a single command, so you do not run git log separately for each path.
    question: Is there a ready-made tool?
  - answer: Compare a recent --since window with the full history. A short window shows current attention; the full history also carries old, finished work. Running both and comparing the two rankings shows which files are busy now and which ones owe their commit counts to work that is finished.
    question: How long a time window should I use?
publishDate: "2026-12-18"
tags:
  - git log
  - git history
  - file change frequency
  - code churn
  - command line
title: How to find the most revisited files in a git repo with git log
---

**To find the most revisited files in a git repo, run `git log --name-only --pretty=format: | sort | uniq -c | sort -rn | head`, a pipeline from [Stack Overflow's most-changed-files thread](https://stackoverflow.com/questions/7686582/finding-most-changed-files-in-git). It counts the commits that touched each file, not lines changed. That is [file change frequency](https://gitdebt.com/blog/code-churn-hotspots): it identifies frequently revisited files without claiming those changes were unstable or defective.**

When you clone an unfamiliar repository or audit a dependency, you rarely have time to read every file. To find most revisited files in git repo history, build a ranked list of the files that commits touch most; it tells you where to start.

You can build that list in a terminal or, for a public repository, in a browser. Both readings are about files, never about the people who edited them.

> **Key Takeaways**
> - Add `--no-merges` so merge commits do not list the same paths a second time.
> - `--follow` takes one file, so check a renamed file separately with `git log --follow`.
> - Fix-labelled changes (commits whose message matches a fix heuristic) are a separate reading from all-commit counts.
> - Pair each count with file size or complexity, since churn is [a prompt to inspect, not proof of instability or defects](https://gitdebt.com/blog/code-churn-hotspots).

## How do you find the most revisited files in a git repo?

One `git log` pipeline finds the most revisited files by counting how many commits touched each path. A high count records that a file was revisited often; it does not measure defects or instability.

![Illustration for How do you find the most revisited files in a git repo?](https://api.birchseek.com/m/Uu5UahigUQtnWmIre6vaixMYxRwZRa96.webp)

1. Open a terminal in a clone (for example `vitejs/vite`) and run:

```bash
git log --name-only --no-merges --pretty=format: | grep -v '^$' | sort | uniq -c | sort -rn | head -20
```

 The command is done when it prints 20 lines and the prompt returns.

2. Read each line as a count, then a path:

```text
<count> <path>
<count> <path>
```

 The top line is the path that appears in the most commits. Read the paths before the ranking and decide which ones deserve a look.

3. Compare recent history with the whole history by adding a date window to the same command:

```bash
git log --name-only --no-merges --pretty=format: --since="2024-01-01" --until="2024-12-31" | grep -v '^$' | sort | uniq -c | sort -rn | head -20
```

 A path that ranks high in both lists has been revisited steadily. One that appears only in the window is recent.

Each part of the pipeline has one job:

- `--name-only` prints the names of changed files instead of diffs.
- `--pretty=format:` suppresses commit headers so only paths remain. `grep -v '^$'` drops the blank lines it leaves between commits.
- `--no-merges` skips merge commits, which would otherwise list the same paths a second time.

Then the counting stage takes over:

- `sort` groups identical paths, and `uniq -c` prefixes each with its count.
- `sort -rn` orders numerically and descending, while plain `sort -r` would rank "9" above "10".
- `head -20` keeps the top 20.

## Why can a file change count mislead, and how do you filter it?

A file change count can mislead because it records only which commits touched a path, and a rename splits one file's history across two paths.

The command you choose also changes the ranking. `git log --name-only` counts commits per path. A [Stack Overflow thread on most-committed files](https://stackoverflow.com/questions/5669621/git-find-out-which-files-have-had-the-most-commits) notes that `git rev-list --objects --all` lists object entries from every ref, so the same pipeline over it ranks paths differently.

Line totals are a third reading. The [git-log documentation](https://git-scm.com/docs/git-log) says `--numstat` adds added and deleted line totals per file.

Renames need separate handling. The git-log documentation says `--follow` continues a file's history beyond renames but "works only for a single file", so a whole-repository ranking can't use it.

Options such as `-M` (`--find-renames`) and `--diff-filter` shape how renames appear in `--name-only` output. When an entry looks split or out of place, check its history on its own:

```bash
git log --follow --oneline -- path/to/file
```

## How do you see the most revisited files without a terminal?

The gitdebt report for a public repository shows the most revisited files in its file change frequency chart, a straight count of analyzed commits per file.

1. Go to `gitdebt.com/owner/repo`, for example `gitdebt.com/facebook/react`, and find the file change frequency chart. If nobody has analyzed the repository yet, enter it on the [report page](https://gitdebt.com/report) and wait for it to queue.
2. Check the coverage. The methodology is at `gitdebt.com/about`.

With coverage confirmed, read the counts:

3. Read the fix-labelled changes chart beside it as a second, separate reading. It counts commits whose message matches a fix heuristic, so it describes fix-labelled history and doesn't prove a bug in any file.
4. Pair each count with file size or complexity. The [code churn hotspots guide](https://gitdebt.com/blog/code-churn-hotspots) covers that pairing and whether churn predicts bugs.
5. Open the file's own history with `git log --follow -- path/to/file`.

Each row in both charts is a path and a count. A path can appear in one chart and not the other: a file touched by many commits without fix-style messages ranks on frequency only.

## Frequently asked questions

### How do I count the commits that touched one file?

Run `git log --follow --oneline -- path/to/file` and count the lines of output. Because `--follow` carries history across renames, the count includes the file's earlier names.

### How do I limit the ranking to one directory?

Add the directory as a pathspec after `--` in the same command, for example `-- src/` at the end of the pipeline's `git log` part.

### Is there a ready-made tool?

Yes. As [Stack Overflow's most-changed-files thread](https://stackoverflow.com/questions/7686582/finding-most-changed-files-in-git) notes, the git-extras package provides `git effort`, which reports commits and active days per file.

### How long a time window should I use?

When you find most revisited files in git repo history, compare a recent `--since` window with the full history. A short window shows current attention; the full history also carries old, finished work.

## Run the command, then open the top file's history

Run the command on your repository, then open the history of the top few files with `git log --follow --oneline -- path/to/file` and compare each count against the file's size.

To find the most revisited files in a git repo without a terminal, look up any public repository at [gitdebt.com](https://gitdebt.com/) and read its report. To see what else commit history can and cannot show about a codebase, read [technical debt metrics from git history](https://gitdebt.com/blog/technical-debt-metrics).

## Sources

[shell - Finding most changed files in Git - Stack Overflow](https://stackoverflow.com/questions/7686582/finding-most-changed-files-in-git) · [Code churn hotspots: find the files that change most in git](https://gitdebt.com/blog/code-churn-hotspots) · [git-log Documentation](https://git-scm.com/docs/git-log) · [Git, find out which files have had the most commits](https://stackoverflow.com/questions/5669621/git-find-out-which-files-have-had-the-most-commits)
