//! Size-bounded animated star-history GIFs for README embeds.
//!
//! GIF is the motion format for surfaces that render an SVG as a single
//! frame — rasterizers, and README renderers outside GitHub such as npm,
//! PyPI and Docker Hub. GitHub itself plays SMIL and CSS animation in an
//! `<img>`-embedded SVG, so `animate=1` is the lighter option there. Frames
//! are rendered from `chart.rs`'s pure geometry and the Postgres-derived
//! series supplied by the API layer.
//!
//! # The only thing that moves in a drawing is the pen
//!
//! Every gitdebt asset is a sheet of one dimensioned engineering drawing. A
//! drawing has no texture, no gradient, no glow and no shadow, so it has
//! nothing decorative left to animate. The one thing that genuinely moves is
//! the plotter pen drawing the object line, and both presets are that pen:
//!
//!   * `draw` — the pen plots the trace once and rests on the finished
//!     sheet. No loop extension is written, so the last frame is what a
//!     README keeps showing.
//!   * `wave` (default) — the same pen, looping. Each cycle OPENS on the
//!     completed sheet and holds it, then re-plots it. Writes the
//!     NETSCAPE2.0 loop extension. Opening on the finished drawing is
//!     deliberate: the first frame a README paints is the whole chart, never
//!     a half-plotted one, and the reader spends most of the cycle looking
//!     at complete data.
//!
//! `wave` keeps its name because `?motion=wave` is a published query
//! parameter. What it names is now a plot cycle, not a dither phase.
//!
//! A comparison has one preset of its own:
//!
//!   * `race` — every series on the overlay plotted by its own pen at one
//!     shared playhead, so the reader watches the lead change hands. Like
//!     `wave`, each cycle OPENS on the finished sheet and holds it, then
//!     runs the race from the first star; the loop closes back onto the
//!     finished sheet. See [`encode_race`].
//!
//! Generic media (badges, cards, any finished sheet handed in as a string)
//! has no pen at all — see [`encode_media_gif`].

use anyhow::{Context, Result, bail};
use gif::Repeat;
use sha2::{Digest, Sha256};

use crate::chart::{ChartConfig, ChartOpts, Point, render_multi_race, render_svg_frame};
use crate::raster::rasterize_rgba;
use crate::theme::Theme;

pub const MOTION_DRAW: &str = "draw";
pub const MOTION_WAVE: &str = "wave";
pub const MOTION_RACE: &str = "race";
pub const FRAME_COUNT: usize = 5;
pub const DURATION_MS: u32 = 220;

/// Frames in one plot cycle: one held frame of the finished sheet plus the
/// re-plot. About 1.5s end to end.
pub const WAVE_FRAME_COUNT: usize = 10;
/// Delay on each frame of the re-plot.
pub const WAVE_FRAME_DELAY_MS: u32 = 70;
/// Base delay on the one frame that holds the finished sheet. The reader
/// spends most of a cycle here, looking at the whole drawing.
pub const WAVE_HOLD_DELAY_MS: u32 = 900;
/// How many dwell rates a repository can be assigned, and the step between
/// them. Two gitdebt GIFs on one README should not pulse in unison; this is
/// the only thing the per-repository seed changes, because the drawing
/// itself is the same drawing whoever owns it.
const WAVE_DWELL_RATES: u32 = 11;
const WAVE_DWELL_STEP_MS: u32 = 20;

/// Frames in one race cycle: the finished sheet, held, then the race from
/// the first star to just short of the finish, which frame 0 completes.
pub const RACE_FRAME_COUNT: usize = 30;
/// Delay on each frame of the race: about 3.2s from the first star to the
/// finished sheet.
pub const RACE_FRAME_DELAY_MS: u32 = 110;
/// The finished sheet is held long enough to read every name and figure on
/// it before the race runs again.
pub const RACE_HOLD_DELAY_MS: u32 = 3_000;
pub const RACE_TARGET_BYTES: usize = 1_500_000;
/// A race is lettered with every name and count on the sheet, and a share
/// is read at full size, so it is tried at the sheet's own scale first.
/// Each frame after the first carries only what changed, which is what keeps
/// full scale inside the budget.
const RACE_SCALES: [f32; 3] = [1.0, 0.75, 0.5];

/// Delay stamped on a single-frame media GIF. A still has nothing to time,
/// but the container still wants a frame delay.
pub const MEDIA_FRAME_DELAY_MS: u32 = 100;

pub const TARGET_BYTES: usize = 1_000_000;
/// The looping plot gets a little more headroom than the 5-frame draw.
pub const WAVE_TARGET_BYTES: usize = 1_500_000;
pub const MEDIA_TARGET_BYTES: usize = 1_500_000;
pub const HARD_MAX_BYTES: usize = 5_000_000;

