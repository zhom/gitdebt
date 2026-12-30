---
name: gitdebt
description: Star history and repository health of any public GitHub repository, and star charts, badges and cards for a README. Use to check if a dependency is maintained, to compare the growth of repositories, to add or repair README images, or to get star counts by day. Needs no key.
---

# gitdebt

gitdebt reads a public GitHub repository and returns its star history and what its commits say about upkeep. It also serves charts, badges and cards as image URLs for a README. It is free and needs no account, key or GitHub token.

Read `https://gitdebt.com/docs.md` first: it has the commands for each task.

If your client supports MCP, connect `https://api.gitdebt.com/mcp`. Else use `curl`:

```bash
curl -L https://gitdebt.com/OWNER/REPO.md                 # the report of a repository
curl https://api.gitdebt.com/api/md/badges                # every README image and its snippet
curl https://api.gitdebt.com/api/md/fix/OWNER/REPO        # broken README images and the repair command
```
