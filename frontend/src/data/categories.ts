/**
 * Curated comparison categories — the source of truth for the
 * programmatic /compare/{category} pages.
 *
 * Editorial rules (from the SEO spec):
 * - Quality over quantity: a small, deliberate set of categories with
 *   4–8 genuinely popular member repos each. Never auto-generate more.
 * - `intro` is HAND-WRITTEN per category (unique crawlable text — the
 *   anti-thin-page requirement). Do not template it.
 * - Member slugs are lowercase `owner/repo` (the cache + CDN convention).
 * - Framing is celebratory and factual. Rankings are of repos by public
 *   star timestamps — never anything about accounts.
 *
 * The array order is semantic: neighboring categories are topically
 * close, so `relatedCategories` (prev/next neighbors) yields sensible
 * cross-links without a separate curation table.
 */

export type Category = {
  /** URL slug under /compare/. Lowercase, hyphenated. */
  slug: string;
  /** Display name, e.g. "React frameworks". */
  name: string;
  /** One-line summary for hubs, link lists, and meta descriptions. */
  short: string;
  /** Hand-written intro paragraph. Unique per category — never templated. */
  intro: string;
  /** Ordered member repos (owner/repo, lowercase). 4–8 entries. */
  repos: string[];
};

export const CATEGORIES: Category[] = [
  {
    slug: "frontend-frameworks",
    name: "Frontend frameworks",
    short: "React, Vue, Svelte, Angular, Solid and Preact compared.",
    intro:
      "Vue's star curve climbed fast in the late 2010s, and React's is the one that newer frameworks get compared with. Svelte and Solid drop the virtual DOM. Where two lines cross, look for a shift in adoption around that date.",
    repos: [
      "facebook/react",
      "vuejs/vue",
      "sveltejs/svelte",
      "angular/angular",
      "solidjs/solid",
      "preactjs/preact",
    ],
  },
  {
    slug: "react-frameworks",
    name: "React meta-frameworks",
    short: "Next.js, React Router, Gatsby, Redwood and Expo compared.",
    intro:
      "Next.js has the most stars of the five. React Router has been the default routing layer for a decade and grows steadily. Gatsby dates from the static-site era, and Expo's curve follows React Native as it became mainstream.",
    repos: [
      "vercel/next.js",
      "remix-run/react-router",
      "gatsbyjs/gatsby",
      "redwoodjs/redwood",
      "expo/expo",
    ],
  },
  {
    slug: "static-site-generators",
    name: "Static site generators",
    short: "Astro, Hugo, Eleventy, Jekyll, Zola and Hexo growth compared.",
    intro:
      "Jekyll's early growth dates from the GitHub Pages era. Hugo, a single fast binary, has climbed steadily, and Astro took off with its islands architecture.",
    repos: [
      "withastro/astro",
      "gohugoio/hugo",
      "11ty/eleventy",
      "jekyll/jekyll",
      "getzola/zola",
      "hexojs/hexo",
    ],
  },
  {
    slug: "css-frameworks",
    name: "CSS frameworks",
    short: "Tailwind CSS, Bootstrap, Bulma, UnoCSS and Pico compared.",
    intro:
      "Bootstrap's curve starts early and led CSS frameworks for a decade. Tailwind's utility-first approach looked contrarian in 2019 and was mainstream by 2022, and the chart shows where the two lines cross. Bulma, UnoCSS and Pico each have their own niche.",
    repos: [
      "tailwindlabs/tailwindcss",
      "twbs/bootstrap",
      "jgthms/bulma",
      "unocss/unocss",
      "picocss/pico",
    ],
  },
  {
    slug: "build-tools",
    name: "JavaScript build tools",
    short: "Vite, webpack, esbuild, Rollup, SWC and Oxc compared.",
    intro:
      "webpack was the default bundler for years. esbuild then showed that builds could be two orders of magnitude faster, and Vite built its developer experience on that speed: its star curve since 2021 is among the steepest of any devtool. SWC and Oxc are written in Rust, and their recent growth says more than their totals.",
    repos: [
      "vitejs/vite",
      "webpack/webpack",
      "evanw/esbuild",
      "rollup/rollup",
      "swc-project/swc",
      "oxc-project/oxc",
    ],
  },
  {
    slug: "js-runtimes",
    name: "JavaScript runtimes",
    short: "Node.js, Deno, Bun and QuickJS compared.",
    intro:
      "Node.js brought JavaScript to the server and had a decade without a rival. Deno came from Node's own creator with a security-first design, and Bun's first months of stars were among the fastest climbs on GitHub for infrastructure software. Node.js leads on total stars, and the race is closer on recent growth.",
    repos: [
      "nodejs/node",
      "denoland/deno",
      "oven-sh/bun",
      "quickjs-ng/quickjs",
    ],
  },
  {
    slug: "orms-typescript",
    name: "TypeScript ORMs",
    short: "Prisma, Drizzle, TypeORM, Sequelize, MikroORM and Knex.",
    intro:
      "Sequelize and Knex date from the callback and promise eras of Node. TypeORM uses decorators, Prisma is schema-first, and Drizzle stays close to SQL and is growing fast now. Compare the recent slopes of Drizzle and Prisma.",
    repos: [
      "prisma/prisma",
      "drizzle-team/drizzle-orm",
      "typeorm/typeorm",
      "sequelize/sequelize",
      "mikro-orm/mikro-orm",
      "knex/knex",
    ],
  },
  {
    slug: "python-web-frameworks",
    name: "Python web frameworks",
    short: "Django, Flask, FastAPI, Starlette, Litestar and Tornado.",
    intro:
      "Django includes everything and Flask is a micro-framework, and for a decade most Python web projects used one of them. FastAPI added async, type hints and automatic OpenAPI docs in one package, and caught up in stars with frameworks fifteen years older. Starlette, the engine under FastAPI, and Litestar show where the async stack is going.",
    repos: [
      "django/django",
      "pallets/flask",
      "fastapi/fastapi",
      "encode/starlette",
      "litestar-org/litestar",
      "tornadoweb/tornado",
    ],
  },
  {
    slug: "python-data-tools",
    name: "Python data tools",
    short: "pandas, Polars, NumPy, Dask and Arrow compared.",
    intro:
      "NumPy and pandas are under nearly every Python data stack, and their curves are long and steady. Polars, a DataFrame library with a Rust core, has grown quickly since 2022. Arrow covers the memory format and Dask covers distributed work.",
    repos: [
      "pandas-dev/pandas",
      "pola-rs/polars",
      "numpy/numpy",
      "dask/dask",
      "apache/arrow",
    ],
  },
  {
    slug: "rust-web-frameworks",
    name: "Rust web frameworks",
    short: "Axum, Actix Web, Rocket, warp, Poem and Salvo compared.",
    intro:
      "Actix Web led early on its benchmark results, and Rocket put ergonomics first. Axum comes from the Tokio team and became the community default soon after its release. The slopes since 2021 show that shift.",
    repos: [
      "tokio-rs/axum",
      "actix/actix-web",
      "rwf2/rocket",
      "seanmonstar/warp",
      "poem-web/poem",
      "salvo-rs/salvo",
    ],
  },
  {
    slug: "code-editors",
    name: "Code editors",
    short: "VS Code, Neovim, Vim, Zed and Helix compared.",
    intro:
      "VS Code has more stars than any other open-source editor. Neovim has outgrown Vim, the project it forked from. Helix is a newer modal editor, and Zed's launch is one of the sharpest spikes in this category.",
    repos: [
      "microsoft/vscode",
      "neovim/neovim",
      "vim/vim",
      "zed-industries/zed",
      "helix-editor/helix",
    ],
  },
  {
    slug: "terminal-tools",
    name: "Terminals & multiplexers",
    short: "Alacritty, kitty, WezTerm, Ghostty, Zellij and tmux.",
    intro:
      "Alacritty and kitty started the generation of GPU-accelerated terminals, and WezTerm built a following among power users. Ghostty was in private beta for years, so its 2024 release shows as an almost vertical line. Among the multiplexers, tmux has grown steadily for a decade and Zellij is the newer project.",
    repos: [
      "alacritty/alacritty",
      "kovidgoyal/kitty",
      "wez/wezterm",
      "ghostty-org/ghostty",
      "zellij-org/zellij",
      "tmux/tmux",
      "microsoft/terminal",
    ],
  },
  {
    slug: "ai-coding-tools",
    name: "AI coding tools",
    short: "Aider, Cline, Continue, OpenHands, Gemini CLI and Codex.",
    intro:
      "Open-source AI coding tools have grown faster in the 2020s than any other category on GitHub. Aider works in the terminal, Cline and Continue work in the editor, and OpenHands aims at autonomous software work. Gemini CLI and Codex come from the model labs. The leader changes by the quarter, so read recent growth before totals.",
    repos: [
      "aider-ai/aider",
      "cline/cline",
      "continuedev/continue",
      "all-hands-ai/openhands",
      "google-gemini/gemini-cli",
      "openai/codex",
    ],
  },
  {
    slug: "llm-inference",
    name: "LLM inference engines",
    short: "llama.cpp, vLLM, Ollama, SGLang and TGI serving stacks.",
    intro:
      "Running a large language model yourself went from a research experiment to a routine task in about two years. llama.cpp showed that strong models can run on a laptop, and Ollama put that behind a one-line install. vLLM and SGLang compete on GPU serving throughput.",
    repos: [
      "ggml-org/llama.cpp",
      "vllm-project/vllm",
      "ollama/ollama",
      "sgl-project/sglang",
      "huggingface/text-generation-inference",
    ],
  },
  {
    slug: "vector-databases",
    name: "Vector databases",
    short: "Qdrant, Milvus, Weaviate, Chroma, FAISS and pgvector.",
    intro:
      "Vector search became core infrastructure when retrieval-augmented generation became a common LLM design, and every curve here bends upward in 2022 and 2023. Chroma grew from zero together with LangChain, Qdrant and Weaviate kept growing after that wave, and pgvector adds vector search to the Postgres you already run.",
    repos: [
      "qdrant/qdrant",
      "milvus-io/milvus",
      "weaviate/weaviate",
      "chroma-core/chroma",
      "facebookresearch/faiss",
      "pgvector/pgvector",
    ],
  },
  {
    slug: "sql-databases",
    name: "Open-source SQL databases",
    short: "Postgres, MySQL, SQLite, MariaDB, CockroachDB, DuckDB, ClickHouse.",
    intro:
      "Several of these databases are decades older than their GitHub repositories. Postgres and SQLite are mirrors that joined GitHub late, so their star counts understate how widely they are used. DuckDB, which runs analytics in-process, and ClickHouse, a columnar database, show the fast growth of newer projects.",
    repos: [
      "postgres/postgres",
      "mysql/mysql-server",
      "sqlite/sqlite",
      "mariadb/server",
      "cockroachdb/cockroach",
      "duckdb/duckdb",
      "clickhouse/clickhouse",
    ],
  },
  {
    slug: "message-queues",
    name: "Message queues & streaming",
    short: "Kafka, RabbitMQ, NATS, Pulsar and Redpanda compared.",
    intro:
      "Kafka has a long, steady climb, and RabbitMQ is the pragmatic default. NATS grows on being small and fast, and Redpanda offers Kafka compatibility without the JVM. Infrastructure curves move slower than devtool curves, so check what happened at any sudden change of slope.",
    repos: [
      "apache/kafka",
      "rabbitmq/rabbitmq-server",
      "nats-io/nats-server",
      "apache/pulsar",
      "redpanda-data/redpanda",
    ],
  },
  {
    slug: "container-platforms",
    name: "Container platforms",
    short: "Kubernetes, Compose, k3s, Nomad, Rancher and Podman.",
    intro:
      "Kubernetes is the standard for container orchestration, and k3s and Rancher build on it for small clusters and for managing them. Docker Compose is the tool many developers use every day, Podman runs containers without a daemon, and Nomad keeps a loyal base outside Kubernetes. Compare the curve of Compose, a developer tool, with that of Kubernetes, a platform.",
    repos: [
      "kubernetes/kubernetes",
      "docker/compose",
      "k3s-io/k3s",
      "hashicorp/nomad",
      "rancher/rancher",
      "containers/podman",
    ],
  },
  {
    slug: "observability",
    name: "Monitoring & observability",
    short: "Grafana, Prometheus, Netdata, SigNoz, VictoriaMetrics, OTel.",
    intro:
      "Grafana and Prometheus are the usual pair for dashboards and metrics. Netdata needs no configuration and suits single nodes. SigNoz is an all-in-one tracing tool, and VictoriaMetrics is built for efficiency. The OpenTelemetry collector grows as the industry settles on one wire format.",
    repos: [
      "grafana/grafana",
      "prometheus/prometheus",
      "netdata/netdata",
      "signoz/signoz",
      "victoriametrics/victoriametrics",
      "open-telemetry/opentelemetry-collector",
    ],
  },
  {
    slug: "self-hosted-analytics",
    name: "Self-hosted analytics",
    short: "Plausible, Umami, PostHog, Matomo and Ackee compared.",
    intro:
      "Privacy regulation and cookie banners created demand for self-hosted analytics. Plausible and Umami both turn upward around 2020, when many sites looked for an alternative to Google Analytics. PostHog grew into a full product-analytics suite, and Matomo has fifteen years of steady open-source development.",
    repos: [
      "plausible/analytics",
      "umami-software/umami",
      "posthog/posthog",
      "matomo-org/matomo",
      "electerious/ackee",
    ],
  },
  {
    slug: "game-engines",
    name: "Open-source game engines",
    short: "Godot, Bevy, libGDX, Defold and O3DE star history.",
    intro:
      "Godot grew steadily for years and then accelerated each time a commercial engine gave developers a reason to look around. Bevy, written in Rust, has a steep curve for an engine that is still before 1.0. libGDX, Defold and O3DE each have their own niche.",
    repos: [
      "godotengine/godot",
      "bevyengine/bevy",
      "libgdx/libgdx",
      "defold/defold",
      "o3de/o3de",
    ],
  },
];

