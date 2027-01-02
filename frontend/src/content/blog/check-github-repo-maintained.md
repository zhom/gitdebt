---
description: "Is that dependency alive? Learn how to check if a GitHub repo is still maintained: read the archived banner, commits, releases, issues and contributors."
faq:
  - answer: "You can script the check with the GitHub REST API, which applies different rate limits to unauthenticated and authenticated requests. Read the current limits in GitHub's REST API rate limit documentation and cache responses, as in our notes on rate limits and star history."
    question: Can I script the check with the GitHub API, and do rate limits apply?
  - answer: "Look at the repository's security policy and its security advisories to see whether it handles security issues. A security policy gives instructions for reporting a vulnerability, and repository security advisories let maintainers privately discuss and fix a vulnerability before publishing it."
    question: Where can I see whether a repo handles security issues?
publishDate: "2026-12-28"
tags:
  - github
  - repo health
  - dependencies
  - open source
  - commit history
title: How to check if a GitHub repo is still maintained in 5 steps
updatedDate: "2027-01-02"
---

**To check if a GitHub repo is still maintained, look for five signals on github.com: no archived banner, recent human commits on the default branch, releases or tags, replies on issues and pull requests, and commits from more than one contributor. Commits are what maintainers did. Stars are only what the crowd did, so they stay out of the verdict.**

You're about to add a dependency, or you've inherited one. The repo looks popular, but its last release looks old. The five checks take a few minutes in a browser, and each one gives a directional reading.

> **Key Takeaways**
> - A missing archived banner proves little, because many abandoned repos are never archived.
> - Bot-only commits from dependency updaters can keep dates fresh, so check who wrote the recent commits.
> - A single last-commit date hides slowdowns. A commit trend or commit heatmap shows how long a quiet spell lasted.
> - Day-count cutoffs such as 90 or 180 days are rules of thumb. GitHub states no such rule.

## How to check if GitHub repo is still maintained on github.com

You can check whether a GitHub repo is still maintained by reading five signals on github.com in about five minutes, with no install, no script and no third-party sign-in.

1. Look for the archived banner. Open the repository's main page and read the top of the file list.  [GitHub Docs on archiving](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories) says you can archive a repository "to make it read-only for all users and indicate that it's no longer actively maintained," and you can also unarchive it. Many [abandoned repos](https://gitdebt.com/blog/abandoned-github-repo) are never archived, so a missing banner proves little, and an archived repo can return.
2. Read recent commits on the default branch. Confirm the branch selector shows the default branch, open the commit history, and check dates and authors. You want recent commits written by people, since bot-only commits from dependency updaters can keep dates fresh. Pushes to other branches don't appear here, and a finished project may have few commits.
3. Open Releases and tags. Check the newest release or tag and whether its notes describe real changes. A repo can tag versions without publishing Releases, and some projects ship no releases at all, so look at both lists before you conclude anything.
4. Scan Issues and Pull requests. Open five recent items and note whether a maintainer replied, labeled, merged or closed them. A reply counts, even a "no." Discussion may happen outside GitHub, so check the README or CONTRIBUTING file for a forum, chat or mailing list.
5. Check contributor spread in Insights. Open the Insights tab and read Pulse, Contributors, Commits and Code frequency. [Bus factor](https://gitdebt.com/blog/bus-factor) is the number of contributors who wrote half the commits. It describes where knowledge has pooled, not a judgement about any person, and a small, well-kept project can legitimately have one author.

On `facebook/react`, an archived banner would sit at the top of the main page. The default branch's commit list opens from the commit count beside the file list. Releases sits in the right-hand sidebar, and the Contributors graph sits under Insights.

Weigh all five signals together, and over time, before you decide.

## How does a gitdebt report show whether a GitHub repo is maintained?

1. Open `gitdebt.com/owner/repo`, or enter the repo on the [gitdebt report page](https://gitdebt.com/report).
2. Read the maintenance reading (commit cadence) and the ownership reading, which counts the contributors who wrote half the commits.
3. Open the commit trend (monthly commit volume). A slowdown shows as several months of falling volume.
4. Open the commit heatmap (last 52 weeks). A gap shows as a run of empty weeks.
5. Read `gitdebt.com/about` to see how each reading is computed and what it does not claim.

The readings come from the analyzed git history only, and they are directional. They don't see releases, issue replies or activity outside git. None of the four readings use stars, which gitdebt draws as a separate curve.

To script the check, request `https://api.gitdebt.com/api/repos/owner/repo/health.json` instead of writing a REST API script. It carries the same analyzed-history limit.

The [repo health dashboard guide](https://gitdebt.com/blog/github-repo-health-dashboard) covers each reading in more detail. You can also [chart any repository's star history](https://gitdebt.com/) beside its commits.

## What can you do when a dependency looks abandoned?

When a dependency looks abandoned, four moves limit your exposure while you confirm the reading. Check the quiet commit history against the README and issue tracker before you migrate.

1. Look for a maintained fork or successor. Read the README for a pointer and browse the fork network, in case a community has already taken the code over.
2. Pin a version. Lock the exact release in your lockfile so every upgrade is deliberate.
3. Check the README for a deprecation notice that names a replacement. A named replacement keeps you from picking a successor the maintainers don't endorse.
4. Plan a migration if it's a core dependency. Schedule it before a security fix or platform change forces a rushed rewrite, and vet the replacement with the [8-step dependency check](https://gitdebt.com/blog/check-github-repo-dependency).

## Frequently asked questions

### Can I script the check with the GitHub API, and do rate limits apply?

Yes. The GitHub REST API applies different rate limits to unauthenticated and authenticated requests, so read the current limits in [GitHub's REST API rate limit documentation](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) and cache responses.

### Where can I see whether a repo handles security issues?

Look at the repository's security policy and its security advisories. A [security policy](https://docs.github.com/en/code-security/getting-started/adding-a-security-policy-to-your-repository) gives instructions for reporting a vulnerability. [Repository security advisories](https://docs.github.com/en/code-security/security-advisories/working-with-repository-security-advisories/about-repository-security-advisories) let maintainers privately discuss and fix one before publishing it.

## Run the five checks on your next dependency, then read its report

Pick the dependency you're least sure about and run the five checks on github.com, starting with the archived banner and the default branch's commit history.

Then open `gitdebt.com/owner/repo` for the same dependency and compare its commit trend and commit heatmap with what you saw on GitHub. If both point to a quiet project, pin the version first and start looking for a fork or successor.

If the repo looks healthy, note the date you checked and repeat the checks before your next major upgrade.

[Chart any repository's star history](https://gitdebt.com/) at gitdebt.com, next to its commit history.

## Sources

[Archiving repositories - GitHub Docs](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories) · [Rate limits for the REST API - GitHub Docs](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) · [Adding a security policy to your repository - GitHub Docs](https://docs.github.com/en/code-security/getting-started/adding-a-security-policy-to-your-repository) · [About repository security advisories - GitHub Docs](https://docs.github.com/en/code-security/security-advisories/working-with-repository-security-advisories/about-repository-security-advisories)

Facts checked on 25 December 2026 against 4 sources.
