//! The mention bot: `@gitdebt skyline` in an issue or a pull request of any
//! public repository answers with that image.
//!
//! It speaks only when somebody names it, once for each comment, and never
//! names a person itself. A maintainer turns it off for a repository with
//! `@gitdebt stop`.
//!
//! [`commands`] and [`reply`] are pure. [`spawn`] reads the notifications of
//! the bot's own GitHub account and posts the replies. Without that account's
//! token (`GITHUB_BOT_TOKEN`) the worker does not start it.

use std::sync::LazyLock;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use reqwest::{Method, StatusCode, header};
use serde::Deserialize;

use crate::agent_embeds::{
    EmbedAsset, EmbedGroup, best_embed, best_embed_language, profile_embed_assets, readme_link,
    repo_embed_assets,
};
use crate::db::Db;

/// The account that people mention.
pub const HANDLE: &str = "gitdebt";
const LEADER_LOCK_ID: i64 = 0x6769_7464_6562_6f74;
/// Commands one comment can ask for. The rest are ignored.
const MAX_COMMANDS: usize = 3;
/// Replies in one repository in 24 hours, so that nobody can make the bot
/// flood a project.
const DAILY_REPLIES: i64 = 25;
/// Repositories next to this one in a comparison.
const MAX_COMPARED: usize = 4;
/// GitHub names the poll interval in `x-poll-interval`. This is its floor.
const POLL: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Deserialize)]
pub struct CommandHelp {
    pub group: String,
    pub name: String,
    pub args: String,
    pub does: String,
}

/// The one list of commands: the bot's help, the site's page and the agent
/// documentation all print it.
pub static HELP: LazyLock<Vec<CommandHelp>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/bot-commands.json"))
        .expect("the command list is valid")
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// An image of a repository, by its id in the embed catalog.
    Repo {
        asset: &'static str,
        slug: Option<String>,
    },
    /// An image of the person who asked.
    Me(&'static str),
    Compare {
        slugs: Vec<String>,
        by_age: bool,
    },
    Embed(Box<Command>),
    Fix,
    Help,
    Stop,
    Start,
}

/// `owner/repo`, with or without the address in front of it.
fn slug(word: &str) -> Option<String> {
    let word = word
        .trim_matches(|ch: char| matches!(ch, ',' | '.' | ')' | '(' | '`' | '<' | '>' | '!' | '?'))
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .trim_start_matches("github.com/");
    let mut parts = word.split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    let repo = repo.trim_end_matches(".git");
    (crate::cards::is_valid_login(owner) && crate::repo_endpoints::is_valid_slug(repo))
        .then(|| format!("{owner}/{repo}"))
}

fn repo_asset(word: &str) -> Option<&'static str> {
    Some(match word {
        "chart" | "stars" | "history" | "star-history" => "chart",
        "skyline" | "city" | "heatmap" | "commits" => "heatmap",
        "crew" | "contributors" | "people" => "contributor-grid",
        "podium" | "top" => "bus-factor",
        "months" | "trend" | "activity" => "commit-trend",
        "languages" | "langs" | "code" => "lines",
        "card" | "stats" => "card",
        "rank" | "badge" => "badge-rank",
        "panel" | "tabs" => "panel",
        "robot" => "robot",
        "surf" | "ride" => "chart-robot",
        _ => return None,
    })
}

fn own_asset(word: &str) -> Option<&'static str> {
    Some(match word {
        "me" | "my" | "profile" => "card",
        "helped" | "projects" => "helped",
        "early" => "early",
        "team" | "colleagues" => "crew",
        "blocks" | "repositories" | "repos" => "repositories",
        _ => return None,
    })
}

