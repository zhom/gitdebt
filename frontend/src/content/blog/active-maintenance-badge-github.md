---
description: "What does an active maintenance badge on GitHub mean? It states the owner's declared intent. Learn to add one, then check it against commits and releases."
faq:
  - answer: Add a Markdown image inside a link near the top of your README, with alt text and a link target, using a static badge for the status you choose. A typed badge never updates itself, so check it against commit history, release activity and archive status.
    question: How do I add an active maintenance badge to my GitHub README?
  - answer: The badge GitHub Docs describe is a workflow status badge, which shows whether a workflow is currently failing or passing. It reports workflow runs, so a maintenance label has to come from the owner or a badge service, and neither proves anyone answers issues.
    question: Does GitHub have an official maintenance badge?
  - answer: Crates.io no longer displays maintenance badges from Cargo.toml, because that functionality has been removed. The Cargo reference says packages should place badges in the README, which crates.io then displays. A badge for a Rust package therefore goes in the README, since crates.io no longer displays it from Cargo.toml.
    question: Does crates.io still show maintenance badges from Cargo.toml?
  - answer: A green CI badge does not mean a project is maintained, because it reports workflow status only. It cannot show whether anyone is maintaining the project. By default the badge shows the default branch, which means a repository nobody touches can still read passing.
    question: Does a green CI badge mean a project is maintained?
  - answer: "A workflow status badge can render inside GitHub in a private repository README, but GitHub Docs state that workflow badges in a private repository are not accessible externally. That means you can't embed them or link to them from an external site."
    question: Can I use a workflow status badge in a private repository README?
publishDate: "2026-11-30"
tags:
  - github
  - readme badges
  - maintenance status
  - open source
  - shields.io
title: "Active maintenance badge GitHub: What it proves, how to add it"
---