export type CategoryGroup = {
  name: string;
  description: string;
  categories: Category[];
};

export const CATEGORY_GROUPS: CategoryGroup[] = [
  {
    name: "Web development",
    description: "Frameworks, runtimes, styling, build tools and data access.",
    categories: CATEGORIES.slice(0, 7),
  },
  {
    name: "Developer ecosystems",
    description: "Language stacks, editors, terminals, AI tools and game engines.",
    categories: [...CATEGORIES.slice(7, 14), CATEGORIES[20]],
  },
  {
    name: "Data & infrastructure",
    description: "Databases, messaging, containers, observability and analytics.",
    categories: CATEGORIES.slice(14, 20),
  },
];

/** Look up a category by slug (exact, lowercase). */
export function getCategory(slug: string): Category | undefined {
  return CATEGORIES.find((c) => c.slug === slug);
}

/** All categories containing the given repo slug (lowercase owner/repo). */
export function categoriesForRepo(repoSlug: string): Category[] {
  const slug = repoSlug.toLowerCase();
  return CATEGORIES.filter((c) => c.repos.includes(slug));
}

/**
 * Deterministic related categories: the nearest neighbors in the curated
 * array (which is ordered so adjacency ≈ topical closeness). Alternates
 * next/prev so links spread both directions; wraps around the ends.
 */