/// FNV-1a over a slug: a stable, dependency-free 32-bit seed so every
/// repository gets its own dwell with zero storage.
pub fn fnv1a(s: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in s.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// A complete encoded GIF plus metadata useful to the HTTP/cache layer.
#[derive(Debug)]
pub struct EncodedGif {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub frame_count: usize,
}

/// Stable revision of the exact filtered data being rendered. Including it
/// in the API cache key prevents a completed backfill from reusing an older
/// GIF even when every query option stays the same.
pub fn data_revision(series: &[Point]) -> String {
    let mut hash = Sha256::new();
    hash.update((series.len() as u64).to_be_bytes());
    for point in series {
        hash.update(point.at.timestamp_millis().to_be_bytes());
        hash.update(point.stars.to_be_bytes());
    }
    hex::encode(&hash.finalize()[..12])
}

/// Encode the `draw` preset. Five frames over 220ms is 22.7fps, under the
/// 24fps ceiling. No Netscape loop extension is written, so the GIF plays
/// once and rests on its fully drawn final frame.
///
/// The initial 0.5× render is a README-friendly 600×300 for the default
/// chart. If content complexity pushes it over the 1MB target, progressively
/// smaller deterministic scales are tried. Output above 5MB is rejected.
pub fn encode_draw(
    series: &[Point],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
) -> Result<EncodedGif> {
    encode_bounded(&SHEET_SCALES, TARGET_BYTES, |scale| {
        encode_at_scale(series, cfg, theme, opts, scale)
    })
}

/// Encode the looping `wave` preset: the finished sheet, held, then
/// re-plotted from the origin. Writes the NETSCAPE2.0 loop extension so the
/// cycle repeats forever. `seed` (typically `fnv1a(slug)`) sets only the
/// dwell rate — see [`wave_dwell_ms`]. Deterministic bytes for identical
/// inputs.
pub fn encode_wave(
    series: &[Point],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
    seed: u32,
) -> Result<EncodedGif> {
    encode_bounded(&SHEET_SCALES, WAVE_TARGET_BYTES, |scale| {
        encode_wave_at_scale(series, cfg, theme, opts, seed, scale)
    })
}

/// Encode a comparison as a star race. Every series is cut at one shared
/// playhead and drawn by [`render_multi_race`], the renderer behind the
/// static overlay, so frame 0 (the finished sheet the cycle opens on and
/// holds) is that overlay exactly. Writes the NETSCAPE2.0 loop extension.
/// Deterministic bytes for identical inputs.
///
/// With no series to plot there is nothing to race, and the GIF is one
/// still frame of the empty sheet.
pub fn encode_race(
    series_per_repo: &[(String, Vec<Point>)],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
) -> Result<EncodedGif> {
    // `animate` is SMIL for the SVG endpoint; the frames carry the motion.
    let static_opts = ChartOpts {
        animate: false,
        ..opts.clone()
    };
    let progress = race_progress();
    let Some(svgs) = render_multi_race(series_per_repo, cfg, theme, &static_opts, &progress) else {
        let still = crate::chart::render_multi_svg(series_per_repo, cfg, theme, &static_opts);
        return encode_media_gif(&still, theme.bg);
    };
    let delays: Vec<u32> = (0..RACE_FRAME_COUNT)
        .map(|frame| {
            if frame == 0 {
                RACE_HOLD_DELAY_MS
            } else {
                RACE_FRAME_DELAY_MS
            }
        })
        .collect();
    encode_bounded(&RACE_SCALES, RACE_TARGET_BYTES, |scale| {
        encode_frames(
            &svgs,
            &delays,
            scale,
            Some(Repeat::Infinite),
            theme.bg,
            Layering::Changes,
        )
    })
}

/// The playhead of each race frame. Frame 0 is the finished sheet; the race
/// then runs at an even pace through time from the first star, and stops one
/// step short of the finish so the loop closes onto frame 0 with no
/// duplicate frame and no jump.
fn race_progress() -> [f32; RACE_FRAME_COUNT] {
    let steps = (RACE_FRAME_COUNT - 1) as f32;
    std::array::from_fn(|frame| {
        if frame == 0 {
            1.0
        } else {
            (frame - 1) as f32 / steps
        }
    })
}

/// Encode any self-contained gitdebt SVG as a GIF.
///
/// This path used to march every authored Bayer pattern through one tile so
/// a badge or a card appeared to move while its data stayed complete. The
/// drawing carries no pattern any more, and the rule this path has always
/// held — every frame is fully readable, a reader never sees partial data
/// masquerading as animation — leaves nothing here that could honestly move.
/// A finished sheet handed in as a string has no pen to follow. So a media
/// GIF is one frame of that sheet: the `format=gif` request is answered, and
/// no motion is invented for a still drawing. The star-history presets above
/// still animate, because plotting a chart genuinely has a pen.
///
/// `backdrop` is the theme canvas the source SVG's ink was designed against
/// (`theme.bg`); the frame is flattened onto it before encoding. `&str`
/// rather than `&Theme` because every call site captures it in a `'static`
/// closure.
pub fn encode_media_gif(svg: &str, backdrop: &str) -> Result<EncodedGif> {
    let frames = [crate::raster::freeze_svg_animations(svg)];
    let mut last = None;
    for scale in [1.0_f32, 0.75, 0.5] {
        let encoded = encode_frames(
            &frames,
            &[MEDIA_FRAME_DELAY_MS],
            scale,
            None,
            backdrop,
            Layering::Whole,
        )?;
        if encoded.bytes.len() <= MEDIA_TARGET_BYTES {
            return Ok(encoded);
        }
        last = Some(encoded);
    }
    let encoded = last.context("media GIF scale candidates are non-empty")?;
    if encoded.bytes.len() >= HARD_MAX_BYTES {
        bail!(
            "media GIF exceeds hard byte cap ({} >= {})",
            encoded.bytes.len(),
            HARD_MAX_BYTES
        );
    }
    Ok(encoded)
}

/// Encode a film ([`crate::robot_film`]): whole images, each with its time in
/// milliseconds. It loops.
pub fn encode_film(frames: &[(String, u32)], backdrop: &str) -> Result<EncodedGif> {
    let (svgs, delays): (Vec<String>, Vec<u32>) = frames.iter().cloned().unzip();
    encode_bounded(&[1.0, 0.75, 0.5], MEDIA_TARGET_BYTES, |scale| {
        encode_frames(
            &svgs,
            &delays,
            scale,
            Some(Repeat::Infinite),
            backdrop,
            Layering::Changes,
        )
    })
}

/// The scales a plotted sheet is tried at, largest first: 0.5 is a
/// README-friendly 600×300 for the default chart.
const SHEET_SCALES: [f32; 3] = [0.75, 0.6, 0.45];

/// Shared deterministic scale-retry ladder + hard byte cap.
fn encode_bounded(
    scales: &[f32],
    target_bytes: usize,
    mut encode: impl FnMut(f32) -> Result<EncodedGif>,
) -> Result<EncodedGif> {
    let mut last = None;
    for &scale in scales {
        let encoded = encode(scale)?;
        if encoded.bytes.len() <= target_bytes {
            return Ok(encoded);
        }
        last = Some(encoded);
    }
    let encoded = last.context("GIF scale candidates are non-empty")?;
    if encoded.bytes.len() >= HARD_MAX_BYTES {
        bail!(
            "animated GIF exceeds hard byte cap ({} >= {})",
            encoded.bytes.len(),
            HARD_MAX_BYTES
        );
    }
    Ok(encoded)
}

fn encode_at_scale(
    series: &[Point],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
    scale: f32,
) -> Result<EncodedGif> {
    // Delays total exactly 220ms. Five frames / 0.22s = 22.7fps.
    const DELAYS_MS: [u32; FRAME_COUNT] = [50, 40, 50, 40, 40];
    const SAMPLES: [f32; FRAME_COUNT] = [0.0, 0.25, 0.5, 0.75, 1.0];

    // `animate` is deliberately ignored for GIFs: the raster frames carry
    // the motion and must never include SMIL.
    let static_opts = ChartOpts {
        animate: false,
        ..opts.clone()
    };
    let svgs = SAMPLES
        .into_iter()
        .map(|sample| render_svg_frame(series, cfg, theme, &static_opts, spline_progress(sample)))
        .collect::<Vec<_>>();
    encode_frames(&svgs, &DELAYS_MS, scale, None, theme.bg, Layering::Whole)
}

/// How long one repository's cycle rests on the finished sheet.
///
/// The only per-repository variation in the loop. The plot is the same
/// drawing for every repository, so nothing about the ink depends on the
/// slug; only the rhythm does, and only so that a README carrying several
/// gitdebt GIFs does not have them all restart together.
fn wave_dwell_ms(seed: u32) -> u32 {
    WAVE_HOLD_DELAY_MS + (seed % WAVE_DWELL_RATES) * WAVE_DWELL_STEP_MS
}

fn encode_wave_at_scale(
    series: &[Point],
    cfg: &ChartConfig,
    theme: &Theme,
    opts: &ChartOpts,
    seed: u32,
    scale: f32,
) -> Result<EncodedGif> {
    let static_opts = ChartOpts {
        animate: false,
        ..opts.clone()
    };
    let dwell = wave_dwell_ms(seed);
    let mut delays = Vec::with_capacity(WAVE_FRAME_COUNT);
    let mut svgs = Vec::with_capacity(WAVE_FRAME_COUNT);
    for frame in 0..WAVE_FRAME_COUNT {
        // Frame 0 is the finished sheet. The re-plot runs 1/N..(N-1)/N and
        // stops just short of complete, so frame 0 closes the cycle with no
        // duplicate frame and no visible jump.
        let (progress, delay) = if frame == 0 {
            (1.0, dwell)
        } else {
            let step = frame as f32 / WAVE_FRAME_COUNT as f32;
            (spline_progress(step), WAVE_FRAME_DELAY_MS)
        };
        delays.push(delay);
        svgs.push(render_svg_frame(series, cfg, theme, &static_opts, progress));
    }
    encode_frames(
        &svgs,
        &delays,
        scale,
        Some(Repeat::Infinite),
        theme.bg,
        Layering::Whole,
    )
}

/// GIF carries one bit of alpha, and every frame after the first keeps the
/// one before it underneath, so a transparent pixel in the art would harden
/// every antialiased edge and ghost the previous frame through it. The one
/// bit is spent on [`delta_frame`]'s unchanged pixels instead. The SVG
/// surfaces are transparent by
/// design, so flatten each rasterized frame onto the tone its ink was drawn
/// against before the encoder ever sees it. Integer round-half-up math keeps
/// the result byte-deterministic.
fn flatten_onto(rgba: &mut [u8], backdrop: [u8; 3]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a == 255 {
            continue;
        }
        for (channel, bg) in px[..3].iter_mut().zip(backdrop) {
            *channel = ((*channel as u32 * a + bg as u32 * (255 - a) + 127) / 255) as u8;
        }
        px[3] = 255;
    }
}

