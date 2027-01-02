//! Which GitHub repository a published package comes from.
//!
//! An editor or a pull request knows a dependency by its package name, and
//! every gitdebt surface is addressed by repository. The answer comes from
//! deps.dev, which reads the registries, except where the name of a Go module
//! already states it. It is kept for a week, a missing one too: a package
//! rarely moves.

use std::time::Duration;

use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::api::{ApiError, ApiState};
use crate::repo_endpoints::is_valid_slug;

const DEPS_DEV: &str = "https://api.deps.dev/v3/systems";
const TTL: chrono::Duration = chrono::Duration::days(7);
const TIMEOUT: Duration = Duration::from_secs(10);
const NAME_MAX: usize = 214;

pub fn router() -> Router<ApiState> {
    Router::new().route("/api/packages/{system}/{*name}", get(package_json))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum System {
    Npm,
    Cargo,
    Pypi,
    Go,
    Maven,
    Nuget,
    Rubygems,
}

impl System {
    fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "npm" => Self::Npm,
            "cargo" => Self::Cargo,
            "pypi" => Self::Pypi,
            "go" => Self::Go,
            "maven" => Self::Maven,
            "nuget" => Self::Nuget,
            "rubygems" => Self::Rubygems,
            _ => return None,
        })
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Npm => "npm",
            Self::Cargo => "cargo",
            Self::Pypi => "pypi",
            Self::Go => "go",
            Self::Maven => "maven",
            Self::Nuget => "nuget",
            Self::Rubygems => "rubygems",
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Source {
    /// `owner/repo`, or `None` when the package names no GitHub repository.
    repo: Option<String>,
}

#[derive(Serialize)]
struct PackageRepo {
    system: String,
    name: String,
    repo: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Package {
    #[serde(default)]
    versions: Vec<PackageVersion>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PackageVersion {
    version_key: VersionKey,
    #[serde(default)]
    is_default: bool,
}

#[derive(Deserialize)]
struct VersionKey {
    version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    #[serde(default)]
    links: Vec<Link>,
    #[serde(default)]
    related_projects: Vec<RelatedProject>,
}

#[derive(Deserialize)]
struct Link {
    label: String,
    url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RelatedProject {
    project_key: ProjectKey,
    relation_type: String,
}

#[derive(Deserialize)]
struct ProjectKey {
    id: String,
}

fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_MAX
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"@/_.:~+-".contains(&byte))
}

/// `owner/repo` of a GitHub address in any of the forms that registries keep.
fn github_repo(address: &str) -> Option<String> {
    let (_, path) = address.split_once("github.com")?;
    let mut parts = path.trim_start_matches(['/', ':']).split(['/', '#', '?']);
    let owner = parts.next()?;
    let repo = parts.next()?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    (is_valid_slug(owner) && is_valid_slug(repo)).then(|| format!("{owner}/{repo}"))
}

/// A Go module path that states its repository.
fn go_repo(module: &str) -> Option<String> {
    if let Some(name) = module.strip_prefix("golang.org/x/") {
        return github_repo(&format!("github.com/golang/{name}"));
    }
    module
        .starts_with("github.com/")
        .then(|| github_repo(module))?
}

/// The registry's own source link keeps the letter case, so it comes first.
fn source_repo(version: &Version) -> Option<String> {
    let link = version
        .links
        .iter()
        .filter(|link| link.label == "SOURCE_REPO")
        .find_map(|link| github_repo(&link.url));
    link.or_else(|| {
        version
            .related_projects
            .iter()
            .filter(|project| project.relation_type == "SOURCE_REPO")
            .find_map(|project| github_repo(&project.project_key.id))
    })
}

fn deps_dev_url(system: System, name: &str, version: Option<&str>) -> Result<Url> {
    let mut url = Url::parse(DEPS_DEV)?;
    {
        let mut segments = url
            .path_segments_mut()
            .map_err(|()| anyhow::anyhow!("deps.dev address cannot hold a path"))?;
        segments.extend([system.as_str(), "packages", name]);
        if let Some(version) = version {
            segments.extend(["versions", version]);
        }
    }
    Ok(url)
}

async fn read<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: Url,
) -> Result<Option<T>> {
    let answer = client.get(url).send().await?;
    if answer.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    Ok(Some(answer.error_for_status()?.json().await?))
}

async fn look_up(system: System, name: &str) -> Result<Source> {
    if system == System::Go
        && let Some(repo) = go_repo(name)
    {
        return Ok(Source { repo: Some(repo) });
    }
    let client = reqwest::Client::builder()
        .user_agent("gitdebt (+https://gitdebt.com)")
        .timeout(TIMEOUT)
        .build()?;
    let package: Option<Package> = read(&client, deps_dev_url(system, name, None)?)
        .await
        .context("deps.dev package")?;
    let versions = package.map(|package| package.versions).unwrap_or_default();
    let Some(version) = versions
        .iter()
        .find(|version| version.is_default)
        .or(versions.last())
    else {
        return Ok(Source { repo: None });
    };
    let url = deps_dev_url(system, name, Some(&version.version_key.version))?;
    let version: Option<Version> = read(&client, url).await.context("deps.dev version")?;
    Ok(Source {
        repo: version.as_ref().and_then(source_repo),
    })
}

