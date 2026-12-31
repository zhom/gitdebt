---
description: What are README best practices? Lead with what the project does, install steps, a license and a maintenance sign. Learn which other sections to keep or cut.
faq:
  - answer: "State what the project does, how to install it, how to use it, what license applies, and whether it's maintained. Keep required sections short, put install above decoration, never include credentials, and check the README against the repository regularly."
    question: What are the best practices for writing a README?
  - answer: Place it in the repository root, the docs directory, or the hidden .github directory. GitHub shows a README from any of those three locations on the repository page.
    question: Where does the README file go in a GitHub repository?
  - answer: Not for a short file. GitHub already generates an outline from your section headings, so write a table of contents by hand only when the README gets long.
    question: Do I need a table of contents in my README?
  - answer: No. Star and fork badges measure popularity. Recent commits show whether anyone is still working on the project, so compare any status claim in the README with the commit history.
    question: Do star and fork badges show a project is maintained?
  - answer: No, never. Anyone who can read the README can read the secret, and it stays in git history after you delete it. Use placeholders, rotate any exposed key, and add a SECURITY.md file that says where to report vulnerabilities.
    question: Is it safe to put API keys or passwords in a README?
publishDate: "2026-10-23"
tags:
  - readme
  - github
  - documentation
  - open source
  - markdown
  - repository maintenance
title: "README best practices: what to include and what to cut"
updatedDate: "2026-12-31"
---

The first screen of a README should show what the project does, how to install it, its license, and a sign that someone maintains it. Further sections depend on project size and reader intent. Never put credentials in a README. If it says the project is active, recent commits should agree.

> **Key Takeaways**
> - Contribution rules and vulnerability reporting belong in separate files. The README links to them in one line.
> - Stars measure popularity and commits measure maintenance, so a badge for one doesn't stand in for the other.
> - A roadmap section shows only intent.
> - Rerun your install steps in a clean directory on a fixed trigger, such as every release.

## Which README sections are required, and which are optional?

A README needs four sections: a title with a one-line description, install steps, usage, and a license. Every other section is optional until a specific reader needs it.

