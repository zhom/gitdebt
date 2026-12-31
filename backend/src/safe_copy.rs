//! Words no repository surface may letter.
//!
//! A maintainer links gitdebt from their own README, so every reading, badge,
//! chart and report about a repository states facts in a neutral or positive
//! frame. A fact that can only read as a decline or a risk is left out for
//! that repository instead. The one exception is the commit row of the Markdown
//! report, which always gives both windows (`agent_report.rs`). Renderer tests feed each surface the least
//! favourable input they can and assert that none of these words come back.
//! The frontend keeps its own list in `src/lib/safe-copy.ts`.

/// Lowercase words and phrases, matched on word boundaries.
pub const BANNED_WORDS: &[&str] = &[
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

/// Every banned word that `text` contains, in list order.
pub fn banned_words(text: &str) -> Vec<&'static str> {
    let lower = text.to_lowercase();
    BANNED_WORDS
        .iter()
        .copied()
        .filter(|word| contains_word(&lower, word))
        .collect()
}

/// Whether lowercase `haystack` contains lowercase `word` on word boundaries.
pub(crate) fn contains_word(haystack: &str, word: &str) -> bool {
    let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    haystack.match_indices(word).any(|(at, _)| {
        boundary(haystack[..at].chars().next_back())
            && boundary(haystack[at + word.len()..].chars().next())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_whole_words_in_any_case() {
        assert_eq!(banned_words("Bus factor 1"), vec!["bus factor"]);
        assert_eq!(banned_words("Went quiet."), vec!["quiet", "went quiet"]);
        assert_eq!(banned_words("risk: High"), vec!["risk"]);
    }

    #[test]
    fn ignores_words_that_only_contain_a_banned_word() {
        assert!(banned_words("asterisk, solos-free, deadline, quietly").is_empty());
        assert!(banned_words("Top contributors · 12 authors").is_empty());
    }
}
