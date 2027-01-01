/**
 * The catalog of everything gitdebt can put in somebody else's README, and the
 * rules for putting it there correctly.
 *
 * Three surfaces publish this information and must never drift apart: the
 * clipboard prompt the "Ask an agent" button hands to a coding agent
 * (`agent-prompt.ts`), the human badge catalog at `/badges`, and the Markdown
 * the API serves at `/api/md/{path}`. The first two read this module; the
 * third is a Rust port in `backend/src/agent_embeds.rs`, held to byte equality
 * with it by `scripts/embed-parity.test.mjs` and the matching Rust test.
 *
 * Everything here is pure and deterministic given a slug and an API origin —
 * no wall clock, no fetch — so the snippet a visitor copies, the snippet the
 * API renders, and the snippet in the prompt are byte-identical.
 *
 * Relative specifiers with their extension: this module is covered by the Node
 * test runner in `scripts/`, which resolves neither the `@/` alias nor an
 * extensionless specifier.
 */

import { srcsetUrl } from "./embed-url.ts";

/** Every raster/vector encoding an asset route can answer with. */
export type EmbedFormat = "svg" | "png" | "webp" | "gif";

/** The surface an asset describes, which decides how it is grouped. */
export type EmbedGroup = "headline" | "health" | "social";

/** One tab of a panel. */
export type EmbedTab = { label: string; path: string; alt: string };

/**
 * A grid of rank-addressed images, each in its own link.
 *
 * One `<a><img></a>` per slot rather than one linked image: an SVG embedded
 * through `<img>` renders as an image and not as a document, so an `<a>` drawn
 * inside it is inert. The only way to give twelve faces twelve destinations is
 * twelve elements.
 */
export type EmbedGrid = {
  /**
   * The rank-addressed route. `{route}/{rank}` redirects to whoever holds that
   * rank right now, and `{route}/{rank}/avatar.svg` renders them.
   */
  route: string;
  /**
   * How many slots the pasted markup carries. Ranks past the end of the list
   * render an empty image, so this is a ceiling and never a claim.
   */
  slots: number;
  /** Per-slot alt text, suffixed with the slot's 1-based rank. */
  alt: string;
  /** What one slot is, and what a click on it opens. */
  kind: string;
  opens: string;
  /** Whether the grid ends with an open place that invites the reader. */
  invite: boolean;
  /** The text of the attributed link under the grid. */
  caption: string;
};

export type EmbedAsset = {
  id: string;
  /** Display name, also the Markdown heading the snippet sits under. */
  name: string;
  /** One line: what a reader learns from it. */
  purpose: string;
  /** Path under the API origin, including any asset-defining query. */
  path: string;
  /** Alt text. Descriptive, because README images are read by screen readers. */
  alt: string;
  /**
   * Whether light and dark variants are both worth publishing. False for
   * assets that ship one baked appearance (GIF-only motion, social PNGs, the
   * contributor grid).
   */
  themed: boolean;
  formats: EmbedFormat[];
  group: EmbedGroup;
  /** Where the asset earns its place, in the words an agent can act on. */
  placement: string;
  /**
   * Set when the asset publishes several images behind native tabs. The first
   * one is the image `path` names.
   */
  tabs?: EmbedTab[];
  /**
   * Set when the asset publishes a grid of rank-addressed images rather than
   * the single image `path` names. `path` is still the first slot, so previews
   * and format swaps keep working.
   */
  grid?: EmbedGrid;
};

/**
 * People a published crew shows. With the open place at its end that is one
 * full row of a README, and six lines a maintainer can read before pasting.
 */
const CREW_SLOTS = 5;
/** Rendered width of one tile, in CSS pixels. */
const TILE_PX = 128;

/**
 * What a published snippet does about motion.
 *
 * GitHub passes an SVG through its image proxy byte for byte and plays its CSS
 * animation. It does not pass the reader's reduced-motion setting into the
 * image, so the snippet answers that setting itself, in its first source. That
 * source names no color scheme on purpose: GitHub's script rewrites every
 * source that names the dark one, which would pin the still image for every
 * reader on a dark theme. It carries `ground=1` so it reads on either page.
 */