**An [active maintenance badge on GitHub](https://gist.github.com/taiki-e/ad73eaea17e2e0372efb76ef6b38f17b) is a README label, usually typed by hand, so it records what the owner says they intend. A declared badge is a static label that changes only when the owner edits it, while an earned badge is computed from repository data. Before trusting either kind, compare it with the commit history, the releases list and the repository's archive status.**

The label is a decision for two people: the maintainer who types it and the developer about to depend on the project.

After reading, you can pick a status level that matches your intent, add the snippet to a README, and check any badge against a repository's commit history.

> **Key Takeaways**
> - Passively-maintained means the maintainer intends to answer issues, an intent no commit log shows, so cadence can't tell it from as-is.
> - A passing CI badge reports workflow status, which is a build signal. [GitHub's workflow badge docs](https://docs.github.com/en/actions/how-tos/monitor-workflows/add-a-status-badge) describe nothing about issue replies.
> - Workflow badges on a private repository can't be embedded or linked from an external site.
> - Stars record what the crowd did and commits record what the maintainers did, so a star curve can't stand in for maintenance.

## What does an active maintenance badge on GitHub mean?

An active maintenance badge on GitHub tells readers which of six status levels the owner has declared, from actively-developed to deprecated. Most are static images chosen by hand, so they state intent rather than measured activity.

![Illustration for What does an active maintenance badge on GitHub mean?](https://api.birchseek.com/m/bTv-B9UU3RbEnaTtMekrD9-yugE9mXT0.webp)

The six-level vocabulary comes from the Rust ecosystem and is laid out in [taiki-e's gist "Markdown Maintenance status badges"](https://gist.github.com/taiki-e/ad73eaea17e2e0372efb76ef6b38f17b). The gist defines actively-developed as "New features are being added and bugs are being fixed."

It defines passively-maintained as "There are no plans for new features, but the maintainer intends to respond to issues that get filed."

The six levels are actively-developed, passively-maintained, as-is, experimental, looking-for-maintainer and deprecated. Each carries a limit:

- `actively-developed`: work is happening. It says nothing about response time.
- `passively-maintained`: the owner will read issues. It does not say what will be fixed.
- `as-is`: the code is shared without support. It gives no promise at all.
- `experimental`: the design may change. It gives no stability guarantee.
- `looking-for-maintainer`: the owner wants a successor. It does not say whether anyone has answered.
- `deprecated`: the owner advises against new use. It is only a request unless the repository is also archived.

The gist's badges are static images with the status written into the image URL, so each one is a declaration by the owner. A label typed two years ago can still read actively-developed after the work has stopped.

Owners copy the vocabulary into a README by convention. Archiving is the one status GitHub itself enforces.

[GitHub Docs on archiving](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories) says you can archive a repository "to make it read-only for all users and indicate that it's no longer actively maintained."

## Static badge or computed badge: what is the difference?

A static badge is a fixed image whose words the owner typed, while a computed badge is drawn from repository data each time it is built. Four badge types sit on that spectrum:

| | Declared static badge | shields.io activity badge | Workflow status badge | Earned maintenance badge |
| --- | --- | --- | --- | --- |
| Who sets the value | Owner types it | The service reads GitHub | GitHub runs it | Computed from repository data |
| What changes it | Only an owner edit | The data source | A new workflow run | New repository data |
| What it reads | Nothing | Commit activity | Build result | Recent commits (gitdebt) |
| How it fails | Stays green after commits stop | Counts commits, not replies | Green build, abandoned repo | Directional only |

The [Rust maintenance-status gist](https://gist.github.com/taiki-e/ad73eaea17e2e0372efb76ef6b38f17b) shows the difference: its `actively-developed` badge is the address `https://img.shields.io/badge/maintenance-actively--developed-brightgreen.svg`. The level sits inside the URL, so the image can't change when commits stop.

[shields.io](https://shields.io/) separates the two kinds on its home page, which lists "Dynamic badges" that "Show metrics for your project" next to "Static Badges". Each activity endpoint's own shields.io page says what it measures, so check whether it counts commits or reads the date of the latest one.

A workflow status badge is computed from build results. [GitHub Docs on workflow badges](https://docs.github.com/en/actions/how-tos/monitor-workflows/add-a-status-badge) says "A status badge shows whether a workflow is currently failing or passing." A repository can pass its build for years with nobody answering issues.

gitdebt lists an actively maintained earned badge for public repositories on its [badges page](https://gitdebt.com/badges).

An earned badge has limits too. Commit cadence can't show whether anyone replies to issues, and a burst of small commits can look like activity. Read the badge as a direction, next to the top contributors and the fix-labelled changes.

Each badge type fits a different job:

- A declared static badge states intent, such as passively-maintained, that no commit log can show.
- A shields.io activity badge gives a live last-activity cue on repositories of any size.
- A workflow status badge tells contributors whether the build is passing.
- An earned maintenance badge shows a reader whether maintainers are still committing.

## How do you add an active maintenance badge to a GitHub README?

You add a maintenance badge to a GitHub README by pasting an image snippet, wrapped in a link, on the line directly under the title, before the first prose paragraph.

1. Open `README.md` and put the badge row on the line right below the title. A badge buried after several paragraphs gets read as decoration.

2. Type a static badge in Markdown. [taiki-e's gist of Rust maintenance badges](https://gist.github.com/taiki-e/ad73eaea17e2e0372efb76ef6b38f17b) gives the shields.io pattern `![maintenance-status](https://img.shields.io/badge/maintenance-actively--developed-brightgreen.svg)`. Wrap it in a link so the badge points somewhere:

   ```text
   [![maintenance-status](https://img.shields.io/badge/maintenance-actively--developed-brightgreen.svg)](#maintenance)
   ```

 The text in square brackets is the alt text, shown when the image fails to load and read aloud by screen readers. The target in parentheses is where a click goes.

 Here it jumps to a `## Maintenance` section you write yourself. That section should say what you will and won't answer.

3. Use HTML when you need more control. The same badge works as an `<a>` wrapping an `<img>`. Keep the `alt` attribute, because an image without it has no fallback text:

   ```html
   <a href="#maintenance">
     <img src="https://img.shields.io/badge/maintenance-actively--developed-brightgreen.svg" alt="maintenance-status: actively-developed">
   </a>
   ```

 This badge is a declared label. When your intent changes, you edit the URL by hand, and nothing flags it if you forget.

4. Embed an earned badge with a light and dark pair.

 Copy the actively maintained snippet from [gitdebt's badges page](https://gitdebt.com/badges) and swap `OWNER/REPO` for your repository. The shape looks like this, with `ASSET` standing for the file name the badges page prints:

   ```html
   <a href="https://gitdebt.com/OWNER/REPO?ref=readme">
     <picture>
       <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/ASSET?theme=dark">
       <img src="https://api.gitdebt.com/api/repos/OWNER/REPO/ASSET?theme=light" alt="Actively maintained badge for OWNER/REPO">
     </picture>
   </a>
   ```

 Keep the `?ref=readme` link around the image. The dark `<source>` is used when the reader's theme is dark, and the light `<img>` is the default.

5. Commit and check the rendered README. The badge row should sit under the title, show in both themes and open its link target.

The embed is a plain public image URL.

A repository nobody has analyzed yet shows a placeholder, and the real badge replaces it at the same URL. The README needs no second edit.

## Where do maintenance badges stop working on GitHub?

A maintenance badge stops working wherever its image URL can't be fetched or its README isn't rendered, because the badge is only an image that the reader's browser requests. Three cases show where that happens.

Private repositories are the first. [GitHub Docs on workflow badges](https://docs.github.com/en/actions/how-tos/monitor-workflows/add-a-status-badge) states: "Workflow badges in a private repository are not accessible externally, so you won't be able to embed them or link to them from an external site."

A badge tied to a private workflow shows outside readers nothing useful.

Package registries are the second. The Cargo reference, quoted in [taiki-e's maintenance badge gist](https://gist.github.com/taiki-e/ad73eaea17e2e0372efb76ef6b38f17b), says crates.io previously displayed badges next to a crate on its website, but that functionality has been removed.

It tells packages to place badges in the README, which crates.io displays. A badge that lives only in `Cargo.toml` reaches no one on that site.

Third-party badge hosts are the third. A badge served by another service works only while that service keeps answering at the same URL. Before you rely on one, confirm on the service's own page that it is still running and that its badge format hasn't changed.

When you judge a dependency, a blank or broken image means only that the image failed to load. It says nothing about maintenance. Check the commit history directly.

## Can an active maintenance badge on GitHub be trusted?

An active maintenance badge on GitHub can be trusted as a directional hint, but every signal behind it stops short of proving that someone is looking after the project.

Commit cadence is the first signal, and its limit is who made the commits. They can come from one person, from bots or from dependency bumps.

A commit count doesn't show who answered an issue or reviewed a pull request. A busy log can sit beside a tracker nobody reads.

A passing CI badge is the second signal. The image served from `https://github.com/OWNER/REPOSITORY/actions/workflows/WORKFLOW-FILE/badge.svg` reports one workflow's result.

[GitHub's workflow badge documentation](https://docs.github.com/en/actions/how-tos/monitor-workflows/add-a-status-badge) notes that by default it reads the default branch. The badge can show green while questions in the tracker go unanswered.

A star curve is the third signal. Stars are what the crowd did, and commits are what the maintainers did. A star curve can keep rising on an abandoned repository, so it can't stand in for maintenance.

To read the crowd side, overlay star history on the [gitdebt compare page](https://gitdebt.com/compare) and read the commit side separately.

Two more readings narrow the gap:

- Ownership concentration shows how few contributors write half the commits. It shows where knowledge has pooled and is not a judgement about any person.
- Repair load is the fix-labelled share of changes. It describes fix-labelled history and doesn't prove bugs.

Read together, maintenance, ownership and repair load point in a direction. They don't measure response time.

## How do you check an active maintenance badge on GitHub before depending on a repo?

You check a maintenance badge by working out whether it's declared or computed, then comparing its claim with commits, releases, archive status and maintainer replies.

1. Right-click the badge and copy the image address. As [taiki-e's gist](https://gist.github.com/taiki-e/ad73eaea17e2e0372efb76ef6b38f17b) shows, a fixed path such as `https://img.shields.io/badge/maintenance-actively--developed-brightgreen.svg` is a static label the owner typed. 

 A URL that reads repository data is computed. Green on a static badge means the owner chose green.

2. Open the commit history. Note the date of the last commit and who authored the recent ones. Automated commits from a bot can keep a log moving while no person works on the project.

3. Open the releases and tags list and compare release dates with the claimed status. An "actively developed" label beside a last release from years back is a mismatch to resolve before you depend on it.

4. Look for the archived banner at the top of the repository page. An archived repository with a live-looking badge has a stale label.

5. Read recent issues and pull requests for replies from maintainers, which the badge can't show.

| Declared status | What commit history can show | What it can't show |
| --- | --- | --- |
| actively-developed | Steady commits and releases are expected, which supports the label | Whether issues get answered |
| passively-maintained | Sparse commits | Whether it differs from as-is |
| as-is | Sparse commits | Whether it differs from passively-maintained |
| experimental | High churn is expected and isn't a defect | Whether the project will stabilize |
| looking-for-maintainer | Commits may continue or stop | Whether a successor exists |
| deprecated | Any pattern | The archive flag is stronger than any commit pattern |

Commit cadence can't tell passively-maintained from as-is. The passively-maintained level rests on the maintainer's intent to respond to issues, and that intent leaves no mark in a commit log, so step 5 is the only check for it.

Commit-based readings carry the same limits as the badge, wherever you read them.

To try it, open the [gitdebt report for angular/angular](https://gitdebt.com/angular/angular) and find the three readings. Then confirm them on GitHub against the commit list, the releases page and the archive banner.

## Frequently asked questions

### How do I add an active maintenance badge to my GitHub README?

Add a Markdown image inside a link near the top of your README, with alt text and a link target, using a static badge for the status you choose. A typed badge never updates itself, so recheck it whenever your plans for the project change.

### Does GitHub have an official maintenance badge?

[GitHub Docs](https://docs.github.com/en/actions/how-tos/monitor-workflows/add-a-status-badge) describe a workflow status badge, which shows whether a workflow is currently failing or passing. It reports workflow runs, so a maintenance label has to come from the owner or a badge service, and neither proves anyone answers issues.

### Does crates.io still show maintenance badges from Cargo.toml?

crates.io no longer displays them, because that functionality has been removed. The Cargo reference, quoted in [taiki-e's gist](https://gist.github.com/taiki-e/ad73eaea17e2e0372efb76ef6b38f17b), says packages should place badges in the README, which crates.io then displays.

### Does a green CI badge mean a project is maintained?

A green CI badge reports workflow status only, so it can't tell you whether anyone maintains the project. By default it shows the default branch, which means a repository nobody touches can still read passing.

### Can I use a workflow status badge in a private repository README?

It can render inside GitHub, but GitHub Docs state that workflow badges in a private repository are not accessible externally. You can't embed them or link to them from an external site.

## What to do today, this week and this quarter

**Today:** Pick the status level that matches your real intent for the repository, from actively-developed through deprecated, and paste that snippet on the line under the README title. If two levels fit, choose the weaker claim.

**This week:** Check your own active maintenance badge on GitHub against your commit history and releases, and change it if they disagree. Run the same check on the badge of any dependency you're about to adopt, before it reaches your lockfile.

**This quarter:** Revisit the status, and change the badge the same day the status changes. If the project is deprecated, archive the repository in its GitHub settings so the label and the repository state agree.

To see what the commits say about any public project, open the [gitdebt report page](https://gitdebt.com/report), enter `owner/repo`, and read the maintenance, ownership and repair load readings beside the badge.

## Sources

[Markdown Maintenance status badges · GitHub](https://gist.github.com/taiki-e/ad73eaea17e2e0372efb76ef6b38f17b) · [Adding a workflow status badge - GitHub Docs](https://docs.github.com/en/actions/how-tos/monitor-workflows/add-a-status-badge) · [Archiving repositories - GitHub Docs](https://docs.github.com/en/repositories/archiving-a-github-repository/archiving-repositories) · [Shields.io](https://shields.io/) · [README badges, star-history charts and embeds](https://gitdebt.com/badges)
