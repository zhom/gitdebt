---
description: "Which technical debt metrics need no cost data? Four git signals: maintenance, ownership, repair load and debt markers. Learn to read them as trends over time."
faq:
  - answer: "There is no universal threshold. The ratio depends on how remediation and development cost are estimated, so compare your own ratio across releases. Check the rating bands in the scanner you use."
    question: What is a good technical debt ratio?
  - answer: "Read the repository's git history. Compare commits in the trailing 90 days with the 90 before, check how few contributors write half the commits, track the fix-labelled share of file changes, and watch to-do and fix-me comment movement."
    question: How do I measure technical debt without paid tools?
  - answer: "No. It counts how often files were touched, not why. Feature work and refactoring raise it too. Treat it as a prompt to open those files, then check whether fix-labelled changes cluster there."
    question: Is high code churn always bad?
  - answer: Read the commit trend and the stars separately. Stars show what the crowd did, and commits show what the maintainers did. A rising star curve can sit beside a thinning commit trend, so check recent commits before you decide.
    question: How can I tell whether a GitHub dependency is still maintained?
  - answer: "They count as self-admitted debt, because developers wrote them to flag shortcuts or unfinished work. A raw count has limits: it shows neither size, age nor cost, and a repository with none may simply not use the convention. Watch the movement over time."
    question: Do to-do and fix-me comments count as technical debt?
publishDate: "2026-10-20"
tags:
  - technical debt
  - git history
  - code ownership
  - code churn
  - dora metrics
  - open source maintenance
title: "Technical debt metrics: what git history can and can't show"
updatedDate: "2027-01-02"
---

The technical debt metrics that matter most are technical debt ratio, lead time and change failure rate, but they need internal effort or cost data. From a repository's git history alone, you can read four others: maintenance, ownership, repair load and debt markers (the movement of comments that flag unfinished work).

If you judge a dependency or read a public repository, you usually have no effort estimates and no paid scanner output. The commit-based signals need neither.

> **Key Takeaways**
> - Stars show what the crowd did, and commit history shows what the maintainers did. The two can disagree.
> - Commit history doesn't record authorship method, so it can't separate AI-written code from hand-written code.
> - One reading is weak evidence. Look for a trend across several.
> - Every signal has a limit: frequent file changes don't prove instability, and fix-labelled changes don't prove bugs.

## What are technical debt metrics, and which ones need cost data?

Technical debt metrics are measurements of how much future rework a codebase's shortcuts are likely to cost. Technical debt ratio, lead time and change failure rate depend on internal records. Commit cadence, author concentration and the movement of unfinished-work comment markers can be read from a public repository's git history.

