---
description: What is Pyrefly? A Rust-based Python type checker and language server, installed with pip. Learn six adoption steps, version pinning and repo health checks.
faq:
  - answer: The PyPI page for pyrefly lists Requires Python >=3.8 as its current packaging metadata, and its development status classifier is 5 - Production/Stable. Packaging metadata can change between releases, so check the PyPI page for the current value before you pin a version.
    question: Which Python versions does Pyrefly support?
  - answer: "gitdebt can't say whether Pyrefly's stars are real. It does not flag stars as fake, real or suspicious, and it stores star dates and day counts, never profiles. Read the commits to pyrefly-org/pyrefly and the PyPI downloads for pyrefly as two separate signals."
    question: "Can gitdebt tell me whether Pyrefly's stars are real?"
  - answer: "To report a bug or contribute to Pyrefly, start with the Getting Involved section of the README in the pyrefly-org/pyrefly repository on GitHub. The maintainers' own instructions there are the ones to follow, so read that section before you file a bug report or send a contribution."
    question: How do I report a bug or contribute to Pyrefly?
publishDate: "2027-01-02"
tags:
  - pyrefly
  - python
  - type checker
  - mypy
  - pyright
  - version pinning
title: How to try pyrefly on a mypy project and pin its version
---

**Pyrefly is a type checker and language server for Python, written in Rust and released under the MIT license. Its source lives in the [`pyrefly-org/pyrefly` repository on GitHub](https://github.com/pyrefly-org/pyrefly), and you install it [from PyPI](https://pypi.org/project/pyrefly/) with `pip install pyrefly`.**

If you already run Mypy or Pyright in CI, two things decide whether a new checker earns a trial in your pipeline: whether it works on your code, and whether the project is alive.

> **Key Takeaways**
> - Pin an exact Pyrefly version with `==`, and upgrade on a branch on a schedule you choose.
> - The [Pyrefly README](https://github.com/pyrefly-org/pyrefly) says Pyrefly "provides fast type checking". That is the project's own wording, so time it on your code.
> - The "Who Uses Pyrefly" list is curated by the maintainers, so treat each entry as a first-party statement.
> - Stars show popularity; commits show whether maintainers are active. Compare Pyrefly, Mypy and Pyright by days since first star on [gitdebt compare](https://gitdebt.com/compare).

## What is Pyrefly and who uses it?

The tool is a Python type checker and editor language server whose README names Google, Microsoft Pylance and Instagram among its users. The [project's docs](https://pyrefly.org/en/docs/) say it "analyzes your Python code to help you catch type-related errors before your code runs."

A type checker reads your code without running it and flags places where the types don't match. A language server passes that same analysis to your editor. The docs say Pyrefly "supports both IDE integration and CLI usage."

The [Pyrefly README](https://github.com/pyrefly-org/pyrefly) describes what it provides as "fast type checking along with IDE features such as code navigation, semantic highlighting, and code completion." 

The README's "Who Uses Pyrefly" list links each entry to a post you can check yourself:

- Google: the README calls Pyrefly "the Python type checker for Google's monorepo, replacing Pytype" and links a blog post.
- Microsoft Pylance: the README says Pylance "can use Pyrefly for type checking through the Type Server Protocol (TSP)" and links an announcement.
- Instagram: the README says Pyrefly is the default type checker for its Python code at Meta.

 Read those posts before you treat any of them as evidence for your own codebase.

## How do you adopt it in a Python project, from install to migration?

You adopt the checker on an existing codebase in six steps: install, init, check, suppress, infer, then the migration guide for your current checker. Work on a branch so a noisy first result doesn't block anyone.

1. Install the package: run `pip install pyrefly` in the environment your project uses, the command the [PyPI page](https://pypi.org/project/pyrefly/) lists. Pin a stable release in your requirements file, not a dev pre-release.
2. Initialize the project by running `pyrefly init` from the project root.
3. Type check from the command line with `pyrefly check`. Treat the first run as a list of work to triage.
4. Suppress the backlog with `pyrefly suppress` for errors you've decided to fix later. Read the check results first, or you'll hide errors you meant to fix now.
5. Have Pyrefly work out types you haven't written with `pyrefly infer`. Read your version control diff afterward and commit the result separately from other changes.
6. Open the [Pyrefly docs home](https://pyrefly.org/en/docs/) and go to its "Already using another type checker?" section for the Mypy or Pyright migration guide. Keep your current checker running in CI until Pyrefly's results are clean.

```bash
pip install pyrefly
pyrefly init
pyrefly check
pyrefly suppress
pyrefly infer
```

A different checker can report different errors, so a first run on a migrated project can show new ones.

## Pyrefly vs Mypy vs Pyright: what does the Pyrefly project claim?

Any comparison the project makes against other checkers is its own first-party claim. Look up the same three criteria in the Mypy and Pyright documentation before you choose.

| Criterion | What the Pyrefly README says |
| --- | --- |
| IDE and language-server features | Code navigation, semantic highlighting, code completion |
| Speed claim | "fast type checking" |
| Named users | Google, Microsoft Pylance, Instagram |

A speed claim from the project that builds the tool can't settle your choice. The [Pyrefly README](https://github.com/pyrefly-org/pyrefly) gives the word "fast" without a method you can inspect.

Real runtimes depend on your codebase size, your hardware, how strict your configuration is, and whether caches are warm. Time all three checkers on your own repository, on the same machine, and record each tool's cold and warm runs separately.

The new checker suits teams that want one tool for the command line and the editor, and that will trial it before committing. Mypy and Pyright suit teams with a working setup and no pain they can measure.

## Should you pin a type checker that can add errors in any release?

Pin an exact Pyrefly version in CI, because the [Pyrefly README's Version Policy](https://github.com/pyrefly-org/pyrefly) says any version may introduce new type errors.

The same policy says minor releases (1.x.0) ship monthly, and patch releases appear as needed for critical fixes. The project doesn't follow strict semantic versioning.

A floating range such as `pyrefly>=1,<2` gives you no protection under that policy. A new check in any release can turn a green build red without a single change to your code.

The [GitHub releases page](https://github.com/pyrefly-org/pyrefly/releases) for `pyrefly-org/pyrefly` lists versions such as `v1.6.0-dev.5` and marks them as pre-releases. It states that dev releases are non-stable snapshots cut periodically from trunk, the main development branch. Use them to test ahead of the stable release, and keep them out of your CI gate.

To check the policy against practice, open the [PyPI release history](https://pypi.org/project/pyrefly/) and compare the release dates against "monthly minor." Then read the changelog notes on the releases page. Both tell you whether the project's behavior matches its stated policy, and nothing about the quality of any release.

Three habits follow from the policy:

1. Pin an exact version with `==` in the file your CI installs from.
2. Upgrade on a schedule you choose, for example after each monthly minor release.
3. Run the new version on a branch before merging, and review any new errors it reports.

## How can you tell whether the type checker is still maintained?

You can tell whether any type checker is still maintained by reading two sources separately: the stars (what the crowd did) and the commits (what the maintainers did).

A star records one click on one day and says nothing about whether anyone is fixing bugs today, so gitdebt never blends the two. Each reading is a directional signal.

1. Read the git history first. Open the repository's [gitdebt report](https://gitdebt.com/report) and read four health readings, all computed from commits:
 - Maintenance is the commit cadence.
 - Ownership is how few contributors write half the commits. It shows where knowledge has pooled.
 - Repair load is the fix-labelled share of changes.
 - Debt markers track TODO/FIXME movement.

2. Check the release cadence against the policy. Compare the dates on the [Pyrefly releases page](https://github.com/pyrefly-org/pyrefly/releases), and the release history on PyPI, with the monthly minor cadence the README states. A steady commit trend shows maintainers are committing. It doesn't prove quality, stability or that the roadmap fits your needs.

3. Compare traction from an equal start. Calendar-date charts favor repositories that began years earlier. The days since first star axis lines up each repository's first star, so young and old projects start at the same point, as in [comparing react and vue at the same age](https://gitdebt.com/blog/react-vs-vue-github-stars).

4. Cross-check stars against downloads. The stars-versus-downloads chart for the pyrefly PyPI package pairs stars with a second signal that doesn't come from stars. Downloads are an imperfect proxy for use, since CI runs and mirrors also download packages.

For the three checkers, open [gitdebt's compare page](https://gitdebt.com/compare) and add `pyrefly-org/pyrefly`, `python/mypy` and `microsoft/pyright`. Switch the axis to days since first star, then compare the early stretch of each line.

Next, open each repository's report and read the commit trend beside the star curve. Where the two disagree, trust the commit history for maintenance and the star curve for popularity.

The same four steps work for any type-checker dependency. To run them on another repository, [chart its star history at gitdebt.com](https://gitdebt.com/).

## Frequently asked questions

### Which Python versions does Pyrefly support?

The [PyPI page for pyrefly](https://pypi.org/project/pyrefly/) lists Requires Python >=3.8 as its current packaging metadata, and its development status classifier is 5 - Production/Stable. Packaging metadata can change between releases, so check the PyPI page for the current value before you pin a version.

### Can gitdebt tell me whether Pyrefly's stars are real?

[gitdebt](https://gitdebt.com/) can't say whether Pyrefly's stars are real. Read the repository's commits and its PyPI downloads as two separate signals.

### How do I report a bug or contribute to Pyrefly?

Start with the Getting Involved section of the README in the [`pyrefly-org/pyrefly` repository on GitHub](https://github.com/pyrefly-org/pyrefly).

## Chart pyrefly-org/pyrefly against Mypy and Pyright

Try the commands on one project, pin an exact version, then check repository health from the commit history.

For that last step, [look up `pyrefly-org/pyrefly`, `python/mypy` or `microsoft/pyright` on gitdebt](https://gitdebt.com/) and read each star history beside its health readings.

## Sources

[GitHub - pyrefly-org/pyrefly: A fast type checker and…](https://github.com/pyrefly-org/pyrefly) · [pyrefly · PyPI](https://pypi.org/project/pyrefly/) · [Introduction | Pyrefly](https://pyrefly.org/en/docs/) · [Releases · pyrefly-org/pyrefly · GitHub](https://github.com/pyrefly-org/pyrefly/releases)

Facts checked on 21 December 2026 against 4 sources.
