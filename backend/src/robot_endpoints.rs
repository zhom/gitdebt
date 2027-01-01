//! `/api/repos/{owner}/{repo}/robot.{svg,gif,png,webp}`: the robot that shows a
//! repository's star count. It reads the stored count and starts no work.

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

pub(crate) fn router() -> Router<ApiState> {
    Router::new().route("/api/repos/{owner}/{repo}/{robot}", get(robot))
}

async fn robot(
    State(state): State<ApiState>,
    Path((owner, repo, file)): Path<(String, String, String)>,
    Query(q): Query<StatQuery>,
    request_headers: HeaderMap,
) -> Result<Response, ApiError> {
    let Some(extension) = file.strip_prefix("robot.") else {
        return Err(ApiError::not_found("there is no such image"));
    };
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

    let format = match extension {
        "svg" => {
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
        "gif" => None,
        "png" => Some(RasterFormat::Png),
        "webp" => Some(RasterFormat::Webp),
        _ => return Err(ApiError::bad_request("use .svg, .gif, .png or .webp")),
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
