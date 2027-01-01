//! The motion layer of a README asset.
//!
//! GitHub shows an SVG through `<img>`, where scripts and pointer events are
//! off but CSS animation plays. Every moving asset therefore keeps its motion
//! in one stylesheet, separate from the drawing:
//!
//! - The attributes of the drawing always describe the finished sheet. A
//!   consumer that ignores the stylesheet (a rasterizer, npm, PyPI) shows all
//!   of the data.
//! - [`strip`] removes the stylesheet, and what is left is the static asset.
//! - The rules sit inside `prefers-reduced-motion: no-preference`, so a reader
//!   who asks for less motion gets the finished sheet.
//!
//! A README image starts its clock when it loads, not when a reader scrolls to
//! it. Motion therefore repeats on [`CYCLE_S`], and each cycle spends most of
//! its time on the finished drawing.

use crate::texture::coord;

/// One full cycle: the drawing builds, then holds.
pub const CYCLE_S: f32 = 14.0;

const OPEN: &str = "<style data-motion=\"true\">";
const CLOSE: &str = "</style>";
/// Opens the frames of a film ([`crate::robot_film`]), which only motion shows.
/// Nothing inside it may be an `<svg>` of its own.
pub const FILM_OPEN: &str = "<svg data-motion=\"true\"";
pub const FILM_CLOSE: &str = "</svg>";

/// Wrap motion rules in the one stylesheet [`strip`] knows how to remove.
pub fn sheet(css: &str) -> String {
    format!(
        "  {OPEN}<![CDATA[\n@media (prefers-reduced-motion: no-preference) {{\n{css}}}\n]]>{CLOSE}\n"
    )
}

/// The same asset without its motion.
pub fn strip(svg: &str) -> String {
    [(OPEN, CLOSE), (FILM_OPEN, FILM_CLOSE)].into_iter().fold(
        svg.to_string(),
        |svg, (open, close)| {
            let mut out = String::with_capacity(svg.len());
            let mut rest = svg.as_str();
            while let Some(start) = rest.find(open) {
                let Some(end) = rest[start..].find(close) else {
                    break;
                };
                out.push_str(rest[..start].trim_end_matches(' '));
                rest = rest[start + end + close.len()..].trim_start_matches('\n');
            }
            out.push_str(rest);
            out
        },
    )
}

/// Advance of one tabular digit, and of a separator, in ems.
const DIGIT_EM: f32 = 0.62;
const MARK_EM: f32 = 0.3;
/// Line step between the digits of a wheel, in ems.
const WHEEL_EM: f32 = 1.2;

/// A figure lettered as a counter: each digit sits on its own wheel.
pub struct Counter {
    pub svg: String,
    pub css: String,
    pub width: f32,
}

/// Letter `text` with its left edge at `x` and its baseline at `baseline`.
///
/// Only digits get a wheel. The wheel's static transform already shows the
/// right digit, so the figure is correct with no stylesheet at all.
pub fn counter(text: &str, x: f32, baseline: f32, size: f32, ink: &str) -> Counter {
    let step = size * WHEEL_EM;
    let mut svg = format!(
        "  <g fill=\"{ink}\" font-family=\"{sans}\" font-size=\"{size}\" font-weight=\"700\" text-anchor=\"middle\">\n",
        sans = crate::texture::SANS,
        size = coord(size),
    );
    let mut used = [false; 10];
    let mut cursor = x;
    for (index, ch) in text.chars().enumerate() {
        let width = size
            * if ch.is_ascii_digit() {
                DIGIT_EM
            } else {
                MARK_EM.max(em_of(ch))
            };
        let mid = width / 2.0;
        match ch.to_digit(10) {
            Some(digit) => {
                used[digit as usize] = true;
                let top = baseline - size * 0.94;
                svg.push_str(&format!(
                    "    <svg x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\"><g class=\"w{digit}\" style=\"animation-delay:{delay}ms\" transform=\"translate(0 {shift})\">",
                    x = coord(cursor),
                    y = coord(top),
                    w = coord(width),
                    h = coord(size * 1.14),
                    delay = index * 70,
                    shift = coord(-(digit as f32) * step),
                ));
                for value in 0..=digit {
                    svg.push_str(&format!(
                        "<text x=\"{}\" y=\"{}\">{value}</text>",
                        coord(mid),
                        coord(size * 0.94 + value as f32 * step),
                    ));
                }
                svg.push_str("</g></svg>\n");
            }
            None => svg.push_str(&format!(
                "    <text x=\"{}\" y=\"{}\">{}</text>\n",
                coord(cursor + mid),
                coord(baseline),
                crate::texture::escape_xml(&ch.to_string()),
            )),
        }
        cursor += width;
    }
    svg.push_str("  </g>\n");
    let mut css = String::new();
    for (digit, _) in used
        .iter()
        .enumerate()
        .filter(|(digit, used)| **used && *digit > 0)
    {
        let shift = coord(-(digit as f32) * step);
        css.push_str(&format!(
            "@keyframes w{digit} {{ 0% {{ transform: translateY(0px); }} 12%, 100% {{ transform: translateY({shift}px); }} }}\n\
.w{digit} {{ animation: w{digit} {CYCLE_S}s cubic-bezier(0.2, 0.9, 0.2, 1) infinite backwards; }}\n",
        ));
    }
    Counter {
        svg,
        css,
        width: cursor - x,
    }
}

fn em_of(ch: char) -> f32 {
    match ch {
        'k' | 'K' => 0.6,
        'M' => 0.9,
        'B' => 0.68,
        '+' => 0.62,
        _ => MARK_EM,
    }
}

/// 1234567 → "1,234,567".
pub fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `ink` moved `share` of the way to `ground`, both `#rrggbb`.
///
/// The three faces of a solid are one ink in three flat tones. Baking them
/// keeps the asset free of opacity, which composites differently on every page.
pub fn tone(ink: &str, ground: &str, share: f32) -> String {
    let channel = |hex: &str, at: usize| {
        hex.get(at..at + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .unwrap_or(0) as f32
    };
    let mix = |at: usize| {
        let (from, to) = (channel(ink, at), channel(ground, at));
        (from + (to - from) * share.clamp(0.0, 1.0)).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", mix(1), mix(3), mix(5))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_leaves_the_finished_drawing() {
        let moving = format!("<svg>\n{}  <path d=\"M0 0\" />\n</svg>", sheet(".a { }\n"));
        assert!(moving.contains("prefers-reduced-motion: no-preference"));
        assert_eq!(strip(&moving), "<svg>\n  <path d=\"M0 0\" />\n</svg>");
        assert_eq!(strip("<svg></svg>"), "<svg></svg>");
        let film = format!("<svg>\n  {FILM_OPEN} width=\"9\"><g></g>{FILM_CLOSE}\n<g></g></svg>");
        assert_eq!(strip(&film), "<svg>\n<g></g></svg>");
    }

    #[test]
    fn a_counter_rests_on_its_own_digits() {
        let counter = counter("5,138", 10.0, 80.0, 50.0, "#111417");
        // The wheel for 5 is shifted five steps, so 5 shows without any CSS.
        assert!(counter.svg.contains("transform=\"translate(0 -300.00)\""));
        assert!(counter.css.contains("@keyframes w5"));
        assert!(!counter.css.contains("@keyframes w9"));
        assert!(counter.width > 100.0);
    }

    #[test]
    fn grouping_and_tones() {
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_234_567), "1,234,567");
        assert_eq!(tone("#000000", "#ffffff", 0.5), "#808080");
        assert_eq!(tone("#cc291f", "#ffffff", 0.0), "#cc291f");
    }
}
