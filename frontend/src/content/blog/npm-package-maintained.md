---
description: How to tell if an npm package is maintained? Check its deprecation flag and archived status, then compare commits with publish dates. Run the five checks.
faq:
  - answer: To tell if an npm package is maintained, first check whether the registry marks it deprecated and whether its repository is archived. Then compare the latest publish date with recent commits, issue replies, and how few contributors write half the commits. Treat the result as a directional signal.
    question: How do I tell if an npm package is maintained?
  - answer: High downloads or stars do not show that a package is maintained, because they record what the crowd did. Maintainer activity is a separate reading from the commit history. A heavily downloaded package can have no recent commits, so check both.
    question: Do high downloads or stars mean a package is maintained?
  - answer: A maintained package is not automatically safe, because it can still ship a vulnerability or a bad release. Maintenance signals show only that people are working on the code, and they cannot prove the code is safe, so review it separately.
    question: Does a maintained package mean it is safe?
publishDate: "2026-12-12"
tags:
  - npm
  - dependency health
  - open source maintenance
  - github
  - software supply chain
title: How to tell if an npm package is maintained in 5 checks
---

**Knowing how to tell if an npm package is maintained starts with two explicit abandonment signals: the registry's deprecation flag and the repository's archived status. If neither is set, compare publish dates against commit dates, then read issue and pull request responses and contributor concentration. The result is a directional signal, not a verdict, and no check proves a package is safe.**

You're about to run `npm install`, or keep a package already in your lockfile, and you need to know whether anyone still looks after it. The registry records what was published, the git history records what maintainers did, and stars and weekly downloads record what the crowd did.

Those three sources answer different questions, so read them separately. If you are searching for how to tell if npm package is maintained, the answer is five checks that place a dependency as maintained, finished or abandoned.

> **Key Takeaways**
> - Empty output from `npm view <package> deprecated` means only that no maintainer set the flag.
> - A recent publish can be a CI or dependency bump; an old one can be a finished, stable package.
> - When the publish date and recent commits disagree, trust the commits and check for issue replies.
> - Stars and weekly downloads can't break a tie between the registry and git.

## How do you tell if an npm package is maintained from its explicit signals?

An npm package's explicit signals are the registry's deprecation message and the repository's archived status, two flags that need no interpretation. Check both before reading dates or commits.

