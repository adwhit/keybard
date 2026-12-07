//! What a struck piano string sounds like, as a list of decaying sine
//! "modes". Rough physics, tuned by ear and by the tests rather than
//! measured from a particular piano:
//!
//! - Stiff strings stretch their overtones sharp (inharmonicity), much more
//!   so in the treble. Too much of this, or too many strong high overtones,
//!   and it twangs like a harpsichord.
//! - The hammer strikes about an eighth of the way along, which silences the
//!   overtones with a node there, and a harder blow (a shorter contact) brings
//!   out more high overtones.
//! - Each overtone loses energy faster the higher it is, so the tone mellows
//!   as it rings, and treble notes die away sooner.
//! - Two or three unison strings, a hair out of tune with each other, share
//!   energy through the bridge: a quick early decay with gentle beating, then
//!   a long quiet aftersound.
//! - The soundboard barely radiates the lowest fundamentals.
//! - Felt dampers stop the strings on release, except on the top keys, which
//!   have none.

use crate::dynamics::Velocity;
use crate::music::MidiNote;

use super::SAMPLE_RATE;

/// Overtones above this are inaudible or would alias.
const HIGHEST: f32 = 0.45 * SAMPLE_RATE as f32;
/// Enough for a bright bass note; treble notes run out of room first.
const MAX_PARTIALS: u32 = 64;
/// Quieter overtones aren't worth computing.
const AUDIBLE: f32 = 2e-4;
/// Where along the string the hammer strikes.
const STRIKE_POINT: f32 = 1.0 / 7.7;
/// How fast overtones fall away with their number, before the hammer: a
/// struck string's, steeper than a plucked one's.
const ROLLOFF: f32 = 1.0;
/// Extra decay per Hz² of overtone frequency.
const AIR_LOSS: f32 = 8e-7;
/// The soundboard's weak low end.
const BOARD_CORNER_HZ: f32 = 60.0;
/// Share of each overtone in the quick-decaying unison component.
const PROMPT_SHARE: f32 = 0.6;
/// The highest key with a damper (E6); above it strings ring on.
const TOP_DAMPED_KEY: u8 = 88;

/// One decaying sine: `amplitude * e^(-decay t) * sin(2π hz t)`, with a
/// faster decay once the key is released.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mode {
    pub amplitude: f32,
    pub hz: f32,
    /// Per second while the key is held.
    pub decay: f32,
    /// Per second once it's let go.
    pub damped: f32,
}

/// 0 at the bottom of the keyboard (A0), 1 at the top (C8).
fn register(note: MidiNote) -> f32 {
    ((f32::from(note.value()) - 21.0) / 87.0).clamp(0.0, 1.0)
}

/// String stiffness: under 1e-4 in the bass, about 4e-4 at middle C and
/// 1e-2 at the top. Too much sounds metallic.
fn inharmonicity(note: MidiNote) -> f32 {
    10.0_f32.powf(-4.2 + 2.2 * register(note).powf(1.3))
}

/// Overtones decay faster the higher they are, and the whole note decays
/// faster up the keyboard.
fn sustain_decay(note: MidiNote, hz: f32) -> f32 {
    let octaves_from_middle_c = (f32::from(note.value()) - 60.0) / 12.0;
    0.35 * 2.0_f32.powf(octaves_from_middle_c) + AIR_LOSS * hz * hz
}

/// How much faster the dampers make a string fall silent.
fn damper(note: MidiNote, hz: f32) -> f32 {
    if note.value() > TOP_DAMPED_KEY {
        0.0
    } else {
        // Bass dampers struggle with heavy strings.
        8.0 + 0.25 * (f32::from(note.value()) - 21.0) + 0.003 * hz
    }
}

/// Above this the felt hammer excites overtones 12 dB per octave less. Felt
/// stiffens as it's compressed, so harder blows reach much further; higher
/// (lighter) hammers do too.
fn hammer_corner(velocity: Velocity, fundamental: f32) -> f32 {
    let force = f32::from(velocity.value()) / 127.0;
    (250.0 + 2000.0 * force * force) * (fundamental / 262.0).powf(0.5)
}

/// A small, fixed scramble so each overtone's unison detuning differs.
fn scatter(note: MidiNote, partial: u32) -> f32 {
    let seed = u32::from(note.value())
        .wrapping_mul(2_654_435_761)
        .wrapping_add(partial.wrapping_mul(40_503));
    let mixed = (seed ^ (seed >> 15)).wrapping_mul(2_246_822_519);
    (mixed >> 8) as f32 / (1u32 << 24) as f32
}

/// The modes of one note, loudest first-ish (in overtone order), with
/// amplitudes summing to 1 so the note can never exceed full scale.
pub fn modes(note: MidiNote, velocity: Velocity) -> Vec<Mode> {
    let fundamental = note.frequency();
    let stiffness = inharmonicity(note);
    let corner = hammer_corner(velocity, fundamental);
    let raw: Vec<(u32, f32, f32)> = (1..=MAX_PARTIALS)
        .map(|k| {
            let n = k as f32;
            let hz = n * fundamental * (1.0 + stiffness * n * n).sqrt();
            (k, n, hz)
        })
        .take_while(|(_, _, hz)| *hz < HIGHEST)
        .map(|(k, n, hz)| {
            let strike = (std::f32::consts::PI * n * STRIKE_POINT).sin().abs();
            let hammer = 1.0 / (1.0 + (hz / corner).powi(2));
            let board = hz * hz / (hz * hz + BOARD_CORNER_HZ * BOARD_CORNER_HZ);
            (k, hz, strike * hammer * board / n.powf(ROLLOFF))
        })
        .collect();
    let total: f32 = raw.iter().map(|(_, _, a)| a).sum();
    raw.into_iter()
        .map(|(k, hz, a)| (k, hz, a / total))
        .filter(|(_, _, a)| *a > AUDIBLE)
        .flat_map(|(k, hz, amplitude)| {
            let sustain = sustain_decay(note, hz);
            let prompt = 3.0 * sustain + 2.0;
            let damp = damper(note, hz);
            // Unison strings 0.4 to 1.6 cents apart.
            let cents = 0.4 + 1.2 * scatter(note, k);
            let spread = hz * (2.0_f32.powf(cents / 1200.0) - 1.0) / 2.0;
            [
                Mode {
                    amplitude: amplitude * PROMPT_SHARE,
                    hz: hz + spread,
                    decay: prompt,
                    damped: prompt + damp,
                },
                Mode {
                    amplitude: amplitude * (1.0 - PROMPT_SHARE),
                    hz: hz - spread,
                    decay: sustain,
                    damped: sustain + damp,
                },
            ]
        })
        .collect()
}
