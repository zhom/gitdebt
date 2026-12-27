//! Draw the README assets from recorded data, to look at them.
//!
//!     cargo run -p backend --example gallery -- DATA_DIR OUT_DIR
//!
//! `DATA_DIR` holds `stars.json` and `stats.json`, saved from
//! `/api/repos/{owner}/{repo}/`.

use std::{fs, path::Path};

use chrono::{Datelike, Duration, NaiveDate, NaiveTime};
use gitdebt::cards::{
    RepoCardData, RepoCardOptions, UserCardData, UserCardOptions, render_repo_card,
    render_user_card, spark_window,
};
use gitdebt::chart::{ChartConfig, ChartOpts, Point, render_multi_svg};
use gitdebt::og;
use gitdebt::repo_charts::{AuthorShare, ContributorRow, DayCount, FileRow, LanguageBar};
use gitdebt::{crew, motion, raster, skyline, solids, star_sheet, theme};
use serde_json::Value;

fn day(value: &Value) -> NaiveDate {
    let text = value.as_str().expect("date");
    NaiveDate::parse_from_str(&text[..10], "%Y-%m-%d").expect("date")
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let (data, out) = (Path::new(&args[1]), Path::new(&args[2]));
    fs::create_dir_all(out)?;
    let read = |name: &str| -> anyhow::Result<Value> {
        Ok(serde_json::from_slice(&fs::read(data.join(name))?)?)
    };
    let (stars, stats) = (read("stars.json")?, read("stats.json")?);
    let repo = stars["repo"].as_str().expect("repo").to_string();
    let series: Vec<Point> = stars["series"]
        .as_array()
        .expect("series")
        .iter()
        .map(|row| Point {
            at: day(row.get("date").or(row.get("day")).expect("date"))
                .and_time(NaiveTime::MIN)
                .and_utc(),
            stars: row
                .get("stars")
                .or(row.get("total"))
                .and_then(Value::as_u64)
                .expect("stars") as u32,
        })
        .collect();
    let days: Vec<DayCount> = stats["commit_days"]
        .as_array()
        .expect("days")
        .iter()
        .map(|row| DayCount {
            day: day(&row["date"]),
            commits: row["value"].as_i64().unwrap_or(0),
        })
        .collect();
    let people: Vec<ContributorRow> = stats["authors"]
        .as_array()
        .expect("authors")
        .iter()
        .map(|row| ContributorRow {
            login: row["login"].as_str().map(str::to_string),
            name: row["label"].as_str().unwrap_or("?").to_string(),
            avatar_url: row["avatar_url"].as_str().map(str::to_string),
            commits: row["commits"].as_i64().unwrap_or(0),
        })
        .collect();
    let files: Vec<FileRow> = stats["files"]
        .as_array()
        .expect("files")
        .iter()
        .take(10)
        .map(|row| FileRow {
            path: row["path"].as_str().unwrap_or("?").to_string(),
            count: row["commits"].as_i64().unwrap_or(0),
        })
        .collect();
    let languages: Vec<LanguageBar> = stats["languages"]
        .as_array()
        .expect("languages")
        .iter()
        .map(|row| LanguageBar {
            language: row["language"].as_str().unwrap_or("?").to_string(),
            files: row["files"].as_i64().unwrap_or(0),
            lines_code: row["code"].as_i64().unwrap_or(0),
            lines_blank: row["blank"].as_i64().unwrap_or(0),
            lines_comment: row["comment"].as_i64().unwrap_or(0),
        })
        .collect();
    // Invented shares: the recorded repository has one main author, and the
    // podium has to be looked at with several people on it.
    let podium: Vec<AuthorShare> = people
        .iter()
        .zip([320, 240, 170, 110, 70, 40, 20])
        .map(|(row, commits)| AuthorShare {
            label: row.name.clone(),
            login: row.login.clone(),
            avatar_url: row.avatar_url.clone(),
            commits,
        })
        .collect();
    // Three copies of one history, scaled and shifted, to look at a race.
    let race: Vec<(String, Vec<Point>)> = [
        ("ada/one", 1.0, 0),
        ("bob/two", 0.8, 120),
        ("cy/three", 0.55, 260),
    ]
    .into_iter()
    .map(|(name, scale, skip)| {
        let run = &series[skip..];
        let base = run[0].stars as f32;
        (
            name.to_string(),
            run.iter()
                .map(|p| Point {
                    at: p.at,
                    stars: ((p.stars as f32 - base) * scale) as u32 + 1,
                })
                .collect(),
        )
    })
    .collect();
    let card = RepoCardData {
        slug: repo.clone(),
        stars: Some(u64::from(series.last().expect("series").stars)),
        forks: Some(564),
        contributors: Some(people.len() as u64),
        commits: Some(2_218),
        created_year: Some(2025),
        spark: spark_window(&series, 90, 60),
        langs: languages
            .iter()
            .take(5)
            .map(|l| (l.language.clone(), l.lines_code))
            .collect(),
        ..RepoCardData::default()
    };
    let card_opts = RepoCardOptions {
        animate: true,
        ..RepoCardOptions::default()
    };
    let profile = UserCardData {
        login: "octocat".into(),
        stars: 5_214,
        commits: 4_512,
        contribs: 27,
        repos_tracked: 67,
        repos_analyzed: 60,
        forks: 571,
        ..UserCardData::default()
    };
    let profile_opts = UserCardOptions {
        animate: true,
        ..UserCardOptions::default()
    };
    let social = og::RepoCard {
        slug: repo.clone(),
        stars: u64::from(series.last().expect("series").stars),
        forks: Some(564),
        downloads: None,
        series: series.clone(),
    };
    let end = series.last().expect("series").at.date_naive();
    let monday = end - Duration::days(end.weekday().num_days_from_monday() as i64);
    for (name, theme) in [("light", &theme::LIGHT), ("dark", &theme::DARK)] {
        let cfg = ChartConfig {
            repo: repo.clone(),
            ..ChartConfig::default()
        };
        let opts = ChartOpts {
            animate: true,
            ..ChartOpts::default()
        };
        let mut sheets = vec![
            (
                "stars".to_string(),
                star_sheet::render(&series, &cfg, theme, &opts, 1.0),
            ),
            (
                "skyline".to_string(),
                skyline::render(
                    &skyline::Skyline {
                        subject: &repo,
                        measure: "commits in the last 52 weeks",
                        start: monday - Duration::days(51 * 7),
                        end,
                        days: &days,
                        analyzed_from: None,
                    },
                    theme,
                ),
            ),
            ("crew".to_string(), crew::render_wall(&repo, &people, theme)),
            (
                "trend".to_string(),
                solids::commit_trend(&repo, &days, theme),
            ),
            (
                "files".to_string(),
                solids::top_changed(&repo, &files, theme),
            ),
            (
                "languages".to_string(),
                solids::languages(&repo, &languages, theme),
            ),
            (
                "podium".to_string(),
                solids::podium(&repo, &podium, 1_000, theme),
            ),
            (
                "race".to_string(),
                render_multi_svg(&race, &cfg, theme, &opts),
            ),
            (
                "repo-card".to_string(),
                render_repo_card(&card, &card_opts, theme).expect("card"),
            ),
            (
                "user-card".to_string(),
                render_user_card(&profile, &profile_opts, theme).expect("card"),
            ),
            ("og".to_string(), og::render_repo_card(&social, theme)),
            ("open".to_string(), crew::render_open_tile(theme)),
        ];
        for (rank, row) in people.iter().take(6).enumerate() {
            let member = crew::Member {
                row: row.clone(),
                months: std::array::from_fn(|month| ((month * 7 + rank * 3) % 11) as i64),
            };
            sheets.push((
                format!("tile-{rank}"),
                crew::render_tile(&member, rank, theme),
            ));
        }
        for (sheet, svg) in sheets {
            fs::write(out.join(format!("{sheet}-{name}.svg")), &svg)?;
            let png = raster::rasterize(&motion::strip(&svg), raster::RasterFormat::Png, 1.0)?;
            fs::write(out.join(format!("{sheet}-{name}.png")), png)?;
        }
    }
    Ok(())
}
