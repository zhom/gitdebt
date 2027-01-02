//! What a person calls a repository, an account or a day, read into what the
//! data is stored under. Every answer that is built on a guess says so, and
//! every refusal names what to send in its place.

use chrono::{Datelike, Months, NaiveDate};

use super::Refusal;
use crate::agent_markdown::thousands;
use crate::api::{self, ApiState};
use crate::repo_endpoints::is_valid_slug;

/// A repository to answer about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Repository {
    pub(super) owner: String,
    pub(super) repo: String,
    /// How the argument was read, when it was not an `OWNER/REPO`.
    pub(super) read_as: Option<String>,
}

impl Repository {
    pub(super) fn slug(&self) -> String {
        format!("{}/{}", self.owner, self.repo)
    }
}

/// The forms an argument can have, before anything is looked up.
#[derive(Debug, PartialEq, Eq)]
enum Given {
    Repository(String, String),
    Package {
        system: &'static str,
        name: String,
    },
    /// One word: a project that somebody knows by name.
    Name(String),
    Unreadable,
}

/// The pages of the registries, and the registry each one shows.
const PACKAGE_PAGES: [(&str, &str); 8] = [
    ("npmjs.com/package/", "npm"),
    ("pypi.org/project/", "pypi"),
    ("crates.io/crates/", "cargo"),
    ("docs.rs/", "cargo"),
    ("lib.rs/crates/", "cargo"),
    ("pkg.go.dev/", "go"),
    ("rubygems.org/gems/", "rubygems"),
    ("nuget.org/packages/", "nuget"),
];

fn package_system(prefix: &str) -> Option<&'static str> {
    Some(match prefix.to_ascii_lowercase().as_str() {
        "npm" => "npm",
        "pypi" | "pip" => "pypi",
        "cargo" | "crate" | "crates" | "crates.io" => "cargo",
        "go" => "go",
        "maven" => "maven",
        "nuget" => "nuget",
        "rubygems" | "gem" => "rubygems",
        _ => return None,
    })
}

fn without_scheme(given: &str) -> &str {
    let given = given.trim();
    let given = given
        .strip_prefix("https://")
        .or_else(|| given.strip_prefix("http://"))
        .or_else(|| given.strip_prefix("git+https://"))
        .or_else(|| given.strip_prefix("ssh://git@"))
        .unwrap_or(given);
    given.strip_prefix("www.").unwrap_or(given)
}

fn read(given: &str) -> Given {
    let path = without_scheme(given);
    for (page, system) in PACKAGE_PAGES {
        if let Some(rest) = path.strip_prefix(page) {
            let rest = rest.split(['?', '#']).next().unwrap_or_default();
            let parts: Vec<&str> = rest.split('/').filter(|part| !part.is_empty()).collect();
            let name = match parts.as_slice() {
                _ if system == "go" => rest.trim_end_matches('/').to_string(),
                [scope, name, ..] if scope.starts_with('@') => format!("{scope}/{name}"),
                [name, ..] => (*name).to_string(),
                [] => return Given::Unreadable,
            };
            return Given::Package { system, name };
        }
    }
    if let Some((prefix, name)) = path.split_once(':')
        && let Some(system) = package_system(prefix)
        && !name.trim().is_empty()
    {
        return Given::Package {
            system,
            name: name.trim().to_string(),
        };
    }
    // Only npm has names that start with an at sign and hold a slash.
    if path.starts_with('@') && path.contains('/') {
        return Given::Package {
            system: "npm",
            name: path.to_string(),
        };
    }
    let path = path
        .strip_prefix("git@github.com:")
        .or_else(|| path.strip_prefix("github.com/"))
        .or_else(|| path.strip_prefix("gitdebt.com/"))
        .unwrap_or(path);
    let mut parts = path
        .split(['/', '?', '#'])
        .map(str::trim)
        .filter(|part| !part.is_empty());
    let owner = parts.next().unwrap_or_default().to_ascii_lowercase();
    let Some(repo) = parts.next().map(str::to_ascii_lowercase) else {
        return if is_valid_slug(&owner) {
            Given::Name(owner)
        } else {
            Given::Unreadable
        };
    };
    let repo = repo.strip_suffix(".git").unwrap_or(&repo).to_string();
    if is_valid_slug(&owner) && is_valid_slug(&repo) && !api::is_reserved_segment(&owner) {
        Given::Repository(owner, repo)
    } else {
        Given::Unreadable
    }
}

pub(super) async fn repository(state: &ApiState, given: &str) -> Result<Repository, Refusal> {
    match read(given) {
        Given::Repository(owner, repo) => Ok(Repository {
            owner,
            repo,
            read_as: None,
        }),
        Given::Package { system, name } => {
            let found = crate::packages::repository_of(state, system, &name)
                .await
                .map_err(|error| Refusal::from_api(&error))?;
            match found.as_deref().map(read) {
                Some(Given::Repository(owner, repo)) => Ok(Repository {
                    read_as: Some(format!(
                        "The package `{system}:{name}` comes from {owner}/{repo}."
                    )),
                    owner,
                    repo,
                }),
                _ => Err(Refusal::not_found(format!(
                    "The registry names no GitHub repository for the package `{system}:{name}`. \
                     Check the name, or give the repository as OWNER/REPO."
                ))),
            }
        }
        Given::Name(name) => Err(Refusal::invalid(format!(
            "`{name}` has no owner. Write OWNER/REPO.{} For a package, name its registry: \
             npm:{name}.",
            closest_sentence(&closest(state, "", &name).await?)
        ))),
        Given::Unreadable => Err(Refusal::invalid(
            "Write the repository as OWNER/REPO, for example vitejs/vite.",
        )),
    }
}

