# gitdebt browser extension

A Manifest V3 extension for Chrome and Firefox that adds a gitdebt section to
the sidebar of public GitHub repository pages.

## Install

- [Chrome Web Store](https://chromewebstore.google.com/detail/gitdebt-github-star-history/amklcgeemgpjacfhdhcekhnekmlhjibl)
- [Firefox Add-ons](https://addons.mozilla.org/firefox/addon/gitdebt-github-star-history/)

## Behavior

- On a public repository's front page, adds one section under About: a
  sparkline of the repository's whole star history, the stars it gained in the
  last 7 and 30 days, its maintenance and ownership readings, and links to the
  full gitdebt report and to compare it with other repositories.
- States only favourable or neutral facts. A window without a net star gain, a
  slowing commit pace and ownership that rests on few people are left out, not
  reworded, so a developer can link to gitdebt from a README without the panel
  arguing against the project.
- Adds nothing to any other GitHub page: issues, pull requests, files, profiles,
  organizations, search and settings stay untouched.
- Waits until GitHub has rendered and hydrated the sidebar before it adds the
  section, and puts it back if GitHub re-renders the sidebar.
- Follows GitHub's in-page navigation (Turbo and React soft navigation) without
  duplicating the section, and keeps finished data for 10 minutes so returning
  to a repository is instant.
- Confirms that GitHub marks the repository public, and that the page metadata
  names the repository in the URL, before it contacts gitdebt.
- Sends one freshness ping when you enter a public repository, with
  `{owner, repo}` and the star count GitHub shows.
- Polls while gitdebt reads a repository for the first time, stops after about
  a minute, pauses in background tabs, and shows one quiet line if the API is
  slow or down.
- Draws the sparkline in the page from data, in GitHub's own colors, so it
  follows light, dark and high-contrast themes. Pointing at it shows the date
  and exact star count there. The section sits in a Shadow
  DOM, so neither stylesheet can reach the other.

The extension does not request GitHub API access, inject remote code, run in
private browsing or collect GitHub account details. See [PRIVACY.md](PRIVACY.md)
for the complete disclosure.

## Develop

Requirements: Node.js 20 or newer.

```bash
cd extension
npm ci
npm test
npm run lint
npm run start:firefox
# or: npm run start:chrome
```

The production extension always uses `https://api.gitdebt.com`. For local API
work, temporarily change `API_BASE` in `background.js`; do not ship that change.

## Package

```bash
npm run package
```

Packaging runs the tests and lints the staged Firefox build with
`addons-linter` (the linter behind `web-ext lint`, with the same options), then
writes:

```text
dist/gitdebt-chrome-<version>.zip
dist/gitdebt-firefox-<version>.zip
```

Each archive carries only the manifest keys its browser reads: the Chrome build
has a `service_worker` background and no `browser_specific_settings`, the
Firefox build has a `scripts` background and no `minimum_chrome_version`. The
source `manifest.json` carries both, so the folder also loads unpacked in either
browser.

When submitting to a store, upload the generated archive, not the working
`extension/` directory. Store listing text, screenshots and promo tiles are in
[store/](store/).

## Permissions

| Permission | Reason |
| --- | --- |
| Content script on `https://github.com/*` | Read which public repository a page shows and add the sidebar section. It runs on every GitHub page so it can follow GitHub's in-page navigation. |
| `storage` | Keep the on/off setting. |

There are no host permissions. The background script makes credential-free CORS
requests to the fixed gitdebt API, because GitHub's page Content-Security-Policy
blocks a content script's own cross-origin requests in Firefox. It accepts only
the API reads and the ping the section needs.

## Files

```text
manifest.json   cross-browser source manifest
logic.js        pure logic: paths, counts, gains, sparkline, readings
content.js      GitHub page integration and the sidebar section
content.css     the section's host element in GitHub's sidebar
background.js   relay for the gitdebt API requests
popup.html/css/js  toolbar popup: on/off setting and report link
icons/ fonts/
test/           node --test suites
build.mjs       staging, lint and per-browser archives
store/          store listing text and media
```
