# Store listing

Text and answers for the Chrome Web Store, addons.mozilla.org (AMO) and
Microsoft Edge Add-ons. Each answer matches the code in this folder. Change
both together.

## Listings

| Store | Item | Account |
| --- | --- | --- |
| Chrome Web Store | `amklcgeemgpjacfhdhcekhnekmlhjibl` | publisher donutbrowser@gmail.com |
| AMO | `gitdebt-github-star-history` (`gitdebt@gitdebt.com`) | contact@gitdebt.com |
| Edge Add-ons | not yet listed | Partner Center publisher "gitdebt" |

## Package

| Store | Upload | Media |
| --- | --- | --- |
| Chrome Web Store | `dist/gitdebt-chrome-<version>.zip` | `media/screenshot-*.png` (1280x800), `media/promo-small-440x280.png`, `media/marquee-1400x560.png`, `media/icon-128.png` |
| AMO | `dist/gitdebt-firefox-<version>.zip` | `media/screenshot-*.png` (1280x800) |
| Edge Add-ons | `dist/gitdebt-chrome-<version>.zip` | as Chrome |

Rebuild the media with `node store/capture.mjs` and `node store/render.mjs`.

## Name

gitdebt: GitHub Star History

## Summary

Chrome "Summary" and AMO "Summary", at most 132 characters. Same as the
manifest description.

> Star history, recent star gains and repository health in the sidebar of public GitHub repository pages.

## Description

> gitdebt adds one section to the sidebar of a public GitHub repository's front page, under About.
>
> The section shows:
> - a sparkline of the repository's whole star history, from GitHub's daily star counts. Point at it to read the exact star count on that date
> - the stars it gained in the last 7 and 30 days
> - maintenance and ownership readings from the commit history
> - links to the full gitdebt report and to compare the repository with others
>
> It adds nothing to issues, pull requests, files, profiles or any other GitHub page. It uses GitHub's own colors, so it follows light, dark and high-contrast themes, and it follows GitHub's in-page navigation.
>
> The extension needs no account and no GitHub sign-in. It sends gitdebt the name and visible star count of each public repository you open, so gitdebt can return and refresh that repository's public data. It never contacts gitdebt for private repositories and does not run in private windows. The toolbar popup turns the section off.
>
> gitdebt is open source: https://github.com/zhom/gitdebt
> Privacy: https://gitdebt.com/privacy

## Category

- Chrome Web Store: Developer Tools
- AMO: Web Development

## Language

English (United States)

## URLs

- Homepage: https://gitdebt.com
- Support: https://github.com/zhom/gitdebt/issues
- Privacy policy: https://gitdebt.com/privacy

## Chrome Web Store: privacy practices

### Single purpose

> Show a public GitHub repository's star history, recent star gains and health readings in the sidebar of that repository's GitHub page.

### Permission justifications

- `storage`: Keeps one setting, whether the GitHub sidebar section is on. The toolbar popup changes it.
- Host permission (content script on `https://github.com/*`): Reads which repository a GitHub page shows, whether GitHub marks it public and its visible star count, and adds the sidebar section to the repository's front page. It runs on all GitHub pages because GitHub changes pages without a full reload, so the script must be present when a person moves from any GitHub page to a repository.

### Remote code

No. All JavaScript is in the package. The extension loads data (JSON) from https://api.gitdebt.com and never runs code from it.

### Data usage

Collected:

- Web history: the owner and name of each public GitHub repository the person opens.
- Website content: the star count GitHub shows on that repository's page.

Not collected: personally identifiable information, health, financial and payment information, authentication information, personal communications, location, user activity.

Certifications (all true):

- I do not sell or transfer user data to third parties, outside of the approved use cases.
- I do not use or transfer user data for purposes that are unrelated to my item's single purpose.
- I do not use or transfer user data to determine creditworthiness or for lending purposes.

## AMO: submission

- Distribution: on this site (listed).
- Data collection: declared in the manifest (`browsingActivity`, `websiteContent`), shown to the person at install.
- Source code: not required. The package is the unminified source; nothing is generated or bundled.
- License: MIT.

### Notes to reviewer

> To test: open https://github.com/react/react. A "Star history" section appears in the right sidebar under About, with a sparkline, recent star gains, two readings and links to gitdebt.com. Point at the sparkline: the row under it shows the date and star count there. Open an issue or a file in the same repository: the section is not shown there. Turn the section off in the toolbar popup: it is removed at once.
>
> The background script relays the section's requests to https://api.gitdebt.com because GitHub's Content-Security-Policy blocks a content script's own cross-origin requests in Firefox. It accepts only the fixed API paths the section reads and one POST to /api/ext/ping, and only from this extension's content scripts on github.com. No host permissions are requested; the API answers with CORS.
