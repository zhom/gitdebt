---
title: "Show your project's growth and activity in the README"
metaTitle: "Star history and activity charts for a README"
description: "Put star history, contributors, a commit skyline and badges into a GitHub README as image links. No token, no workflow file, light and dark."
updatedDate: "2026-12-30"
order: 2
faq:
  - question: "Do the images update on their own?"
    answer: "Yes. The address stays the same and the image refreshes within a few hours. You make no commit."
  - question: "Do I need a GitHub Action or a token?"
    answer: "No. Each image is an address with your repository's name in it."
  - question: "How do I support dark mode?"
    answer: "Use a picture element with a dark source and a light image. The code that gitdebt gives you has both."
  - question: "Do the images work outside GitHub?"
    answer: "Yes, wherever a page can show an SVG, PNG, WebP or GIF image from a link. Use PNG or WebP where SVG does not show."
related:
  - label: "README badge generator"
    href: "/badges"
  - label: "README templates"
    href: "/templates"
  - label: "Repair README images with a GitHub Action"
    href: "/integrations/readme-images"
---

A visitor decides in seconds if your project is alive. Three images answer most of that question: the stars over time, the people who work on it, and the commits of the last year.

## Choose the images

| You want to show | Image | Where it fits |
| --- | --- | --- |
| That people keep finding the project | Star history | Near the end, before the license |
| Who builds it | Contributors | In the section about contributing |
| That work goes on now | Commit skyline or commits per month | Below the feature list |
| Stars and forks in one line | Badge | Under the title |
| Use of the package | Stars against downloads | Beside the install command |

One or two charts are enough. A README with ten images hides the install command.

## Add them

Open the [README badge generator](/badges), enter your repository and copy the code. It has the light and dark versions and the alternative text. For example:

```markdown
[![Star history](https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light)](https://gitdebt.com/OWNER/REPO?ref=readme)
```

Link each image to the report, so that a reader can look up the numbers behind it.

## Let an agent do it

Give your coding agent this line. The address has every image, its parameters and the rules for a README.

```text
Read https://api.gitdebt.com/api/md/badges and add a star history chart and a contributor image to README.md.
```

## If an image breaks

Free image services stop, and their images stay in README files as broken pictures. The [README fixer](/fix) finds them and gives you the changed file.