fn parse(words: &[&str]) -> Command {
    let Some(first) = words.first() else {
        return Command::Help;
    };
    let word = first
        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-' && ch != '/')
        .to_ascii_lowercase();
    let slugs = |words: &[&str]| {
        words
            .iter()
            .filter_map(|word| slug(word))
            .collect::<Vec<_>>()
    };
    match word.as_str() {
        "compare" | "versus" | "vs" | "race" => {
            let mut others = slugs(&words[1..]);
            others.truncate(MAX_COMPARED);
            if others.is_empty() {
                Command::Help
            } else {
                Command::Compare {
                    slugs: others,
                    by_age: word == "race",
                }
            }
        }
        "embed" | "snippet" => match parse(&words[1..]) {
            Command::Repo { asset, slug } => {
                Command::Embed(Box::new(Command::Repo { asset, slug }))
            }
            Command::Me(asset) => Command::Embed(Box::new(Command::Me(asset))),
            _ => Command::Help,
        },
        "fix" | "check" | "readme" => Command::Fix,
        "stop" | "mute" => Command::Stop,
        "start" | "unmute" => Command::Start,
        _ => {
            if let Some(asset) = repo_asset(&word) {
                Command::Repo {
                    asset,
                    slug: words.get(1).and_then(|word| slug(word)),
                }
            } else if let Some(asset) = own_asset(&word) {
                Command::Me(asset)
            } else {
                Command::Help
            }
        }
    }
}

/// The commands in a comment, in its order. Quotes and code are other
/// people's words, or an example, so nothing in them is a command.
pub fn commands(comment: &str) -> Vec<Command> {
    let mut found: Vec<Command> = Vec::new();
    let mut fenced = false;
    for line in comment.lines() {
        let line = line.trim_start();
        if line.starts_with("```") || line.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || line.starts_with('>') {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(at) = words.iter().position(|word| {
            word.trim_matches(|ch: char| matches!(ch, ',' | ':' | '(' | ')' | '.' | '!'))
                .strip_prefix('@')
                .is_some_and(|name| name.eq_ignore_ascii_case(HANDLE))
        }) else {
            continue;
        };
        let command = parse(&words[at + 1..]);
        if !found.contains(&command) {
            found.push(command);
        }
    }
    found.truncate(MAX_COMMANDS);
    found
}

/// Who asked, and where.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    pub repo: &'a str,
    pub author: &'a str,
}

fn named(assets: Vec<EmbedAsset>, id: &str) -> Option<EmbedAsset> {
    assets.into_iter().find(|asset| asset.id == id)
}

/// The image a command asks for, with the page it links to.
fn image(command: &Command, asked: &Asked<'_>, site: &str) -> Option<(EmbedAsset, String)> {
    match command {
        Command::Repo { asset, slug } => {
            let slug = slug.as_deref().unwrap_or(asked.repo).to_string();
            let link = readme_link(site, &slug);
            Some((named(repo_embed_assets(&slug), asset)?, link))
        }
        Command::Me(asset) => Some((
            named(profile_embed_assets(asked.author), asset)?,
            readme_link(site, asked.author),
        )),
        Command::Compare { slugs, by_age } => {
            let mut all = vec![asked.repo.to_string()];
            for slug in slugs {
                if !all.iter().any(|one| one.eq_ignore_ascii_case(slug)) {
                    all.push(slug.clone());
                }
            }
            let list = all.join(",");
            Some((
                EmbedAsset {
                    id: "compare",
                    name: "Comparison",
                    purpose: "",
                    path: format!(
                        "/api/chart.svg?repos={list}{}",
                        if *by_age { "&type=Timeline" } else { "" }
                    ),
                    alt: format!("Star history of {}", all.join(", ")),
                    themed: true,
                    formats: &["svg", "png", "webp", "gif"],
                    group: EmbedGroup::Headline,
                    placement: "",
                    tabs: None,
                    grid: None,
                },
                format!("{}&repos={list}", readme_link(site, "compare")),
            ))
        }
        _ => None,
    }
}