export function relatedCategories(cat: Category, count = 4): Category[] {
  const i = CATEGORIES.findIndex((c) => c.slug === cat.slug);
  if (i === -1) return [];
  const out: Category[] = [];
  const n = CATEGORIES.length;
  for (let step = 1; out.length < Math.min(count, n - 1); step++) {
    const next = CATEGORIES[(i + step) % n];
    if (next.slug !== cat.slug && !out.includes(next)) out.push(next);
    if (out.length >= Math.min(count, n - 1)) break;
    const prev = CATEGORIES[(i - step + n * step) % n];
    if (prev.slug !== cat.slug && !out.includes(prev)) out.push(prev);
  }
  return out;
}

/**
 * Related repos for a repo page: members of the categories this repo
 * belongs to, self excluded, order-preserving and deduped. Empty when the
 * repo isn't in any curated category (callers fall back to a generic
 * popular set).
 */
export function relatedRepos(repoSlug: string, count = 6): string[] {
  const slug = repoSlug.toLowerCase();
  const out: string[] = [];
  for (const cat of categoriesForRepo(slug)) {
    for (const member of cat.repos) {
      if (member !== slug && !out.includes(member)) out.push(member);
      if (out.length >= count) return out;
    }
  }
  return out;
}

const STATIC_PAIRS = new Set(
  CATEGORIES.flatMap((category) =>
    category.repos.flatMap((first, i) =>
      category.repos.slice(i + 1).map((second) => [first, second].sort().join("/")),
    ),
  ),
);

/**
 * Where a comparison of two repositories lives. Only pairs inside one curated
 * category have a page, at the sorted path. Every other pair opens in the
 * comparison builder, because its `/vs/` address answers 404.
 */
export function comparisonHref(first: string, second: string): string {
  const pair = [first.toLowerCase(), second.toLowerCase()].sort();
  const key = pair.join("/");
  return STATIC_PAIRS.has(key)
    ? `/vs/${key}`
    : `/compare?repos=${encodeURIComponent(pair.join(","))}`;
}