/// `#rrggbb` → channels. Theme canvases are always well-formed; an
/// unparseable value falls back to black rather than panicking on a
/// request path.
fn backdrop_rgb(hex: &str) -> [u8; 3] {
    let digits = hex.strip_prefix('#').unwrap_or(hex);
    if digits.len() != 6 {
        return [0, 0, 0];
    }
    let mut out = [0u8; 3];
    for (channel, pair) in out.iter_mut().zip(digits.as_bytes().as_chunks::<2>().0) {
        let Ok(text) = std::str::from_utf8(pair) else {
            return [0, 0, 0];
        };
        let Ok(value) = u8::from_str_radix(text, 16) else {
            return [0, 0, 0];
        };
        *channel = value;
    }
    out
}

/// Quantizer speed. 10 gives stable, compact palettes without making a
/// request-path render unreasonably CPU-heavy.
const QUANTIZE_SPEED: i32 = 10;

/// How the frames after the first are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layering {
    /// Every frame is the whole sheet. The presets that shipped before the
    /// race keep this, so the bytes they already publish do not change.
    Whole,
    /// Every frame after the first carries only the rectangle that changed
    /// since the one before it, with the pixels inside it that did not
    /// change left transparent, and keeps what is under it. A drawing that
    /// moves is mostly a drawing that stays still, so this saves most of the
    /// bytes of a long animation with no change to any frame a reader sees.
    Changes,
}

