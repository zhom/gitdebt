/**
 * The blog's topics. An external publisher writes the articles, so a post's
 * topic comes from its slug: the first rule that matches wins, and a post that
 * no rule names is about star history.
 */

export type BlogTopic = {
  id: string;
  name: string;
  intro: string;
  /** The page on gitdebt that does the job these articles describe. */
  tool: { label: string; href: string };
};

export const BLOG_TOPICS = [
  {
    id: "star-history",
    name: "GitHub star history",
    intro: "Where star data comes from, how to read a curve, and what a jump or a drop means.",
    tool: { label: "Look up a repository", href: "/" },
  },
  {
    id: "readme",
    name: "README charts, badges and images",
    intro: "Star charts, cards and badges as image links, in light and dark.",
    tool: { label: "Make a README badge", href: "/badges" },
  },
  {
    id: "maintenance",
    name: "Repository maintenance",
    intro: "Checks to make on a dependency before you adopt it, from commits and contributors.",
    tool: { label: "Check a repository", href: "/" },
  },
  {
    id: "compare",
    name: "Repository comparisons",
    intro: "Projects of different ages and sizes, side by side on the same scale.",
    tool: { label: "Compare repositories", href: "/compare" },
  },
  {
    id: "metrics",
    name: "Git and package metrics",
    intro: "Commits, lines of code, churn and downloads: how to count them and where they mislead.",
    tool: { label: "See the leaderboard", href: "/leaderboard" },
  },
] as const satisfies readonly BlogTopic[];

export type BlogTopicId = (typeof BLOG_TOPICS)[number]["id"];

const RULES: readonly (readonly [RegExp, BlogTopicId])[] = [
  [/download/, "metrics"],
  [/readme|badge|card|embed|chart-maker|gif|social-preview/, "readme"],
  [/(^|-)(vs|compare|alternatives)(-|$)/, "compare"],
  [/maintain|maintenance|health|abandoned|inactive|dependency|activity-check|bus-factor/, "maintenance"],
  [/churn|commit|lines-of-code|language|todo|debt|insights|revisited|analytics/, "metrics"],
];

export function blogTopicId(slug: string): BlogTopicId {
  return RULES.find(([pattern]) => pattern.test(slug))?.[1] ?? "star-history";
}

export function blogTopic(slug: string): BlogTopic {
  const id = blogTopicId(slug);
  return BLOG_TOPICS.find((topic) => topic.id === id) ?? BLOG_TOPICS[0];
}
