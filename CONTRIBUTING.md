# Contributing to gitdebt

Open a pull request only when the change makes gitdebt better for you and for other people. Do not open one only to be on the contributors list. For a large change, open an issue first and agree on the plan.

## Before you start

- Search the open issues and pull requests.
- Make sure that nobody else works on the same issue.
- Make sure that the change obeys the [product rules](#product-rules).

## Set up

Follow [Self-host and develop](README.md#self-host-and-develop) in the README. For the extension, read [extension/README.md](extension/README.md).

## Checks

Run the checks for each part that you change. CI runs all of them. A compiler, Clippy, Astro or lint warning fails the build.

```bash
# Backend (the tests need scripts/db.sh up)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
GITDEBT_TEST_DATABASE_URL=postgres://gitdebt:gitdebt@localhost:5432/gitdebt \
  cargo test --workspace

# Frontend
pnpm --filter gitdebt-frontend test
PUBLIC_API_BASE=https://api.gitdebt.com pnpm --filter gitdebt-frontend build

# Extension
npm --prefix extension ci
npm --prefix extension run package
```

## Product rules

Maintainers link gitdebt from the READMEs of the repositories that it shows. These rules keep that safe:

- Each statement about a repository is neutral or positive. When a fact can only read badly for a repository, leave it out for that repository. Tests reject the words in `frontend/src/lib/safe-copy.ts` and `backend/src/safe_copy.rs`.
- No fake-star detection, no labels for stargazer accounts and no score for a stargazer.
- Store star counts per day. Do not collect who starred, their profiles or event payloads.
- Read star history only from GitHub's star-history endpoint, in the worker. Never read the stargazer list (`/stargazers` without `/history`).
- A request never pages through GitHub. Cold work goes into the durable queue in Postgres.
- A reader never serves partial data. A `*_complete` flag gates each read, and a writer replaces the data and sets the flag in one transaction. A change to `backend/src/db.rs` or `backend/src/cache.rs` needs a test for the invariant.
- Renderers are deterministic: the same input gives the same bytes.
- The site stays fully static: no server adapter and no `prerender = false`. The Worker in `frontend/worker/` serves the built files and never renders a page.
- A visual change follows [frontend/DESIGN.md](frontend/DESIGN.md).

[AGENTS.md](AGENTS.md) has the full list.

## Pull requests

- Link the issue: `Fixes #123`.
- Add screenshots in light and dark for a visual change.
- Do not change `Cargo.lock`, `pnpm-lock.yaml` or `extension/package-lock.json`, unless the pull request updates dependencies.
- Let maintainers edit the pull request.

## AI use

You can use AI to write code. Say in the pull request if you used it and what it did. Do not add an AI tool as a co-author, and remove "Generated with" lines from commits. Write the commit messages, the pull request text and your review replies yourself. Simple English is welcome.

## License

gitdebt is under the [MIT license](LICENSE). Before we can merge your pull request, you must agree to the [Contributor License Agreement](CONTRIBUTOR_LICENSE_AGREEMENT.md): tick its box in the pull request description. The agreement also lets us offer gitdebt under other licenses. You keep all rights to use your contribution in other places.
