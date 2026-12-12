---
description: "Is a GitHub repo abandoned? Judge it by maintainer activity: human commits, releases, issue replies and deprecation notices. Learn the 7 checks to run today."
faq:
  - answer: "A year without commits does not make a repository abandoned, because no single time threshold defines abandonment. A quiet year proves little on its own. Read the date of the last commit together with the release gap, issue replies and any deprecation notice before drawing a conclusion about the project's status."
    question: Is a repo abandoned after a year without commits?
  - answer: An archived repo carries an explicit signal from the owner, though it does not always mean abandonment. The owner sets the archived state, which makes the repository read-only. Some owners archive finished work, so check the README to see whether the project is complete.
    question: "Does an archived repo mean it's abandoned?"
  - answer: "You can't claim an abandoned repo yourself, but two routes are open to you. You can fork it and maintain your own copy, or you can ask the owner to transfer the repository to you. Either path leaves the work in your hands."
    question: Can I take over an abandoned repo?
  - answer: Stars do not show that a project is maintained, because a high star count says nothing about upkeep. Stars record what the crowd did, while commits record what the maintainers did. Check recent commits to judge upkeep instead of relying on the popularity of the repository.
    question: Do stars show a project is maintained?
publishDate: "2026-12-03"
tags:
  - github
  - abandoned repos
  - dependency health
  - open source maintenance
  - commit history
title: Is a GitHub repo abandoned? Run these 7 checks in order
---