export const MOTION_RULE =
  "Published snippets move. " +
  "`animate=1` plays in a GitHub README, while the image is on screen. Readers who ask for reduced motion get the still source at the top of the `<picture>`. " +
  "The bare URL is the finished, static image, so remove `animate=1` for a still README. " +
  "Use the `.gif` variant where an SVG shows as one static frame: npm, PyPI, and Docker Hub.";

/** Repository-health charts share a route shape, a caveat, and a placement. */
const HEALTH_CHARTS: {
  id: string;
  name: string;
  purpose: string;
  alt: string;
}[] = [
  {
    id: "heatmap",
    name: "Commit skyline",
    purpose: "The last 52 weeks, one column for each day, the busiest in red.",
    alt: "commit skyline",
  },
  {
    id: "commit-trend",
    name: "Commits per month",
    purpose: "Commits per month as solid columns, the busiest in red.",
    alt: "commit trend",
  },
  {
    id: "contributors",
    name: "Contributors",
    purpose: "Everyone who made a commit, the most active first.",
    alt: "contributors",
  },
  {
    id: "bus-factor",
    name: "Top contributors",
    purpose: "The people who write the most commits, each on their own column.",
    alt: "top contributors",
  },
  {
    id: "lines",
    name: "Language activity",
    purpose: "Lines of code by language across the analyzed history.",
    alt: "language activity",
  },
  {
    id: "top-files",
    name: "File change frequency",
    purpose: "The files the most commits touch, dependency manifests excluded.",
    alt: "file change frequency",
  },
  {
    id: "bug-magnets",
    name: "Fix-labelled changes",
    purpose: "Files most often touched by commits whose message reads like a fix.",
    alt: "fix-labelled changes",
  },
  {
    id: "todo-trend",
    name: "TODO/FIXME movement",
    purpose: "The running count of TODO and FIXME markers across the analyzed commits.",
    alt: "recent TODO and FIXME movement",
  },
];

/**
 * Everything embeddable for one repository, in the order a README would want
 * it: the badge row first, then the chart most projects came for, then the
 * evidence a reader would ask for next.
 */
