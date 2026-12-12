---
description: "What is a good bus factor for open source? There is no fixed cutoff: it is the fewest people behind 50% of commits. Learn to count it and read it in context."
faq:
  - answer: "A bus factor of 1 isn't always a reason to avoid a package. It means one contributor wrote half of the contributions in the window. Weigh that against project size, release activity, issue response and how easily you could replace the dependency."
    question: Is a bus factor of 1 always a reason to avoid a package?
  - answer: Pick one window and keep it fixed. The result changes with the period counted, so keep the window and method the same when you compare readings over time. Two readings from different windows tell you little about which way the number is moving.
    question: What time window should I use?
  - answer: gitdebt does not analyze private repositories. Private repositories are never analyzed or counted, and reports exist only for public GitHub repositories. To get a reading for a private codebase, you can count the commits per author in your own clone.
    question: Does gitdebt analyze private repositories?
publishDate: "2026-12-11"
tags:
  - bus factor
  - open source
  - dependency risk
  - git shortlog
  - maintainer concentration
  - contributor absence factor
title: What is a good bus factor for open source dependencies?
---

**There is no single answer to what is a good bus factor for open source: [Safeguard's walkthrough](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency) says higher is more resilient, and any value needs its method, window and project beside it. The factor is the smallest number of contributors who account for 50% of contributions in the chosen window, so a 1 means one person made half of them. CHAOSS now calls it the contributor absence factor.**

Developers asking what is a good bus factor for open source dependencies often meet one ownership number from a tool, with nothing beside it to say whether that number is bad.

You can count the factor yourself from commit history, name the definition a tool used, and read the number against context you can check.

> **Key Takeaways**
> - Tools disagree: [Safeguard's method](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency) counts contributors behind 50% of commits, while [Repowise's method](https://repowise.dev/blog/engineering/one-maintainer-bus-factor) counts main authors of files.
> - Cleaning and window change the result: merge a person's emails, drop bots and fix the dates.
> - A heavily starred repository can still have concentrated ownership, so read stars and ownership as separate signals.
> - Read two windows beside release activity, a security policy and issue response times, because direction tells you more than one reading.

## What is a good bus factor for open source?

A good bus factor for open source has no fixed cutoff: judge the number against project size, activity and how replaceable the dependency is.

![Illustration for What is a good bus factor for open source?](https://api.birchseek.com/m/gN_sruGDfMzbiggy2kjvW5-DSKGpkbLN.webp)

A 2 or 3 means a small group shares half the contributions in your window. The number shows where knowledge has pooled in a codebase; it is not a judgement about any person.

Replaceability changes the weight of a low number. A 1 on a small utility with drop-in alternatives carries less risk than a 1 on a database driver you can't swap out.

[Repowise's 2026 post](https://repowise.dev/blog/engineering/one-maintainer-bus-factor) on 35 popular repositories is a sample from one index, not a population figure. It counted the main author of each file, a different method from commit counts, and found a bus factor of 1 in 13 of the 35 repositories.

## How do you calculate a repository's bus factor?

A repository's bus factor comes from counting commits per author over a fixed window, cleaning the author list, and adding shares from the top until they pass 50%.

[Safeguard's walkthrough](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency) puts it this way: count commits per contributor, sort from highest to lowest, and add them until you pass 50 percent of the total, and "the number of people it took is the factor."

1. Pick a window and clone the full history. Use 12 months and write the dates down so you can rerun the count later. A shallow clone (`--depth`) cuts history off, so use a plain `git clone`.
2. List authors with `git shortlog`, which prints one line per author: a commit count, then a name, highest first.
3. Merge aliases. Add a line to a `.mailmap` file that maps each old address to one canonical name and email, then rerun step 2 so that person's rows collapse into one.
4. Drop bots and bulk commits. Delete names ending in `[bot]`, then scan the `--shortstat` output for commits that touch thousands of lines, such as formatter runs or mass renames, and subtract them from their author's count.
5. Add shares from the top. Divide each count by the cleaned total and add from the largest down until the running sum passes 50%. If the top two authors together pass half, the factor is 2; if they don't, add the third.

```bash
git clone https://github.com/vitejs/vite.git
cd vite
git shortlog -s -n --no-merges --since="12 months ago"
printf 'Maintainer Name <maintainer@example.com> <old-address@example.com>\n' >> .mailmap
git shortlog -s -n --no-merges --since="12 months ago"
git log --no-merges --since="12 months ago" --shortstat --format="%h %an"
```

The second `git shortlog` run is your check. After the `.mailmap` line, the merged person appears once, with the combined count.

A long tail of one-commit authors doesn't change the result, because the count stops once half the commits are covered.

Commit counts measure contribution, and knowledge can sit elsewhere. Reviewers, triagers and people who answer questions never appear in this list.

## How do you read ownership next to the star history?

Reading ownership next to the star history means checking two separate sources for one repository: stars show what the crowd did, and the commit history shows what the maintainers did.

1. Open the report at `gitdebt.com/owner/repo`, or enter the slug on the [report page](https://gitdebt.com/report). Write down the date you read it.
2. Read the ownership reading first.
3. Read contributors, commit trend and maintenance. A long contributor list can hide a small group writing most commits, and the trend shows whether activity is rising or falling.
4. Read the star history as its own chart. A steep curve says nothing about the ownership number, so don't let one soften the other.
5. Add context you can check: recent release dates, whether the repository has a security policy, how quickly issues get answers, and how hard the dependency would be to replace. Note whether the ownership number moves in the same direction across two windows.

For [the angular/angular report](https://gitdebt.com/angular/angular), read the top contributors and the commits per month, and only then scroll to the stars. Write the two readings down as separate lines.

[gitdebt's methodology page](https://gitdebt.com/about) says the top contributors chart shows each author's share of the commits, and how many people write half of them when the work is widely shared. It reads authorship from commit history, so it can't see knowledge that never appears in commits.

[Run a report on a dependency you use](https://gitdebt.com/report) and compare its ownership reading with its star history.

## Why can't one number tell you what is a good bus factor for open source?

One bus factor number can mislead you because the definition, the window and the data cleaning behind it change the result, and the number leaves out whatever the data doesn't record.

Definitions differ first. [Repowise's sample](https://repowise.dev/blog/engineering/one-maintainer-bus-factor) counts file authorship: in its 35-repository sample, a bus factor of 1 means "one person is the main author of more than half the files." The commit-based count stops at 50 percent of commits instead, so figures from two tools aren't comparable.

Write the definition, window and cleaning beside any number, and compare a repository only with itself under the same method.

[Lisan and Norris](https://www.cs.uoregon.edu/Reports/DRP-202311-Lisan.pdf) describe the risk behind all of these methods as a matter of how knowledge is spread: "One way to quantify this risk is to measure the concentration of knowledge about the project among its developers." Each method is a different proxy for that concentration.

Commits are one data source among several. [Safeguard notes](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency) the metric can be applied to "commits, issues, comments or documentation," and calls commits the simplest place to start.

A long contributor list can hide concentration. Repowise reports 916 people with commits in Hugo's history, yet its lead maintainer is the main author of 89% of its files.

Put these checks beside the number:

- Release activity: whether tagged releases are still shipping.
- A security policy file, such as `SECURITY.md`, in the repository.
- How quickly maintainers answer new issues.
- Direction: the number for two windows under the same method, and which way it moves.
- How easily the dependency could be replaced.

## How should dependency users and maintainers act on a low number?

Dependency users should record how a low number was measured and weigh it against replaceability, while maintainers should write down and share what one person knows.

For people choosing a dependency:

1. Record the method and window, including the definition, the dates and the cleaning steps. A later number only compares against the same method.
2. Check the context around the number: release activity, the security policy, issue response time and the direction across two windows. Together they show whether a 1 is new or long-standing.
3. Weigh replaceability. A library you can swap in an afternoon carries less risk at a low number than one wired through your whole codebase.
4. Compare alternatives with the same method. Star history for several repositories can sit side by side on [the star history compare page](https://gitdebt.com/compare), kept apart from the ownership reading.

For maintainers who want to widen ownership:

1. Read concentration as a map of what needs writing down, since it describes the commit history.
2. Document what lives in one head, such as release steps and CI quirks, so others can act without asking.
3. Share review and release duties. A second person who can approve and ship removes a single point of failure.
4. Recheck at intervals with the same method and window to see the direction of the number instead of one snapshot.

A contributor grid or signal badge for your README is available from the [README badges and embeds page](https://gitdebt.com/badges).

## Frequently asked questions

### Is a bus factor of 1 always a reason to avoid a package?

A bus factor of 1 isn't always a reason to avoid a package. [Safeguard's walkthrough](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency) explains that it means one contributor wrote half of the contributions in the window. Weigh that against project size, release activity, issue response and how easily you could replace the dependency.

### What time window should I use?

Pick one window and keep it fixed. The result changes with the period counted, so two readings from different windows tell you little about direction.

### Does gitdebt analyze private repositories?

For a private codebase, run `git shortlog` in your own clone and count the factor yourself with the steps above.

## How do you check what is a good bus factor for open source before you pin it?

The answer to what is a good bus factor for open source starts when you pin a version: check ownership then, and recheck it later with the same method.

Read the ownership reading, then contributors, commit trend and maintenance.

Write down the number and the date, and check it again at a later window. Then decide with context: how easily you could replace the package, and whether releases continue.

## Sources

[How do you calculate the bus factor of an open source](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency) · [Bus Factor of 35 Popular Open-Source Repos (2026)](https://repowise.dev/blog/engineering/one-maintainer-bus-factor) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about) · [Using Bus Factor Analysis to Guide Effort Allocation in…](https://www.cs.uoregon.edu/Reports/DRP-202311-Lisan.pdf)