/// The repository of a package, as `owner/repo` in the letter case of its
/// registry, or `None` when the package names no GitHub repository.
pub(crate) async fn repository_of(
    state: &ApiState,
    system: &str,
    name: &str,
) -> Result<Option<String>, ApiError> {
    let system = System::parse(system).ok_or_else(|| {
        ApiError::bad_request("system must be npm, cargo, pypi, go, maven, nuget or rubygems")
    })?;
    if !is_valid_name(name) {
        return Err(ApiError::bad_request("invalid package name"));
    }
    let cache = &state.analyzer.cache;
    let source = format!("repo:{}", system.as_str());
    let stored =
        |body: Option<String>| body.and_then(|body| serde_json::from_str::<Source>(&body).ok());
    let found = match stored(cache.get_usage_fresh(&source, name, TTL).await?) {
        Some(found) => found,
        None => match look_up(system, name).await {
            Ok(found) => {
                let body = serde_json::to_string(&found).context("encode package source")?;
                cache.put_usage(&source, name, &body).await?;
                found
            }
            Err(error) => {
                tracing::warn!(system = system.as_str(), %error, "package lookup failed");
                stored(cache.get_usage_any(&source, name).await?)
                    .ok_or_else(|| ApiError::unavailable("package lookup failed"))?
            }
        },
    };
    Ok(found.repo)
}

/// `GET /api/packages/{system}/{name}` answers `{system,name,repo}`, where
/// `repo` is null for a package that names no GitHub repository.
async fn package_json(
    State(state): State<ApiState>,
    Path((system, name)): Path<(String, String)>,
) -> Result<impl IntoResponse, ApiError> {
    let repo = repository_of(&state, &system, &name).await?;
    Ok((
        [(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, s-maxage=86400, max-age=3600"),
        )],
        Json(PackageRepo { system, name, repo }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_addresses_give_the_repository() {
        for address in [
            "git+https://github.com/JamesNK/Newtonsoft.Json.git",
            "https://github.com/JamesNK/Newtonsoft.Json/tree/v13",
            "git@github.com:JamesNK/Newtonsoft.Json.git",
            "https://github.com/JamesNK/Newtonsoft.Json#readme",
            "github.com/JamesNK/Newtonsoft.Json",
        ] {
            assert_eq!(
                github_repo(address).as_deref(),
                Some("JamesNK/Newtonsoft.Json"),
                "{address}"
            );
        }
        assert_eq!(github_repo("https://go.googlesource.com/net"), None);
        assert_eq!(github_repo("https://github.com/JamesNK"), None);
    }

    #[test]
    fn a_go_module_path_states_its_repository() {
        assert_eq!(
            go_repo("github.com/gorilla/mux/v2").as_deref(),
            Some("gorilla/mux")
        );
        assert_eq!(go_repo("golang.org/x/net").as_deref(), Some("golang/net"));
        assert_eq!(go_repo("example.com/github.com/a/b"), None);
    }

    #[test]
    fn the_source_link_wins_over_the_lowercase_project_key() {
        let version: Version = serde_json::from_value(serde_json::json!({
            "links": [
                {"label": "HOMEPAGE", "url": "https://github.com/a/homepage"},
                {"label": "SOURCE_REPO", "url": "https://github.com/JamesNK/Newtonsoft.Json"}
            ],
            "relatedProjects": [{
                "projectKey": {"id": "github.com/jamesnk/newtonsoft.json"},
                "relationType": "SOURCE_REPO"
            }]
        }))
        .unwrap();
        assert_eq!(
            source_repo(&version).as_deref(),
            Some("JamesNK/Newtonsoft.Json")
        );
        let version: Version = serde_json::from_value(serde_json::json!({
            "relatedProjects": [
                {"projectKey": {"id": "github.com/a/issues"}, "relationType": "ISSUE_TRACKER"},
                {"projectKey": {"id": "github.com/a/source"}, "relationType": "SOURCE_REPO"}
            ]
        }))
        .unwrap();
        assert_eq!(source_repo(&version).as_deref(), Some("a/source"));
    }

    #[test]
    fn a_name_is_one_escaped_segment() {
        assert_eq!(
            deps_dev_url(System::Npm, "@astrojs/node", Some("11.2.3"))
                .unwrap()
                .as_str(),
            "https://api.deps.dev/v3/systems/npm/packages/@astrojs%2Fnode/versions/11.2.3"
        );
        assert!(is_valid_name("@astrojs/node"));
        assert!(is_valid_name("com.google.guava:guava"));
        assert!(!is_valid_name("a b"));
        assert!(!is_valid_name("a?b"));
    }
}