export function repoEmbedAssets(slug: string): EmbedAsset[] {
  const base = `/api/repos/${slug}`;
  return [
    {
      id: "badge-metrics",
      name: "Metrics badge",
      purpose: "Stars and forks in one chip, served from gitdebt's cache.",
      path: `${base}/badge.svg?metrics=stars,forks`,
      alt: `${slug} stars and forks`,
      themed: true,
      formats: ["svg", "png", "webp"],
      group: "headline",
      placement:
        "the badge row directly under the project title, alongside CI and license badges",
    },
    {
      id: "badge-signal",
      name: "Earned signal badge",
      purpose:
        "One claim that the repository's data supports: actively maintained, community powered, star momentum, or contributor ready.",
      path: `${base}/badge.svg?signal=active`,
      alt: `${slug} actively maintained`,
      themed: true,
      formats: ["svg", "png", "webp"],
      group: "headline",
      placement:
        "the badge row, only for signals the repository has earned",
    },
    {
      id: "badge-rank",
      name: "GitHub rank badge",
      purpose:
        "The repository's rank among all GitHub repositories by stars, or its star count until it is in the top 100,000.",
      path: `${base}/badge.svg?type=rank`,
      alt: `${slug} GitHub star rank`,
      themed: true,
      formats: ["svg", "png", "webp"],
      group: "headline",
      placement: "the badge row, next to the metrics badge",
    },
    {
      id: "chart",
      name: "Star history",
      purpose: "The full cumulative star curve, served from Postgres.",
      path: `${base}/chart.svg`,
      alt: `${slug} star history`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "headline",
      placement:
        "a `## Star history` section near the bottom of the README, above License",
    },
    {
      id: "chart-robot",
      name: "Star history with a rider",
      purpose:
        "The star curve with the gitdebt robot on the pen. Its eyes turn to stars " +
        "at each milestone.",
      path: `${base}/chart.svg?pen=robot`,
      alt: `${slug} star history, drawn by the gitdebt robot`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "headline",
      placement: "the `## Star history` section, in place of the plain chart",
    },
    {
      id: "robot",
      name: "Star robot",
      purpose:
        "The gitdebt robot with the star count on its visor. It turns around once " +
        "and counts up again.",
      path: `${base}/robot.svg`,
      alt: `${slug} stars on the visor of the gitdebt robot`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "headline",
      placement: "the top of the README, under the title",
    },
    {
      id: "card",
      name: "Repository card",
      purpose:
        "Stars, forks, contributors, languages, and a 90-day sparkline in one panel.",
      path: `${base}/card.svg`,
      alt: `${slug} repository statistics`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "headline",
      placement: "an About or Project status section, or a docs-site sidebar",
    },
    {
      id: "usage",
      name: "Stars versus downloads",
      purpose:
        "Star growth against package-registry downloads, for projects that publish a package.",
      path: `${base}/usage.svg`,
      alt: `${slug} stars versus package downloads`,
      themed: true,
      formats: ["svg", "png", "webp"],
      group: "headline",
      placement: "next to the star-history chart, when the project ships a package",
    },
    {
      id: "contributor-grid",
      name: "Clickable contributors",
      purpose:
        "The top contributors as tiles. Each tile links to that person's GitHub " +
        "profile, names them, and turns by itself to show their commits and their last twelve " +
        "months. The last tile invites the reader to contribute. Each URL " +
        "addresses a rank, so the row changes with the ranking. Add a line for each further rank.",
      // Rank zero: the asset's own path is the first slot, so a preview or a
      // format swap resolves to a real image rather than a template.
      path: `${base}/contributors/0/tile.svg`,
      alt: `${slug} contributor 1`,
      themed: true,
      formats: ["svg", "png", "webp"],
      group: "headline",
      placement:
        "a Contributors or Thanks section",
      grid: {
        route: `${base}/contributors`,
        slots: CREW_SLOTS,
        alt: `${slug} contributor`,
        kind: "Contributor",
        opens: "the GitHub profile",
        invite: true,
        caption: "Contributors on gitdebt",
      },
    },
    {
      id: "panel",
      name: "Tabbed panel",
      purpose:
        "Stars, commits and people in one place. A click on a name opens that chart and closes " +
        "the others, with no script.",
      path: `${base}/chart.svg`,
      alt: `${slug} star history`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "headline",
      placement: "a Project activity section, in place of separate charts",
      tabs: [
        { label: "Stars", path: `${base}/chart.svg`, alt: `${slug} star history` },
        { label: "Commits", path: `${base}/stats/heatmap.svg`, alt: `${slug} commit skyline` },
        { label: "People", path: `${base}/stats/bus-factor.svg`, alt: `${slug} top contributors` },
      ],
    },
    ...HEALTH_CHARTS.map((chart): EmbedAsset => ({
      id: chart.id,
      name: chart.name,
      purpose: chart.purpose,
      path: `${base}/stats/${chart.id}.svg`,
      alt: `${slug} ${chart.alt}`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "health",
      placement:
        "a Project health or Contributing section",
    })),
    {
      id: "og",
      name: "Social preview",
      purpose: "A 1200x630 PNG for link unfurls on social platforms and chat apps.",
      path: `${base}/og.png`,
      alt: `${slug} on gitdebt`,
      themed: false,
      formats: ["png", "webp"],
      group: "social",
      placement:
        "a docs-site `og:image` meta tag, not the README",
    },
  ];
}

