use bevy::prelude::{Color, Luminance, Mix};

use crate::dynamics::Velocity;
use crate::music::KeyColor;
use crate::performance::{Grade, Timing};
use crate::song::Hand;

/// Headings and the main accent: a soft lavender.
pub const ACCENT: Color = Color::srgb(0.74, 0.68, 1.0);
/// Yellow, kept for emphasis: chord badges, perfect hits, top grades.
pub const HIGHLIGHT: Color = Color::srgb(1.0, 0.82, 0.36);

pub const BACKGROUND: Color = Color::srgb(0.045, 0.047, 0.085);
/// Top of the falling area's backdrop gradient.
pub const BACKDROP_GLOW: Color = Color::srgba(0.24, 0.20, 0.50, 0.38);
/// What the backdrop glow becomes at the top of a streak.
pub const BACKDROP_FIRE: Color = Color::srgba(0.50, 0.07, 0.22, 0.60);
/// Streaks, challenges and other "keep it going" lines: a light raspberry.
pub const FIRE: Color = Color::srgb(0.96, 0.42, 0.55);
/// Darker lanes under the black keys.
pub const BLACK_LANE: Color = Color::srgba(0.0, 0.0, 0.0, 0.28);
pub const PAPER: Color = Color::srgb(0.96, 0.94, 0.88);
pub const INK: Color = Color::srgb(0.10, 0.10, 0.12);
/// Noteheads you've played correctly.
pub const PLAYED_INK: Color = Color::srgb(0.22, 0.34, 0.74);
pub const STAFF_LINE: Color = Color::srgb(0.35, 0.35, 0.38);
pub const PLAYHEAD: Color = Color::srgb(0.62, 0.12, 0.28);
pub const GUIDE: Color = Color::srgb(0.11, 0.11, 0.19);
pub const BAR_LINE: Color = Color::srgb(0.17, 0.16, 0.28);
pub const HIT_LINE: Color = Color::srgb(0.70, 0.62, 1.0);
pub const MISSED: Color = Color::srgb(0.86, 0.22, 0.34);
pub const WHITE_KEY: Color = Color::srgb(0.97, 0.97, 0.95);
pub const BLACK_KEY: Color = Color::srgb(0.07, 0.07, 0.08);
/// Hand-position shift markers on bars.
pub const SHIFT: Color = HIGHLIGHT;
/// "softer"/"louder" coaching under hits.
pub const TOUCH_CUE: Color = Color::srgb(0.80, 0.70, 1.0);
/// Text drawn on light and dark surfaces.
pub const DARK_INK: Color = Color::srgb(0.04, 0.04, 0.06);
pub const LIGHT_INK: Color = Color::srgb(0.97, 0.97, 0.95);
/// A stray key, and the "try E4" hint pointing at the right one.
pub const PRESSED: Color = HIGHLIGHT;
/// Cards and panels floating over the game.
pub const PANEL: Color = Color::srgba(0.07, 0.07, 0.13, 0.96);
/// Clickable buttons.
pub const BUTTON: Color = Color::srgb(0.12, 0.13, 0.23);
pub const BUTTON_HOVER: Color = Color::srgb(0.18, 0.19, 0.33);
pub const BUTTON_PRESSED: Color = Color::srgb(0.42, 0.12, 0.26);
/// The setting in effect, and the main action.
pub const BUTTON_SELECTED: Color = Color::srgb(0.27, 0.19, 0.46);
pub const BUTTON_BORDER: Color = Color::srgb(0.24, 0.25, 0.42);
/// Notes around a drilled section (warm-up and tail): greyed out.
pub const DRILL_CONTEXT: Color = Color::srgba(0.55, 0.55, 0.60, 0.45);
/// The chord shortcut tag in a button's corner.
pub const CHORD_BADGE: Color = HIGHLIGHT;
/// A chord badge whose chord the held keys are heading for.
pub const CHORD_HINT: Color = Color::srgb(0.50, 0.85, 1.0);
pub const KEY_LABEL: Color = Color::srgb(0.45, 0.45, 0.50);
pub const HUD_TEXT: Color = Color::srgb(0.86, 0.86, 0.92);
pub const HUD_DIM: Color = Color::srgb(0.52, 0.52, 0.64);
pub const PROGRESS_TRACK: Color = Color::srgb(0.15, 0.15, 0.25);
/// The looped section on the progress strip.
pub const LOOP_REGION: Color = Color::srgba(1.0, 0.82, 0.36, 0.55);
pub const PROGRESS_FILL: Color = Color::srgb(0.52, 0.48, 0.92);

