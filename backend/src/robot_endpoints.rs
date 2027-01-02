//! `/api/repos/{owner}/{repo}/robot.{svg,gif,png,webp}`: the robot that shows a
//! repository's star count. The count is there when this runs
//! (`first_read::before_image`), or the visor shows none.

use std::sync::Arc;

use axum::{
    Router,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, header},
    response::Response,
    routing::get,
};

use crate::api::{
    ApiError, ApiState, GifMiss, RENDER_REVISION, card_cache_control, card_raster_response,
    conditional_media_response, gif_media_response, rasterize_limited, single_flight_gif,
    with_raster_permit,
};
use crate::raster::RasterFormat;
use crate::repo_endpoints::{StatQuery, is_valid_slug, stat_svg_motion};
use crate::robot_card::{self, RobotCard};
use crate::theme::theme_for;

/// One route for each format. A pattern in the last segment would take every
/// wrong address under a repository from the 404 that names the closest ones.
pub(crate) fn router() -> Router<ApiState> {
    [Format::Svg, Format::Gif, Format::Png, Format::Webp]
        .into_iter()
        .fold(Router::new(), |router, format| {
            let path = format!("/api/repos/{{owner}}/{{repo}}/robot.{}", format.extension());
            router.route(
                &path,
                get(move |state, path, query, headers| robot(format, state, path, query, headers)),
            )
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Svg,
    Gif,
    Png,
    Webp,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Gif => "gif",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }
}

async fn robot(
    format: Format,
    State(state): State<ApiState>,
    Path((owner, repo)): Path<(String, String)>,
    Query(q): Query<StatQuery>,
    request_headers: HeaderMap,
) -> Result<Response, ApiError> {
    if !is_valid_slug(&owner) || !is_valid_slug(&repo) {
        return Err(ApiError::bad_request("invalid owner/repo"));
    }
    let name = format!("{owner}/{repo}").to_ascii_lowercase();
    let theme = theme_for(q.theme.as_deref());
    let summary = state.analyzer.cache.get_repo_summary(&name).await?;
    let stars = summary
        .filter(|summary| !summary.missing)
        .and_then(|summary| summary.star_count)
        .and_then(|stars| u64::try_from(stars).ok());
    let pending = stars.is_none();
    let card = RobotCard { repo: &name, stars };

    let extension = format.extension();
    let format = match format {
        Format::Svg => {
            let svg = stat_svg_motion(robot_card::render(&card, theme), q.animate());
            let mut headers = HeaderMap::new();
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("image/svg+xml; charset=utf-8"),
            );
            headers.insert(header::CACHE_CONTROL, card_cache_control(pending));
            return Ok(conditional_media_response(
                &request_headers,
                headers,
                q.finish(svg, theme).into_bytes(),
            ));
        }
        Format::Gif => None,
        Format::Png => Some(RasterFormat::Png),
        Format::Webp => Some(RasterFormat::Webp),
    };
    let shade = if theme.dark { "dark" } else { "light" };
    let key = format!("robot:{name}|{extension}|{shade}|{stars:?}|{RENDER_REVISION}");
    let Some(format) = format else {
        let frames = robot_card::frames(&card, theme);
        let (bytes, _) = single_flight_gif(&state.raster_cache, key, async move {
            let gif =
                with_raster_permit(move || crate::animated_gif::encode_film(&frames, theme.bg))
                    .await?
                    .map_err(ApiError::from)?;
            Ok::<_, GifMiss>(Arc::new(gif.bytes))
        })
        .await?;
        let filename = format!("{owner}-{repo}-robot-{shade}.gif").to_ascii_lowercase();
        return gif_media_response(&request_headers, bytes, pending, &filename);
    };
    let bytes = match state.raster_cache.get(&key).await {
        Some(bytes) => bytes,
        None => {
            let still = crate::motion::strip(&robot_card::render(&card, theme));
            let bytes = Arc::new(rasterize_limited(still, format, 2.0).await?);
            state.raster_cache.insert(key, bytes.clone()).await;
            bytes
        }
    };
    Ok(card_raster_response(
        &request_headers,
        format,
        bytes,
        pending,
    ))
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    /// Only the four image addresses are taken. The router alone answers any
    /// other one with its own 404, and the application with the closest routes.
    #[tokio::test]
    async fn a_wrong_address_is_left_to_the_404_that_helps() {
        let Some(state) = crate::api::tests::test_db_state().await else {
            eprintln!("skipping: set GITDEBT_TEST_DATABASE_URL to run");
            return;
        };
        let app = super::router().with_state(state);
        for (path, status) in [
            ("robot.svg", StatusCode::OK),
            ("robot.gif", StatusCode::OK),
            ("robot.txt", StatusCode::NOT_FOUND),
            ("star-history", StatusCode::NOT_FOUND),
        ] {
            let request = Request::get(format!("/api/repos/gitdebt-test-robot/none/{path}"))
                .body(Body::empty())
                .expect("request");
            let response = app.clone().oneshot(request).await.expect("response");
            assert_eq!(response.status(), status, "{path}");
        }
    }
}
