---
description: How do you show a dark mode image in a GitHub README? Wrap it in a picture element with a dark source and a light img fallback. Copy the snippet and test it.
faq:
  - answer: You do not need an account, token, API key, build step or GitHub Action, because a gitdebt chart is a plain public image URL. Swap OWNER/REPO for your repository and paste the picture block from gitdebt.com/badges. A repository not yet analyzed shows a placeholder until the real chart replaces it.
    question: Do I need a token, build step or GitHub Action to add a dark mode star history chart?
  - answer: The width goes on the img element inside the picture element. GitHub ignores sizing in Markdown syntax, so the width has to be written in HTML. Set it as an attribute on the img tag within the picture block that holds your dark mode star history chart.
    question: Which element takes the width, the picture or the img?
  - answer: A gitdebt chart animates in a README only if you opt in by adding animate=1 to the SVG URL. Charts are static by default, so without that parameter the chart stays still in your README. Add the parameter to the SVG URL in your picture block when you want motion.
    question: Can a gitdebt chart animate in a README?
publishDate: "2026-12-08"
tags:
  - github readme
  - dark mode
  - picture element
  - svg charts
  - star history
title: How to add a dark mode image to a GitHub README in 4 steps
---

**To show a dark mode GitHub README image, wrap it in a `<picture>` element: a `<source media="(prefers-color-scheme: dark)">` carries the dark file, and the `<img>` inside holds the light version. According to [Benibix's guide to dark mode README images](https://tools.benibix.com/blog/dark-mode-images-github-readme/), GitHub then serves each visitor the image that matches their theme. For a generated chart with a theme parameter, the two URLs differ only in `theme=light` and `theme=dark`.**

A chart with dark text and transparent pixels reads fine on a white page. Open the same README on GitHub's dark theme, and the labels vanish into the background. Any maintainer who commits a logo or chart without checking the dark theme runs into this.

One snippet fixes it: a dark mode GitHub README image that follows the viewer's theme. A short check in both themes confirms the result before anyone else sees it.

## How do you add a dark mode GitHub README image?

You add a dark mode image to a GitHub README by wrapping it in a `<picture>` element that holds a dark `<source>` and a light `<img>`. [Benibix](https://tools.benibix.com/blog/dark-mode-images-github-readme/) puts it this way: "GitHub supports the HTML `<picture>` element with a prefers-color-scheme media query."

The `#gh-dark-mode-only` and `#gh-light-mode-only` URL fragments are deprecated, according to the [accepted Stack Overflow answer](https://stackoverflow.com/questions/65413712/changing-readme-md-image-display-conditional-to-github-light-mode-dark-mode), which says the fragment method "is deprecated and will be removed".

The snippet below draws a star-history chart twice from one `chart.svg` URL, once per theme. The whole block sits inside a link to the repository report.

```html
<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark">
    <img alt="Star history chart for OWNER/REPO" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light">
  </picture>
</a>
```

1. Paste the block into your README. Replace both `OWNER/REPO` pairs and the one in the link with your slug, for example `facebook/react`. Keep `?ref=readme` on the link, outside the image URLs. When it works, a chart appears where the block sits.
2. Check the light theme by opening the README on a white page. You should see the light drawing with readable labels. If nothing shows, check the `<img>` first, since it is the fallback.
3. Switch your GitHub appearance setting to a dark theme and reload. The dark drawing replaces the light one without any README edit.
4. Click the chart. It opens the [facebook/react report](https://gitdebt.com/facebook/react) in this example, or your own repository's report.

The snippet handles only the theme switch. The numbers drawn are the same in both versions.

| Viewer theme | Element GitHub uses | Chart URL parameter |
| --- | --- | --- |
| Dark | `<source>` | `theme=dark` |
| Light | `<img>` (fallback) | `theme=light` |

[Copy the embed snippet from the README badges page](https://gitdebt.com/badges) and swap in your slug.

## How do you test a dark mode GitHub README image in both themes?

You test a README image in both themes by loading the pushed README on github.com under each appearance setting, then checking the fallback image on a plain white page.

1. Push the README change to your repository's default branch.
2. Open the repository page on github.com and scroll to the image.
3. Set your GitHub appearance setting to a dark theme and reload. Success: the dark source shows, and every label reads against the dark page.
4. Switch the appearance setting to a light theme and reload. Success: the fallback `<img>` shows, which is the light version.
5. Load the light image URL on its own in a browser tab with a white background, or paste it into a plain white page. Success: it reads without any help from GitHub's page color.

Step 3 catches a transparent image with dark text, which can disappear on a dark page. As Sycamore Garden's post on [light and dark README images](https://blog.sycamore.garden/github-light-dark-mode-images/) puts it, "Images that look great in one mode might be completely illegible in another."

## Where does a dark mode GitHub README image switch, and where does it not?

GitHub's `<picture>` switch works where GitHub renders Markdown, and other sites apply their own HTML rules. Package registries and docs sites that display your README run their own renderers, so open those pages and confirm the fallback `<img>` reads on a white background.

Images hosted elsewhere still load on GitHub. [GitHub Docs on anonymized URLs](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-anonymized-urls) says "Camo generates an anonymous URL proxy for each image", so a generated chart reaches the reader through GitHub's proxy, and the README keeps pointing at the original URL.

A plain image URL is cacheable and needs no JavaScript to render. Two URLs in a `<picture>`, one with `theme=light` and one with `theme=dark`, leave the theme decision to GitHub.

If you paste a gitdebt `chart.svg` snippet for a repository nobody has analyzed yet, the [README badges page](https://gitdebt.com/badges) says it "renders a placeholder and queues the work". You see the placeholder on first load. Later the real chart appears at the same URL.

## Frequently asked questions

### Do I need a token, build step or GitHub Action to add a dark mode star history chart?

Swap OWNER/REPO for your repository and paste the `<picture>` block from [gitdebt.com/badges](https://gitdebt.com/badges).

### Which element takes the width, the picture or the img?

Set width on the `<img>` inside the `<picture>`. According to [Markdown Tools' GitHub image guide](https://www.markdowntools.io/github-markdown-image), GitHub ignores sizing in Markdown syntax, so write it in HTML.

### Can a gitdebt chart animate in a README?

Only if you opt in: add `animate=1` to the SVG URL. Charts are static by default, according to the [gitdebt badges page](https://gitdebt.com/badges).

## Put a themed star history chart in your README

Look up your repository on [gitdebt](https://gitdebt.com/), then open the [badges page](https://gitdebt.com/badges) and copy the star-history snippet. It carries the light and dark drawings in one `<picture>`, with the `?ref=readme` link kept around the image.

Swap `OWNER/REPO` for your own slug and commit the change. Then switch GitHub's appearance setting between dark and light, and confirm the fallback image reads on a white page.

To see your curve beside similar projects, open the [star history comparison](https://gitdebt.com/compare).

## Sources

[Dark mode images in a GitHub README · BENIBIX](https://tools.benibix.com/blog/dark-mode-images-github-readme/) · [Changing README.md image display conditional to GitHub…](https://stackoverflow.com/questions/65413712/changing-readme-md-image-display-conditional-to-github-light-mode-dark-mode) · [Add light and dark mode images to your GitHub readme](https://blog.sycamore.garden/github-light-dark-mode-images/) · [About anonymized URLs - GitHub Docs](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-anonymized-urls) · [GitHub Markdown Image Generator - README Images](https://www.markdowntools.io/github-markdown-image) · [README badges, star-history charts and embeds · gitdebt](https://gitdebt.com/badges)