**Is a GitHub repo abandoned? Judge it by what the maintainers do, because [no single date proves it](https://apifyforge.com/blog/how-to-detect-abandoned-github-repositories-at-scale). Check the last human commit, the latest release, the archived banner, unanswered issues and any deprecation notice, since [a repo can keep its stars and downloads](https://www.trustoss.org/blog/signals-of-abandoned-github-repo) long after the maintainer stops showing up.**

It's for developers about to add a library to `package.json`, or deciding whether to keep one already there, whose last commit is old. If you're asking "is a GitHub repo abandoned?" before you depend on it, start here.

After reading, you'll be able to run an ordered check on any public dependency, tell a finished project from a dead one, and pick a next move for each outcome.

> **Key Takeaways**
> - Stars record what the crowd did; commits record what the maintainers did. Treat them as independent sources.
> - Quiet commits plus a quiet issue tracker read as finished; plus unanswered requests, abandoned.
> - Maintenance, ownership, repair load and debt markers are directional signals, never verdicts.

## How do you tell if a GitHub repo is abandoned?

You can tell whether a GitHub repo is abandoned by running seven checks in order, each at a specific place on the repo page or its package registry. Abandoned means no one maintains the code and nobody's answering users.

![Illustration for How do you tell if a GitHub repo is abandoned?](https://api.birchseek.com/m/ezpGTrydMUzu3gSt7maNzjiG7fa9JDpy.webp)

That status shows in what the maintainer does, because [TrustOSS](https://www.trustoss.org/blog/signals-of-abandoned-github-repo) notes that "Open-source projects almost never announce that they are dead."

People keep asking GitHub to settle it. [Community discussion #23164](https://github.com/orgs/community/discussions/23164), opened June 11, 2020, asks "What is the GitHub policy about abandoned repositories on GitHub?" and describes the case as "no activity at all."

[Discussion #172919](https://github.com/orgs/community/discussions/172919) asks whether GitHub will automatically clean up long-disabled repositories, and [a Stack Overflow question](https://stackoverflow.com/questions/62318763/does-github-delete-repositories-with-no-activity-after-some-length-of-time) asks "Does GitHub delete repositories with no activity after some length of time?" Don't wait for a platform verdict; read the repo yourself.

1. Last human commit. Open the Commits page on the default branch and skip bot authors such as Dependabot. Worrying: months of bot-only commits.
2. Release and tag gap. Open the Releases and Tags tabs and compare the newest entry with the latest commit date. Worrying: code changes that never reach a tag, or a newest tag years old.
3. Archived banner. Look at the top of the repo page. Worrying: a banner saying the repo is archived, which is the maintainer's own signal.
4. Issue response behavior. Open the Issues tab and sort by newest. Worrying: recent issues with no maintainer reply.
5. Stale pull requests. Open the Pull requests tab and check the open ones. Worrying: pull requests with no review or comment.
6. Package deprecation notice. Open the package's registry page (npm, crates.io, PyPI). Worrying: a deprecation message or a yanked-release marker.
7. CI and ecosystem lag. Open the Actions tab, then the README or CI config for supported runtime or language versions. Worrying: no recent runs, red builds, or versions long out of support.

Check 1 filters bots because automated dependency bumps can keep a last-commit date fresh on a repo no human touches. [ApifyForge's guide to abandoned repos](https://apifyforge.com/blog/how-to-detect-abandoned-github-repositories-at-scale) describes "A Kubernetes operator with daily Dependabot pushes looks alive but hasn't seen a human commit in 18 months."

## Is a GitHub repo abandoned or just finished?

Is a GitHub repo abandoned just because it's gone quiet? Not always. A repo's finished when the code does its job and users have little left to ask, and it's abandoned when requests keep arriving and nobody answers.

The last-commit date misleads in both directions. Bot commits can keep it fresh on a dead project, so read the author names in the commit list before trusting the date.

The date can also look stale on a healthy project. A small, complete library may have no reason to change, so an old date alone says nothing about neglect.

Read the commits together with the issue tracker:

- Quiet commits and a quiet tracker: likely finished.
- Quiet commits, with unanswered issues and pull requests: likely abandoned.

[TrustOSS](https://www.trustoss.org/blog/signals-of-abandoned-github-repo) describes the second row as an issue that is "sitting on top of two hundred others nobody will ever read."

The test has limits. A quiet tracker can mean issues are switched off, or that users have moved on to another project, so it doesn't settle the matter alone.

Finished code can still carry unpatched security problems, since no one's watching for them. A maintainer can also be slow rather than gone, so check how long the oldest unanswered request has waited.

## How do you read one dependency's report for maintenance signals?

Replace `angular/angular` in each address with your own `owner/repo`.

1. Open the report for the dependency, for example [the `angular/angular` report](https://gitdebt.com/angular/angular).
2. Read the maintenance reading (commit cadence). It counts commits, so check the contributors chart or the commit log for bot authors before you trust it.
3. Open the commit trend, then the commit heatmap for the last 52 weeks. Look for activity that stopped suddenly versus activity that tapered off. A gap shows when commits stopped, not why.
4. Read the top contributors: who writes the commits, and each author's share. It shows where knowledge has pooled and is not a judgment about any person. A small author count is normal for many healthy small libraries.
5. Read repair load and debt markers. Repair load is the fix-labelled share of changes, and debt markers track TODO/FIXME movement. Each describes commit history and does not prove bugs or neglect.
6. Check the star history last, as popularity context. A flat stretch in the star history is never a maintenance signal.

To keep the reading for your notes, the same data is available as JSON at `https://api.gitdebt.com/api/repos/angular/angular/health.json`. The [methodology page](https://gitdebt.com/about) explains how each reading is computed.

## Which option fits when a dependency looks unmaintained: fork, successor or alternative?

When the answer to "is a GitHub repo abandoned?" is yes for your dependency, work down five options in order of effort. Stop at the first one that fits your project. Don't skip ahead.

1. Look for a successor or deprecation notice at the top of the README and on the package registry page. It costs a minute, though many maintainers never post one.
2. Look for an actively maintained fork in the repository's Forks view, and run the same maintenance checklist on it. A fork may itself be one person's side project.
3. Ask the maintainer in an issue whether the repository can be transferred to an active contributor. The cost is waiting on a reply that may never arrive.
4. Pick a maintained alternative that passes the same checks. That means migration work in your code and tests.
5. Accept the risk knowingly and pin the exact version. You then own every future compatibility or security fix.

If you end up at step 4, overlay the candidates on [our star history comparison](https://gitdebt.com/compare). Treat the curves as popularity context only; maintenance still comes from commits, releases and issue replies.

## Frequently asked questions

### Is a repo abandoned after a year without commits?

No single time threshold defines abandonment, so a quiet year proves little. Read the commit date with the release gap, issue replies and any deprecation notice.

### Does an archived repo mean it's abandoned?

The owner sets the archived state, which makes the repository read-only, so it's an explicit signal ([GitHub Docs on archiving](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories)). Some owners archive finished work, so check the README.

### Can I take over an abandoned repo?

You can't claim it yourself. Fork it and maintain your copy, or ask the owner to transfer the repository to you.

### Do stars show a project is maintained?

No. The star count is cumulative and can stay high after commits stop, so a high count says nothing about upkeep.

## Check one dependency today with a free gitdebt report

Pick one dependency from your lockfile and answer "is a GitHub repo abandoned?" for it by running the checks in order. Start with the archived banner and any deprecation notice, since those answer the question most directly, then read human commits, releases, and how issues and pull requests get answered.

Next, enter that `owner/repo` on [gitdebt](https://gitdebt.com/) and read its report beside your own notes. Then choose a successor, a fork, an alternative, or a pinned version you maintain yourself.

## Sources

[Detect Abandoned GitHub Repos at Scale (2026)…](https://apifyforge.com/blog/how-to-detect-abandoned-github-repositories-at-scale) · [Is That GitHub Repo Abandoned? Nine Signals of an…](https://www.trustoss.org/blog/signals-of-abandoned-github-repo) · [What is GitHub policy about abandoned repositories?](https://github.com/orgs/community/discussions/23164) · [Will GitHub automatically clean up repositories that have…](https://github.com/orgs/community/discussions/172919) · [policy - Does GitHub delete repositories with no activity…](https://stackoverflow.com/questions/62318763/does-github-delete-repositories-with-no-activity-after-some-length-of-time) · [gitdebt.com](https://gitdebt.com/compare) · [Archiving repositories - GitHub Docs](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories)
