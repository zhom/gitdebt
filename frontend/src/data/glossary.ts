/**
 * The terms in gitdebt's reports, charts and articles. `/glossary` prints them
 * in alphabetical order. A definition stands on its own, because search
 * results and agents quote it without the page around it.
 */

export type GlossaryTerm = {
  id: string;
  term: string;
  definition: string;
  more?: { label: string; href: string };
};

export const GLOSSARY: readonly GlossaryTerm[] = [
  {
    id: "archived-repository",
    term: "Archived repository",
    definition:
      "A GitHub repository that its owner made read-only. Nobody can push commits or open issues, but the code, the stars and the history stay public.",
    more: { label: "How to spot an inactive project", href: "/blog/spot-inactive-github-project" },
  },
  {
    id: "bus-factor",
    term: "Bus factor",
    definition:
      "The number of people a project depends on for its work. gitdebt counts how many people wrote half of the commits. It is also called truck factor. A larger number means that more people know the code.",
    more: { label: "Bus factor, explained with git commands", href: "/blog/bus-factor" },
  },
  {
    id: "code-churn",
    term: "Code churn",
    definition:
      "How often code changes after it was written. It is counted per file as the number of commits that touched it, or as lines added and deleted. High churn shows where work happens. It does not prove that the code is bad.",
    more: { label: "Find the files that change most", href: "/blog/code-churn-hotspots" },
  },
  {
    id: "commit",
    term: "Commit",
    definition:
      "One saved change in a git repository, with an author, a date and a message. Commits are the record of who worked on a project and when.",
    more: { label: "Count the commits of a repository", href: "/blog/git-commit-count" },
  },
  {
    id: "commit-cadence",
    term: "Commit cadence",
    definition:
      "How regularly a project receives commits, for example the number of commits in the last 90 days. A steady cadence is a sign that somebody maintains the project.",
    more: { label: "Commit activity metrics", href: "/blog/github-commit-activity-metrics" },
  },
  {
    id: "commit-skyline",
    term: "Commit skyline",
    definition:
      "A gitdebt image that draws the last 52 weeks of commits as blocks, one for each day. More commits make a taller block.",
    more: { label: "Add a commit graph to a README", href: "/guides/commit-activity-graph-readme" },
  },
  {
    id: "contributor",
    term: "Contributor",
    definition:
      "A person who helped a project. Tools that read git count the authors of commits, so people who only review, translate or answer issues are often missing.",
    more: { label: "Show contributors in a README", href: "/guides/show-contributors-in-readme" },
  },
  {
    id: "dependency",
    term: "Dependency",
    definition:
      "Code from another project that your project needs to run or build. When a dependency has no maintainer, its bugs become your work.",
    more: { label: "Check a dependency before you adopt it", href: "/use-cases/check-a-dependency" },
  },
  {
    id: "file-coupling",
    term: "File coupling",
    definition:
      "Two files that often change in the same commit. Coupling shows parts of the code that depend on each other although no import says so.",
  },
  {
    id: "fix-labelled-change",
    term: "Fix-labelled change",
    definition:
      "A commit whose message says that it fixes something, matched by words such as fix. gitdebt counts them for each file. The count depends on how a team writes its messages, so it is not a count of bugs.",
    more: { label: "How gitdebt reads commits", href: "/about" },
  },
  {
    id: "fork",
    term: "Fork",
    definition:
      "A copy of a GitHub repository under another account. People fork to change the code or to send a pull request. Many forks never receive a commit.",
    more: { label: "Compare a fork with its source", href: "/blog/compare-two-github-repos" },
  },
  {
    id: "github-rank",
    term: "GitHub rank",
    definition:
      "The position of a repository among all public repositories, ordered by stars. gitdebt works it out from the counts of GitHub search.",
    more: { label: "GitHub star leaderboard", href: "/leaderboard" },
  },
  {
    id: "github-star",
    term: "GitHub star",
    definition:
      "A bookmark that a GitHub user puts on a repository. It shows interest at one moment. It does not say that the person uses the project, and the person can remove it at any time.",
    more: { label: "What stars can and cannot tell you", href: "/blog/github-stars-meaningless" },
  },
  {
    id: "github-trending",
    term: "GitHub Trending",
    definition:
      "GitHub's own page of repositories that gain stars faster than usual, by day, week or month. GitHub does not publish the formula.",
    more: { label: "How GitHub Trending works", href: "/blog/github-trending" },
  },
  {
    id: "lines-of-code",
    term: "Lines of code",
    definition:
      "The size of a code base, counted by language and usually without blank lines and comments. gitdebt counts them with tokei on the current version of the repository.",
    more: { label: "Count lines of code", href: "/blog/count-lines-of-code" },
  },
  {
    id: "log-scale",
    term: "Log scale",
    definition:
      "A chart axis where each step multiplies the value, for example 100, 1,000 and 10,000. On a log scale, two repositories that grow at the same rate have the same slope, also when one is much larger.",
    more: { label: "When to use a log scale", href: "/blog/star-history-log-scale" },
  },
  {
    id: "maintainer",
    term: "Maintainer",
    definition:
      "A person who decides what enters a project: they review changes, answer issues and publish releases. A maintainer usually has write access to the repository.",
  },
  {
    id: "openssf-scorecard",
    term: "OpenSSF Scorecard",
    definition:
      "An open source tool that checks the security practices of a repository, such as branch protection and pinned dependencies, and gives each check a score from 0 to 10.",
    more: { label: "Maintenance checks for a dependency", href: "/blog/open-source-dependency-maintenance-check" },
  },
  {
    id: "picture-element",
    term: "Picture element",
    definition:
      "The HTML element that lets a README show one image in light mode and another in dark mode. GitHub supports it in Markdown files.",
    more: { label: "Dark mode images in a README", href: "/guides/readme-dark-mode-images" },
  },
  {
    id: "rate-limit",
    term: "Rate limit",
    definition:
      "The number of requests that an API accepts in a period. GitHub allows 60 requests an hour without a token and 5,000 with one.",
    more: { label: "Rate limits and star history", href: "/blog/github-rate-limit-star-history" },
  },
  {
    id: "readme-badge",
    term: "README badge",
    definition:
      "A small image in a README that states one fact, such as the star count, the license or the build status. A dynamic badge reads its value when the image loads.",
    more: { label: "README badge generator", href: "/badges" },
  },
  {
    id: "signal-badge",
    term: "Signal badge",
    definition:
      "A gitdebt badge that a repository earns from its data: actively maintained, community, momentum or contributor-ready. Until it earns one, the badge shows stars and forks.",
    more: { label: "Add an actively maintained badge", href: "/guides/actively-maintained-badge" },
  },
  {
    id: "social-preview",
    term: "Social preview image",
    definition:
      "The picture that appears when somebody shares a repository link in a chat or a post. GitHub makes one for each repository, and the owner can upload another.",
    more: { label: "Social preview image size", href: "/blog/github-social-preview-image-size" },
  },
  {
    id: "star-history",
    term: "Star history",
    definition:
      "The number of stars of a repository over time, usually drawn as a line. It shows when a project was found, how fast it grew and on which days it gained the most.",
    more: { label: "Read a star history chart", href: "/blog/read-star-history-chart" },
  },
  {
    id: "star-velocity",
    term: "Star velocity",
    definition:
      "The number of stars that a repository gains in a period, for example in 7 or 30 days. It compares young and old projects better than the total does.",
    more: { label: "Compare repositories by star velocity", href: "/blog/github-star-velocity-ranking" },
  },
  {
    id: "stargazer",
    term: "Stargazer",
    definition:
      "A GitHub user who starred a repository. Since July 2026 only the admins and collaborators of a repository can read its list of stargazers through the API.",
    more: { label: "How the star history API works", href: "/blog/github-star-history-api" },
  },
  {
    id: "technical-debt",
    term: "Technical debt",
    definition:
      "Work that a team put off to finish sooner, and that makes later changes slower. Git history shows traces of it, such as files that need repeated fixes and old TODO comments, but no tool can measure it exactly.",
    more: { label: "Technical debt metrics from git", href: "/blog/technical-debt-metrics" },
  },
  {
    id: "todo-marker",
    term: "TODO and FIXME markers",
    definition:
      "Comments that developers leave in code for later work. gitdebt follows how their number changes from commit to commit.",
    more: { label: "Follow TODO comments over time", href: "/blog/github-todo-fixme-tracker" },
  },
];
