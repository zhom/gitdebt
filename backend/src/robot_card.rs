//! The robot as a README image: it shows a repository's star count on its
//! visor.
//!
//! Its cycle opens on the count. The eyes then turn to stars, the head turns
//! once around, rests as the logo, looks about, faces the reader again and
//! counts up to the same figure. The still image is the first view.

use crate::motion::{self, CYCLE_S, grouped};
use crate::robot::{self, Eyes, Look, Outline, Pose};
use crate::robot_film::{self, FACING, Film, Place};
use crate::texture::{SANS, coord, escape_xml, fit};
use crate::theme::Theme;

pub const WIDTH: f32 = 440.0;
pub const HEIGHT: f32 = 330.0;
/// Width of the logo's ink. The head of every other view fits beside it.
const ROBOT_W: f32 = 300.0;
const ROBOT_Y: f32 = 26.0;

pub struct RobotCard<'a> {
    pub repo: &'a str,
    /// `None` until the star count is known.
    pub stars: Option<u64>,
}

/// The count as the visor letters it: whole while it fits, short above that.
fn reading(stars: u64) -> String {
    let short = |unit: f64, name: &str| {
        let value = stars as f64 / unit;
        // Cut and not rounded: 99,999 is not 100K yet.
        let tenths = (value * 10.0).floor() / 10.0;
        if tenths >= 100.0 || tenths.fract() == 0.0 {
            format!("{}{name}", tenths.floor())
        } else {
            format!("{tenths:.1}{name}")
        }
    };
    match stars {
        0..=99_999 => grouped(stars as i64),
        100_000..=999_999 => short(1_000.0, "K"),
        _ => short(1_000_000.0, "M"),
    }
}

/// What the robot knows about a few counts. Everyone else gets star eyes.
fn aside(stars: u64) -> Option<String> {
    match stars {
        42 => Some("??".into()),
        404 => Some("FOUND".into()),
        1_337 => Some("LEET".into()),
        n if n >= 256 && n.is_power_of_two() => Some(format!("2^{}", n.trailing_zeros())),
        _ => None,
    }
}

fn letters(text: &str) -> Vec<Outline> {
    robot::lettering(text, 206.0, 66.0)
}

fn showing(text: &str) -> Look {
    Look {
        screen: Some(letters(text)),
        ..Look::at(FACING)
    }
}

fn film(card: &RobotCard<'_>) -> Film {
    let mut film = Film::new(20.0);
    let rest = Look::at(robot::rest());
    let text = card.stars.map_or_else(|| "HI!".to_string(), reading);
    let shown = showing(&text);

    film.hold(&shown, 3.4);
    let starry = Look {
        eyes: Eyes::Star,
        ..Look::at(FACING)
    };
    match card.stars.and_then(aside) {
        Some(aside) => {
            let aside = showing(&aside);
            film.turn(0.3, &shown, &aside);
            film.hold(&aside, 1.5);
            film.turn(0.3, &aside, &starry);
        }
        None => film.turn(0.3, &shown, &starry),
    }
    // Two nods.
    film.play(0.9, |t| Look {
        pose: Pose {
            pitch: -0.13 * (t * std::f64::consts::TAU).sin().abs(),
            ..FACING
        },
        ..starry.clone()
    });
    film.spin(1.2, FACING, Eyes::Star);
    film.hold(&rest, 1.0);
    film.blink(&rest);
    film.hold(&rest, 0.5);
    for (gaze, seconds) in [((-15.0, 4.0), 0.4), ((15.0, -5.0), 0.4)] {
        film.hold(
            &Look {
                gaze,
                ..rest.clone()
            },
            seconds,
        );
    }
    film.hold(&rest, 0.3);
    match card.stars {
        Some(stars) if stars > 9 => {
            film.turn(0.45, &rest, &showing("0"));
            film.play(0.8, |t| {
                let part = 1.0 - (1.0 - t).powi(3);
                showing(&reading((stars as f64 * part).round() as u64))
            });
        }
        _ => film.turn(0.45, &rest, &shown),
    }
    film.hold_until(&shown, CYCLE_S);
    film
}

