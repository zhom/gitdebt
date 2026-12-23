---
description: What is the GitHub social preview image size? Use 1280 × 640 pixels, under 1 MB, as PNG, JPG or GIF. Learn how to upload it and refresh a stale preview card.
faq:
  - answer: A 2560 × 1280 export is not the size GitHub recommends for the social preview. GitHub Docs recommend 1280 × 640 pixels, with a 640 × 320 minimum, and the file must stay under 1 MB. Export at 1280 × 640 instead, and check the file size before uploading.
    question: Can I upload a 2560 × 1280 image for a sharper card?
  - answer: Either format works, because GitHub accepts PNG, JPG and GIF files, and PNG transparency is supported. A transparent PNG shows whatever color sits behind it, so dark text can vanish on a dark background. A solid background is safe in both formats.
    question: Should I use PNG or JPG?
  - answer: An uploaded file cannot show a live star count, because GitHub serves exactly what you upload. A plain image URL, such as a gitdebt embed, can re-render at the same URL, though platform caches may still hold an older render.
    question: Can the card show a live star count?
publishDate: "2026-12-23"
tags:
  - github
  - social preview
  - open graph
  - og image
  - repository settings
  - link previews
title: What GitHub social preview image size should you upload?
---

According to [Gradiently's guide](https://gradiently.design/guide/github-social-preview), you upload it in the repository's Settings, on the General page, under Social preview. If an old preview still shows on X, LinkedIn or Slack, that platform has cached it, so refresh the fetch instead of uploading again.**

You paste a repository link into a chat, a post or a dependency review, and the card comes back generic, cropped or showing an image you replaced weeks ago. For maintainers, and for anyone judging a dependency from its link, the card should represent the project truthfully.

With the GitHub social preview image size settled, you can upload a correct file, tell three look-alike images apart, and refresh a stale preview on each platform.

> **Key Takeaways**
> - [Slategit notes](https://slategit.com/blog/github-social-preview-images-that-stand-out) that a repository with no upload still gets a generated card with its owner and repo name.
> - [BetterHeader says](https://betterheader.app/headers/github-social-preview) PNG transparency is supported, but dark text can vanish on a dark background. Use a solid one.
> - Each platform caches previews separately, so a replaced image can linger until it refetches.
> - Leave star counts and version numbers off: an uploaded preview is a static file.

## What is the GitHub social preview image size, and where do you upload it?

GitHub recommends a social preview image of 1280 × 640 pixels, with a 640 × 320 pixel minimum and a file under 1 MB, as [the githubstart guide](https://githubstart.com/guides/github-social-preview-image/) reports. You upload it from the [Social preview area of Settings](https://gradiently.design/guide/github-social-preview), on the repository's Settings page.

[ProfileRun's summary of GitHub Docs](https://profilerun.com/github/social-preview-size/) gives the spec in five lines:

- Recommended size: 1280 × 640 pixels, a 2:1 shape.
- Minimum size: 640 × 320 pixels.
- Formats: PNG, JPG or GIF.
- File size: under 1 MB.
- Transparency: supported in PNG files, per [BetterHeader's spec page](https://betterheader.app/headers/github-social-preview).

### Where to upload it

Open the repository's Settings, stay on the General page, and find Social preview. Choose Edit, then upload the file.

The image is set per repository, so each repository you maintain needs its own upload. An organization with ten repositories needs ten uploads.

### What you see before you upload

A repository nobody has customized still produces a card when its link is shared. [Slategit describes it](https://slategit.com/blog/github-social-preview-images-that-stand-out) as a flat gray rectangle with your username and repository name in small type.

Paste your repository link into a chat before you change anything. That card is your baseline to compare the new image against.

## How does the GitHub social preview image size compare with og:image and README images?

Three different images get called a "social preview": the file you upload in repository Settings, the og:image on a project's own website, and a picture embedded in a README. They live in different places, use different sizes and reach readers by different routes.

The repository social preview is the file you upload under Settings, General, Social preview. [ProfileRun explains](https://gradiently.design/guide/github-social-preview) that GitHub then publishes it as the repository page's Open Graph image, so chat apps and social platforms pick it up from the repository URL.

A project website's og:image is a meta tag in the `<head>` of your own page. [The Open Graph protocol](https://ogp.me/) at ogp.me defines it as "An image URL which should represent your object within the graph." You host the file, so you choose the size.

A README image is a Markdown or HTML image shown on the repository page. It plays no part in link previews, and you set its width.

The uploaded file is static, so a star count or commit tally drawn on it will drift. A README embed is a plain image URL, so it re-renders at the same URL. Link-preview platforms still cache whatever og:image they fetched, and [a stale card means the platform cached it](https://gradiently.design/guide/github-social-preview).

[gitdebt is free and MIT-licensed](https://github.com/zhom/gitdebt). [Its social preview](https://gitdebt.com/badges) is `og.png` at 1200x630, a different size from GitHub's 1280 × 640 upload, so use it in og:image tags and READMEs rather than in the Settings upload. For vitejs/vite:

```html
<meta property="og:image" content="https://api.gitdebt.com/api/repos/vitejs/vite/og.png?theme=dark">
```

Swap in `theme=light` for a light version. Our [star chart maker guide](https://gitdebt.com/blog/github-star-chart-maker) covers README use, and the [guide to the README picture element](https://gitdebt.com/blog/github-readme-picture-element) covers light and dark variants. To see a repository's numbers first, [chart any repository's star history](https://gitdebt.com/).

## How do crops and PNG transparency change what people see?

A 2:1 social preview card gets trimmed whenever the frame showing it has a different shape, and a transparent PNG takes on whatever color sits behind it.

GitHub's recommended 1280 × 640 is, as [ProfileRun](https://betterheader.app/headers/github-social-preview) puts it, a 2:1 shape. [BetterHeader adds](https://betterheader.app/headers/github-social-preview) that "GitHub serves exactly what you upload, so X, LinkedIn, Slack, Discord and iMessage each draw it their own way."

You can run the trim arithmetic yourself. If a frame measures 1200 × 630 pixels (a 40:21 ratio) and scales the card to fill its height, the card's 640 px of height spans about 1219 px of frame width. Roughly 61 px of the 1280 is then cut, near 30 px per side.

[GitHubStart](https://githubstart.com/guides/github-social-preview-image/) advises: "Keep important text away from the edges in case a sharing surface crops the image." Put the project name in the middle of the canvas.

Transparent pixels in a PNG show the destination's background: white on a light page, near-black on a dark theme or chat surface. Dark text on a transparent PNG can disappear on the dark one. When you don't know where the link will land, fill the canvas with a solid color.

A README can swap images by theme, as our guide to a [dark mode image in a GitHub README](https://gitdebt.com/blog/dark-mode-github-readme-image) shows. The uploaded social preview is one file, so it can't.

## Why does a GitHub social preview show the old image, and how do you refresh it?

A GitHub social preview shows the old image when the site where you shared the link has stored its own copy of the card and keeps serving that copy. Re-uploading changes the file on GitHub. It doesn't change what another platform remembers.

[Gradiently's guide](https://gradiently.design/guide/github-social-preview) gives the fix: "If an old preview still appears after you upload a new one, the sharing platform has cached it, and a fresh fetch or a new URL fixes it." Each platform keeps its own cache, so each one needs its own refresh.

One refresh route per platform:

- LinkedIn: ask LinkedIn for a fresh fetch of the repository link, or share a different URL for the same page.
- Facebook: a fresh fetch of the link, or a different URL.
- X: share a different URL.
- Slack and Discord: share a different URL.

For Slack, add a query string such as `?v=2` to the link you paste. Slack then sees a URL it hasn't stored, which is the "new URL" Gradiently's guide describes.

## What should you check about the GitHub social preview image size before you upload?

Check these five items about the GitHub social preview image size and file before you upload.

1. Pixel size: export at 1280 × 640. [The githubstart guide](https://githubstart.com/guides/github-social-preview-image/) says GitHub recommends at least 640 × 320 pixels, with 1280 × 640 for the best display.
2. File size: stay under 1 MB.
3. Format: use PNG, JPG or GIF, the three types GitHub's guidance accepts.
4. Contrast: [GitHub supports PNG transparency](https://betterheader.app/headers/github-social-preview), so open the file on a light and a dark background and confirm the text stays readable.
5. Test share: after uploading, paste the repository link into the platform where you'll post it and look at the card.

Put nothing countable on the card: no star counts, forks, contributor counts or version numbers. GitHub serves exactly what you upload, so every figure on the image goes stale as the project changes. Name the project and say what it does.

Dependency evaluators should read a card as the owner's own presentation. Judge whether a project is alive from its commit history. You can [analyze any repository's health](https://gitdebt.com/report) to read that history.

## Frequently asked questions

### Can I upload a 2560 × 1280 image for a sharper card?

A 2560 × 1280 export is not the size GitHub recommends. [ProfileRun reports](https://profilerun.com/github/social-preview-size/) that GitHub Docs recommend 1280 × 640 pixels, with a 640 × 320 minimum, and the file must stay under 1 MB. Export at 1280 × 640 instead, and check the file size before uploading.

### Should I use PNG or JPG?

Either works, because [GitHub accepts PNG, JPG and GIF files](https://betterheader.app/headers/github-social-preview), and PNG transparency is supported. A transparent PNG shows whatever color sits behind it, so a solid background is safe in both formats.

### Can the card show a live star count?

Not from an uploaded file, because GitHub serves exactly what you upload. A plain image URL, such as a [gitdebt star chart embed](https://gitdebt.com/blog/github-star-chart-maker), can re-render at the same URL, though platform caches may still hold an older render.

## Check the card, then put a live star history in the README

Before you upload, run the checklist: pixel size, file size, format, and contrast on light and dark backgrounds. Then paste the link where people will read it and look at the card.

If a platform still shows the old card, request a fresh fetch or share the link with a query string such as `?v=2`.

Put anything countable, such as stars, in a README image URL, which re-renders at the same address. gitdebt isn't affiliated with GitHub.

## Sources

[GitHub social preview image: size, safe area and design](https://gradiently.design/guide/github-social-preview) · [GitHub Social Preview Images: Size, Setup, and Examples](https://slategit.com/blog/github-social-preview-images-that-stand-out) · [GitHub Social Preview Image Size: 1280×640px, 1MB Limit](https://betterheader.app/headers/github-social-preview) · [GitHub social preview image: size, setup and checklist](https://githubstart.com/guides/github-social-preview-image/) · [GitHub Social Preview Image Size: 1280 × 640 px | ProfileRun](https://profilerun.com/github/social-preview-size/) · [The Open Graph protocol](https://ogp.me/) · [zhom/gitdebt](https://github.com/zhom/gitdebt) · [gitdebt README badges and embeds](https://gitdebt.com/badges). Every other source is linked where the article cites it.

Facts checked on 20 December 2026 against 10 sources.