![Illustration for How do you tell if an npm package is maintained from its explicit signals?](https://api.birchseek.com/m/tY6jTMkf7Nd9DpuS7ZumQ4oMaPmFJhSy.webp)

1. **Run `npm view <package> deprecated` in a terminal.** Maintainers set this flag with `npm deprecate`, which the [npm deprecate documentation](https://docs.npmjs.com/cli/commands/npm-deprecate) describes as providing "a deprecation warning to all who attempt to install it." If the command prints a message, read it for a named replacement and for the versions it covers. If that message names a successor package, evaluate the successor instead.

2. **Open the package's GitHub repository and look for the archived notice on the repository page.** According to [GitHub Docs on archiving](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories), archiving "makes it read-only for all users and indicates that it's no longer actively maintained." A read-only repository can't receive new commits, so its history has ended.

3. **Decide before reading anything else.** A deprecation message or an archived notice is the maintainer's own statement, so start planning a replacement. If neither appears, move on to publish dates and commit activity.

A clear result rules out only explicit abandonment. A maintainer can walk away without setting either flag.

## What do publish dates, commits, issues and contributors each show?

Publish dates show what the registry received, commits show what maintainers did, issues and pull requests show whether anyone answers, and contributor counts show where the work has pooled. Read each separately, because each misleads in its own way.

1. **Read the registry's timeline.** Run `npm view <package> time --json`. Note the newest version and its date, then check the list against the Versions tab on the package page.

2. **Read the commit history.** In the repository, open Insights, then Commits and Contributors, to see cadence and who writes the commits. Open three or four recent commits, since a busy history can be bots and housekeeping only.

3. **Check responsiveness.** Open Issues, then Pull requests, and sort by recently updated. Look for a maintainer reply or a merge in recent items, and note items that sat open without any answer. Set your own tolerance; no number applies to every project.

4. **Check contributor concentration.** In the Contributors view, count how few names account for roughly half the commits. Ownership concentration shows where knowledge sits in a codebase. It does not judge any person.

5. **Set the result beside popularity.** High stars or downloads can sit beside thin recent commits, and the reverse.

The [OpenSSF Scorecard Maintained check](https://github.com/ossf/scorecard/blob/main/docs/checks.md#maintained) is one published maintenance signal. It says "If the project is archived, it receives the lowest score" and rewards "at least one commit per week during the previous 90 days."

To test a release date, run the `time` command, note the newest version's date, then open the commits after that release. If they touch only lockfiles and CI config, the registry date overstates activity. If they touch source files and maintainers answer issues, the package is moving even without a release.

gitdebt pairs [star history with four health readings from the commit history](https://gitdebt.com/), including maintenance, ownership and repair load. Repair load is the fix-labelled share of changes, taken from commit messages, so it doesn't prove a bug. A report such as [angular/angular on gitdebt](https://gitdebt.com/angular/angular) shows these readings for one repository; to read them for your candidate, [analyze the repository in a gitdebt report](https://gitdebt.com/report).

## Is the npm package maintained, finished or abandoned when the signals disagree?

When the signals about an npm package disagree, weigh the git history and issue responsiveness over the registry date, and read popularity as a separate crowd signal. Run the checks in this order:

1. **Explicit flags:** the registry's deprecation message and the repository's archived status. Stop here if either is set.

2. **Registry cadence:** the publish dates on the Versions tab.
3. **Git cadence:** the dates of recent commits.
4. **Issues and pull requests:** whether anyone answers.
5. **Concentration:** how few contributors write half the commits.

If the last publish is two years old but commits landed last month, trust the commits, then read the issue tracker to see whether people reply. A recent publish with no matching human commits may be a CI or dependency bump. Stars and weekly downloads show what the crowd did, so they don't settle a disagreement between the registry and git.

A finished, stable package shows few changes, a small focused scope, and issues that are answered or closed with a stated reason. An abandoned package shows unanswered issues and pull requests, no maintainer replies and no commits, or it carries an explicit flag.

Readings derived from git history carry method limits, which [gitdebt's methodology page](https://gitdebt.com/about) describes.

## Frequently asked questions

### How do I tell if an npm package is maintained?

Check whether the registry marks it deprecated and whether its repository is archived. If neither is set, compare the latest publish date with recent commits, issue replies, and how few contributors write half the commits.

### Do high downloads or stars mean a package is maintained?

Downloads and stars record what the crowd did, while maintainer activity comes from the commit history. A heavily downloaded package can have no recent commits, so check both.

### Does a maintained package mean it is safe?

A maintained package can still ship a vulnerability or a bad release. Maintenance signals show that people are working on the code, so review the code's safety separately.

## Run the five checks on your next dependency

Pick one dependency in your lockfile and use it to learn how to tell if npm package is maintained. Check its deprecation flag and archived status first, then its publish dates, commits, issues and contributors, and read each on its own.

For the git-history half, enter the package's `owner/repo` on [gitdebt](https://gitdebt.com/).

When you're choosing between candidates, set their star history side by side on the [compare page](https://gitdebt.com/compare). Star history is a crowd signal, separate from maintenance.

## Sources

[npm-deprecate | npm Docs](https://docs.npmjs.com/cli/commands/npm-deprecate) · [Archiving repositories - GitHub Docs](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories) · [OpenSSF Scorecard checks documentation](https://github.com/ossf/scorecard/blob/main/docs/checks.md#maintained) · [gitdebt: GitHub star history and repository health](https://gitdebt.com/) · [angular/angular on gitdebt](https://gitdebt.com/angular/angular)
