---
description: Need dark and light images in a GitHub README? Use one picture element with a dark source, a light source and a fallback img. Get the snippet and test it.
faq:
  - answer: "The minimal markup is a picture element containing a source for prefers-color-scheme: dark, a source for prefers-color-scheme: light, and a fallback img element with alt text. GitHub's guide describes this approach as switching images \"based on the user’s color scheme\". The older #gh-dark-mode-only fragments are deprecated."
    question: "What's the minimal picture markup for dark and light README images?"
  - answer: You do not need a GitHub Action for gitdebt, because its dark and light chart variants are plain image URLs. One URL carries theme=dark and the other carries theme=light. Since both are ordinary image URLs, no build step or Action is involved in producing either variant.
    question: Do I need a GitHub Action to build the dark and light chart variants?
  - answer: "The older #gh-dark-mode-only fragments are deprecated, so the picture element is the approach to use. GitHub's guide describes the picture element as switching images \"based on the user’s color scheme\". It uses a prefers-color-scheme: dark source, a prefers-color-scheme: light source, and a fallback img with alt text."
    question: "Are the #gh-dark-mode-only fragments still the right way to do dark mode images in a README?"
publishDate: "2026-12-05"
tags:
  - github readme
  - picture element
  - dark mode
  - light mode
  - star history chart
title: How to add a GitHub README picture element for dark and light
---