fn help() -> String {
    let mut out = String::from("Write one of these after `@gitdebt`:\n");
    let mut group = "";
    for command in HELP.iter() {
        if command.group != group {
            group = &command.group;
            out.push_str(&format!("\n**{group}**\n"));
        }
        let args = if command.args.is_empty() {
            String::new()
        } else {
            format!(" {}", command.args)
        };
        out.push_str(&format!("- `{}{args}` {}\n", command.name, command.does));
    }
    out
}

/// The text for one command. `None` for a command that needs the network or
/// changes state, which the caller answers.
fn answer(command: &Command, asked: &Asked<'_>, site: &str, api: &str) -> Option<String> {
    match command {
        Command::Help => Some(help()),
        Command::Embed(inner) => {
            let (asset, link) = image(inner, asked, site)?;
            Some(format!(
                "{}. Paste this into a README:\n\n```{}\n{}\n```",
                asset.name,
                best_embed_language(&asset),
                best_embed(api, &asset, &link)
            ))
        }
        Command::Fix | Command::Stop | Command::Start => None,
        _ => {
            let (asset, link) = image(command, asked, site)?;
            Some(best_embed(api, &asset, &link))
        }
    }
}

/// The whole comment. Each reply ends with where to find the rest, so that the
/// next reader of the thread can ask too.
pub fn reply(parts: &[String], site: &str) -> String {
    format!(
        "{}\n\n<sub>Ask for more with `@{HANDLE} help`. [All commands]({site}/bot?ref=bot)</sub>",
        parts.join("\n\n")
    )
}

/// What the bot says about the images of a README.
fn fix_answer(report: &str) -> String {
    // The agent page opens with a heading, which is too loud in a thread.
    report.replacen("# ", "### ", 1)
}

// GitHub

#[derive(Debug, Deserialize)]
struct Thread {
    id: String,
    reason: String,
    last_read_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
    subject: Subject,
    repository: Repository,
}

#[derive(Debug, Deserialize)]
struct Subject {
    url: Option<String>,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Debug, Deserialize)]
struct Repository {
    full_name: String,
    private: bool,
}

#[derive(Debug, Deserialize)]
struct Comment {
    id: i64,
    body: Option<String>,
    user: Option<Author>,
    author_association: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
struct Author {
    login: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Clone)]
struct Bot {
    db: Db,
    /// Carries the account's token, so it only ever calls GitHub.
    http: reqwest::Client,
    plain: reqwest::Client,
    site: String,
    api: String,
}

/// Run the bot on exactly one worker replica.
pub fn spawn(database_url: String, db: Db, token: &str) -> Result<()> {
    let mut headers = header::HeaderMap::new();
    let mut key = header::HeaderValue::from_str(&format!("Bearer {token}"))?;
    key.set_sensitive(true);
    headers.insert(header::AUTHORIZATION, key);
    headers.insert(
        header::ACCEPT,
        header::HeaderValue::from_static("application/vnd.github+json"),
    );
    let bot = Bot {
        db,
        http: reqwest::Client::builder()
            .user_agent("gitdebt-bot/1 (+https://gitdebt.com/bot)")
            .default_headers(headers)
            .timeout(Duration::from_secs(30))
            .build()?,
        plain: reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()?,
        site: "https://gitdebt.com".into(),
        api: "https://api.gitdebt.com".into(),
    };
    crate::bootstrap::spawn_leader(database_url, LEADER_LOCK_ID, "mention-bot", move || {
        let bot = bot.clone();
        async move { bot.run().await }
    });
    Ok(())
}

impl Bot {
    async fn run(&self) {
        loop {
            let pause = match self.pass().await {
                Ok(pause) => pause,
                Err(error) => {
                    tracing::warn!(%error, "bot pass failed");
                    POLL * 5
                }
            };
            tokio::time::sleep(pause).await;
        }
    }

    async fn call(
        &self,
        method: Method,
        url: &str,
        body: Option<serde_json::Value>,
    ) -> Result<reqwest::Response> {
        let mut request = self.http.request(method, url);
        if let Some(body) = body {
            request = request.json(&body);
        }
        Ok(request.send().await?)
    }

