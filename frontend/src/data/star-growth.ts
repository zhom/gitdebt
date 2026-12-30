/**
 * The numbers behind `/research/github-star-statistics`.
 *
 * Every public repository with 1,000 or more stars whose daily star history
 * gitdebt holds complete, read once from the production database. A milestone
 * is the first day on which the running total of current stars reaches it.
 */

export const STAR_GROWTH = {
  collected: "2026-12-29",
  repositories: 3607,
  onGitHub: { min1000: 67813, min10000: 5947 },
  /** Public repositories on all of GitHub with at least so many stars. */
  tiers: [
    { stars: 10, repositories: 3016317 },
    { stars: 100, repositories: 503625 },
    { stars: 1000, repositories: 67813 },
    { stars: 10000, repositories: 5947 },
    { stars: 50000, repositories: 557 },
    { stars: 100000, repositories: 152 },
  ],
  to1000: { count: 3607, p25: 37, median: 237, p75: 856, week: 458, month: 835, year: 2063 },
  to10000: { count: 1464, p25: 132, median: 563, p75: 1351, week: 58, month: 139, year: 602 },
  /** Only repositories that are at least a year old, so each had the same time. */
  firstYear: [
    { created: "2008 to 2016", reached: 374, median: 78, month: 139 },
    { created: "2017 to 2020", reached: 441, median: 82, month: 147 },
    { created: "2021 to 2023", reached: 330, median: 71, month: 107 },
    { created: "2024 and 2025", reached: 502, median: 60, month: 186 },
  ],
  /** Share of all stars that came in the busiest seven days, in percent. */
  busiestWeek: [
    { stars: "1,000 to 4,999", count: 1609, p25: 2.6, median: 7.9, p75: 23.4 },
    { stars: "5,000 to 9,999", count: 534, p25: 2.5, median: 9.7, p75: 24.5 },
    { stars: "10,000 to 49,999", count: 924, p25: 3.3, median: 8.9, p75: 20.0 },
    { stars: "50,000 and more", count: 540, p25: 2.3, median: 5.2, p75: 11.6 },
  ],
  busiestWeekAll: { p25: 2.7, median: 7.7, p75: 20.5, half: 232 },
} as const;