![Image generated](https://api.birchseek.com/m/Fp8IME48gwb88u-t_BAl8ndIqm_GdDwe.webp)

| Section | Weekend script | Library others install | Team or organization project | Reader who needs it |
| --- | --- | --- | --- | --- |
| Title, install, usage, license | Required | Required | Required | Evaluate, install |
| Table of contents | Skip | Add when it scrolls | Add | Evaluate |
| Features, tech stack, architecture | Skip | Features only | Add | Evaluate, contribute |
| Tests, roadmap, credits | Skip | Tests if you take pull requests | Add | Contribute |
| Contributing and security | Skip | Link to files | Link to files | Contribute |
| Badges | Skip | Build status | Build status | Evaluate |

For each section, name the reader who would miss it if it were gone. If you can't name one, cut it.

In "Categorizing the Content of GitHub README Files," [Prana et al.](https://arxiv.org/abs/1802.06997) start from the point that README files shape a developer's first impression of a repository and document the project. They then sort README content into categories. The categories describe what READMEs contain and don't rule on what each one must contain.

GitHub treats files such as CONTRIBUTING, CODE_OF_CONDUCT and SECURITY as [community health files](https://docs.github.com/en/communities/setting-up-your-project-for-healthy-contributions/creating-a-default-community-health-file), so contribution rules and vulnerability reporting can live there.

For a 40-line backup script, write the core four, which takes a few minutes, and stop. If you later publish it as a library, add a features list, then add a link to `CONTRIBUTING.md` once a stranger asks how to send a patch.

## What do README best practices look like in Markdown?

Write four short blocks near the top. Each sample below uses placeholders, so swap in your own names.

1. Name the thing in the title, then say what it does and for whom in one line. Keep the logo and badge row below these two lines.

```html
# PACKAGE_NAME

PACKAGE_NAME does WHAT for WHO, in one sentence.
```

2. Make install copy-pasteable and state prerequisites on the line above the command. If you fetch a raw file, check the repository's default branch first (the branch dropdown on the main page shows it). It isn't always `main` or `master`.

```bash
# Requires RUNTIME_NAME VERSION_NUMBER
PACKAGE_MANAGER install PACKAGE_NAME

# Fetching a raw file? Use the default branch, not an assumed name:
curl -fsSL https://raw.githubusercontent.com/OWNER/REPO/DEFAULT_BRANCH/FILE_PATH -o FILE_PATH
```

3. Show the smallest working example: one command or call, plus what the reader should see. Link to longer docs for the full tutorial.

```bash
PACKAGE_NAME INPUT_FILE
# Expected output: DESCRIBE_THE_RESULT
```

4. Name the license and link the `LICENSE` file in the repository. [GitHub's licensing docs](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository) explain why the file matters: "For your repository to truly be open source, you'll need to license it so that others are free to use, change, and distribute the software."

```html
## License

PACKAGE_NAME is released under the [LICENSE_NAME](LICENSE).
```

Choose the license by what you want others to be allowed to do.

Test the README by following your own install and usage blocks in a clean directory. If either step needs knowledge the README doesn't give, add it to that block.

## How does GitHub render a README file?

GitHub renders the README as Markdown on the repository page.

[GitHub Docs on READMEs](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-readmes) says GitHub recognizes a README in the `.github` directory, the repository root or `docs`, and will "automatically surface your README to repository visitors." If a repository holds more than one, the docs say the file shown is chosen "from locations in the following order": `.github`, then the root, then `docs`. A `docs/README.md` never appears if the root already has one.

Links and image paths resolve against the repository. Write `docs/CONTRIBUTING.md` instead of a full URL, and GitHub transforms the path "based on whatever branch you're currently on," so it works on any branch.

The docs also say GitHub will "automatically generate a table of contents based on section headings" for rendered Markdown files, README files included. A short README can skip a hand-written one.

[GitHub's basic formatting guide](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax) supports the `<picture>` element, so you can show a different image per theme with a `prefers-color-scheme` media query. This example has a light image as the fallback:

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/logo-dark.svg">
  <img alt="Project logo" src="docs/logo-light.svg">
</picture>
```

A single dark-on-transparent image can disappear into the page on GitHub's dark theme. Open your README in both themes before you publish.

## What can README badges and screenshots tell a reader, and what can't they?

Each badge or screenshot reports one narrow fact.

1. Build status badge: shows the last pipeline result. It doesn't measure code quality, and it can point to a workflow that no longer runs.
2. Version or package badge: shows that a release was published. It doesn't show that anyone still maintains the project.
3. Star and fork badges: show popularity. They aren't credibility signals.
4. Screenshot: shows what the output looked like when you captured it. It goes stale the day the interface changes.
5. [Star-history chart](https://gitdebt.com/blog/read-star-history-chart) (optional): shows how stars accumulated over time. Place it next to evidence from commits. gitdebt does not flag stars as real, fake or suspicious.

The chart is a plain image URL, so it renders without JavaScript. The `<picture>` element swaps in the `theme=light` and `theme=dark` variants. The surrounding link keeps `?ref=readme`.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark">
    <img alt="Star history chart for OWNER/REPO" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light">
  </picture>
</a>
```

The [gitdebt README embeds](https://gitdebt.com/badges) are plain public image URLs that need no account and no token. Copy the snippet from that page and swap `OWNER/REPO` for your repository.

Decoration hurts when it pushes the install command and the license below the first screen. A badge wall, a heavy GIF or a run of emoji headings can do it.

## How do you handle security and credentials in a README?

Keep every secret out of the README and point readers to a security policy. That rules out real passwords, tokens and keys, and also "demo" logins that might be real. If a demo needs an account, explain how a reader creates their own.

[GitHub Docs on secret scanning](https://docs.github.com/en/code-security/secret-scanning/introduction/about-secret-scanning) says a secret committed to a repository can be used by anyone who can read the repository. On a public repository, that means everyone.

Show placeholders, and commit only the example file:

```text
# .env.example (committed)
API_KEY=your-api-key-here
DATABASE_URL=postgres://user:password@localhost:5432/dbname
```

Tell readers to copy it to `.env`, fill in their own values, and keep `.env` in `.gitignore` so the real file never enters version control.

If a secret has already been committed, [GitHub's guidance on removing sensitive data](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/removing-sensitive-data-from-a-repository) says to treat any committed secret as compromised and change it.

Rotate it before you clean up, because deleting the line in a later commit doesn't erase it from history.

For the security section, link to a policy. [GitHub Docs on security policies](https://docs.github.com/en/code-security/getting-started/adding-a-security-policy-to-your-repository) says a `SECURITY.md` file gives people instructions for reporting vulnerabilities in your project.

Write yours so it asks for a private report. Then link it from the README in one line:

```html
## Security
Report vulnerabilities as described in [SECURITY.md](SECURITY.md). Please don't open a public issue.
```

## What does a README need when someone is deciding to depend on your project?

That reader needs the first screen to show what the project does, how to install it, the license, and a sign that someone maintains it. They're deciding whether you're a risk in their lockfile.

If your README implies an active project, the commit history should agree. gitdebt keeps two sources apart: stars show what the crowd did, and commits show what the maintainers did.

| Topic | README can state | Only the repository shows |
| --- | --- | --- |
| Install steps | The commands | Whether they work today |
| "Actively maintained" | The phrase | Recent commits |
| Supported versions | A list | Release history |

### Annotated example: angular/angular

Open the README for `angular/angular` and check four criteria in order:

1. The first screen says what the project does.
2. There is an install command, or a link to one.
3. The license is named.
4. Any status wording, such as a maintenance claim, is present.

Then open the [gitdebt report for angular/angular](https://gitdebt.com/angular/angular) and compare any status wording from step 4 with the maintenance reading. gitdebt takes that reading from the direction of the commit trend, as described on the [gitdebt methodology page](https://gitdebt.com/about).

If the wording and the trend disagree, trust the history and look closer.

Health readings are directional. A flat commit trend can describe a finished, stable library as easily as an abandoned one. Read the numbers on the day you decide, because they change.

## How do you keep a README accurate after launch?

Run a short checklist on a fixed trigger, such as every release or the first day of each quarter, and fix whatever fails.

1. Install steps. Clone into an empty directory, check out the repository's actual default branch (don't assume `main`), and run the commands as written. This catches renamed commands, missing dependencies and version pins that no longer exist.
2. Links. Click every link, including relative paths to files and images, to find 404s and docs that moved.
3. Badges. Open the target of each badge. It may point to a deleted workflow, an unpublished package or a service that's gone.
4. Screenshots. Put each image beside the current interface and look for removed buttons, renamed menus and old branding.
5. Status wording. Compare a line like "actively maintained" with the recent commit history.
6. Roadmap. Check each item against what shipped. Finished work may still be listed as planned, and abandoned work as upcoming.
7. License section. Check that it names the same license as the `LICENSE` file.

For check 5, open the project's report and read [the commit trend](https://gitdebt.com/about) for its recent direction. The [apache/airflow report](https://gitdebt.com/apache/airflow) shows what that looks like. Reword the status line if the two disagree.

Put the trigger in your release checklist or a calendar reminder. A seven-item pass takes minutes.

## Frequently asked questions

### What are the best practices for writing a README?

State what the project does, how to install it, how to use it, what license applies, and whether it's maintained. Keep required sections short, put install above decoration, never include credentials, and check the README against the repository regularly.

### Where does the README file go in a GitHub repository?

Put it in the repository root, the `docs` directory, or the hidden `.github` directory. [GitHub surfaces a README](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-readmes) from any of those three locations on the repository page.

### Do I need a table of contents in my README?

Not for a short file. GitHub generates an outline from your section headings, so write one by hand only when the README gets long.

### Do star and fork badges show a project is maintained?

No. They measure popularity. Recent commits show whether anyone is still working on the project, so compare any status claim in the README with the commit history.

### Is it safe to put API keys or passwords in a README?

Never. Anyone who can read the README can read the secret, and it stays in git history after you delete it. Use placeholders, rotate any exposed key, and add a [`SECURITY.md` file](https://docs.github.com/en/code-security/getting-started/adding-a-security-policy-to-your-repository) that says where to report vulnerabilities.

## What to do with your README this week

- Today: Trim the README to the core sections: title with description, install, usage and license. Then run the install command against the default branch and fix what breaks.
- This week: Add a `LICENSE` file and link a `SECURITY.md`. If you want one, add a single star-history embed.
- Each release: Run the seven-item maintenance checklist.

Open the [report page](https://gitdebt.com/report) on [gitdebt](https://gitdebt.com/), enter your `owner/repo`, and read the maintenance reading beside what your README says. [Every public repository report works without an account](https://gitdebt.com/about). A repository nobody has analyzed yet is queued, and the real result appears at the same page.

## Sources

[Categorizing the Content of GitHub README Files](https://arxiv.org/abs/1802.06997) · [Creating a default community health file - GitHub Docs](https://docs.github.com/en/communities/setting-up-your-project-for-healthy-contributions/creating-a-default-community-health-file) · [Licensing a repository - GitHub Docs](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/licensing-a-repository) · [About READMEs - GitHub Docs](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-readmes) · [Adding a security policy to your repository - GitHub Docs](https://docs.github.com/en/code-security/getting-started/adding-a-security-policy-to-your-repository) · [Analyze a GitHub repository](https://gitdebt.com/about)