/// A GitHub login, from a name, a mention or an address.
pub(super) fn login(given: &str) -> Result<String, Refusal> {
    let path = without_scheme(given);
    let path = path
        .strip_prefix("github.com/")
        .or_else(|| path.strip_prefix("gitdebt.com/"))
        .unwrap_or(path);
    let path = path.strip_prefix("orgs/").unwrap_or(path);
    let login = path
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim_matches('/')
        .trim_start_matches('@')
        .to_ascii_lowercase();
    if crate::aggregate::is_valid_login(&login) && !api::is_reserved_segment(&login) {
        return Ok(login);
    }
    Err(Refusal::invalid(
        "Write the login of one GitHub user or organization, for example vercel. \
         For a repository, use get_repository_report.",
    ))
}

/// The repository whose README is meant: a login alone is a profile README.
pub(super) async fn readme(state: &ApiState, given: &str) -> Result<Repository, Refusal> {
    match read(given) {
        Given::Name(login) => Ok(Repository {
            read_as: Some(format!(
                "`{login}` was read as the profile README in {login}/{login}."
            )),
            owner: login.clone(),
            repo: login,
        }),
        _ => repository(state, given).await,
    }
}

/// A repository, its stars, and the names it had before.
type Known = (String, i64, Option<String>);

/// Known repositories that a wrong name probably meant, with their stars: the
/// same name under another owner first, then the other repositories of the
/// owner.
pub(super) async fn closest(
    state: &ApiState,
    owner: &str,
    repo: &str,
) -> Result<Vec<Known>, Refusal> {
    sqlx::query_as(
        "SELECT entry.repo, entry.stars, \
                (SELECT string_agg(old.repo, ', ' ORDER BY old.repo) FROM repos old \
                 WHERE old.github_id = repos.github_id AND old.moved_to = entry.repo) AS before \
         FROM leaderboard_entries entry \
         JOIN repos ON repos.repo = entry.repo AND repos.moved_to IS NULL \
         WHERE split_part(entry.repo, '/', 2) = $2 OR split_part(entry.repo, '/', 1) = $1 \
         ORDER BY (split_part(entry.repo, '/', 2) = $2) DESC, entry.stars DESC, entry.repo ASC \
         LIMIT 5",
    )
    .bind(owner)
    .bind(repo)
    .fetch_all(&state.analyzer.cache.db().pool)
    .await
    .map_err(|error| Refusal::from_api(&error.into()))
}

/// A sentence with a leading space, or nothing.
pub(super) fn closest_sentence(known: &[Known]) -> String {
    if known.is_empty() {
        return String::new();
    }
    let names: Vec<String> = known
        .iter()
        .map(|(repo, stars, before)| {
            let before = before
                .as_ref()
                .map(|before| format!(", before: {before}"))
                .unwrap_or_default();
            format!("{repo} ({} stars{before})", thousands(*stars))
        })
        .collect();
    format!(" The closest names are {}.", names.join(", "))
}

pub(super) async fn not_public(state: &ApiState, owner: &str, repo: &str) -> Refusal {
    match closest(state, owner, repo).await {
        Ok(known) => Refusal::not_found(format!(
            "{owner}/{repo} is not a public GitHub repository. gitdebt cannot read a private one. \
             Check the owner and the name.{}",
            closest_sentence(&known)
        )),
        Err(refusal) => refusal,
    }
}

/// Which end of a range a date is, when only its month or year is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    First,
    Last,
}

/// `2026-02-01`, `2026-02` or `2026`. Another order of day and month is
/// refused, because both readings of `01/02/2026` are real dates.
pub(super) fn day(given: Option<&str>, end: End) -> Result<Option<NaiveDate>, Refusal> {
    let Some(given) = given.map(str::trim).filter(|given| !given.is_empty()) else {
        return Ok(None);
    };
    let numbers: Option<Vec<u32>> = given.split('-').map(|part| part.parse().ok()).collect();
    let year = |year: u32| (1970..=9999).contains(&year).then_some(year as i32);
    if let Some([y, m @ 1..=12, d @ 1..=31]) = numbers.as_deref()
        && let Some(last) = year(*y)
            .and_then(|y| NaiveDate::from_ymd_opt(y, *m, 1))
            .and_then(|first| End::Last.of(first, 1))
            .filter(|last| *d > last.day())
    {
        return Err(Refusal::invalid(format!(
            "{given} does not exist. The last day of that month is {last}."
        )));
    }
    let read = match numbers.as_deref() {
        Some([y, m, d]) => year(*y).and_then(|y| NaiveDate::from_ymd_opt(y, *m, *d)),
        Some([y, m]) => year(*y)
            .and_then(|y| NaiveDate::from_ymd_opt(y, *m, 1))
            .and_then(|first| end.of(first, 1)),
        Some([y]) => year(*y)
            .and_then(|y| NaiveDate::from_ymd_opt(y, 1, 1))
            .and_then(|first| end.of(first, 12)),
        _ => None,
    };
    read.map(Some).ok_or_else(|| {
        Refusal::invalid(format!(
            "`{}` is not a date that can be read. Write YYYY-MM-DD, for example 2026-02-01, \
             or YYYY-MM for a month, or YYYY for a year.",
            given.chars().take(40).collect::<String>()
        ))
    })
}

