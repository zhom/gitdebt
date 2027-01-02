/**
 * The page of a repository or a login that the build has no file for.
 *
 * The host answers such an address with the 404 page, where a script draws the
 * live report. A reader that runs no script (an agent, a search engine, a link
 * preview) would read "Page not found" about a repository that exists. So the
 * Worker asks the API first and writes what it says into that page: the title,
 * the figures and the addresses of the whole report, with the status that fits.
 *
 * The API reads a repository that nobody asked for before. A browser does not
 * wait for that: its script draws the report and its progress.
 */
import {
  missingProfileReportTarget,
  missingRepoReportTarget,
} from "../src/lib/static-routing.mjs";
import { BODY, FIELD, MEASURE, PROSE_LINK, TITLE } from "../src/components/style-tokens.ts";
import { repoFigures, type RepoFigure } from "../src/lib/repo-figures.ts";
import type { HistoryPoint } from "../src/lib/star-insights.ts";
import { escape } from "./html.ts";

/** Where `404.astro` leaves room for the summary, in place of the script's. */
export const SUMMARY_SLOT = '<div id="live-summary"></div>';
/** What that page tells a reader without a script when nothing was found. */
export const NO_SCRIPT = /<noscript data-missing[^>]*>[\s\S]*?<\/noscript>/;
/** The API address that the build wrote into the page. */
export const API_ORIGIN = /name="gitdebt-agent-markdown" content="(https?:\/\/[^/"]+)/;

const BROWSER_WAIT_MS = 1_000;
const READER_WAIT_MS = 20_000;

type Subject = {
  name: string;
  path: string;
  /** Its data on the API. */
  source: string;
  /** What the report is called where the API has it. */
  kind: "repository" | "profile";
};

/** The fields of the two `analyze` answers that this page states. */
type Answer = {
  not_found?: boolean;
  total_stars?: number | null;
  created_at?: string | null;
  description?: string | null;
  history_approximate?: boolean;
  history?: HistoryPoint[];
  repos_included?: number;
};

type Fetch = (url: string, init: RequestInit) => Promise<Response>;

function subjectOf(pathname: string): Subject | null {
  const repo = missingRepoReportTarget(pathname);
  if (repo) {
    return { name: repo.slice(1), path: repo, source: `/api/repos${repo}/analyze`, kind: "repository" };
  }
  const login = missingProfileReportTarget(pathname);
  return login
    ? { name: login.slice(1), path: login, source: `/api/users${login}/analyze`, kind: "profile" }
    : null;
}

/** A browser says what a request is for. No agent or preview bot does. */
function runsScripts(request: Request): boolean {
  return request.headers.has("sec-fetch-mode");
}

/**
 * The page about the subject of this address, or `page` unchanged when the
 * address names none or the API did not answer in time.
 */
export async function subjectPage(
  request: Request,
  page: Response,
  ask: Fetch = fetch,
): Promise<Response> {
  const url = new URL(request.url);
  const subject = subjectOf(url.pathname);
  if (!subject) return page;
  const html = await page.clone().text();
  const api = API_ORIGIN.exec(html)?.[1];
  if (!api) return page;

  let status: number;
  let answer: Answer;
  let retryAfter: string | null;
  try {
    const response = await ask(`${api}${subject.source}`, {
      headers: { accept: "application/json" },
      signal: AbortSignal.timeout(runsScripts(request) ? BROWSER_WAIT_MS : READER_WAIT_MS),
    });
    status = response.status;
    retryAfter = response.headers.get("retry-after");
    if (![200, 202, 404].includes(status)) return page;
    answer = (await response.json()) as Answer;
  } catch {
    return page;
  }

  const missing = status === 404 || answer.not_found === true;
  const text = missing ? missingText(subject) : status === 202 ? pendingText(subject) : readText(subject, answer);
  const headers = new Headers(page.headers);
  headers.delete("content-length");
  headers.delete("etag");
  if (status === 202 && retryAfter) headers.set("retry-after", retryAfter);
  return new Response(
    request.method === "HEAD" ? null : write(html, subject, { ...text, api, origin: url.origin, missing }),
    { status: missing ? 404 : status, headers },
  );
}

type Text = {
  title: string;
  /** Under the name. */
  lead: string;
  figures: RepoFigure[];
  /** For a search result and a link preview. */
  description: string;
};

