/**
 * Words no repository surface may letter.
 *
 * A maintainer links gitdebt from their own README, so every reading, badge,
 * chart and caption about a repository states facts in a neutral or positive
 * frame. A fact that can only read as a decline or a risk is left out for
 * that repository instead. Tests feed each surface the least favourable input
 * they can and assert that none of these words come back. The backend keeps
 * its own list in `backend/src/safe_copy.rs`.
 */

/** Lowercase words and phrases, matched on word boundaries. */
export const BANNED_WORDS: readonly string[] = [
  "abandoned",
  "below its lifetime pace",
  "below lifetime pace",
  "bus factor",
  "cooling",
  "dead",
  "decline",
  "declining",
  "dormant",
  "dying",
  "firefighting",
  "inactive",
  "losing",
  "not earned",
  "piling",
  "quiet",
  "repair-heavy",
  "risk",
  "risky",
  "shrinking",
  "slowdown",
  "slower",
  "slowing",
  "solo",
  "stale",
  "went quiet",
];

const escape = (word: string) => word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** Every banned word that `text` contains, in list order. */
export function bannedWords(text: string): string[] {
  const lower = text.toLowerCase();
  return BANNED_WORDS.filter((word) =>
    new RegExp(`(?<![\\p{L}\\p{N}])${escape(word)}(?![\\p{L}\\p{N}])`, "u").test(
      lower,
    ),
  );
}