/// Rasterize each frame SVG at `scale` and encode the GIF. `repeat` writes
/// the NETSCAPE2.0 loop extension (wave, race); `None` plays once (draw) or
/// is a single still (media). Frames are flattened onto `backdrop` first —
/// see [`flatten_onto`].
fn encode_frames(
    svgs: &[String],
    delays_ms: &[u32],
    scale: f32,
    repeat: Option<Repeat>,
    backdrop: &str,
    layering: Layering,
) -> Result<EncodedGif> {
    let backdrop = backdrop_rgb(backdrop);
    let mut encoder: Option<gif::Encoder<Vec<u8>>> = None;
    let mut previous: Option<Vec<u8>> = None;
    let mut dimensions = None;
    for (svg, delay) in svgs.iter().zip(delays_ms) {
        let (mut rgba, width, height) = rasterize_rgba(svg, scale)?;
        flatten_onto(&mut rgba, backdrop);
        match dimensions {
            Some((w, h)) if (w, h) != (width, height) => {
                bail!("GIF frames have inconsistent dimensions")
            }
            None => dimensions = Some((width, height)),
            _ => {}
        }
        let (Ok(screen_w), Ok(screen_h)) = (u16::try_from(width), u16::try_from(height)) else {
            bail!("GIF frame {width}x{height} exceeds the format's limit");
        };
        let encoder = match &mut encoder {
            Some(encoder) => encoder,
            None => {
                let mut fresh =
                    gif::Encoder::new(Vec::new(), screen_w, screen_h, &[]).context("start GIF")?;
                if let Some(repeat) = repeat {
                    fresh.set_repeat(repeat).context("set GIF repeat")?;
                }
                encoder.insert(fresh)
            }
        };
        let mut frame = match (&previous, layering) {
            (Some(before), Layering::Changes) => delta_frame(before, &rgba, width, height),
            _ => gif::Frame::from_rgba_speed(screen_w, screen_h, &mut rgba.clone(), QUANTIZE_SPEED),
        };
        // The container counts delays in hundredths of a second.
        frame.delay = u16::try_from(delay / 10).unwrap_or(u16::MAX);
        frame.dispose = match layering {
            Layering::Whole => gif::DisposalMethod::Background,
            Layering::Changes => gif::DisposalMethod::Keep,
        };
        encoder.write_frame(&frame).context("encode GIF frame")?;
        previous = Some(rgba);
    }
    let (width, height) = dimensions.context("GIF has at least one frame")?;
    let bytes = encoder
        .context("GIF has at least one frame")?
        .into_inner()
        .context("finish GIF")?;
    Ok(EncodedGif {
        bytes,
        width,
        height,
        frame_count: svgs.len(),
    })
}

/// The rectangle of `next` that differs from `before`, as `(x0, y0, x1, y1)`
/// with the far edges exclusive. `None` when the two are identical.
fn changed_rect(
    before: &[u8],
    next: &[u8],
    width: u32,
    height: u32,
) -> Option<(u32, u32, u32, u32)> {
    let row_len = width as usize * 4;
    let mut rect: Option<(u32, u32, u32, u32)> = None;
    for y in 0..height {
        let start = y as usize * row_len;
        let (a, b) = (
            &before[start..start + row_len],
            &next[start..start + row_len],
        );
        if a == b {
            continue;
        }
        let first = a
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0)
            .position(|(p, q)| p != q);
        let last = a
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0)
            .rposition(|(p, q)| p != q);
        let (Some(first), Some(last)) = (first, last) else {
            continue;
        };
        let (x0, x1) = (first as u32, last as u32 + 1);
        rect = Some(match rect {
            None => (x0, y, x1, y + 1),
            Some((rx0, ry0, rx1, _)) => (rx0.min(x0), ry0, rx1.max(x1), y + 1),
        });
    }
    rect
}