/** Everything embeddable for one maintainer account or organization. */
export function profileEmbedAssets(login: string): EmbedAsset[] {
  const base = `/api/users/${login}`;
  return [
    {
      id: "card",
      name: "Profile card",
      purpose:
        "Photo, stars, commits, languages, and the star history of all public repositories in one panel.",
      path: `${base}/card.svg`,
      alt: `${login} on GitHub`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "headline",
      placement: "the top of a profile README, under the introduction",
    },
    {
      id: "helped",
      name: "Projects you helped build",
      purpose:
        "Other people's projects with your commits in them, as tiles. Each tile " +
        "opens the repository and turns by itself to show your commits and your " +
        "last twelve months. Each URL addresses a rank, so the row changes with " +
        "your work.",
      path: `${base}/helped/0/tile.svg`,
      alt: `${login} project 1`,
      themed: true,
      formats: ["svg", "png", "webp"],
      group: "headline",
      placement: "a profile README, under a `## Projects I helped build` heading",
      grid: {
        route: `${base}/helped`,
        slots: CREW_SLOTS + 1,
        alt: `${login} project`,
        kind: "Project",
        opens: "the repository",
        invite: false,
        caption: `${login} on gitdebt`,
      },
    },
    {
      id: "early",
      name: "There early",
      purpose:
        "The star curve of a project that grew after your first commit in it, " +
        "with that commit flagged at the star count of its day.",
      path: `${base}/stats/early.svg`,
      alt: `A project ${login} joined early`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "headline",
      placement: "a profile README, below the card",
    },
    {
      id: "crew",
      name: "People you build with",
      purpose:
        "The people with commits in the same projects, as tiles. Each tile " +
        "opens that person's gitdebt page. Each URL addresses a rank.",
      path: `${base}/crew/0/tile.svg`,
      alt: `${login} builds with 1`,
      themed: true,
      formats: ["svg", "png", "webp"],
      group: "headline",
      placement: "a profile README, under a `## People I build with` heading",
      grid: {
        route: `${base}/crew`,
        slots: CREW_SLOTS + 1,
        alt: `${login} builds with`,
        kind: "Person",
        opens: "their gitdebt page",
        invite: false,
        caption: `${login} on gitdebt`,
      },
    },
    {
      id: "repositories",
      name: "Repositories as blocks",
      purpose:
        "Your most starred repositories as cubes. The volume of a cube is its stars.",
      path: `${base}/stats/repositories.svg`,
      alt: `${login} repositories by stars`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "headline",
      placement: "a profile README, in place of a trophy widget",
    },
    {
      id: "chart",
      name: "Aggregate star history",
      purpose: "One curve summing star growth across every public repository owned.",
      path: `${base}/chart.svg`,
      alt: `Aggregate star history across ${login}'s public repositories`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "headline",
      placement: "a profile README, below the card",
    },
    {
      id: "contributions",
      name: "Contribution footprint",
      purpose: "Authored work in owned projects versus other people's projects.",
      path: `${base}/stats/contributions.svg`,
      alt: `${login} contribution footprint`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "health",
      placement: "a profile README, in place of a contribution-count widget",
    },
    {
      id: "languages",
      name: "Language footprint",
      purpose: "Lines of code by language across every analyzed owned repository.",
      path: `${base}/stats/languages.svg`,
      alt: `${login} language footprint`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "health",
      placement: "a profile README, next to the contribution footprint",
    },
    {
      id: "commit-activity",
      name: "Commit activity",
      purpose: "Every commit of the last 52 weeks, summed across owned repositories.",
      path: `${base}/stats/commit-activity.svg`,
      alt: `${login} commit activity`,
      themed: true,
      formats: ["svg", "png", "webp", "gif"],
      group: "health",
      placement: "a profile README, as the activity strip",
    },
    {
      id: "og",
      name: "Social preview",
      purpose: "A 1200x630 PNG for link unfurls.",
      path: `${base}/og.png`,
      alt: `${login} on gitdebt`,
      themed: false,
      formats: ["png", "webp"],
      group: "social",
      placement: "a personal site's `og:image` meta tag",
    },
  ];
}

/** Swap an asset path onto another format, preserving its query string. */
function withFormat(path: string, format: EmbedFormat): string {
  const query = path.indexOf("?");
  const file = query === -1 ? path : path.slice(0, query);
  const search = query === -1 ? "" : path.slice(query);
  return `${file.replace(/\.(svg|png|webp|gif)$/, `.${format}`)}${search}`;
}

function withParam(path: string, key: string, value: string): string {
  return `${path}${path.includes("?") ? "&" : "?"}${key}=${value}`;
}

/**
 * The absolute URL a README would carry: no cache-busting revision, no
 * attribution parameter. Attribution belongs on the surrounding link, never on
 * an image URL that a CDN has to key on.
 */
export function assetUrl(
  apiBase: string,
  asset: EmbedAsset,
  options: { theme?: "light" | "dark"; format?: EmbedFormat } = {},
): string {
  const format = options.format ?? asset.formats[0];
  let path = withFormat(asset.path, format);
  if (options.theme && asset.themed) path = withParam(path, "theme", options.theme);
  return `${apiBase}${path}`;
}

/** The gitdebt report an embed links back to, carrying README attribution. */
export function readmeLink(siteOrigin: string, path: string): string {
  const origin = siteOrigin.replace(/\/+$/, "");
  const route = path.startsWith("/") ? path : `/${path}`;
  return `${origin}${route}?ref=readme`;
}

