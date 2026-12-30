/** README files to copy. `OWNER/REPO` and `LOGIN` are the reader's to replace. */

export type ReadmeTemplate = {
  id: string;
  name: string;
  use: string;
  code: string;
};

const starHistory = `## Star history

<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=dark" />
    <img alt="Star history of OWNER/REPO" src="https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg?theme=light" />
  </picture>
</a>`;

const contributors = `## Contributors

<a href="https://gitdebt.com/OWNER/REPO?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg?theme=dark" />
    <img alt="Contributors of OWNER/REPO" src="https://api.gitdebt.com/api/repos/OWNER/REPO/stats/contributors.svg?theme=light" />
  </picture>
</a>`;

export const README_TEMPLATES: readonly ReadmeTemplate[] = [
  {
    id: "library",
    name: "Library or package",
    use: "For code that other developers install. The install command and one working example come before everything else.",
    code: `# PROJECT NAME

One sentence: what it does and for whom.

[![Stars and forks](https://api.gitdebt.com/api/repos/OWNER/REPO/badge.svg?metrics=stars,forks&theme=light)](https://gitdebt.com/OWNER/REPO?ref=readme)

## Install

\`\`\`bash
npm install PACKAGE
\`\`\`

## Use

\`\`\`js
import { thing } from "PACKAGE";

thing("input"); // what it returns
\`\`\`

## Options

| Option | Default | What it does |
| --- | --- | --- |
| \`name\` | \`"value"\` | One line |

## Requirements

Node.js 22 or later.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before you open a pull request.

${starHistory}

## License

[MIT](LICENSE)
`,
  },
  {
    id: "application",
    name: "Application or command-line tool",
    use: "For something that people run. A picture shows what they get, and the quick start has the fewest commands that work.",
    code: `# PROJECT NAME

One sentence: the job it does.

![The main screen of PROJECT NAME](docs/screenshot.png)

## Quick start

\`\`\`bash
docker run -p 8080:8080 OWNER/REPO
\`\`\`

Open http://localhost:8080.

## Features

- The first thing a user does with it
- The second thing

## Configuration

| Variable | Required | What it sets |
| --- | --- | --- |
| \`DATABASE_URL\` | Yes | The database address |

## Develop

\`\`\`bash
git clone https://github.com/OWNER/REPO
cd REPO
make dev
\`\`\`

## Get help

Open an [issue](https://github.com/OWNER/REPO/issues).

${contributors}

${starHistory}

## License

[MIT](LICENSE)
`,
  },
  {
    id: "profile",
    name: "GitHub profile",
    use: "For the repository that has the same name as your account. GitHub shows its README at the top of your profile.",
    code: `# Hello, I'm YOUR NAME

What you work on, in one sentence.

## Projects

- [REPO](https://github.com/LOGIN/REPO): what it does

<a href="https://gitdebt.com/LOGIN?ref=readme">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=dark" />
    <img alt="GitHub profile card of LOGIN" src="https://api.gitdebt.com/api/users/LOGIN/card.svg?theme=light" />
  </picture>
</a>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.svg?theme=dark" />
  <img alt="Commits of LOGIN in the last 52 weeks" src="https://api.gitdebt.com/api/users/LOGIN/stats/commit-activity.svg?theme=light" />
</picture>

## Contact

you@example.com
`,
  },
];