fn document(card: &RobotCard<'_>, theme: &Theme, motion: &str, robot: &str) -> String {
    let said = card.stars.map_or_else(
        || format!("{} on gitdebt", card.repo),
        |stars| format!("{}: {} stars", card.repo, grouped(stars as i64)),
    );
    let measure = match card.stars {
        Some(1) => "star on GitHub",
        Some(_) => "stars on GitHub",
        None => "on gitdebt",
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH:.0} {HEIGHT:.0}" width="{WIDTH:.0}" height="{HEIGHT:.0}" role="img" aria-label="{said}">
{motion}{robot}  <text x="{mid}" y="282" text-anchor="middle" fill="{fg}" font-family="{SANS}" font-size="17" font-weight="600">{repo}</text>
  <text x="{mid}" y="303" text-anchor="middle" fill="{ink3}" font-family="{SANS}" font-size="13">{measure}, by gitdebt</text>
</svg>"##,
        said = escape_xml(&said),
        mid = coord(WIDTH / 2.0),
        repo = escape_xml(&fit(card.repo, 17.0, WIDTH - 32.0)),
        fg = theme.fg,
        ink3 = theme.ink_3,
    )
}

fn place(theme: &Theme) -> Place<'static> {
    Place {
        x: (WIDTH - ROBOT_W) / 2.0,
        y: ROBOT_Y,
        width: ROBOT_W,
        ink: theme.fg,
        ground: None,
    }
}

fn still(look: &Look, theme: &Theme) -> String {
    format!(
        "  <g class=\"head\">{}</g>\n",
        robot_film::still(look, &place(theme))
    )
}

pub fn render(card: &RobotCard<'_>, theme: &Theme) -> String {
    let film = film(card);
    let reel = film.reel("robot", "head", &place(theme));
    let first = still(&film.shots[0].look, theme);
    document(
        card,
        theme,
        &motion::sheet(&reel.css),
        &format!("{}{first}", reel.svg),
    )
}

/// The same cycle as whole images, each with its time in milliseconds.
pub fn frames(card: &RobotCard<'_>, theme: &Theme) -> Vec<(String, u32)> {
    film(card)
        .shots
        .iter()
        .map(|shot| {
            (
                document(card, theme, "", &still(&shot.look, theme)),
                (shot.seconds * 1_000.0).round() as u32,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DARK, LIGHT};

    fn card(stars: Option<u64>) -> RobotCard<'static> {
        RobotCard {
            repo: "foo/bar",
            stars,
        }
    }

    #[test]
    fn the_visor_never_overstates_a_count() {
        for (stars, text) in [
            (0, "0"),
            (5_138, "5,138"),
            (99_999, "99,999"),
            (100_000, "100K"),
            (249_990, "249K"),
            (999_999, "999K"),
            (1_000_000, "1M"),
            (1_260_000, "1.2M"),
        ] {
            assert_eq!(reading(stars), text);
        }
    }

    #[test]
    fn a_few_counts_have_a_line_of_their_own() {
        assert_eq!(aside(404).as_deref(), Some("FOUND"));
        assert_eq!(aside(1_337).as_deref(), Some("LEET"));
        assert_eq!(aside(4_096).as_deref(), Some("2^12"));
        assert_eq!(aside(128), None);
        assert_eq!(aside(5_138), None);
    }

    #[test]
    fn the_cycle_fits_and_ends_where_it_starts() {
        for stars in [None, Some(1), Some(404), Some(5_138), Some(1_048_576)] {
            let film = film(&card(stars));
            assert!((film.seconds() - CYCLE_S).abs() < 0.01, "{stars:?}");
            let [first, .., last] = &film.shots[..] else {
                panic!("a film has shots");
            };
            assert_eq!(robot::outlines(&first.look), robot::outlines(&last.look));
        }
    }

    #[test]
    fn the_still_image_states_the_count() {
        let svg = render(&card(Some(5_138)), &LIGHT);
        let still = motion::strip(&svg);
        assert!(still.contains("aria-label=\"foo/bar: 5,138 stars\""));
        assert!(!still.contains("@keyframes") && !still.contains("robot-film"));
        assert_eq!(still.matches("<path").count(), 1);
        assert_eq!(svg, render(&card(Some(5_138)), &LIGHT));
        assert_ne!(svg, render(&card(Some(5_138)), &DARK));
        assert!(svg.len() < 150_000, "{} bytes", svg.len());
    }

    #[test]
    fn a_repository_without_a_count_gets_a_greeting() {
        let svg = render(&card(None), &LIGHT);
        assert!(svg.contains("foo/bar on gitdebt"));
        assert!(!svg.contains("star"), "nothing is claimed");
    }
}