pub fn hand(hand: Hand) -> Color {
    match hand {
        Hand::Right => Color::srgb(0.78, 0.45, 0.86),
        Hand::Left => Color::srgb(0.32, 0.58, 0.98),
    }
}

/// Bars and keys while their note is sounding.
pub fn hand_lit(hand: Hand) -> Color {
    match hand {
        Hand::Right => Color::srgb(0.94, 0.78, 1.0),
        Hand::Left => Color::srgb(0.62, 0.80, 1.0),
    }
}

/// A key tinted ahead of its note, keeping a hint of the key's own colour.
pub fn hand_hint(hand: Hand, key: KeyColor) -> Color {
    match key {
        KeyColor::White => WHITE_KEY.mix(&self::hand(hand), 0.45),
        KeyColor::Black => BLACK_KEY.mix(&self::hand(hand), 0.55),
    }
}

/// Whichever ink reads better on `background` (by WCAG luminance; the two
/// contrasts are equal around 0.18).
pub fn ink_on(background: Color) -> Color {
    let c = background.to_linear();
    let luminance = 0.2126 * c.red + 0.7152 * c.green + 0.0722 * c.blue;
    if luminance > 0.18 {
        DARK_INK
    } else {
        LIGHT_INK
    }
}

/// Shade a bar by how loudly its note is marked: soft notes sink towards
/// the background, loud ones stand out brighter. Mezzo-forte is unchanged.
pub fn by_dynamics(color: Color, velocity: Velocity) -> Color {
    let lean = (f32::from(velocity.value()) - f32::from(Velocity::DEFAULT.value())) / 127.0;
    if lean >= 0.0 {
        color.lighter(lean * DYNAMICS_SPREAD)
    } else {
        color.darker(-lean * DYNAMICS_SPREAD)
    }
}

/// How far loudness moves a bar's shade (per full velocity range).
const DYNAMICS_SPREAD: f32 = 0.4;

/// Bars that have finished playing.
pub fn hand_played(hand: Hand) -> Color {
    match hand {
        Hand::Right => Color::srgb(0.34, 0.18, 0.40),
        Hand::Left => Color::srgb(0.16, 0.26, 0.46),
    }
}

/// Per-bar accuracy cells: red (bad) through amber to green (perfect).
pub fn bar_accuracy(accuracy: Option<f32>) -> Color {
    match accuracy {
        None => PROGRESS_TRACK,
        Some(a) if a >= 0.5 => {
            Color::srgb(0.95, 0.75, 0.25).mix(&Color::srgb(0.30, 0.85, 0.45), (a - 0.5) * 2.0)
        }
        Some(a) => MISSED.mix(&Color::srgb(0.95, 0.75, 0.25), a * 2.0),
    }
}

pub fn timing(timing: Timing) -> Color {
    match timing {
        Timing::Perfect => HIGHLIGHT,
        Timing::Great => Color::srgb(0.50, 0.74, 1.0),
        Timing::Good => Color::srgb(0.70, 0.62, 1.0),
    }
}

pub fn grade(grade: Grade) -> Color {
    match grade {
        Grade::S => HIGHLIGHT,
        Grade::A => Color::srgb(0.50, 0.74, 1.0),
        Grade::B => ACCENT,
        Grade::C => Color::srgb(0.90, 0.48, 0.66),
        Grade::D => Color::srgb(0.70, 0.22, 0.34),
    }
}
