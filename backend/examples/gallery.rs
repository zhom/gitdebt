//! Draw the README assets from recorded data, to look at them.
//!
//!     cargo run -p backend --example gallery -- DATA_DIR OUT_DIR [DATA_DIR...]
//!
//! `DATA_DIR` holds `stars.json` and `stats.json`, saved from
//! `/api/repos/{owner}/{repo}/`. Each further directory joins the comparison.

use std::{fs, path::Path};

use chrono::{Datelike, Duration, NaiveDate, NaiveTime};
use gitdebt::cards::{
    RepoCardData, RepoCardOptions, UserCardData, UserCardOptions, render_repo_card,
    render_user_card, spark_window,
};
use gitdebt::chart::{
    ChartConfig, ChartOpts, DownloadCumPoint, OverlayConfig, Point, TimeAxis, render_multi_svg,
    render_overlay_svg,
};
use gitdebt::og;
use gitdebt::repo_charts::{AuthorShare, ContributorRow, DayCount, FileRow, LanguageBar};
use gitdebt::{crew, motion, raster, robot_card, skyline, solids, star_sheet, theme};
use serde_json::Value;

fn day(value: &Value) -> NaiveDate {
    let text = value.as_str().expect("date");
    NaiveDate::parse_from_str(&text[..10], "%Y-%m-%d").expect("date")
}

fn history(stars: &Value) -> Vec<Point> {
    stars["series"]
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
        .collect()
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
    let series = history(&stars);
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
    let mut race = vec![(repo.clone(), series.clone())];
    for other in &args[3..] {
        let stars: Value = serde_json::from_slice(&fs::read(Path::new(other).join("stars.json"))?)?;
        race.push((
            stars["repo"].as_str().expect("repo").to_string(),
            history(&stars),
        ));
    }
    let aged = ChartOpts {
        axis: TimeAxis::Timeline,
        ..ChartOpts::default()
    };
    let logged = ChartOpts {
        log_y: true,
        ..ChartOpts::default()
    };
    let downloads: Vec<DownloadCumPoint> = series
        .iter()
        .skip(series.len() / 3)
        .enumerate()
        .map(|(index, point)| DownloadCumPoint {
            at: point.at,
            total: (index as u64 + 1).pow(2) * 9_731,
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
        langs: card.langs.clone(),
        avatar: people.first().and_then(|row| row.avatar_url.clone()),
        spark: gitdebt::cards::spark(&series),
        ..UserCardData::default()
    };
    let profile_opts = UserCardOptions {
        animate: true,
        ..UserCardOptions::default()
    };
    let social = og::RepoCard {
        slug: repo.clone(),
        stars: series.last().map(|point| u64::from(point.stars)),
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
                "stars-robot".to_string(),
                star_sheet::render(
                    &series,
                    &cfg,
                    theme,
                    &ChartOpts {
                        rider: true,
                        ..opts.clone()
                    },
                    1.0,
                ),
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
                "compare".to_string(),
                render_multi_svg(&race, &cfg, theme, &opts),
            ),
            (
                "compare-age".to_string(),
                render_multi_svg(&race, &cfg, theme, &aged),
            ),
            (
                "compare-log".to_string(),
                render_multi_svg(&race, &cfg, theme, &logged),
            ),
            (
                "usage".to_string(),
                render_overlay_svg(
                    &series,
                    &downloads,
                    &cfg,
                    &OverlayConfig {
                        repo: repo.clone(),
                        downloads_label: Some("npm downloads".into()),
                    },
                    theme,
                    &opts,
                ),
            ),
            (
                "repo-card".to_string(),
                render_repo_card(&card, &card_opts, theme).expect("card"),
            ),
            (
                "user-card".to_string(),
                render_user_card(&profile, &profile_opts, theme).expect("card"),
            ),
            (
                "early".to_string(),
                star_sheet::render_early(
                    &series,
                    &repo,
                    &star_sheet::Moment {
                        who: "@ada",
                        at: series[series.len() / 12].at,
                        stars: series[series.len() / 12].stars,
                    },
                    theme,
                ),
            ),
            (
                "repositories".to_string(),
                solids::repositories(
                    "@ada",
                    &[5138, 214, 98, 41, 12, 7, 2, 1]
                        .iter()
                        .enumerate()
                        .map(|(index, stars)| (format!("ada/project-{index}"), *stars))
                        .collect::<Vec<_>>(),
                    theme,
                ),
            ),
            ("og".to_string(), og::render_repo_card(&social, theme)),
            ("open".to_string(), crew::render_open_tile(theme)),
            (
                "robot".to_string(),
                robot_card::render(
                    &robot_card::RobotCard {
                        repo: &repo,
                        stars: Some(u64::from(series.last().expect("series").stars)),
                    },
                    theme,
                ),
            ),
        ];
        for (rank, row) in people.iter().take(6).enumerate() {
            let member = crew::Member {
                row: row.clone(),
                months: std::array::from_fn(|month| ((month * 7 + rank * 3) % 11) as i64),
                unit: "commit",
                project: None,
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
