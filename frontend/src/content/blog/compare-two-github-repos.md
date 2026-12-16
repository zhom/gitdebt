---
description: Want to compare two GitHub repos? Use the compare view for forks, git diff for unrelated repos, and star history plus commit readings for health. Start here.
faq:
  - answer: To compare code, add the other repository as a remote with git remote add -f and run git diff against its branch; for forks, use the compare URL. To choose between projects, overlay star history and check commit-based health. The right method depends on whether you mean code or the projects.
    question: How do I compare two GitHub repositories?
  - answer: "Append /compare to one fork's repository path, then pick a ref from the other fork. In the URL, that ref is written owner:branch, for example octocat:main. The view lists commits and changed files, and it does not show whether either fork is maintained."
    question: How do I compare two forks on GitHub?
  - answer: "Inside a clone of the first repository, run git remote add -f other followed by the second repository's URL. Then run git diff HEAD other/main, and clean up with git remote rm other. The output shows what differs and says nothing about which project is healthier."
    question: "How do I diff two repositories that aren't forks of each other?"
  - answer: A young repository can be compared fairly with an old one by reading both at the same age, which means aligning each history to days since its first star. The gitdebt compare page offers that axis beside calendar dates, on linear or log scales. Calendar dates favor whichever repository started earlier.
    question: Can I compare a young repository with an old one fairly?
publishDate: "2026-11-29"
tags:
  - github
  - git diff
  - star history
  - repository health
  - forks
title: "Compare two GitHub repos: Code diffs and project health"
updatedDate: "2026-12-16"
---

