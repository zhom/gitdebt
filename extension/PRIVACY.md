# gitdebt extension privacy disclosure

Last updated: 2026-12-12

The browser extension adds a star-history section to public GitHub repository
pages. It does not run in private browsing and does not contact gitdebt for
repositories that GitHub marks private.

## Where it runs

The extension runs on `github.com` pages so it can follow GitHub's in-page
navigation. It reads GitHub's page metadata to learn which repository a page
shows and whether GitHub marks it public. It contacts gitdebt only on public
repository pages.

## Data sent to gitdebt

When you open a public GitHub repository, the extension sends:

- the repository owner and name; and
- the star count GitHub shows on the page, if the page shows one.

On the repository's front page it also requests that repository's public
gitdebt data: its star history, its recent star counts and its health summary.
Those requests carry only the repository owner and name.

All requests go over HTTPS to `https://api.gitdebt.com` and are made by the
extension's background script. They carry no cookies or credentials. gitdebt
uses them to return the repository's public data, keep cached data fresh, queue
missing public repositories for analysis, and keep aggregate repository
popularity counters.

The observed star count is an untrusted freshness hint and is not stored.
Aggregate repository views and public repository analytics may be retained, but
they are not tied to an account or an installation. The extension does not
create an account, set a cookie or send a stable identifier. As with any web
request, the hosting provider receives standard request metadata such as an IP
address and user agent. The service may process it briefly for rate limiting,
security and operational logs.

gitdebt does not sell extension data or use it for advertising. It does not
collect stargazer profiles, private repository contents, browsing outside
GitHub repositories, keystrokes or page interactions.

## Data stored in the browser

The extension stores one setting: whether the GitHub section is on. It uses the
browser's `storage.sync` service, so the browser vendor may sync that setting
according to your browser-account settings and the vendor's privacy policy.
Repository data it reads is kept in page memory for at most 10 minutes and is
gone when the tab closes.

## Your controls

The toolbar popup turns the GitHub section and the freshness pings off at once.
You can also uninstall the extension. Opening a full report from the popup or
the section is an explicit navigation to `gitdebt.com`.

The service privacy policy is at
[https://gitdebt.com/privacy](https://gitdebt.com/privacy).