/// One frame as the change from the frame before it: the changed rectangle,
/// with every pixel in it that did not change made transparent so the
/// previous frame shows through.
fn delta_frame(before: &[u8], next: &[u8], width: u32, height: u32) -> gif::Frame<'static> {
    let Some((x0, y0, x1, y1)) = changed_rect(before, next, width, height) else {
        // Nothing moved: a one-pixel frame that keeps the timing.
        let mut pixel = next[..4].to_vec();
        let mut frame = gif::Frame::from_rgba_speed(1, 1, &mut pixel, QUANTIZE_SPEED);
        frame.left = 0;
        frame.top = 0;
        return frame;
    };
    let mut patch = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    for y in y0..y1 {
        let start = (y * width + x0) as usize * 4;
        let end = (y * width + x1) as usize * 4;
        for (old, new) in before[start..end]
            .as_chunks::<4>()
            .0
            .iter()
            .zip(next[start..end].as_chunks::<4>().0)
        {
            patch.extend_from_slice(if old == new { &[0, 0, 0, 0] } else { new });
        }
    }
    // Both bounds came from a frame whose sides fit in u16.
    let (w, h) = ((x1 - x0) as u16, (y1 - y0) as u16);
    let mut frame = gif::Frame::from_rgba_speed(w, h, &mut patch, QUANTIZE_SPEED);
    frame.left = x0 as u16;
    frame.top = y0 as u16;
    frame
}

