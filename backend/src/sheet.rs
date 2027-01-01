//! The frame every README asset shares.
//!
//! A sheet opens with its subject, one figure at display size, what the figure
//! measures, and one line of detail. It closes with the gitdebt mark. The
//! drawing owns everything between.
//!
//! Sheets are 880 units wide because a README column is about that many pixels:
//! 13 units of lettering stay 12 pixels tall there.

use crate::brand;
use crate::motion;
use crate::texture::{SANS, coord, escape_xml, fit};
use crate::theme::Theme;

pub const WIDTH: f32 = 880.0;
pub const MARGIN: f32 = 32.0;
/// Where a drawing may begin under the header.
pub const HEADER_H: f32 = 148.0;
/// Room the closing mark takes under a drawing.
pub const FOOTER_H: f32 = 44.0;

pub struct Sheet<'a> {
    pub width: f32,
    pub height: f32,
    /// Read aloud in place of the drawing.
    pub aria: &'a str,
    pub subject: &'a str,
    /// The display figure. Empty letters `measure` as a title instead.
    pub figure: &'a str,
    pub measure: &'a str,
    pub detail: &'a str,
    /// Fills and strokes only this drawing uses.
    pub css: &'a str,
    /// Motion only this drawing uses. The figure brings its own.
    pub motion: &'a str,
}

impl Sheet<'_> {
    /// Set `drawing` in the frame.
    pub fn draw(&self, drawing: &str, theme: &Theme) -> String {
        let (figure, figure_css, measure) = if self.figure.is_empty() {
            (
                String::new(),
                String::new(),
                format!(
                    "  <text x=\"{MARGIN}\" y=\"98\" fill=\"{}\" font-family=\"{SANS}\" font-size=\"38\" font-weight=\"700\">{}</text>\n",
                    theme.fg,
                    escape_xml(self.measure),
                ),
            )
        } else {
            let counter = motion::counter(self.figure, MARGIN, 104.0, 56.0, theme.fg);
            let measure = format!(
                "  <text class=\"m\" x=\"{}\" y=\"104\">{}</text>\n",
                coord(MARGIN + counter.width + 12.0),
                escape_xml(self.measure),
            );
            (counter.svg, counter.css, measure)
        };
        let detail = if self.detail.is_empty() {
            String::new()
        } else {
            format!(
                "  <text class=\"q\" x=\"{MARGIN}\" y=\"128\">{}</text>\n",
                escape_xml(self.detail)
            )
        };
        let footer = brand::moving_lockup(self.width - MARGIN, self.height - 18.0, theme);
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-label="{aria}">
  <style><![CDATA[
    .n {{ fill: {fg}; font: 600 17px {SANS}; }}
    .m {{ fill: {muted}; font: 15px {SANS}; }}
    .q {{ fill: {ink3}; font: 13px {SANS}; }}
    .v {{ fill: {fg}; font: 600 14px {SANS}; }}
    .footer-link {{ fill: {muted}; font: 600 13px {SANS}; }}
{css}  ]]></style>
{motion}  <text class="n" x="{MARGIN}" y="40">{subject}</text>
{figure}{measure}{detail}{drawing}{footer}</svg>"##,
            w = self.width.round(),
            h = self.height.round(),
            aria = escape_xml(self.aria),
            subject = escape_xml(&fit(self.subject, 17.0, self.width - MARGIN * 2.0)),
            fg = theme.fg,
            muted = theme.muted,
            ink3 = theme.ink_3,
            css = self.css,
            motion = motion::sheet(&format!("{figure_css}{}{}", self.motion, footer.css)),
            footer = footer.svg,
        )
    }
}

/// A sheet with nothing to plot: it names the subject and says why.
pub fn empty(subject: &str, reason: &str, theme: &Theme) -> String {
    Sheet {
        width: WIDTH,
        height: 180.0,
        aria: &format!("{subject}: {reason}"),
        subject,
        figure: "",
        measure: "",
        detail: "",
        css: "",
        motion: "",
    }
    .draw(
        &format!(
            "  <text class=\"m\" x=\"{MARGIN}\" y=\"92\">{}</text>\n",
            escape_xml(reason)
        ),
        theme,
    )
}

/// Keep the end of `text`: the end of a path says which file it is.
pub fn tail(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_string();
    }
    ['…']
        .into_iter()
        .chain(text.chars().skip(count + 1 - max))
        .collect()
}

/// Keep the start of `text`: the start of a name says who it is.
pub fn head(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    text.chars().take(max - 1).chain(['…']).collect()
}

/// "1 commit", "1,749 commits".
pub fn count_of(n: i64, unit: &str) -> String {
    format!(
        "{} {unit}{}",
        motion::grouped(n),
        if n == 1 { "" } else { "s" }
    )
}
