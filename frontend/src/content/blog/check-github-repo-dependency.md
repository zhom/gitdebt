---
description: How do you check a GitHub repo before using a dependency? Read 8 signals, from archived status to install scripts, then pin, vendor or switch. Learn the order.
faq:
  - answer: "You can check a public repository without signing in or installing anything. To analyze a GitHub repository, open gitdebt.com/owner/repo and read the maintenance, ownership, repair load and debt markers readings. No account is needed. GitHub's own commit list works signed out too."
    question: Can I check a GitHub repository without signing in or installing anything?
  - answer: "An archived repository does not always mean you should reject the dependency. GitHub Docs says archiving makes a repository read-only, and the owner can unarchive it. A named successor decides it: if one exists, move there; if not, pin, vendor or accept the risk."
    question: Is an archived repository always a reason to reject a dependency?
  - answer: You should re-check a dependency at each release you adopt, since that is when the code you run changes. Before you bump the version, read recent commits and advisories again. Until you adopt a new release, the code you run stays the same.
    question: How often should I re-check a dependency after adopting it?
  - answer: "A fork counts as a maintained alternative only if its own history shows recent changes from people who are still active. Read the fork's own commits and ownership before you decide. Check the dates of its latest commits and who made them."
    question: Do forks count as maintained alternatives?
publishDate: "2026-12-10"
tags:
  - github
  - dependency management
  - open source maintenance
  - npm install scripts
  - security advisories
title: How to check a GitHub repo before using a dependency in 8 steps
---

**Check a GitHub repo before using a dependency by reading eight signals in order: archived status, last commit and release, commit cadence, who writes the commits, issue and pull request responsiveness, license, security policy, and published advisories. Then read the install-time scripts before you run anything. The commit history shows whether maintainers are still working; the star count shows only what the crowd did.**

The problem starts when a candidate package turns up with a reassuring star count and an install command one paste away. A star curve can keep climbing long after the last commit.

You can run every check signed out on any public repository and finish with one of four decisions: pin, vendor, switch, or accept the risk.

