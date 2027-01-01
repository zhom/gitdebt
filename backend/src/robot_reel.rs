//! Films of the logo alone: the one in this repository's README, and the short
//! loops that a chat takes as emojis.

use std::f64::consts::TAU;

use crate::brand::{INK_H, INK_W};
use crate::motion::{self, CYCLE_S};
use crate::robot::{self, Eyes, Look, Pose};
use crate::robot_film::{self, FACING, Film, Place, between, ease};

const SIZE: f32 = 128.0;

/// The logo as an SVG that looks about, blinks and turns around.
pub fn logo(ink: &str) -> String {
    let (width, height) = (240.0, 180.0);
    let mark = 176.0;
    let place = Place {
        x: (width - mark) / 2.0,
        y: (height - mark * INK_H / INK_W) / 2.0,
        width: mark,
        ink,
        ground: None,
    };
    let rest = Look::at(robot::rest());
    let aside = Look::at(Pose {
        yaw: -rest.pose.yaw,
        roll: -rest.pose.roll,
        ..rest.pose
    });
    let mut film = Film::new(24.0);
    film.hold(&rest, 2.0);
    film.blink(&rest);
    film.hold(&rest, 0.9);
    film.play(0.5, |t| Look::at(between(rest.pose, aside.pose, ease(t))));
    film.hold(&aside, 1.1);
    film.blink(&aside);
    film.hold(&aside, 0.4);
    film.spin(1.3, aside.pose, Eyes::Star);
    film.hold(&rest, 2.6);
    film.blink(&rest);
    film.hold_until(&rest, CYCLE_S);
    let reel = film.reel("robot", "still", &place);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\" role=\"img\" aria-label=\"gitdebt robot\">\n{}{}  <g class=\"still\">{}</g>\n</svg>\n",
        motion::sheet(&reel.css),
        reel.svg,
        robot_film::still(&rest, &place),
    )
}

/// Loops for a chat, by name. Each one ends in the view it starts from.
pub fn emojis() -> Vec<(&'static str, Film)> {
    let rest = Look::at(robot::rest());
    let facing = |eyes| Look {
        eyes,
        ..Look::at(FACING)
    };
    let new = || Film::new(20.0);

    let mut spin = new();
    let note = robot::lettering("TODO", 170.0, 56.0);
    spin.play(1.6, |t| Look {
        note: note.clone(),
        ..Look::at(Pose {
            yaw: rest.pose.yaw + TAU * t,
            ..FACING
        })
    });

    let mut yes = new();
    yes.play(0.9, |t| Look {
        pose: Pose {
            pitch: -0.32 * (t * TAU).sin(),
            ..FACING
        },
        ..facing(Eyes::Happy)
    });

    let mut no = new();
    no.play(0.8, |t| {
        Look::at(Pose {
            yaw: 0.55 * (t * TAU).sin(),
            ..FACING
        })
    });

    let mut star = new();
    star.hold(&rest, 0.6);
    let starry = facing(Eyes::Star);
    star.turn(0.4, &rest, &starry);
    star.hold(&starry, 0.9);
    star.turn(0.4, &starry, &rest);

    let mut love = new();
    love.play(1.2, |t| Look {
        pose: Pose {
            yaw: 0.3 * (t * TAU).sin(),
            pitch: 0.0,
            roll: 0.16 * (t * TAU).sin(),
        },
        ..facing(Eyes::Heart)
    });

    let mut dizzy = new();
    dizzy.play(1.2, |t| Look {
        pose: Pose {
            yaw: 0.22 * (t * TAU).cos(),
            pitch: 0.22 * (t * TAU).sin(),
            roll: 0.0,
        },
        twist: TAU * t,
        ..Look::at(FACING)
    });

    vec![
        ("spin", spin),
        ("yes", yes),
        ("no", no),
        ("star", star),
        ("love", love),
        ("dizzy", dizzy),
    ]
}

/// The frames of an emoji: the robot in white on the black of the app icon, so
/// that it reads on every chat theme.
pub fn emoji_frames(film: &Film) -> Vec<(String, u32)> {
    let mark = SIZE * 0.86;
    let place = Place {
        x: (SIZE - mark) / 2.0,
        y: (SIZE - mark * INK_H / INK_W) / 2.0,
        width: mark,
        ink: "#ffffff",
        ground: None,
    };
    film.shots
        .iter()
        .map(|shot| {
            (
                format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {SIZE} {SIZE}\"><rect width=\"{SIZE}\" height=\"{SIZE}\" fill=\"#000000\"/>{}</svg>",
                    robot_film::still(&shot.look, &place),
                ),
                (shot.seconds * 1_000.0).round() as u32,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_moving_logo_rests_as_the_logo() {
        let svg = logo("#111417");
        let still = motion::strip(&svg);
        assert_eq!(still.matches("<path").count(), 1);
        assert!(svg.contains("prefers-reduced-motion: no-preference"));
        assert!(svg.len() < 120_000, "{} bytes", svg.len());
    }

    #[test]
    fn an_emoji_is_small_enough_for_a_chat() {
        for (name, film) in emojis() {
            let gif =
                crate::animated_gif::encode_film(&emoji_frames(&film), "#000000").expect("encode");
            assert_eq!((gif.width, gif.height), (128, 128), "{name}");
            // Slack refuses a larger emoji.
            assert!(gif.bytes.len() < 128 * 1_024, "{name}: {}", gif.bytes.len());
        }
    }
}