impl End {
    /// The first or the last day of a period that starts on `first`.
    fn of(self, first: NaiveDate, months: u32) -> Option<NaiveDate> {
        match self {
            Self::First => Some(first),
            Self::Last => first.checked_add_months(Months::new(months))?.pred_opt(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_read_from_a_slug_or_an_address() {
        for given in [
            "facebook/react",
            " Facebook/React ",
            "https://github.com/facebook/react",
            "https://www.github.com/facebook/react/",
            "https://github.com/facebook/react.git",
            "https://github.com/facebook/react/issues?q=1",
            "git@github.com:facebook/react.git",
            "github.com/facebook/react",
            "https://gitdebt.com/facebook/react",
        ] {
            assert_eq!(
                read(given),
                Given::Repository("facebook".into(), "react".into()),
                "{given}"
            );
        }
        for given in ["", "a b/c", "docs/api", "https://gitdebt.com/docs/api"] {
            assert_eq!(read(given), Given::Unreadable, "{given}");
        }
        assert_eq!(read("React"), Given::Name("react".into()));
    }

    #[test]
    fn a_package_is_read_from_its_registry_or_its_page() {
        for (given, system, name) in [
            ("npm:lodash", "npm", "lodash"),
            ("npm:@tanstack/query", "npm", "@tanstack/query"),
            ("@tanstack/query", "npm", "@tanstack/query"),
            (
                "https://www.npmjs.com/package/@tanstack/query?activeTab=readme",
                "npm",
                "@tanstack/query",
            ),
            ("pip:requests", "pypi", "requests"),
            ("https://pypi.org/project/requests/", "pypi", "requests"),
            ("crate:tokio", "cargo", "tokio"),
            ("https://crates.io/crates/tokio/1.0.0", "cargo", "tokio"),
            (
                "go:github.com/gin-gonic/gin",
                "go",
                "github.com/gin-gonic/gin",
            ),
            (
                "https://pkg.go.dev/github.com/gin-gonic/gin",
                "go",
                "github.com/gin-gonic/gin",
            ),
            (
                "maven:com.google.guava:guava",
                "maven",
                "com.google.guava:guava",
            ),
        ] {
            let name = name.to_string();
            assert_eq!(read(given), Given::Package { system, name }, "{given}");
        }
    }

    #[test]
    fn a_close_name_says_what_it_was_called_before() {
        let known = [
            (
                "react/react".to_string(),
                251_837,
                Some("facebook/react".to_string()),
            ),
            ("greensock/react".to_string(), 350, None),
        ];
        assert_eq!(
            closest_sentence(&known),
            " The closest names are react/react (251,837 stars, before: facebook/react), \
             greensock/react (350 stars)."
        );
        assert_eq!(closest_sentence(&[]), "");
    }

    #[test]
    fn a_login_is_read_from_a_name_or_an_address() {
        for given in [
            "@Vercel",
            "https://github.com/vercel/",
            "github.com/orgs/vercel",
            "https://gitdebt.com/vercel",
        ] {
            assert_eq!(login(given).expect("login"), "vercel", "{given}");
        }
        for given in ["a/b", "", "docs"] {
            assert!(login(given).is_err(), "{given}");
        }
    }

    #[test]
    fn a_month_or_a_year_is_a_whole_period() {
        let date = |y, m, d| NaiveDate::from_ymd_opt(y, m, d);
        for (given, first, last) in [
            ("2026-02-03", date(2026, 2, 3), date(2026, 2, 3)),
            ("2024-02", date(2024, 2, 1), date(2024, 2, 29)),
            ("2025", date(2025, 1, 1), date(2025, 12, 31)),
            (" ", None, None),
        ] {
            assert_eq!(day(Some(given), End::First).expect("date"), first);
            assert_eq!(day(Some(given), End::Last).expect("date"), last);
        }
        let refusal = day(Some("2024-02-31"), End::First).expect_err("no such day");
        assert!(refusal.message.contains("2024-02-29"), "{refusal:?}");
        for given in ["01/02/2026", "1 March 2024", "2026-13", "2026-02-32", "26"] {
            let refusal = day(Some(given), End::First).expect_err("not a date");
            assert!(refusal.message.contains("YYYY-MM-DD"), "{given}");
        }
    }
}