**A github readme picture element for dark and light mode has three parts, as [GitHub's guide to dark and light images](https://github.blog/developer-skills/github/how-to-make-your-images-in-markdown-on-github-adjust-for-dark-mode-and-light-mode/) shows: a dark `<source>` set to `prefers-color-scheme: dark`, a light `<source>` set to `prefers-color-scheme: light`, and a fallback `<img>` with alt text. The older `#gh-dark-mode-only` and `#gh-light-mode-only` URL fragments are deprecated and will be removed, according to [the accepted Stack Overflow answer](https://stackoverflow.com/questions/65413712/changing-readme-md-image-display-conditional-to-github-light-mode-dark-mode), so write new READMEs with `<picture>` instead.**

A README chart often reads well in one GitHub theme and badly in the other. Dark axis labels disappear on a dark page, or a white box sits on it.

With one GitHub README picture element (dark/light variants in a single block), you can add a linked star-history chart for your repository that reads in both themes, then check it in each.

> **Key Takeaways**
> - Both variants are separate files, so a broken dark or light URL breaks that theme.
> - The `#gh-dark-mode-only` fragment is [GitHub-specific](https://dev.to/srbhr/how-to-display-different-images-for-github-light-mode-and-dark-mode-edg), so other renderers get no theme switching from it.
> - Point the fallback `<img>` at the variant most viewers should see.
> - Keep the alt text and the `?ref=readme` link around gitdebt embeds in the snippet.

## How do you show dark and light images in a GitHub README with the picture element?

You show dark and light README images by pasting one `<picture>` block with a dark `<source>`, a light `<source>` and a fallback `<img>`, then checking it in both themes.

![Illustration for How do you show dark and light images in a GitHub README with the picture element?](https://api.birchseek.com/m/ByXFoh3fomSQVT5sLFNO7lUIgPlAIYk8.webp)

1. **Use `<picture>` for new READMEs.** [GitHub's guide to dark and light README images](https://github.blog/developer-skills/github/how-to-make-your-images-in-markdown-on-github-adjust-for-dark-mode-and-light-mode/) says the `<picture>` element lets you "dynamically switch images based on the user’s color scheme".

2. **Paste the full block with remote URLs.** Set one dark URL and one light URL, then wrap everything in a link. Both images are separate files, so both URLs must load. This example uses `theme=dark` and `theme=light` chart URLs for `vitejs/vite`:

```html
<a href="https://gitdebt.com/vitejs/vite?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/vitejs/vite/chart.svg?theme=dark">
    <source media="(prefers-color-scheme: light)" srcset="https://api.gitdebt.com/api/repos/vitejs/vite/chart.svg?theme=light">
    <img alt="Star history chart for vitejs/vite" src="https://api.gitdebt.com/api/repos/vitejs/vite/chart.svg?theme=light">
  </picture>
</a>
```

 Keep the `alt` text, and keep the `?ref=readme` link around the image for gitdebt embeds.

3. **Know how the browser chooses.** [MDN's picture element reference](https://developer.mozilla.org/en-US/docs/Web/HTML/Element/picture) says that "The browser will consider each child `<source>` element and choose the best match among them." The dark `<source>` matches a dark color scheme, and the light one matches a light scheme. If neither matches, the browser uses the `<img>`, so it is required and should point at your default variant.

4. **Check both themes.** Open the README while signed out or in a private window, then switch your GitHub appearance setting between light and dark. The dark chart should appear on the dark page and the light chart on the light page, with no white box.

## How do you add a README star-history chart that works in dark and light themes?

A star-history chart works in both GitHub themes when one `<picture>` block points at a dark image URL and a light image URL, and the README links to the report.

1. **Pick the two URLs.** Open the [gitdebt badges page](https://gitdebt.com/badges), choose the star-history chart, and note the `theme=dark` and `theme=light` variants. For `facebook/react` they are `https://api.gitdebt.com/api/repos/facebook/react/chart.svg?theme=dark` and the same address ending `theme=light`.

2. **Paste the block.** Make the fallback `<img>` one of the two URLs.

3. **Wrap it in a link.** Copy the link target ending `?ref=readme` from the badges snippet instead of typing it.

4. **Preview it.** Labels should stay readable in light, and no white box should appear in dark.

```html
<a href="https://gitdebt.com/facebook/react?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/facebook/react/chart.svg?theme=dark">
    <source media="(prefers-color-scheme: light)" srcset="https://api.gitdebt.com/api/repos/facebook/react/chart.svg?theme=light">
    <img alt="Star history chart for facebook/react" src="https://api.gitdebt.com/api/repos/facebook/react/chart.svg?theme=light">
  </picture>
</a>
```

The [gitdebt features list](https://gitdebt.com/badges) says every asset is "a plain public image URL", so there is no account, token or build step to set up.

The chart shows star history only and says nothing about commit health.

## Where does a GitHub README picture element dark/light setup work outside GitHub?

A README picture element works fully only where the renderer implements `<picture>`; everywhere else, readers see the fallback image.

[MDN's picture element reference](https://developer.mozilla.org/en-US/docs/Web/HTML/Element/picture) says that when no `<source>` matches, or the browser doesn't support the element, "the URL of the `<img>` element's src attribute is selected." Set the fallback `src` to the variant that suits most viewers, and keep the alt text on that `<img>`.

The older fragment method is tied to GitHub. One [dev.to guide](https://dev.to/srbhr/how-to-display-different-images-for-github-light-mode-and-dark-mode-edg) titles it "The GitHub-Specific URL Fragment". Outside GitHub, the fragment is just the tail of an ordinary image URL.

Each variant URL must stay reachable, because the browser requests whichever one matches the viewer's color scheme. For a gitdebt chart, copy the `theme=light` and `theme=dark` URLs together from the [badges page](https://gitdebt.com/badges) into one block.

Before you publish, open the fallback URL on its own. That is the image every non-matching renderer will show.

## Frequently asked questions

### What's the minimal picture markup for dark and light README images?

A picture element with a prefers-color-scheme: dark source, a prefers-color-scheme: light source, and a fallback img with alt text. [GitHub's guide](https://github.blog/developer-skills/github/how-to-make-your-images-in-markdown-on-github-adjust-for-dark-mode-and-light-mode/) describes it as switching images "based on the user’s color scheme". The older #gh-dark-mode-only fragments are deprecated, per [a Stack Overflow answer](https://stackoverflow.com/questions/65413712/changing-readme-md-image-display-conditional-to-github-light-mode-dark-mode).

## Paste the gitdebt star-history snippet into your README

Open [gitdebt.com/badges](https://gitdebt.com/badges), copy the star-history snippet, and swap `OWNER/REPO` for your repository. Keep the `?ref=readme` link wrapped around the `<picture>` block, then view your README in both GitHub themes.

Once the chart is in place, open your repository's report on [gitdebt](https://gitdebt.com/) to read its commit history next to the stars. Stars show popularity; the commit history shows whether a repository is alive.

## Sources

[How to make your images in Markdown on GitHub adjust for…](https://github.blog/developer-skills/github/how-to-make-your-images-in-markdown-on-github-adjust-for-dark-mode-and-light-mode/) · [Changing README.md image display conditional to GitHub…](https://stackoverflow.com/questions/65413712/changing-readme-md-image-display-conditional-to-github-light-mode-dark-mode) · [How to display different images for GitHub light mode and…](https://dev.to/srbhr/how-to-display-different-images-for-github-light-mode-and-dark-mode-edg) · [`<picture>`: The Picture element - HTML | MDN](https://developer.mozilla.org/en-US/docs/Web/HTML/Element/picture) · [README badges, star-history charts and embeds · gitdebt](https://gitdebt.com/badges) · [gitdebt](https://gitdebt.com/)