function readText(subject: Subject, answer: Answer): Text {
  const stars = (answer.total_stars ?? 0).toLocaleString("en-US");
  if (subject.kind === "profile") {
    const repos = answer.repos_included ?? 0;
    return {
      title: `${subject.name}: GitHub stars and repositories · gitdebt`,
      lead: `The public repositories of ${subject.name} on GitHub, counted together.`,
      figures: [
        { label: "Stars", value: stars },
        { label: "Repositories", value: repos.toLocaleString("en-US") },
      ],
      description: `${subject.name}: ${stars} GitHub stars across ${repos.toLocaleString("en-US")} public repositories.`,
    };
  }
  const figures = repoFigures(
    {
      total_stars: answer.total_stars ?? null,
      created_at: answer.created_at ?? null,
      history: answer.history ?? [],
    },
    answer.history_approximate,
  );
  const recent = figures.find((figure) => figure.label === "Last 30 days");
  return {
    title: `${subject.name}: star history & stats · gitdebt`,
    lead: answer.description?.trim() ?? "",
    figures,
    description:
      `${subject.name}: ${stars} GitHub stars${recent ? `, ${recent.value} in the last 30 days` : ""}. ` +
      "Star history by day, commits, contributors and README charts.",
  };
}

function pendingText(subject: Subject): Text {
  const lead = `gitdebt is reading ${subject.name} from GitHub. Ask for this page again in a moment.`;
  return { title: `${subject.name} · gitdebt`, lead, figures: [], description: lead };
}

function missingText(subject: Subject): Text {
  const what = subject.kind === "repository" ? "repository" : "account";
  const lead = `GitHub has no public ${what} named ${subject.name}. Check the name. gitdebt reads no private data.`;
  return { title: `${subject.name}: not public or not found · gitdebt`, lead, figures: [], description: lead };
}

function write(
  html: string,
  subject: Subject,
  { title, lead, figures, description, api, origin, missing }: Text & { api: string; origin: string; missing: boolean },
): string {
  const summary = section(subject, { lead, figures, api, missing });
  let out = html.replace(NO_SCRIPT, "").replace(SUMMARY_SLOT, () => summary);
  out = out.replace(/<title>[^<]*<\/title>/, () => `<title>${escape(title)}</title>`);
  const meta = (attribute: "name" | "property", names: string[], value: string) => {
    for (const name of names) {
      out = out.replace(
        new RegExp(`(<meta ${attribute}="${name}" content=")[^"]*`),
        (_, before: string) => before + escape(value),
      );
    }
  };
  meta("property", ["og:title", "og:image:alt"], title);
  meta("name", ["twitter:title", "twitter:image:alt"], title);
  meta("name", ["description", "twitter:description"], description);
  meta("property", ["og:description"], description);
  if (missing) return out;

  const page = `${origin}${subject.path}`;
  const image = `${api}/api/${subject.kind === "repository" ? "repos" : "users"}${subject.path}/og.png`;
  meta("property", ["og:url"], page);
  meta("property", ["og:image", "og:image:url", "og:image:secure_url"], image);
  meta("name", ["twitter:image"], image);
  return out
    .replace(/(<link rel="canonical" href=")[^"]*/, (_, before: string) => before + escape(page))
    .replace(
      /(<link rel="alternate" type="text\/markdown" href=")[^"]*/,
      (_, before: string) => `${before}${api}/api/md${escape(subject.path)}`,
    );
}

/** The same header as `RepoHero`, so nothing moves when the script takes over. */
function section(
  subject: Subject,
  { lead, figures, api, missing }: Pick<Text, "lead" | "figures"> & { api: string; missing: boolean },
): string {
  const name = escape(subject.name);
  const rows = figures.map(
    ({ label, value }) =>
      `<div class="flex items-baseline gap-2.5"><dt class="${FIELD}">${escape(label)}</dt>` +
      `<dd class="font-draft text-[1.25rem] leading-none tabular-nums text-ink">${escape(value)}</dd></div>`,
  );
  const link = (href: string, words: string) =>
    `<li><a href="${escape(href)}" class="${PROSE_LINK} text-ink">${words}</a></li>`;
  const data = `${api}/api/repos${subject.path}`;
  const links = missing
    ? []
    : subject.kind === "repository"
      ? [
          link(`${subject.path}.md`, "The whole report as Markdown"),
          link(`${data}/stars.json`, "Star history by day as JSON"),
          link(`${data}/chart.svg`, "Star history chart as SVG"),
          link(`${data}/health.json`, "Repository health as JSON"),
          link(`https://github.com${subject.path}`, `${name} on GitHub`),
        ]
      : [
          link(`${subject.path}.md`, "The whole report as Markdown"),
          link(`https://github.com${subject.path}`, `${name} on GitHub`),
        ];
  return (
    `<section id="live-summary"><h1 class="${TITLE} break-words">${name}</h1>` +
    (lead ? `<p class="${BODY} ${MEASURE} mt-3">${escape(lead)}</p>` : "") +
    (rows.length > 0
      ? `<dl class="mt-5 flex min-h-7 flex-wrap items-baseline gap-x-8 gap-y-2">${rows.join("")}</dl>`
      : "") +
    (links.length > 0 ? `<ul role="list" class="${BODY} mt-6 space-y-1">${links.join("")}</ul>` : "") +
    "</section>"
  );
}
