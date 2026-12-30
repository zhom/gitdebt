/**
 * Stars gained in 2026, for `/research/fastest-growing-github-repositories-2026`.
 *
 * Every repository with 3,000 or more stars that gitdebt tracks, summed once
 * from the daily star history in the production database. A gain counts the
 * people who starred the repository in the period and still do.
 */

export type YearGain = {
  repo: string;
  /** Total stars at the end of the period. */
  stars: number;
  /** Creation month, `YYYY-MM`. */
  created: string;
  gained: number;
  language: string | null;
};

export const GROWTH_2026: {
  from: string;
  to: string;
  repositories: number;
  gained10k: { all: number; created2026: number };
  gained100k: { all: number; created2026: number };
  fastest: readonly YearGain[];
  older: readonly YearGain[];
  byLanguage: readonly YearGain[];
} = {
  from: "2026-01-01",
  to: "2026-12-29",
  repositories: 2486,
  gained10k: { all: 527, created2026: 211 },
  gained100k: { all: 43, created2026: 23 },
  fastest: [
    { repo: "morluto/rea", stars: 515790, created: "2026-04", gained: 515790, language: "TypeScript" },
    { repo: "openclaw/openclaw", stars: 397033, created: "2025-11", gained: 396146, language: "TypeScript" },
    { repo: "mattpocock/skills", stars: 360682, created: "2026-02", gained: 360682, language: "Shell" },
    { repo: "obra/superpowers", stars: 345547, created: "2025-10", gained: 333094, language: "Shell" },
    { repo: "affaan-m/ecc", stars: 331883, created: "2026-01", gained: 331882, language: "JavaScript" },
    { repo: "deepseek-ai/deepseek-harness", stars: 302497, created: "2026-08", gained: 302497, language: "TypeScript" },
    { repo: "nousresearch/hermes-agent", stars: 277680, created: "2025-07", gained: 277243, language: "Python" },
    { repo: "multica-ai/andrej-karpathy-skills", stars: 243907, created: "2026-01", gained: 243907, language: null },
    { repo: "stablyai/orca", stars: 223718, created: "2026-03", gained: 223718, language: "TypeScript" },
    { repo: "dietrichgebert/ponytail", stars: 222013, created: "2026-06", gained: 222013, language: "JavaScript" },
    { repo: "anomalyco/opencode", stars: 237699, created: "2025-04", gained: 194602, language: "Rust" },
    { repo: "ultraworkers/claw-code", stars: 194017, created: "2026-03", gained: 194017, language: "Rust" },
    { repo: "anthropics/skills", stars: 213599, created: "2025-09", gained: 183504, language: "Python" },
    { repo: "msitarzewski/agency-agents", stars: 178928, created: "2025-10", gained: 178106, language: "Shell" },
    { repo: "nextlevelbuilder/ui-ux-pro-max-skill", stars: 175724, created: "2025-11", gained: 173220, language: "Python" },
    { repo: "graphify-labs/graphify", stars: 166153, created: "2026-04", gained: 166153, language: "Python" },
    { repo: "farion1231/cc-switch", stars: 165004, created: "2025-08", gained: 157066, language: "Rust" },
    { repo: "firecrawl/firecrawl", stars: 225440, created: "2024-04", gained: 155694, language: "TypeScript" },
    { repo: "voltagent/awesome-design-md", stars: 148631, created: "2026-03", gained: 148631, language: null },
    { repo: "garrytan/gstack", stars: 146304, created: "2026-03", gained: 146304, language: "TypeScript" },
    { repo: "sindresorhus/awesome", stars: 560806, created: "2014-07", gained: 141307, language: null },
    { repo: "debpalash/voicestudio", stars: 137752, created: "2026-04", gained: 137752, language: "Python" },
    { repo: "leonxlnx/taste-skill", stars: 134994, created: "2026-02", gained: 134994, language: "JavaScript" },
    { repo: "pbakaus/impeccable", stars: 133166, created: "2025-11", gained: 133166, language: "Rust" },
    { repo: "panniantong/agent-reach", stars: 130324, created: "2026-02", gained: 130324, language: "Python" },
  ],
  /** Created before 2025. */
  older: [
    { repo: "firecrawl/firecrawl", stars: 225440, created: "2024-04", gained: 155694, language: "TypeScript" },
    { repo: "sindresorhus/awesome", stars: 560806, created: "2014-07", gained: 141307, language: null },
    { repo: "codecrafters-io/build-your-own-x", stars: 572014, created: "2018-05", gained: 128648, language: "Markdown" },
    { repo: "public-apis/public-apis", stars: 507212, created: "2016-03", gained: 124830, language: "Python" },
    { repo: "microsoft/markitdown", stars: 205389, created: "2024-11", gained: 122675, language: "Python" },
    { repo: "tauricresearch/tradingagents", stars: 127899, created: "2024-12", gained: 101533, language: "TypeScript" },
    { repo: "awesome-selfhosted/awesome-selfhosted", stars: 351278, created: "2015-06", gained: 89412, language: null },
    { repo: "yt-dlp/yt-dlp", stars: 219399, created: "2020-10", gained: 82023, language: "Python" },
    { repo: "trimstray/the-book-of-secret-knowledge", stars: 270011, created: "2018-06", gained: 72368, language: null },
    { repo: "vinta/awesome-python", stars: 343447, created: "2014-06", gained: 72092, language: "Python" },
    { repo: "521xueweihan/hellogithub", stars: 199493, created: "2016-05", gained: 63272, language: "Python" },
    { repo: "remotion-dev/remotion", stars: 82359, created: "2020-06", gained: 57619, language: "TypeScript" },
    { repo: "comfy-org/comfyui", stars: 153867, created: "2023-01", gained: 57428, language: "Python" },
    { repo: "n8n-io/n8n", stars: 216004, created: "2019-06", gained: 55898, language: "TypeScript" },
    { repo: "donnemartin/system-design-primer", stars: 382024, created: "2017-02", gained: 55692, language: "Python" },
  ],
  byLanguage: [
    { repo: "morluto/rea", stars: 515790, created: "2026-04", gained: 515790, language: "TypeScript" },
    { repo: "mattpocock/skills", stars: 360682, created: "2026-02", gained: 360682, language: "Shell" },
    { repo: "affaan-m/ecc", stars: 331883, created: "2026-01", gained: 331882, language: "JavaScript" },
    { repo: "nousresearch/hermes-agent", stars: 277680, created: "2025-07", gained: 277243, language: "Python" },
    { repo: "anomalyco/opencode", stars: 237699, created: "2025-04", gained: 194602, language: "Rust" },
    { repo: "juliusbrussee/caveman", stars: 129446, created: "2026-04", gained: 129446, language: "Go" },
    { repo: "niko1221/strata", stars: 71345, created: "2026-09", gained: 71345, language: "C++" },
    { repo: "justvugg/colibri", stars: 57979, created: "2026-07", gained: 57979, language: "C" },
    { repo: "nationalsecurityagency/ghidra", stars: 104324, created: "2019-03", gained: 42209, language: "Java" },
    { repo: "knifelemon/filee", stars: 40852, created: "2026-09", gained: 40852, language: "C#" },
    { repo: "vorssaint/vorssaint-utils", stars: 40477, created: "2026-06", gained: 40477, language: "Swift" },
    { repo: "metacubex/clashmetaforandroid", stars: 52597, created: "2022-06", gained: 22137, language: "Kotlin" },
  ],
};