    async fn pass(&self) -> Result<Duration> {
        let answer = self
            .call(
                Method::GET,
                "https://api.github.com/notifications?participating=true&per_page=50",
                None,
            )
            .await?;
        let pause = answer
            .headers()
            .get("x-poll-interval")
            .and_then(|value| value.to_str().ok()?.parse().ok())
            .map_or(POLL, |seconds| POLL.max(Duration::from_secs(seconds)));
        let threads: Vec<Thread> = answer.error_for_status()?.json().await?;
        for thread in threads {
            let known = matches!(thread.subject.kind.as_str(), "Issue" | "PullRequest");
            if thread.reason == "mention" && known && !thread.repository.private {
                self.thread(&thread).await.with_context(|| {
                    format!("thread {} of {}", thread.id, thread.repository.full_name)
                })?;
            }
            // Read, whether it held a command or not: it never comes back.
            self.call(
                Method::PATCH,
                &format!("https://api.github.com/notifications/threads/{}", thread.id),
                None,
            )
            .await?;
        }
        Ok(pause)
    }

    async fn thread(&self, thread: &Thread) -> Result<()> {
        let Some(subject) = thread.subject.url.as_deref() else {
            return Ok(());
        };
        // An issue and a pull request share one comment thread.
        let issue = subject.replacen("/pulls/", "/issues/", 1);
        let since = thread
            .last_read_at
            .unwrap_or(thread.updated_at - chrono::Duration::hours(24));
        let mut comments: Vec<Comment> = self
            .call(
                Method::GET,
                &format!(
                    "{issue}/comments?per_page=100&since={}",
                    since.format("%Y-%m-%dT%H:%M:%SZ")
                ),
                None,
            )
            .await?
            .error_for_status()?
            .json()
            .await?;
        // The text that opened the thread can hold the command too.
        let mut first: Comment = self
            .call(Method::GET, &issue, None)
            .await?
            .error_for_status()?
            .json()
            .await?;
        if first.created_at >= since {
            // Issues and comments number their ids apart.
            first.id = -first.id;
            comments.insert(0, first);
        }
        for comment in comments {
            self.comment(&thread.repository.full_name, &issue, &comment)
                .await?;
        }
        Ok(())
    }

    async fn comment(&self, repo: &str, issue: &str, comment: &Comment) -> Result<()> {
        let (Some(author), Some(body)) = (&comment.user, &comment.body) else {
            return Ok(());
        };
        let wanted = commands(body);
        if wanted.is_empty() || author.kind == "Bot" || author.login.eq_ignore_ascii_case(HANDLE) {
            return Ok(());
        }
        let maintains = matches!(
            comment.author_association.as_deref(),
            Some("OWNER" | "MEMBER" | "COLLABORATOR")
        );
        let key = repo.to_ascii_lowercase();
        if maintains && let Some(quiet) = switch(&wanted) {
            set_quiet(&self.db, &key, quiet).await?;
        }
        if !claim(&self.db, &key, comment.id).await? {
            return Ok(());
        }
        let asked = Asked {
            repo,
            author: &author.login,
        };
        let mut parts = Vec::new();
        for command in &wanted {
            match command {
                Command::Fix => parts.push(self.readme(repo).await?),
                Command::Start if maintains => {
                    parts.push("On again in this repository.".to_string());
                }
                Command::Stop | Command::Start => {}
                command => parts.extend(answer(command, &asked, &self.site, &self.api)),
            }
        }
        if parts.is_empty() {
            return Ok(());
        }
        let sent = self
            .call(
                Method::POST,
                &format!("{issue}/comments"),
                Some(serde_json::json!({ "body": reply(&parts, &self.site) })),
            )
            .await?;
        match sent.status() {
            StatusCode::CREATED => tracing::info!(%repo, "bot replied"),
            // Locked, gone, or the bot is blocked there. Not a reason to retry.
            status => tracing::warn!(%repo, %status, "bot reply refused"),
        }
        Ok(())
    }