/// Cubic-bezier(0.23, 1, 0.32, 1), matching the SVG draw reveal. Solve the
/// x component by bisection, then evaluate y; fixed iterations keep output
/// deterministic across runs.
fn spline_progress(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    fn cubic(t: f32, a: f32, b: f32) -> f32 {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    }
    let mut lo = 0.0;
    let mut hi = 1.0;
    for _ in 0..18 {
        let mid = (lo + hi) * 0.5;
        if cubic(mid, 0.23, 0.32) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    cubic((lo + hi) * 0.5, 1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use chrono::{TimeZone, Utc};
    use image::AnimationDecoder;
    use image::codecs::gif::GifDecoder;

    use super::*;
    use crate::chart::cumulative_series;
    use crate::theme::{DARK, LIGHT};

    fn series() -> Vec<Point> {
        let arrivals = (0..80)
            .map(|day| Utc.timestamp_opt(1_700_000_000 + day * 86_400, 0).unwrap())
            .collect::<Vec<_>>();
        cumulative_series(&arrivals)
    }

    fn cfg() -> ChartConfig {
        ChartConfig {
            repo: "owner/repo".into(),
            ..ChartConfig::default()
        }
    }

    fn opts() -> ChartOpts {
        ChartOpts {
            animate: true, // encoder must ignore this
            ..ChartOpts::default()
        }
    }

    fn decode(bytes: &[u8]) -> Vec<image::Frame> {
        GifDecoder::new(Cursor::new(bytes))
            .unwrap()
            .into_frames()
            .collect_frames()
            .unwrap()
    }

    fn has_netscape_loop(bytes: &[u8]) -> bool {
        bytes
            .windows(b"NETSCAPE2.0".len())
            .any(|w| w == b"NETSCAPE2.0")
    }

    #[test]
    fn draw_gif_is_bounded_deterministic_and_plays_once() {
        let a = encode_draw(&series(), &cfg(), &LIGHT, &opts()).unwrap();
        let b = encode_draw(&series(), &cfg(), &LIGHT, &opts()).unwrap();
        assert_eq!(a.bytes, b.bytes);
        assert_eq!((a.width, a.height), (660, 330));
        assert_eq!(a.frame_count, FRAME_COUNT);
        assert!(a.bytes.len() <= TARGET_BYTES, "{} bytes", a.bytes.len());
        assert!(a.bytes.len() < HARD_MAX_BYTES);
        assert!(
            !has_netscape_loop(&a.bytes),
            "no loop extension means play once"
        );
        let frames = decode(&a.bytes);
        assert_eq!(frames.len(), FRAME_COUNT);
        assert!(frames.iter().all(|f| f.buffer().dimensions() == (660, 330)));
    }

    #[test]
    fn first_middle_and_final_frames_are_distinct() {
        let gif = encode_draw(&series(), &cfg(), &LIGHT, &opts()).unwrap();
        let frames = decode(&gif.bytes);
        let first = frames.first().unwrap().buffer().as_raw();
        let middle = frames[FRAME_COUNT / 2].buffer().as_raw();
        let final_frame = frames.last().unwrap().buffer().as_raw();
        assert_ne!(first, middle);
        assert_ne!(middle, final_frame);
        assert_ne!(first, final_frame);
    }

    /// Both prints of the drawing are baked into the frames: an embedder
    /// picks one with `?theme=`, and a GIF cannot re-decide later.
    #[test]
    fn light_and_dark_are_baked_and_visibly_different() {
        let light = encode_draw(&series(), &cfg(), &LIGHT, &opts()).unwrap();
        let dark = encode_draw(&series(), &cfg(), &DARK, &opts()).unwrap();
        assert_ne!(light.bytes, dark.bytes);
        let light_px = decode(&light.bytes)[0].buffer().get_pixel(0, 0).0;
        let dark_px = decode(&dark.bytes)[0].buffer().get_pixel(0, 0).0;
        // Paper, and the dark print's ground.
        assert_eq!(&light_px[..3], &[0xff, 0xff, 0xff]);
        assert_eq!(&dark_px[..3], &[0x0c, 0x0f, 0x11]);
        // The chart SVG is transparent; the encoder must have flattened it.
        // Leaked alpha would harden edges and ghost across frames.
        assert_eq!(light_px[3], 0xff);
        assert_eq!(dark_px[3], 0xff);
    }

    /// The looping plot: it opens on the finished sheet, holds it, re-plots,
    /// and closes back onto frame 0 without a duplicate.
    #[test]
    fn wave_gif_opens_finished_loops_and_stays_bounded() {
        let seed = fnv1a("owner/repo");
        let a = encode_wave(&series(), &cfg(), &DARK, &opts(), seed).unwrap();
        let b = encode_wave(&series(), &cfg(), &DARK, &opts(), seed).unwrap();
        assert_eq!(a.bytes, b.bytes, "identical inputs → identical GIF bytes");
        assert_eq!((a.width, a.height), (660, 330));
        assert_eq!(a.frame_count, WAVE_FRAME_COUNT);
        assert!(
            a.bytes.len() <= WAVE_TARGET_BYTES,
            "{} bytes over budget",
            a.bytes.len()
        );
        assert!(
            has_netscape_loop(&a.bytes),
            "wave must write the NETSCAPE2.0 loop extension"
        );

        let frames = decode(&a.bytes);
        assert_eq!(frames.len(), WAVE_FRAME_COUNT);
        // The pen actually moves.
        assert_ne!(
            frames[0].buffer().as_raw(),
            frames[WAVE_FRAME_COUNT / 2].buffer().as_raw(),
            "the re-plot must differ from the finished sheet"
        );
        // Frame 0 is the completed drawing and matches the play-once
        // preset's final frame: the loop never rests on partial data.
        let drawn = encode_draw(&series(), &cfg(), &DARK, &opts()).unwrap();
        assert_eq!(
            frames[0].buffer().as_raw(),
            decode(&drawn.bytes).last().unwrap().buffer().as_raw(),
            "the cycle must open on the finished sheet"
        );
        // Frame 0 rests; every plotted frame runs at the same pen rate.
        let hold = frames[0].delay().numer_denom_ms();
        let plot = frames[1].delay().numer_denom_ms();
        assert_ne!(hold, plot, "the finished sheet must be held longer");
        for frame in &frames[1..] {
            assert_eq!(frame.delay().numer_denom_ms(), plot);
        }
    }

    /// The seed changes the rhythm and nothing else. Two GIFs on one README
    /// should not restart in unison; the ink is the same drawing either way.
    #[test]
    fn wave_dwell_breathes_per_repository() {
        let mine = fnv1a("owner/repo");
        let theirs = fnv1a("other/slug");
        assert_ne!(wave_dwell_ms(mine), wave_dwell_ms(theirs));
        assert!(
            (WAVE_HOLD_DELAY_MS..=WAVE_HOLD_DELAY_MS + (WAVE_DWELL_RATES - 1) * WAVE_DWELL_STEP_MS)
                .contains(&wave_dwell_ms(mine))
        );
        // Every dwell survives the GIF container's 10ms delay quantization.
        for seed in 0..WAVE_DWELL_RATES {
            assert_eq!(wave_dwell_ms(seed) % 10, 0);
        }

        let a = encode_wave(&series(), &cfg(), &LIGHT, &opts(), mine).unwrap();
        let b = encode_wave(&series(), &cfg(), &LIGHT, &opts(), theirs).unwrap();
        assert_ne!(a.bytes, b.bytes, "the dwell differentiates repositories");
        // Only the timing moved: every plotted frame is the same ink.
        for (left, right) in decode(&a.bytes).iter().zip(decode(&b.bytes).iter()) {
            assert_eq!(left.buffer().as_raw(), right.buffer().as_raw());
        }
    }

    #[test]
    fn draw_keeps_play_once_semantics() {
        let draw = encode_draw(&series(), &cfg(), &LIGHT, &opts()).unwrap();
        assert!(
            !has_netscape_loop(&draw.bytes),
            "draw keeps play-once semantics (no loop extension)"
        );
    }

    /// A finished sheet has no pen to follow, so the media path encodes one
    /// readable still rather than inventing motion. It must never loop and
    /// never show partial content.
    #[test]
    fn media_gif_is_one_complete_still_frame() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40" viewBox="0 0 80 40">
  <rect width="80" height="40" fill="#0c0f11" />
  <line x1="8" y1="32" x2="72" y2="32" stroke="#2b2e31" stroke-width="1" />
  <path d="M8 32L40 20L72 10" fill="none" stroke="#f0674e" stroke-width="2" />
  <text x="8" y="14" fill="#e6e8ea" font-size="8">ready</text>
</svg>"##;
        let gif = encode_media_gif(svg, DARK.bg).unwrap();
        assert_eq!(gif.frame_count, 1);
        assert!(
            !has_netscape_loop(&gif.bytes),
            "a still has nothing to loop"
        );
        assert!(gif.bytes.len() <= MEDIA_TARGET_BYTES);
        assert_eq!(decode(&gif.bytes).len(), 1);
        assert_eq!(gif.bytes, encode_media_gif(svg, DARK.bg).unwrap().bytes);
    }

    /// The media path takes an already-transparent SVG, so the flatten has to
    /// happen inside the encoder rather than in the renderers that feed it.
    #[test]
    fn gif_frames_are_flattened_onto_the_theme_canvas() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20" viewBox="0 0 40 20">
  <rect x="8" y="4" width="24" height="12" fill="#5ca5e1" />
</svg>"##;
        let gif = encode_media_gif(svg, DARK.bg).unwrap();
        let frames = decode(&gif.bytes);
        let first = frames[0].buffer();
        assert!(
            first.pixels().all(|px| px.0[3] == 0xff),
            "GIF's single alpha bit must never be spent on the canvas"
        );
        assert_eq!(&first.get_pixel(0, 0).0[..3], &[0x0c, 0x0f, 0x11]);

        // The light print flattens onto paper.
        let light = encode_media_gif(svg, LIGHT.bg).unwrap();
        assert_eq!(
            &decode(&light.bytes)[0].buffer().get_pixel(0, 0).0[..3],
            &[0xff, 0xff, 0xff]
        );
    }

    /// SMIL that reached this path from an `animate=1` renderer is frozen to
    /// its final state before rasterizing: the still shows completed data.
    #[test]
    fn media_still_freezes_any_authored_animation() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20" viewBox="0 0 40 20">
  <rect width="40" height="20" fill="#ffffff" />
  <path d="M4 16L36 4" fill="none" stroke="#cc291f" stroke-width="2" stroke-dasharray="40" stroke-dashoffset="40">
    <animate attributeName="stroke-dashoffset" from="40" to="0" dur="1s" fill="freeze" />
  </path>
</svg>"##;
        let gif = encode_media_gif(svg, LIGHT.bg).unwrap();
        let frozen = decode(&gif.bytes);
        assert_eq!(frozen.len(), 1);
        // The trace is present: a frame stuck at dashoffset 40 would be bare
        // paper, so some pixel has to carry drafting red.
        assert!(
            frozen[0]
                .buffer()
                .pixels()
                .any(|px| px.0[0] > 120 && px.0[1] < 140 && px.0[2] < 140),
            "the frozen still must show the completed trace"
        );
    }

    fn race_pair() -> Vec<(String, Vec<Point>)> {
        let day = |d: i64| Utc.timestamp_opt(1_700_000_000 + d * 86_400, 0).unwrap();
        let early = (0..=100)
            .map(|d| Point {
                at: day(d),
                stars: 10 * d as u32 + 5,
            })
            .collect();
        let late = (40..=100)
            .map(|d| Point {
                at: day(d),
                stars: 40 * (d as u32 - 40) + 1,
            })
            .collect();
        vec![("o/early".to_string(), early), ("o/late".to_string(), late)]
    }

    /// The race opens on the finished overlay, holds it, runs from the first
    /// star and loops. Identical inputs give identical bytes.
    #[test]
    fn race_gif_is_deterministic_loops_and_opens_on_the_static_overlay() {
        // A small sheet keeps the debug-build test quick; the scale ladder
        // is the same at any size.
        let cfg = ChartConfig {
            width: 480,
            height: 240,
            ..ChartConfig::default()
        };
        let a = encode_race(&race_pair(), &cfg, &LIGHT, &opts()).unwrap();
        let b = encode_race(&race_pair(), &cfg, &LIGHT, &opts()).unwrap();
        assert_eq!(a.bytes, b.bytes, "identical inputs → identical GIF bytes");
        assert_eq!(
            (a.width, a.height),
            (480, 240),
            "a race is lettered at full size"
        );
        assert_eq!(a.frame_count, RACE_FRAME_COUNT);
        assert!(
            a.bytes.len() <= RACE_TARGET_BYTES,
            "{} bytes",
            a.bytes.len()
        );
        assert!(has_netscape_loop(&a.bytes));

        let frames = decode(&a.bytes);
        assert_eq!(frames.len(), RACE_FRAME_COUNT);
        assert!(frames.iter().all(|f| f.buffer().dimensions() == (480, 240)));
        // Frame 0 is the still comparison GIF: the same static overlay,
        // rasterized and quantized the same way.
        let static_opts = ChartOpts {
            animate: false,
            ..opts()
        };
        let still_svg = crate::chart::render_multi_svg(&race_pair(), &cfg, &LIGHT, &static_opts);
        let still = encode_media_gif(&still_svg, LIGHT.bg).unwrap();
        assert_eq!(
            frames[0].buffer().as_raw(),
            decode(&still.bytes)[0].buffer().as_raw(),
            "the cycle opens on the static overlay"
        );
        // It is held; the race runs at one pace, and it moves.
        assert_eq!(frames[0].delay().numer_denom_ms(), (RACE_HOLD_DELAY_MS, 1));
        for frame in &frames[1..] {
            assert_eq!(frame.delay().numer_denom_ms(), (RACE_FRAME_DELAY_MS, 1));
        }
        for pair in frames.windows(2) {
            assert_ne!(pair[0].buffer().as_raw(), pair[1].buffer().as_raw());
        }
        // The last race frame is one step short of the finish, so the loop
        // closes onto frame 0 without showing the finished sheet twice.
        assert_ne!(
            frames[RACE_FRAME_COUNT - 1].buffer().as_raw(),
            frames[0].buffer().as_raw()
        );

        let dark = encode_race(&race_pair(), &cfg, &DARK, &opts()).unwrap();
        assert_eq!(
            &decode(&dark.bytes)[0].buffer().get_pixel(0, 0).0[..3],
            &[0x0c, 0x0f, 0x11]
        );
    }

    #[test]
    fn race_progress_opens_finished_and_runs_evenly_from_the_first_star() {
        let progress = race_progress();
        assert_eq!(progress[0], 1.0);
        assert_eq!(progress[1], 0.0);
        let step = progress[2] - progress[1];
        for pair in progress[1..].windows(2) {
            assert!((pair[1] - pair[0] - step).abs() < 1e-6);
        }
        assert!(progress[RACE_FRAME_COUNT - 1] < 1.0);
        assert!((progress[RACE_FRAME_COUNT - 1] + step - 1.0).abs() < 1e-6);
    }

    /// Nothing to plot is nothing to race: one still frame, no loop.
    #[test]
    fn a_race_of_no_series_is_one_still_frame() {
        let empty = vec![("o/none".to_string(), Vec::new())];
        let gif = encode_race(&empty, &ChartConfig::default(), &LIGHT, &opts()).unwrap();
        assert_eq!(gif.frame_count, 1);
        assert!(!has_netscape_loop(&gif.bytes));
    }

    /// A frame after the first carries only the rectangle that changed, with
    /// its unchanged pixels transparent; laid over the frame before, it is
    /// exactly the next frame.
    #[test]
    fn a_change_frame_composites_to_the_next_frame() {
        let (width, height) = (6_u32, 4_u32);
        let white = [0xff, 0xff, 0xff, 0xff];
        let before: Vec<u8> = (0..width * height).flat_map(|_| white).collect();
        let mut next = before.clone();
        let mut paint = |x: u32, y: u32, px: [u8; 4]| {
            let at = ((y * width + x) * 4) as usize;
            next[at..at + 4].copy_from_slice(&px);
        };
        paint(2, 1, [0xcc, 0x29, 0x1f, 0xff]);
        paint(4, 2, [0x11, 0x14, 0x17, 0xff]);
        assert_eq!(
            changed_rect(&before, &next, width, height),
            Some((2, 1, 5, 3))
        );

        let frame = delta_frame(&before, &next, width, height);
        assert_eq!(
            (frame.left, frame.top, frame.width, frame.height),
            (2, 1, 3, 2)
        );
        let palette = frame.palette.as_ref().unwrap();
        let mut composite = before.clone();
        for (i, index) in frame.buffer.iter().enumerate() {
            if Some(*index) == frame.transparent {
                continue;
            }
            let (x, y) = (2 + i as u32 % 3, 1 + i as u32 / 3);
            let at = ((y * width + x) * 4) as usize;
            let rgb = &palette[*index as usize * 3..*index as usize * 3 + 3];
            composite[at..at + 3].copy_from_slice(rgb);
        }
        assert_eq!(composite, next);

        // Nothing moved: one pixel, kept only for its timing.
        assert_eq!(changed_rect(&before, &before, width, height), None);
        let idle = delta_frame(&before, &before, width, height);
        assert_eq!((idle.width, idle.height), (1, 1));
    }

    #[test]
    fn backdrop_parsing_never_panics() {
        assert_eq!(backdrop_rgb("#0c0f11"), [0x0c, 0x0f, 0x11]);
        assert_eq!(backdrop_rgb("ffffff"), [0xff, 0xff, 0xff]);
        for bad in ["", "#fff", "#gggggg", "nonsense", "#00ff0"] {
            assert_eq!(backdrop_rgb(bad), [0, 0, 0]);
        }
    }

    #[test]
    fn fnv1a_is_stable_and_slug_sensitive() {
        assert_eq!(fnv1a(""), 0x811c_9dc5);
        assert_eq!(fnv1a("owner/repo"), fnv1a("owner/repo"));
        assert_ne!(fnv1a("owner/repo"), fnv1a("owner/repo2"));
    }

    #[test]
    fn data_revision_tracks_exact_filtered_series() {
        let a = series();
        let mut b = a.clone();
        b.last_mut().unwrap().stars += 1;
        assert_eq!(data_revision(&a), data_revision(&a));
        assert_ne!(data_revision(&a), data_revision(&b));
        assert_ne!(data_revision(&[]), data_revision(&a));
    }

    #[test]
    fn spline_has_correct_endpoints_and_is_monotonic() {
        assert_eq!(spline_progress(0.0), 0.0);
        assert_eq!(spline_progress(1.0), 1.0);
        let samples = (0..=20)
            .map(|i| spline_progress(i as f32 / 20.0))
            .collect::<Vec<_>>();
        assert!(samples.windows(2).all(|w| w[0] <= w[1]));
    }
}