![Image generated](https://api.birchseek.com/m/Tt49dYbNiXTD1nc2165zyYH6-ZrbVp7q.webp)

The metaphor comes from [Ward Cunningham's 1992 OOPSLA experience report](http://c2.com/doc/oopsla92.html) on the WyCash portfolio management system. He wrote that "Shipping first time code is like going into debt."

[Martin Fowler](https://martinfowler.com/bliki/TechnicalDebt.html) later described the interest as the extra effort it takes to add new features, so it shows up where code gets changed.

### Metrics that need internal effort or cost data

- Technical debt ratio (TDR): [SonarSource's metric definitions](https://docs.sonarsource.com/sonarqube-server/user-guide/code-metrics/metrics-definition/) define it from the cost to develop the software and the cost to fix it. Both inputs are estimates only your team holds.
- Lead time for changes: [DORA's four keys guide](https://dora.dev/guides/dora-metrics-four-keys/) describes it as the time it takes for a code commit or change to be successfully deployed to production. It needs deployment records.
- Change failure rate: [DORA's guide](https://dora.dev/guides/dora-metrics-four-keys/) describes it as the ratio of deployments that require immediate intervention following a deployment. It needs incident data.

### Metrics a public repository's history shows

Four readings need only commits: maintenance, ownership, repair load and debt markers. [File change frequency](https://gitdebt.com/blog/code-churn-hotspots) adds a view of where change concentrates. None of them shows cost.

## How are the four classic technical debt metrics calculated?

The four classic technical debt metrics are technical debt ratio, code churn, defect ratio and cycle time. The numbers in the examples are illustrations.

1. Technical debt ratio (TDR). [SonarSource's documentation](https://docs.sonarsource.com/sonarqube-server/user-guide/code-metrics/metrics-definition/) gives the formula as "Remediation cost / Development cost". If fixing every flagged issue would take 40 hours and writing the code took 800, TDR is 0.05. SonarQube's scale rates that an A ("A=0-0.05").

 *Limit:* both costs are estimates, so TDR shifts when the estimating model changes.

2. Code churn. Churn here follows [Nagappan and Ball's relative definition](https://www.microsoft.com/en-us/research/publication/use-of-relative-code-churn-measures-to-predict-system-defect-density/) from ICSE 2005, which will "relate the amount of churn to other variables such as component size and the temporal extent of churn". In formula form: relative churn = churned lines ÷ total lines.

 If 300 lines were added or changed in a 6,000-line component during a release, relative churn is 0.05. Other definitions count raw lines or commits, so churn figures don't compare across sources.

 *Limit:* the same paper found that "absolute measures of code churn are poor predictors of defect density". Churn also can't separate planned feature work from rework.

3. Defect ratio. Defect ratio = defects ÷ thousands of [lines of code](https://gitdebt.com/blog/count-lines-of-code). If 12 defects were logged against 40,000 lines, the ratio is 12 ÷ 40 = 0.3 per 1,000 lines.

 Flip the fraction and the number rises as quality improves, so check the direction before comparing sources.

 *Limit:* it counts only defects someone reported. In a public repository, fix-labelled commits don't prove bugs.

4. Cycle time. Cycle time is the time from the first commit on a change to its merge. DORA's lead time for changes starts at the same commit but ends later: [the DORA guide](https://dora.dev/guides/dora-metrics-four-keys/) describes it as the span from "code committed to code successfully running in production".

 If a change is first committed Monday, merged Wednesday and deployed Friday, cycle time is 2 days and lead time is 4.

 *Limit:* it doesn't show how much debt sits behind the changes. It also needs pull request or deployment timestamps, which a bare commit history doesn't hold.

## Which technical debt metrics can you read from git history?

It shows four: maintenance, ownership, repair load and debt markers. Remediation costs and deployment records stay out of reach, because a public repository doesn't publish them.

- Maintenance is read from the [commit trend](https://gitdebt.com/about), which shows whether monthly commit volume is rising or falling. It counts activity, not quality, and a finished library can be quiet on purpose.
- Ownership measures concentration of authorship. gitdebt's [methodology page](https://gitdebt.com/about) says "Ownership concentration shows how few contributors it takes to write half the commits." It shows where knowledge has pooled, and it doesn't judge any person.
- Repair load is the fix-labelled share of file changes. It depends on how people word commit messages.
- Debt markers are the to-do and fix-me comments developers leave in code, and whether they're growing or shrinking. A count says nothing about what one note would cost to resolve.

Stars are a separate source. gitdebt never blends them with commit readings.

To compare the two sources, open `facebook/react` and `vitejs/vite` and read both. The [frontend frameworks star history comparison](https://gitdebt.com/compare/frontend-frameworks) puts the star curves side by side.

[Martin Fowler's technical debt essay](https://martinfowler.com/bliki/TechnicalDebt.html) says that "the extra effort that it takes to add new features is the interest paid on the debt." File change frequency, a count of analyzed commits touching each file, shows where that change concentrates.

According to the methodology page, signals are computed from a shallow clone.

## How do you read code ownership and bus factor from commits?

Count how few authors it takes to write half the commits. A low count means a small group wrote most of the history. A high count means the work is spread out.

Avelino et al. (ICPC 2016) [describe truck factor](https://arxiv.org/abs/1604.06766) as "the minimal number of developers that have to be hit by a truck (or quit) before a project is incapacitated."

Bird et al. (ESEC/FSE 2011) [studied Windows Vista and Windows 7](https://www.microsoft.com/en-us/research/publication/dont-touch-my-code-examining-the-effects-of-ownership-on-software-quality/) and report that ownership measures, such as the proportion of ownership for the top owner, have a relationship with pre-release faults and post-release failures.

The count can mislead in four cases:

- Squashed merges credit the person who merged.
- Bots add commits.
- Vendored or generated files inflate a few names.
- Company-paid teams often commit under a few shared accounts.

Read the trend. On the [apache/airflow report](https://gitdebt.com/apache/airflow), open the ownership concentration and contributors charts. Check whether the author count for half the commits is widening or narrowing.

## When do churn, fix and TODO/FIXME signals mislead?

Churn, fix-labelled changes and debt markers mislead when you read them as proof of bad code.

Churn. Lockfiles, configuration, changelogs and generated files often top the file change frequency chart. So does any file where a feature is being built right now. Look at a file's diffs before you draw a conclusion.

Fix-labelled changes. From outside a project you usually have only commit messages, so a keyword match on "fix" is a rough stand-in for a link between commits and a bug tracker.

The keyword match misses fixes worded as "patch" or "resolve" and catches typo and lint fixes. If the fix-labelled share rises, read a sample of those messages first.

Debt markers. A count of to-do and fix-me comments shows only the markers developers left.

Debt nobody commented stays invisible. A falling count may mean comments were deleted without the work being done, so check whether removed markers sit in commits that also changed code.

AI-generated code. Git history shows the volume and timing of changes: a burst of large commits, a jump in file change frequency. It can't show that a tool wrote them. If you see a spike, open the diffs.

Read all three signals beside the commit trend.

## How do you read technical debt metrics as a set over time?

Check the git-history signals in a fixed order, write down a direction for each, then ask whether the directions agree.

1. Open the repository's report. Enter the `owner/repo` slug in the [gitdebt report lookup](https://gitdebt.com/report) and wait for the sheet to load. Keep the star curve out of this pass.
2. Read the commit trend for its recent direction. Compare the latest months with the months before them: higher, flat or lower. One quiet month, such as a holiday, isn't a decline.
3. Read the file change frequency chart and note which files recur. A file near the top is revisited often, which doesn't make it defective.
4. Compare against debt marker movement. Note whether the count of self-admitted markers is rising, flat or falling. A team that never writes them leaves nothing to read.
5. Check ownership concentration and repair load. Count how few contributors write half the commits, then note the fix-labelled share of file changes.
6. Write down a direction for each signal. Four words (rising, flat, falling, unclear) are enough.

When the directions agree, the reading is firmer. Falling maintenance, narrowing ownership and rising marker counts together suggest fewer people are doing less work while open notes pile up.

When they conflict, check something else before concluding anything. Falling commits with flat markers and wide ownership might describe a stable project, so look at release cadence and issue activity.

To practice, open `facebook/react` and `vitejs/vite` in two tabs. Compare the commit trend and file change frequency charts side by side.

Then repeat the steps on the [angular/angular report](https://gitdebt.com/angular/angular) and see whether your four directions match or split.

Re-read on a schedule, such as monthly, and compare windows.

## Frequently asked questions

### What is a good technical debt ratio?

There is no universal threshold. The ratio depends on how remediation and development cost are estimated, so look for one that falls across your own releases. Check the rating bands in the scanner you use.

### How do I measure technical debt without paid tools?

Read the repository's git history. Check the commit trend, how few contributors write half the commits, the fix-labelled share of file changes, and to-do and fix-me comment movement.

### Is high code churn always bad?

No. It counts how often files were touched, not why. Feature work and refactoring raise it too. Treat it as a prompt to open those files, then check whether fix-labelled changes cluster there.

### How can I tell whether a GitHub dependency is still maintained?

Read the commit trend and the stars separately, since stars show what the crowd did and commits show what the maintainers did. A rising star curve can sit beside a thinning commit trend, so check recent commits before you decide.

### Do to-do and fix-me comments count as technical debt?

They count as self-admitted debt, because developers wrote them to flag shortcuts or unfinished work. A raw count shows neither size, age nor cost, and a repository with none may simply not use the convention. Watch the movement over time.

## What should you do in the next 90 days?

Today: Open the report for one dependency you rely on, such as `vitejs/vite`, and read its commit trend first. Then note maintenance, ownership, repair load and debt markers.

This month: Record the direction of each reading (up, flat or down) with the date you read it.

At 90 days: Open the same report and compare which directions changed and which held.

Add TDR, lead time and change failure rate only if your team already records the cost and deployment data they need.

[Look up any public repository on gitdebt](https://gitdebt.com/) and read its maintenance.

gitdebt is [MIT-licensed](https://github.com/zhom/gitdebt), and [every public repository report works without an account](https://gitdebt.com/about). If you maintain a project, you can also copy an embed from the [README badges page](https://gitdebt.com/badges).

## Sources

[The WyCash Portfolio Management System (Ward Cunningham…](http://c2.com/doc/oopsla92.html) · [Metric definitions (SonarQube documentation)](https://docs.sonarsource.com/sonarqube-server/user-guide/code-metrics/metrics-definition/) · [DORA's software delivery metrics: the four keys](https://dora.dev/guides/dora-metrics-four-keys/) · [Use of relative code churn measures to predict system…](https://www.microsoft.com/en-us/research/publication/use-of-relative-code-churn-measures-to-predict-system-defect-density/) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about) · [Technical Debt, Martin Fowler](https://martinfowler.com/bliki/TechnicalDebt.html) · [A Novel Approach for Estimating Truck Factors](https://arxiv.org/abs/1604.06766) · [Don't Touch My Code! Examining the Effects of Ownership on…](https://www.microsoft.com/en-us/research/publication/dont-touch-my-code-examining-the-effects-of-ownership-on-software-quality/)
