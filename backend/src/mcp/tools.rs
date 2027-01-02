//! The tools as a client lists them: names, descriptions, schemas, hints.
//!
//! `mcp-evals/prompts.json` tests what a model picks from these words. Run it
//! after each change of a name, a description, a schema or the instructions.

use serde_json::{Value, json};

use super::{MAX_BOARD_ROWS, MAX_COMPARED, MAX_PROFILE_ROWS};

/// Complete in the first 512 characters, because some clients show no more.
pub(super) const INSTRUCTIONS: &str = "gitdebt knows public GitHub repositories: stars by day, growth, commits, \
contributors, rankings, and the totals of a user or organization. It also makes star charts, badges, cards and \
contributor tiles for a README, and finds README images that no longer load. One repository: get_repository_report. \
Several: compare_repositories. An image for a README or profile: get_readme_images. It has no issues, pull requests, \
releases, licenses, downloads, security notices, private code or names of stargazers.\n\n\
A missing figure is not a zero. Give the person the gitdebt.com link from the answer. Docs: https://gitdebt.com/docs.md";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    RepositoryReport,
    StarHistory,
    CompareRepositories,
    Profile,
    Leaderboard,
    ReadmeImages,
    CheckReadme,
}

impl Tool {
    pub(super) const ALL: [Self; 7] = [
        Self::RepositoryReport,
        Self::StarHistory,
        Self::CompareRepositories,
        Self::Profile,
        Self::Leaderboard,
        Self::ReadmeImages,
        Self::CheckReadme,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::RepositoryReport => "get_repository_report",
            Self::StarHistory => "get_star_history",
            Self::CompareRepositories => "compare_repositories",
            Self::Profile => "get_profile",
            Self::Leaderboard => "get_leaderboard",
            Self::ReadmeImages => "get_readme_images",
            Self::CheckReadme => "check_readme",
        }
    }

    pub(super) fn describe(self) -> Value {
        let repository = json!({
            "type": "string",
            "description": "OWNER/REPO, a GitHub address, or a package as npm:NAME, pypi:NAME, cargo:NAME, go:PATH. Example: vitejs/vite",
        });
        let day = |text: &str| json!({ "type": "string", "description": format!("{text}, as YYYY-MM-DD, YYYY-MM or YYYY") });
        let (title, description, properties, required) = match self {
            Self::RepositoryReport => (
                "Repository report",
                "Facts about one public GitHub repository: stars, growth in the last 7 to 365 days, star milestones, commits in the last 90 days and in the 90 before, last commit, contributors, most changed file. Answers if a project is popular and if people still work on it. For several repositories use compare_repositories.",
                json!({ "repository": repository }),
                json!(["repository"]),
            ),
            Self::StarHistory => (
                "Star history",
                "The stars of one public GitHub repository as numbers over time: the total and the stars gained in each day, week, month or year, or the total on one date. For a picture in a README use get_readme_images.",
                json!({
                    "repository": repository,
                    "interval": {
                        "type": "string",
                        "enum": ["day", "week", "month", "year"],
                        "description": "One row for each. Default: day for up to 62 days, else month",
                    },
                    "from": day("First date, included"),
                    "to": day("Last date, included"),
                }),
                json!(["repository"]),
            ),
            Self::CompareRepositories => (
                "Compare repositories",
                "Two to eight public GitHub repositories in one table: stars, stars gained in 30, 90 and 365 days, commits in 90 days, last commit, contributors. Links to one chart with all star curves. Answers which project is more popular, grows faster or, as far as commits show, is better maintained.",
                json!({
                    "repositories": {
                        "type": "array",
                        "items": repository,
                        "minItems": 2,
                        "maxItems": MAX_COMPARED,
                        "description": "The repositories or packages to compare",
                    },
                    "date": day("Adds the stars that each one had at the end of this past date"),
                }),
                json!(["repositories"]),
            ),
            Self::Profile => (
                "GitHub profile",
                "One GitHub user or organization: the stars of its public repositories together, its most starred repositories, and the commits of a user. For images on a profile page use get_readme_images.",
                json!({
                    "login": { "type": "string", "description": "The GitHub login or the address of the profile. Example: vercel" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_PROFILE_ROWS, "default": 10, "description": "Rows in the list, the most starred repositories first" },
                }),
                json!(["login"]),
            ),
            Self::Leaderboard => (
                "Repository leaderboard",
                "Public GitHub repositories ranked by total stars, or by stars gained in the last 1, 7, 30 or 365 days (trending). Filters: language, owner and age. The ranking is the one of now: for a past date use compare_repositories.",
                json!({
                    "rank_by": {
                        "type": "string",
                        "enum": ["stars", "stars_gained"],
                        "description": "Default: stars_gained when `days` is given, else stars",
                    },
                    "days": { "type": "integer", "enum": [1, 7, 30, 365], "default": 7, "description": "Period of the stars gained" },
                    "language": { "type": "string", "description": "Main language, as GitHub writes it. Example: Rust" },
                    "owner": { "type": "string", "description": "Only repositories of this login" },
                    "created_within_days": { "type": "integer", "enum": [90, 365], "description": "Only repositories younger than this" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_BOARD_ROWS, "default": 20, "description": "Rows in one answer" },
                    "page": { "type": "integer", "minimum": 1, "default": 1, "description": "The next rows, with the same filters" },
                }),
                json!([]),
            ),
            Self::ReadmeImages => (
                "README images",
                "Snippets to paste in a README or web page: star history chart, badges for stars and rank, repository card, contributor tiles, commit and language charts. They need no token and no GitHub Action. For a project give `repository`, for a GitHub profile page give `login`. To find images that no longer load use check_readme.",
                json!({
                    "repository": repository,
                    "login": { "type": "string", "description": "GitHub login, for the README of a profile" },
                    "image": { "type": "string", "description": "The id of an image, or several with commas. Without it: the star chart and the list of ids. Example: chart,badge-metrics" },
                }),
                json!([]),
            ),
            Self::CheckReadme => (
                "Check README images",
                "Finds the images in the README of a public GitHub repository or profile that no longer load. Gives a replacement for each one and the command that applies them. Changes nothing itself.",
                json!({
                    "repository": {
                        "type": "string",
                        "description": "OWNER/REPO or a GitHub address. For the README of a profile, the login",
                    },
                }),
                json!(["repository"]),
            ),
        };
        json!({
            "name": self.name(),
            "title": title,
            "description": description,
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false,
            },
            "annotations": {
                "title": title,
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": true,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_512_characters_of_the_instructions_are_complete() {
        let (first, _) = INSTRUCTIONS.split_once("\n\n").expect("two paragraphs");
        assert!(first.chars().count() <= 512, "{}", first.chars().count());
        for word in first.split_whitespace().filter(|word| word.contains('_')) {
            let name = word.trim_end_matches(['.', ':', ',']);
            assert!(Tool::ALL.iter().any(|tool| tool.name() == name), "{name}");
        }
    }

    #[test]
    fn every_argument_is_described_and_no_schema_is_open() {
        for tool in Tool::ALL.map(Tool::describe) {
            assert_eq!(tool["annotations"]["readOnlyHint"], true);
            let schema = &tool["inputSchema"];
            assert_eq!(schema["additionalProperties"], false);
            let properties = schema["properties"].as_object().expect("properties");
            for (name, property) in properties {
                assert!(property["description"].is_string(), "{tool}: {name}");
            }
            for required in schema["required"].as_array().expect("required") {
                assert!(properties.contains_key(required.as_str().expect("name")));
            }
            let description = tool["description"].as_str().expect("description");
            assert!(description.chars().count() <= 500, "{description}");
        }
    }
}