**To compare two GitHub repos, first decide whether you mean their code or the projects themselves. For code, use the [GitHub compare view](https://docs.github.com/en/pull-requests/how-tos/commit-changes/comparing-commits) when one repository is a fork of the other, or run `git remote add -f` and `git diff` when they're unrelated. For the projects, read star history for what the crowd did, then commit-based health readings for what the maintainers did.**

A team with two candidate libraries open in separate tabs, or two forks of one codebase, has two jobs. One is finding what differs in the code. The other is judging which project is healthier.

Each job needs its own tool when you compare two GitHub repos. After reading, you can run the comparison that fits your question and read its result without claiming more than it shows.

> **Key Takeaways**
> - Put the reference state in base, because swapping base and compare turns every addition into a deletion.
> - Between unrelated repositories, use the two-ref `git diff` form, because they share no merge base for `A...B`.
> - Read star histories by days since first star so a young repository meets an old one at the same age.
> - Neither a diff nor a star curve shows maintenance. Commit-based readings cover it as directional signals.

## What does it mean to compare two GitHub repos?

Comparing two GitHub repos means one of two jobs: finding what differs between refs, forks or unrelated repositories, or judging which project to depend on.

![Illustration for What does it mean to compare two GitHub repos?](https://api.birchseek.com/m/YrEeL-D2JynpQ7anZ0oAqGsOlhC1KYCR.webp)

The first job asks what changed. GitHub Docs describes the [compare view](https://docs.github.com/en/pull-requests/how-tos/commit-changes/comparing-commits) as a way to "Compare branches, tags, commits, forks, and dates to analyze changes and track repository history effectively."

Two unrelated repositories need a different route: add one as a remote, then run `git diff`.

The second job asks which project is the safer choice. Stars record attention from visitors. Commits record what the maintainers did.

A choice between `facebook/react` and `vuejs/core` holds both questions: what differs in the code, and which project will still be maintained next year.

Code comparison answers the first question with the compare view or `git diff`. Both show changes only, so neither tells you whether a project is alive.

Repository comparison answers the second with star history, then commit history. Stars can't show maintenance. The commit readings cover maintenance, ownership, repair load and debt markers.

## How do you compare two GitHub repos across forks?

To compare two GitHub repos across forks, open the compare view of one repository and choose a ref from the other.

1. Open the compare view. [GitHub Docs](https://docs.github.com/en/pull-requests/how-tos/commit-changes/comparing-commits) says to append `/compare` to the repository path, which gives `https://github.com/OWNER/REPOSITORY/compare`. Start from the repository whose code you want to measure against.
2. Set base and compare. GitHub Docs states that "the compare page uses base as the starting point and compare as the endpoint." Put the older or reference state in base.
3. Qualify each ref with its owner. Within one repository, a bare branch name works. Across forks, prefix it with the account, as in `https://github.com/octocat/Hello-World/compare/octocat:main...hubot:main`.
4. Read the result. The page lists commits and changed files. A fork that hasn't changed shows no differences.

[GitHub's compare page](https://github.com/github/app/compare/) labels the ref picker as choosing "different branches or forks" to review changes.

The compare view only reaches repositories that are forks of each other. For two unrelated repositories, run this sequence in a local clone of the first:

```bash
git remote add -f other https://github.com/OWNER/OTHER.git
git remote update
git diff main other/main --stat
git remote rm other
```

The `--stat` flag summarizes changed files. Expect a large diff, because unrelated histories share no ancestor.

The compare view and `git diff` show what changed between refs, which is a different question from whether a project is alive. To judge that, read commit cadence on the [gitdebt compare page](https://gitdebt.com/compare) after the code review.

## How do you compare two GitHub repos that are unrelated, using git diff?

Comparing two unrelated GitHub repositories with `git diff` takes four commands run inside a clone of one repository, which treats the other repository as a remote. You need Git installed and a local clone of the first repository.

```bash
git remote add -f other https://github.com/OWNER/REPO.git
git remote update
git diff main remotes/other/main
git remote rm other
```

1. Register and fetch the other repository. The [git-remote documentation](https://git-scm.com/docs/git-remote) says that with `-f`, "git fetch &lt;name> is run immediately after the remote information is set up." Replace `other` with any name; your clone now holds tracking refs under `remotes/other`.
2. Refetch when you need fresh data. `git remote update` fetches updates for your configured remotes. Skip it right after step 1, since the fetch just ran.
3. Diff the two branches. Run `git branch -r` first to confirm the other repository's default branch name, because `main` and `master` both exist in the wild. `git diff main remotes/other/main` prints every file difference between the two tips.
4. Remove the remote. The documentation says `git remote rm` removes the remote, and that "All remote-tracking branches and configuration settings for the remote are removed."

Use the two-ref form from step 3. The [git-diff documentation](https://git-scm.com/docs/git-diff) describes it as viewing "the changes between two arbitrary &lt;commit>" and says `A...B` is equivalent to `git diff $(git merge-base A B) B`.

Unrelated repositories share no history, so no merge base exists and the three-dot form has nothing to compare against.

The output lists which files and lines differ between two trees. It says nothing about activity, adoption or maintenance, so for those, read each repository's [star history and commit-based health readings](https://gitdebt.com/compare).

## How do you decide between two GitHub repositories?

To decide between two GitHub repositories, overlay their star histories first, then read each one's commit-based health, and keep the two sources apart.

| | Star history | Commit-based readings |
| --- | --- | --- |
| Whose actions | The crowd's | The maintainers' |
| Where it comes from | Star timestamps from the API | Commit log or statistics endpoints |
| What it shows | Attention over time | Cadence, contributor spread |
| What it can't show | Whether anyone maintains it | Whether anyone wants it |

[GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) describes starring as a way to "keep track of projects you find interesting and discover related content in your news feed." A star is a bookmark, so a star curve measures attention.

Star-over-time data comes from timestamps: the [REST API's starring endpoints](https://docs.github.com/en/rest/activity/starring) return them when you request the `application/vnd.github.star+json` media type.

Commit signals come from a different source. The [REST API's statistics endpoints](https://docs.github.com/en/rest/metrics/statistics), for example, return "the last year of commit activity grouped by week."

1. Overlay both star histories on the gitdebt [compare page](https://gitdebt.com/compare). A [curated field such as frontend frameworks](https://gitdebt.com/compare/frontend-frameworks) shows how a set looks together.
2. Read the shape. A steady slope, a step and a flat line each describe attention; none says why people starred.
3. Open each repository's report for maintenance, ownership, repair load and debt markers, all measured from the commit history.
4. Note where one repository leads on one source and trails on the other.

The sources can disagree. Pairs such as `facebook/react` and `vuejs/core`, or `sveltejs/svelte` and `angular/angular`, are worth checking on both.

One repository can carry a large star curve with little recent commit activity, while another shows steady commits behind a modest curve.

Weigh the two by the decision. Adopting a dependency leans on the commit readings, because they record what maintainers did. The star curve then shows attention and momentum, best read at the same age.

## What do the four repository health readings show?

The four repository health readings are maintenance, ownership, repair load and debt markers, and gitdebt computes each one from commits, never from stars.

The [report for angular/angular](https://gitdebt.com/angular/angular) shows all four beside its star history, and the [methodology page](https://gitdebt.com/about) describes the signals as computed from a shallow clone.

Each reading has a limit:

- Maintenance is recent commit cadence. It shows that people are committing and says nothing about commit quality; a finished, stable library can have a quiet log.
- Ownership is how few contributors write half the commits. It shows where knowledge has pooled in a codebase; it is not a judgement about any person. Commit authorship also misses review, design and support work.
- Repair load is the fix-labelled share of file changes. The label comes from a commit-message heuristic, so it describes history and does not prove a bug. A message that says "fix" is counted whatever it fixed.
- Debt markers are TODO/FIXME movement. Teams that track follow-up work in an issue tracker leave fewer of these comments, so a low count can mean the notes live elsewhere.

These are directional signals, not verdicts. Put both repositories on the same reading and read the direction, such as one project's cadence rising while the other's falls.

A single number on its own says little, and gitdebt gives no combined score.

## How do you compare two GitHub repos by star history in gitdebt?

To compare two GitHub repos by star history in gitdebt, open the compare page, add both repositories, and read them at the same age.

1. Open the [compare page](https://gitdebt.com/compare) and enter `owner/repo` pairs. gitdebt overlays up to eight repositories on one set of axes. A misspelled slug returns no curve, so check each pair against its GitHub URL.
2. Change the axis to days since first star. This equal-start growth view lines up each repository's first star, so a young repository and an old one are read at the same age. On the calendar axis, the newer curve is a short line at the right edge.
3. Use log scale when the sizes differ widely. On a linear scale the smaller curve flattens against the bottom.
4. Set the from and to dates. Both ends are inclusive.
5. Read the source line. Each chart names its source, coverage date and state. As [gitdebt's methodology](https://gitdebt.com/about) explains, the series comes from GitHub's own star history, with exact daily counts net of unstars.

For example, add `vitejs/vite` and `webpack/webpack`, switch to days since first star, then set the window to the first 90 days. The chart shows how each project grew in its opening months, whichever year it launched.

Widen the window and switch to log scale to follow both curves over their full lives.

## How do you share the result when you compare two GitHub repos?

A gitdebt comparison is shared as a link: head-to-head pages follow the pattern `gitdebt.com/vs/{owner1}/{repo1}/{owner2}/{repo2}`.

A repository nobody has analyzed yet shows a placeholder and queues the work. The real chart replaces it at the same URL.

As [gitdebt's badges page](https://gitdebt.com/badges) documents, each repository's own chart is a plain image URL that renders without JavaScript and needs no account, token or build step. Paste this snippet into a README and replace `OWNER/REPO` in each URL:

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark">
    <img alt="Star history" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light">
  </picture>
</a>
```

[Compare two repositories on gitdebt](https://gitdebt.com/compare)

## Do fake stars change a repository comparison?

Fake or inflated stars can only skew a comparison that rests on star counts alone, because a star count says nothing about who gave the stars; reading commits beside stars gives a second, independent check.

As [gitdebt's methodology page](https://gitdebt.com/about) states, gitdebt does not flag stars as fake, real or suspicious, and it doesn't score accounts. It stores star dates and day counts only, never stargazer profiles.

Telling genuine stars from fake ones correctly would need privileged access to GitHub's full dataset, so gitdebt doesn't try.

Overlay both star histories on the [compare page](https://gitdebt.com/compare), then open each repository's report and read the maintenance reading and the commit trend.

If one curve climbs steeply while its commit trend stays thin, ask why before you adopt it. If both sources agree, you have two independent signals pointing the same way.

## Frequently asked questions

### How do I compare two GitHub repositories?

It depends on whether you mean code or the projects. For code, add the other repository as a remote with git remote add -f, then run git diff against its branch; for forks, use the compare URL. To choose between projects, overlay star history and check commit-based health.

### How do I compare two forks on GitHub?

Following [GitHub's compare documentation](https://docs.github.com/en/pull-requests/how-tos/commit-changes/comparing-commits), append /compare to one fork's repository path, then pick a ref from the other fork. In the URL, that ref is written owner:branch, for example octocat:main. The view lists commits and changed files, not whether either fork is maintained.

### How do I diff two repositories that aren't forks of each other?

Inside a clone of the first repository, run git remote add -f other followed by the second repository's URL. Then run git diff HEAD other/main, and clean up with git remote rm other. The output shows what differs, not which project is healthier.

### Can I compare a young repository with an old one fairly?

Read both at the same age by aligning each history to days since its first star. Calendar dates favor whichever repository started earlier.

## What to do next

Before you compare two GitHub repos, name the job: a code difference or a project-health judgement. Then run the matching method today.

- For code, append `/compare` to a repository's path when the two are forks, or run the `git remote` sequence when they're unrelated.
- Within the week, read maintenance, ownership, repair load and debt markers for both candidates, and note where the star curve and the commit history disagree.
- Over time, put each repository's [star-history chart](https://gitdebt.com/blog/read-star-history-chart) in its README as an image URL, keep the head-to-head link, and re-check both as the projects change.

Add both `owner/repo` names on the [compare page](https://gitdebt.com/compare), then open each repository's [report](https://gitdebt.com/report) to read the health readings beside the star history.

## Sources

[Comparing commits - GitHub Docs](https://docs.github.com/en/pull-requests/how-tos/commit-changes/comparing-commits) · [Compare GitHub star history](https://gitdebt.com/compare) · [Comparing changes](https://github.com/github/app/compare/) · [git-remote Documentation](https://git-scm.com/docs/git-remote) · [git-diff Documentation](https://git-scm.com/docs/git-diff) · [Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [REST API endpoints for starring - GitHub Docs](https://docs.github.com/en/rest/activity/starring) · [gitdebt methodology](https://gitdebt.com/about). Every other source is linked where the article cites it.