/** `[![alt](url)](link)` against one baked theme. */
export function markdownEmbed(
  apiBase: string,
  asset: EmbedAsset,
  link: string,
  theme: "light" | "dark" = "dark",
): string {
  return `[![${asset.alt}](${assetUrl(apiBase, asset, { theme })})](${link})`;
}

/**
 * The `<picture>` alone: the still source for reduced motion where the asset
 * moves, then the dark print, then the light one.
 *
 * GitHub renders README images against the reader's theme rather than the page,
 * and an SVG cannot answer that itself because its colors are baked, so both
 * prints ship and `<picture>` chooses.
 */
function pictureLines(
  apiBase: string,
  path: string,
  alt: string,
  moves: boolean,
  attributes = "",
): string[] {
  const url = (theme: "light" | "dark", extra: string) =>
    `${apiBase}${withParam(path, "theme", theme)}${extra}`;
  const motion = moves ? "&animate=1" : "";
  return [
    "<picture>",
    ...(moves
      ? [
          `  <source media="(prefers-reduced-motion: reduce)" srcset="${srcsetUrl(url("light", "&ground=1"))}" />`,
        ]
      : []),
    `  <source media="(prefers-color-scheme: dark)" srcset="${srcsetUrl(url("dark", motion))}" />`,
    `  <img alt="${alt}" src="${url("light", motion)}"${attributes} />`,
    "</picture>",
  ];
}

/** One linked image that follows the reader's theme. */
function linkedPicture(
  apiBase: string,
  path: string,
  alt: string,
  moves: boolean,
  link: string,
): string {
  return [
    `<a href="${link}">`,
    ...pictureLines(apiBase, path, alt, moves).map((line) => `  ${line}`),
    "</a>",
  ].join("\n");
}

/** The theme-aware form of one asset. */
export function pictureEmbed(
  apiBase: string,
  asset: EmbedAsset,
  link: string,
): string {
  const moves = asset.formats.includes("gif");
  return linkedPicture(apiBase, asset.path, asset.alt, moves, link);
}

/**
 * One link per person, then the open place, then the attributed link.
 *
 * A link drawn inside an image never fires in a README, so each person is an
 * image of their own in an `<a>` of the README's. The `title` is what a pointer
 * reads. It names the rank and not the person, because the same line shows
 * whoever holds the rank today.
 */
export function linkedGridEmbed(
  apiBase: string,
  grid: EmbedGrid,
  link: string,
): string {
  const tile = (slot: string, alt: string, title: string) => {
    const picture = pictureLines(
      apiBase,
      `${grid.route}/${slot}/tile.svg`,
      alt,
      true,
      ` width="${TILE_PX}"`,
    )
      .map((line) => line.trimStart())
      .join("");
    return `  <a href="${apiBase}${grid.route}/${slot}" title="${title}">${picture}</a>`;
  };
  return [
    "<p>",
    ...Array.from({ length: grid.slots }, (_unused, rank) =>
      tile(
        `${rank}`,
        `${grid.alt} ${rank + 1}`,
        `${grid.kind} ${rank + 1}: open ${grid.opens}`,
      ),
    ),
    ...(grid.invite ? [tile("you", "You?", "See where to start")] : []),
    "</p>",
    `<a href="${link}">${grid.caption}</a>`,
  ].join("\n");
}

/**
 * Several charts behind native tabs: `<details>` elements that share a `name`
 * open one at a time.
 */
export function tabbedEmbed(
  apiBase: string,
  tabs: EmbedTab[],
  link: string,
): string {
  return tabs
    .map(
      (tab, index) =>
        `<details name="gitdebt"${index === 0 ? " open" : ""}>\n<summary><b>${tab.label}</b></summary>\n${linkedPicture(apiBase, tab.path, tab.alt, true, link)}\n</details>`,
    )
    .join("\n");
}

/**
 * The snippet to publish: a grid or a panel where the asset is one, theme-aware
 * where that is meaningful, Markdown otherwise.
 */
export function bestEmbed(
  apiBase: string,
  asset: EmbedAsset,
  link: string,
): string {
  if (asset.grid) return linkedGridEmbed(apiBase, asset.grid, link);
  if (asset.tabs) return tabbedEmbed(apiBase, asset.tabs, link);
  return asset.themed
    ? pictureEmbed(apiBase, asset, link)
    : markdownEmbed(apiBase, asset, link);
}

