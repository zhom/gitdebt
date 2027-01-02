---
name: gitdebt
description: Star history and repository health of any public GitHub repository, and star charts, badges and cards for a README. Use to check if a dependency is maintained, to compare the growth of repositories, to add or repair README images, or to get star counts by day. Needs no key.
---

# gitdebt

gitdebt reads a public GitHub repository and returns its star history and what its commits say about upkeep. It also serves charts, badges and cards as image URLs for a README. It is free and needs no account, key or GitHub token. Any public repository works on the first request, also one that nobody asked for before.

An answer with status 202 has no figures yet: wait for the seconds in `Retry-After` and ask again. Never read it as zero stars.

With the GitHub CLI, install the extension and run its instructions. They have the command for each task:

```bash
gh extension install zhom/gh-gitdebt && gh gitdebt instructions
```

Without `gh`, read `https://gitdebt.com/docs.md`. It has the same tasks with `curl`. If your client supports MCP, connect `https://api.gitdebt.com/mcp`.