> **Key Takeaways**
> - A clean GitHub Advisory Database result covers disclosed advisories only, so it isn't evidence that anyone maintains the project.
> - npm lifecycle scripts can run during install; [`--ignore-scripts`](https://docs.npmjs.com/cli/v10/using-npm/config) skips them.
> - A missing archived banner proves nothing: an unarchived repository can still be abandoned.
> - Every reading is directional: commit cadence isn't quality, and a fix-labelled share doesn't prove bugs.

## How do you check a GitHub repo before using it as a dependency?

To check a GitHub repo before using it as a dependency, read the repository page in a fixed order, then read the install scripts before running anything.

![Illustration for How do you check a GitHub repo before using it as a dependency?](https://api.birchseek.com/m/HDwYybJKnpqbfMsJyOOYR-_wCqqfQoX9.webp)

1. Look for the archived banner. [GitHub Docs on archiving](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories) says you can archive a repository "to make it read-only for all users and indicate that it's no longer actively maintained." Nobody can land a fix in an archived repository, so your choice narrows to pinning, vendoring or an alternative.
2. Read the latest commit date and the Releases entry on the front page. A recent commit may come from a bot or fix a typo, so open it and see what changed.
3. Open the commit history and contributor list. Read cadence across months, and note how few authors wrote most of the commits.
4. Scan recent issues and pull requests to see whether they were answered or merged, and ignore the open count. A reply doesn't mean a fix is coming. Look for maintainers who explain a decision or ask for details, since that shows someone is reading.
5. Open the `LICENSE` file and the license shown in the sidebar. Confirm an [SPDX identifier](https://spdx.org/licenses/) is present and that its terms fit your use.

6. Open `SECURITY.md`. A policy shows that reports are accepted; it doesn't show how fast they get answered.
7. Open the Security tab and read the published advisories, keeping in mind that a clean result covers disclosed advisories only.
8. Read install-time scripts. [npm's configuration docs](https://docs.npmjs.com/cli/using-npm/config) say `ignore-scripts`, when true, means "npm does not run scripts specified in package.json files." Open `package.json`, read the `scripts` block for install-related entries, then open the files they call.

 For other ecosystems, look up the equivalent install hooks in your package manager's docs.

```bash
npm install --ignore-scripts some-package
```

A successful run finishes the install with no script executed and leaves you with a `scripts` block you've read. That reading covers the code as it is today. A later release can change it.

## Check a GitHub repo before using a dependency: is it still maintained?

A GitHub repository is still maintained when its commit history shows maintainers making changes at a steady pace over recent months, whatever the star count says.

Stars record people clicking to bookmark or follow the project. Commits record what the maintainers did. Read the two side by side: you can overlay candidates' star histories on the [compare page](https://gitdebt.com/compare), then open each commit history separately.

Read the shape of the commits across months rather than the newest date. Open a repository such as `facebook/react` or `vitejs/vite` and scroll back through the history. Most histories fall into one of three shapes:

- Steady: commits land across most months, with no long gaps.
- Tapering: the gaps between commits grow longer each quarter.
- Burst, then silence: a dense cluster around a rewrite or a big release, then nothing.

Lay the release dates over the same months. Releases that follow visible commit activity point to a working pipeline. A lone release after a long gap is worth opening to see what changed.

[OpenSSF Scorecard documentation](https://github.com/ossf/scorecard/blob/main/docs/checks.md) says the Maintained check "determines whether the project is actively maintained." Treat its result the way you treat a commit shape: as a direction to follow up.

Commit cadence says nothing about code quality. A quiet repository can be finished, such as a small library with nothing left to add. A busy one can be churn, with many commits rewriting the same code.

Pair the shape with who writes the commits and how maintainers answer issues before you decide. A steady shape with one author is a different risk from a steady shape with many, so read both before you settle on a call.

## How do you read a gitdebt report for a candidate package?

You read a gitdebt report for a candidate package by opening its page, reading the four commit-based readings, checking stars against downloads, and comparing the package with an alternative. The report puts that evidence on one page in place of a tab per signal.

1. Open the report at `gitdebt.com/owner/repo` in any browser, with no sign-in. The [angular/angular report](https://gitdebt.com/angular/angular) shows the page layout. Private repositories are never analyzed.

 If nobody has analyzed the repository yet, you see a placeholder while the work is queued, so reload later.

2. Read the four readings. Maintenance is recent commit activity. Ownership is how few contributors write half the commits. Repair load is the fix-labelled share of file changes, and debt markers track TODO and FIXME movement.

 Repair load doesn't prove bugs, and file change frequency doesn't prove instability.

 A low ownership number means a small group holds the knowledge, so check who else has merged or reviewed. Commit counts miss review, design and support work, and squash merges and bots can distort authorship.

 As [gitdebt's methodology page](https://gitdebt.com/about) puts it, ownership concentration "shows where knowledge has pooled in a codebase; it is not a judgement about any person." The same page defines all four readings.

3. Check stars against downloads. If the package is on npm, crates.io, PyPI or Docker, find the stars-versus-downloads chart, which draws both curves on one set of axes. The two lines come from separate sources, so read each on its own.

4. Compare two candidates by opening `gitdebt.com/vs/{owner1}/{repo1}/{owner2}/{repo2}` with both slugs filled in.

For example, `gitdebt.com/vs/vercel/next.js/vitejs/vite` overlays the two star histories and lists each repository's maintenance and ownership readings side by side. Read maintenance first to see which project's commits are recent, then compare ownership to see where each codebase's knowledge sits.

To run your own pair, enter both slugs at [gitdebt.com/report](https://gitdebt.com/report) and queue a report for each.

## What does a clean advisory result leave out?

A clean advisory result means no one has published a reviewed advisory for that package, which is a narrower fact than "the project is safe."

A flaw in an unsupported ecosystem, or one nobody has reported, can't appear in that set.

Unreviewed entries add a second limit. GitHub's documentation states that "Dependabot doesn't create Dependabot alerts for unreviewed advisories", so alerts rest on the reviewed set alone.

[OWASP Dependency-Check](https://github.com/dependency-check/DependencyCheck) draws the same line, describing itself as a tool that "attempts to detect publicly disclosed vulnerabilities".

An advisory list records reports, and reports need people. A project with no active maintainers and few users can show an empty list for years because nobody is looking or triaging.

Read the list beside the commit history, and check whether the repository has a `SECURITY.md` that says where to report a problem.

[OpenSSF Scorecard's checks](https://github.com/ossf/scorecard/blob/main/docs/checks.md) cover the same ground. Vulnerabilities looks for "open, known unfixed vulnerabilities", and Security-Policy "tries to determine if the project has published a security policy". Each result points to something to investigate, and none is a pass or fail for adoption.

## Pin, vendor, switch or accept the risk: which fits what you found?

Switch away from an archived or silent project when a live alternative exists, pin a live project you rely on and want to upgrade on purpose, vendor small stable code your team can read and maintain, and accept the risk where replacing the package later is cheap.

| What you found | What it suggests | What to do |
| --- | --- | --- |
| Archived, no named successor | No one is shipping changes | Switch |
| Active, but a few people write half the commits | Knowledge has pooled in a small group | Pin and watch |
| Quiet, but small and stable | Little left to change, or little attention | Vendor, or accept with a note |
| Commits continue, issues sit unanswered | Maintainers are busy elsewhere in the code | Pin, and shortlist an alternative |
| License missing or unclear | Your right to use it is undefined | Resolve before adopting |

None of these readings is a quality score, and the call stays yours. Record the reason next to each decision so the next reviewer can see what changed. When the signals disagree, let the weakest one guide how closely you watch the package.

To find alternatives, start from a curated field such as the [frontend frameworks star-history comparison](https://gitdebt.com/compare/frontend-frameworks). Then read each candidate by its commits as well as its stars.

## Frequently asked questions

### Can I check a GitHub repository without signing in or installing anything?

You can check a public repository without signing in or installing anything. [Analyze a GitHub repository](https://gitdebt.com/report) by opening `gitdebt.com/owner/repo` and reading the maintenance, ownership, repair load and debt markers readings. GitHub's own commit list works signed out too.

### Is an archived repository always a reason to reject a dependency?

Not always. [GitHub Docs on archiving](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories) says archiving makes a repository read-only, and the owner can unarchive it. A named successor decides it: if one exists, move there; if not, pin, vendor or accept the risk.

### How often should I re-check a dependency after adopting it?

Re-check at each release you adopt, since that's when the code you run changes. Read recent commits and advisories again before you bump the version. Repeat the install-script check too, because a new release can add or change scripts.

### Do forks count as maintained alternatives?

A fork counts as maintained only if its own history shows recent changes from people who are still active. Read the fork's own commits and ownership before treating it as an alternative. A fork with one recent commit and nothing else is closer to a snapshot than a maintained project.

## Check a GitHub repo before using a dependency, one candidate at a time

Take your shortlist and run the same order on every candidate, from the archived banner through the install scripts, so two candidates become comparable. Skipping a step for a familiar name is how a quiet project slips through.

Read the four report readings beside the star count, then weigh them with the license and advisory results.

Write one line per candidate: pin, vendor, switch or accept, plus the signal that led you there. Start by [analyzing the first candidate on the gitdebt report page](https://gitdebt.com/report).

## Sources

[config | npm Docs](https://docs.npmjs.com/cli/v10/using-npm/config) · [Archiving repositories - GitHub Docs](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories) · [config | npm Docs](https://docs.npmjs.com/cli/using-npm/config) · [OpenSSF Scorecard: Scorecard checks](https://github.com/ossf/scorecard/blob/main/docs/checks.md) · [How gitdebt works: methodology and data sources](https://gitdebt.com/about) · [About the GitHub Advisory database - GitHub Docs](https://docs.github.com/en/code-security/security-advisories/working-with-global-security-advisories-from-the-github-advisory-database/about-the-github-advisory-database) · [GitHub - dependency-check/DependencyCheck](https://github.com/dependency-check/DependencyCheck)