/** The dialect `bestEmbed` returned, for fencing it in a code block. */
export function bestEmbedLanguage(asset: EmbedAsset): "html" | "markdown" {
  return asset.themed || asset.grid ? "html" : "markdown";
}

/** The rules that make a published embed correct rather than merely present. */
export const EMBED_RULES: string[] = [
  "You need no account, token, API key, build step, or GitHub Action. Every URL is a plain public image.",
  "Each asset has its colors baked in, and there is no `theme=auto`. Publish " +
    "both variants with an HTML `<picture>` element, which follows the " +
    "reader's OS preference, or pick one with `theme=light` or `theme=dark`.",
  MOTION_RULE,
  "Keep the link and its `?ref=readme` attribution. Never put `ref` in an " +
    "image URL, so that CDNs can cache it.",
  "Do not add cache-busting query parameters. Images are edge-cached for a " +
    "few hours and refresh on their own.",
  "Write alt text that says what the image shows, not \"chart\".",
  "A repository nobody has analyzed yet shows a placeholder and queues the " +
    "work. After a few minutes the real chart replaces it at the same URL.",
];

/** Query parameters that change what an asset renders. */
export const QUERY_REFERENCE: {
  param: string;
  applies: string;
  effect: string;
}[] = [
  {
    param: "theme=light|dark",
    applies: "every SVG and raster asset",
    effect: "Bakes that palette into the output. Default is light.",
  },
  {
    param: "animate=1",
    applies: "SVG charts, cards, and badges",
    effect:
      "Plays the motion, in a GitHub README too. The bare URL is static. Use the `.gif` variant where an SVG shows as one static frame.",
  },
  {
    param: "ground=1",
    applies: "SVG charts",
    effect: "Paints the sheet's own background, for a page whose theme is unknown.",
  },
  {
    param: "from=YYYY-MM-DD&to=YYYY-MM-DD",
    applies: "star-history charts",
    effect: "Inclusive date window. An invalid or inverted range is a 400.",
  },
  {
    param: "rebase=1",
    applies: "star-history charts",
    effect: "Starts every series at zero, so projects of different ages compare fairly.",
  },
  {
    param: "type=date|timeline",
    applies: "star-history charts",
    effect: "Calendar dates, or days since the first star.",
  },
  {
    param: "log=1",
    applies: "star-history charts",
    effect: "Logarithmic y axis.",
  },
  {
    param: "pen=robot",
    applies: "/chart.svg of one repository",
    effect: "Puts the gitdebt robot on the curve.",
  },
  {
    param: "repos=owner/repo,owner/repo",
    applies: "/api/chart.svg",
    effect: "Overlays several repositories on one chart.",
  },
  {
    param: "metrics=stars,forks,downloads",
    applies: "/badge.svg",
    effect: "Chooses the chips and their order. `downloads` needs a published package.",
  },
  {
    param: "signal=active|community|momentum|contributor-ready",
    applies: "/badge.svg",
    effect: "Shows one signal, or the metrics badge while the repository does not hold it.",
  },
  {
    param: "hide_border=1, hide_title=1, card_width=N",
    applies: "/card.svg",
    effect: "Trims the card for tight layouts.",
  },
];

/**
 * Star-history widgets a project may already carry. An agent should replace
 * these in place rather than stacking a second chart underneath.
 */
export const EXISTING_STAR_HISTORY_MARKERS: string[] = [
  "star-history.com",
  "api.star-history.com",
  "starchart.cc",
  "stars.medv.io",
  "seladb/starhistory",
];

/** Files worth checking beyond `README.md`, in the order they usually pay off. */
export const CANDIDATE_FILES: string[] = [
  "README.md at the repository root",
  "docs/index.md, docs/README.md, or a docs-site landing page",
  "website/ or site/ landing content, if the project publishes one",
  "CONTRIBUTING.md, where repository-health charts tell a contributor what they are joining",
  // An organization profile README is `profile/README.md` inside a repository
  // literally named `.github`. `.github/profile/README.md` is a path that
  // exists in no other checkout, so an agent told to look there finds nothing.
  "profile/README.md, when the checkout is the account's `.github` repository, " +
    "which is where an organization profile README lives",
];