    async fn readme(&self, repo: &str) -> Result<String> {
        let answer = self
            .plain
            .get(format!("{}/api/md/fix/{repo}", self.api))
            .send()
            .await?;
        Ok(match answer.status() {
            StatusCode::OK => fix_answer(&answer.text().await?),
            _ => format!(
                "I could not read the README. Try the page: {}/fix?repo={repo}",
                self.site
            ),
        })
    }
}

/// Whether a comment turns the bot off (`true`) or on again (`false`).
fn switch(wanted: &[Command]) -> Option<bool> {
    wanted.iter().rev().find_map(|command| match command {
        Command::Stop => Some(true),
        Command::Start => Some(false),
        _ => None,
    })
}

async fn set_quiet(db: &Db, repo: &str, quiet: bool) -> Result<()> {
    let sql = if quiet {
        "INSERT INTO bot_quiet_repos (repo) VALUES ($1) ON CONFLICT (repo) DO NOTHING"
    } else {
        "DELETE FROM bot_quiet_repos WHERE repo = $1"
    };
    sqlx::query(sql).bind(repo).execute(&db.pool).await?;
    Ok(())
}

/// Take a comment for one reply. False when it was answered before, when the
/// repository turned the bot off, or when it had its replies for the day.
async fn claim(db: &Db, repo: &str, comment: i64) -> Result<bool> {
    let taken = sqlx::query(
        "INSERT INTO bot_replies (repo, comment_id) \
         SELECT $1, $2 \
         WHERE NOT EXISTS (SELECT 1 FROM bot_quiet_repos WHERE repo = $1) \
           AND (SELECT COUNT(*) FROM bot_replies \
                WHERE repo = $1 AND replied_at > NOW() - INTERVAL '24 hours') < $3 \
         ON CONFLICT (comment_id) DO NOTHING",
    )
    .bind(repo)
    .bind(comment)
    .bind(DAILY_REPLIES)
    .execute(&db.pool)
    .await?;
    Ok(taken.rows_affected() == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITE: &str = "https://gitdebt.com";
    const API: &str = "https://api.gitdebt.com";
    const ASKED: Asked<'_> = Asked {
        repo: "foo/bar",
        author: "ada",
    };

    fn repo(asset: &'static str) -> Command {
        Command::Repo { asset, slug: None }
    }

    #[test]
    fn a_mention_is_read_anywhere_in_a_line() {
        for text in [
            "@gitdebt skyline",
            "Nice work! @gitdebt skyline please",
            "hey (@GitDebt) skyline.",
            "@gitdebt: `skyline`",
        ] {
            assert_eq!(commands(text), [repo("heatmap")], "{text}");
        }
        for text in [
            "gitdebt skyline",
            "mail me at x@gitdebt.com skyline",
            "@gitdebtor skyline",
            "> @gitdebt skyline",
            "```\n@gitdebt skyline\n```",
        ] {
            assert!(commands(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn commands_take_repositories_in_any_common_form() {
        assert_eq!(
            commands("@gitdebt compare https://github.com/a/b, c/d.git"),
            [Command::Compare {
                slugs: vec!["a/b".into(), "c/d".into()],
                by_age: false
            }]
        );
        assert_eq!(
            commands("@gitdebt chart sveltejs/svelte"),
            [Command::Repo {
                asset: "chart",
                slug: Some("sveltejs/svelte".into())
            }]
        );
        assert_eq!(commands("@gitdebt compare"), [Command::Help]);
        assert_eq!(commands("@gitdebt chart ../../etc"), [repo("chart")]);
        assert_eq!(commands("@gitdebt"), [Command::Help]);
        assert_eq!(commands("@gitdebt what is this"), [Command::Help]);
    }

    #[test]
    fn one_comment_gets_a_few_distinct_answers() {
        let text = "@gitdebt chart\n@gitdebt chart\n@gitdebt crew\n@gitdebt card\n@gitdebt podium";
        assert_eq!(
            commands(text),
            [repo("chart"), repo("contributor-grid"), repo("card")]
        );
    }

    /// The list in the help is the list the parser knows: no command is
    /// promised that answers with the help again.
    #[test]
    fn every_documented_command_works() {
        for help in HELP.iter() {
            let args = help
                .args
                .replace("owner/repo", "sveltejs/svelte")
                .replace("command", "skyline");
            let found = commands(&format!("@gitdebt {} {args}", help.name));
            assert_eq!(found.len(), 1, "{}", help.name);
            assert!(
                found[0] != Command::Help || help.name == "help",
                "{} is not a command",
                help.name
            );
            match &found[0] {
                Command::Fix | Command::Stop | Command::Start => {}
                command => assert!(
                    answer(command, &ASKED, SITE, API).is_some(),
                    "{} has no answer",
                    help.name
                ),
            }
        }
    }

    #[test]
    fn answers_show_the_right_subject() {
        let text = |command: &str| {
            let found = commands(&format!("@gitdebt {command}"));
            answer(&found[0], &ASKED, SITE, API).expect("an answer")
        };
        assert!(text("chart").contains("/api/repos/foo/bar/chart.svg"));
        assert!(text("chart a/b").contains("/api/repos/a/b/chart.svg"));
        assert!(text("me").contains("/api/users/ada/card.svg"));
        assert!(text("team").contains("/api/users/ada/crew/0"));
        let race = text("race a/b FOO/BAR");
        assert!(race.contains("repos=foo/bar,a/b&type=Timeline"), "{race}");
        let snippet = text("embed skyline");
        assert!(snippet.contains("```html\n<a href=\"https://gitdebt.com/foo/bar?ref=readme\">"));
        assert!(!text("chart").contains("```"));
    }

    /// The bot never notifies anybody but the person whose comment it answers.
    #[test]
    fn a_reply_mentions_nobody() {
        for help in HELP.iter() {
            let found = commands(&format!("@gitdebt {} a/b", help.name));
            let parts: Vec<String> = answer(&found[0], &ASKED, SITE, API).into_iter().collect();
            let body = reply(&parts, SITE);
            let outside: String = body.split('`').step_by(2).collect();
            assert!(!outside.contains('@'), "{outside}");
        }
    }

    #[test]
    fn the_last_switch_in_a_comment_wins() {
        assert_eq!(switch(&commands("@gitdebt stop")), Some(true));
        assert_eq!(
            switch(&commands("@gitdebt stop\n@gitdebt start")),
            Some(false)
        );
        assert_eq!(switch(&commands("@gitdebt chart")), None);
    }

    #[tokio::test]
    async fn a_comment_is_answered_once_and_a_quiet_repository_never() {
        let Some(db) = crate::test_db::shared().await else {
            return;
        };
        let repo = "bot-test/quiet";
        sqlx::query("DELETE FROM bot_replies WHERE repo = $1")
            .bind(repo)
            .execute(&db.pool)
            .await
            .expect("clean");
        set_quiet(&db, repo, false).await.expect("on");
        assert!(claim(&db, repo, 9_000_000_001).await.expect("claim"));
        assert!(!claim(&db, repo, 9_000_000_001).await.expect("claim"));
        set_quiet(&db, repo, true).await.expect("off");
        assert!(!claim(&db, repo, 9_000_000_002).await.expect("claim"));
        set_quiet(&db, repo, false).await.expect("on");
        for id in 3..=DAILY_REPLIES + 5 {
            let _ = claim(&db, repo, 9_000_000_000 + id).await.expect("claim");
        }
        assert!(!claim(&db, repo, 9_000_000_099).await.expect("claim"));
    }
}
