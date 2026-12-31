---
description: "What is a good bus factor for open source? There is no fixed cutoff: it is the fewest people behind 50% of commits. Learn to count it and read it in context."
faq:
  - answer: "No. It means one contributor wrote half of the contributions in the window. Weigh that against project size, release activity, issue response and how easily you could replace the dependency."
    question: Is a bus factor of 1 always a reason to avoid a package?
  - answer: Pick one window and keep it fixed. The result changes with the period counted, so two readings from different windows tell you little about direction.
    question: What time window should I use?
  - answer: No, reports exist only for public GitHub repositories. For a private codebase, count the commits per author in your own clone.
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
updatedDate: "2026-12-31"
---

No single value is a good [bus factor](https://gitdebt.com/blog/bus-factor) for open source. [Safeguard's walkthrough](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency) says higher is more resilient. The factor is the smallest number of contributors who account for 50% of contributions in the chosen window, so a 1 means one person made half of them. CHAOSS now calls it the contributor absence factor.

> **Key Takeaways**
> - Tools disagree: [Safeguard's method](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency) counts contributors behind 50% of commits, while [Repowise's method](https://repowise.dev/blog/engineering/one-maintainer-bus-factor) counts main authors of files.
> - Cleaning and window change the result, so merge a person's emails, drop bots and fix the dates.
> - A heavily starred repository can still have concentrated ownership.
> - The direction across two windows tells you more than one reading.

## What is a good bus factor for open source?

There is no fixed cutoff. Judge the number against project size, activity and how replaceable the dependency is.

![Illustration for What is a good bus factor for open source?](https://api.birchseek.com/m/gN_sruGDfMzbiggy2kjvW5-DSKGpkbLN.webp)

A 2 or 3 means a small group shares half the contributions in your window. The number shows where knowledge has pooled in a codebase and does not judge any person.

A 1 on a small utility with drop-in alternatives carries less risk than a 1 on a database driver you can't swap out.

[Repowise's 2026 post](https://repowise.dev/blog/engineering/one-maintainer-bus-factor) on 35 popular repositories is a sample from one index. It counted the main author of each file, a different method from commit counts, and found a bus factor of 1 in 13 of the 35 repositories.

## How do you calculate a repository's bus factor?

Count commits per author over a fixed window, clean the author list, and add shares from the top until they pass 50%.

In [Safeguard's walkthrough](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency), "the number of people it took is the factor."

1. Pick a window and clone the full history. Use 12 months and write the dates down so you can rerun the count later. A shallow clone (`--depth`) cuts history off, so use a plain `git clone`.
2. List authors with `git shortlog`, which prints one line per author: a commit count, then a name, highest first.
3. Merge aliases. Add a line to a `.mailmap` file that maps each old address to one canonical name and email, then rerun step 2 so that person's rows collapse into one.
4. Drop bots and bulk commits. Delete names ending in `[bot]`, then scan the `--shortstat` output for commits that touch thousands of lines, such as formatter runs or mass renames, and subtract them from their author's count.
5. Add shares from the top. Divide each count by the cleaned total and add from the largest down until the running sum passes 50%. If the top two authors together pass half, the factor is 2. If they don't, add the third.

```bash
git clone https://github.com/vitejs/vite.git
cd vite
git shortlog -s -n --no-merges --since="12 months ago"
printf 'Maintainer Name <maintainer@example.com> <old-address@example.com>\n' >> .mailmap
git shortlog -s -n --no-merges --since="12 months ago"
git log --no-merges --since="12 months ago" --shortstat --format="%h %an"
```

In the second `git shortlog` run, the merged person should appear once, with the combined count.

A long tail of one-commit authors doesn't change the result, because the count stops once half the commits are covered.

Reviewers, triagers and people who answer questions never appear in this list.

## How do you read ownership next to the star history?

Stars show what the crowd did, and the commit history shows what the maintainers did, so read them as two sources.

1. Open the report at `gitdebt.com/owner/repo`, or enter the slug on the [report page](https://gitdebt.com/report). Write down the date you read it.
2. Read the ownership reading first.
3. Read contributors, commit trend and maintenance. A long contributor list can hide a small group writing most commits, and the trend shows whether activity is rising or falling.
4. Read the star history as its own chart. A steep curve says nothing about the ownership number.
5. Add context: recent release dates, whether the repository has a security policy, how quickly issues get answers, and how hard the dependency would be to replace. Note whether the ownership number moves in the same direction across two windows.

For [the angular/angular report](https://gitdebt.com/angular/angular), read the top contributors and the commits per month, then the stars, and write the two readings down as separate lines.

[gitdebt's methodology page](https://gitdebt.com/about) says the top contributors chart shows each author's share of the commits, and how many people write half of them when the work is widely shared. It reads authorship from commit history, so it can't see knowledge that never appears in commits.

[Run a report on a dependency you use](https://gitdebt.com/report) and compare its ownership reading with its star history.

## Why can't one number tell you what is a good bus factor for open source?

The definition, the window and the data cleaning behind the number change the result, and it leaves out whatever the data doesn't record.

[Repowise's sample](https://repowise.dev/blog/engineering/one-maintainer-bus-factor) counts file authorship, so a bus factor of 1 means "one person is the main author of more than half the files." Safeguard's count stops at 50 percent of commits, so the two figures aren't comparable.

Write the definition, window and cleaning beside any number, and compare a repository only with itself under the same method.

[Lisan and Norris](https://www.cs.uoregon.edu/Reports/DRP-202311-Lisan.pdf) write: "One way to quantify this risk is to measure the concentration of knowledge about the project among its developers."

[Safeguard notes](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency) the metric can be applied to "commits, issues, comments or documentation," and calls commits the simplest place to start.

A long contributor list can hide concentration. Repowise reports 916 people with commits in Hugo's history, yet its lead maintainer is the main author of 89% of its files.

Check these beside the number:

- Release activity: whether tagged releases are still shipping.
- A security policy file, such as `SECURITY.md`, in the repository.
- How quickly maintainers answer new issues.
- Direction: which way the number moves between two windows under the same method.
- How easily the dependency could be replaced.

## How should dependency users and maintainers act on a low number?

For people choosing a dependency:

1. Record the method and window, including the definition, the dates and the cleaning steps.
2. Check the release activity, security policy, issue response time and the direction across two windows, which shows whether a 1 is new or long-standing.
3. Weigh replaceability. A library you can swap in an afternoon carries less risk than one wired through your whole codebase.
4. Compare alternatives with the same method. Star history for several repositories can sit side by side on [the star history compare page](https://gitdebt.com/compare), kept apart from the ownership reading.

For maintainers who want to widen ownership:

1. Use the concentration to see what needs writing down.
2. Document what lives in one head, such as release steps and CI quirks, so others can act without asking.
3. Share review and release duties. A second person who can approve and ship removes a single point of failure.
4. Recheck at intervals with the same method and window.

A contributor grid or signal badge for your README is available from the [README badges and embeds page](https://gitdebt.com/badges).

## Frequently asked questions

### Is a bus factor of 1 always a reason to avoid a package?

No. [Safeguard's walkthrough](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency) explains that it means one contributor wrote half of the contributions in the window. Weigh that against project size, release activity, issue response and how easily you could replace the dependency.

### What time window should I use?

Pick one window and keep it fixed. The result changes with the period counted, so two readings from different windows tell you little about direction.

### Does gitdebt analyze private repositories?

No. For a private codebase, run `git shortlog` in your own clone and count the factor yourself with the steps above.

## How do you check what is a good bus factor for open source before you pin it?

Check ownership when you pin a version. Write down the number and the date, and recheck it at a later window with the same method.

## Sources

[How do you calculate the bus factor of an open source](https://safeguard.sh/resources/blog/how-to-calculate-bus-factor-for-an-open-source-dependency) · [Bus Factor of 35 Popular Open-Source Repos (2026)](https://repowise.dev/blog/engineering/one-maintainer-bus-factor) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about) · [Using Bus Factor Analysis to Guide Effort Allocation in…](https://www.cs.uoregon.edu/Reports/DRP-202311-Lisan.pdf)
