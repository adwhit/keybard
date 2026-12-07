//! What a hard blow adds beyond a string's own overtones, strongest in the
//! bass where strings are long, heavy and wound:
//!
//! - Stretching the string as it swings couples its overtones, sounding
//!   "phantom" partials at their sums, close to but not on the true
//!   overtones, so they roughen the tone.
//! - The string also rings lengthways, a metallic "zing" well above the
//!   hammer's reach.
//!
//! Both grow with the square of the blow and fade out up the keyboard.

use super::{HIGHEST, Mode, Partial, key};
use crate::music::MidiNote;

/// Above this key neither effect is heard.
const TOP_KEY: f32 = 64.0;
const BOTTOM_KEY: f32 = 21.0;
/// Phantom level for a full blow, per product of overtone amplitudes.
const PHANTOM: f32 = 1.0;
/// Only sums of low overtones matter.
const PHANTOM_ORDER: u32 = 16;
/// Lengthways modes' level for a full blow, against overtones summing to 1.
const LONGITUDINAL: f32 = 0.01;
/// The lowest string's lengthways ring, rising an octave every 30 keys.
const LONGITUDINAL_AT_A0_HZ: f32 = 1100.0;
const LONGITUDINAL_KEYS_PER_OCTAVE: f32 = 30.0;
/// It and its octave.
const LONGITUDINAL_HARMONICS: [(f32, f32); 2] = [(1.0, 1.0), (2.0, 0.5)];

/// 1 at the bottom of the keyboard, fading to 0 by [`TOP_KEY`].
fn presence(note: MidiNote) -> f32 {
    ((TOP_KEY - key(note)) / (TOP_KEY - BOTTOM_KEY)).clamp(0.0, 1.0)
}

/// Sum tones of pairs of overtones, decaying as both of theirs do.
pub(super) fn phantoms(note: MidiNote, force: f32, partials: &[Partial], damp: f32) -> Vec<Mode> {
    let strength = PHANTOM * force * force * presence(note);
    if strength <= 0.0 {
        return Vec::new();
    }
    partials
        .iter()
        .enumerate()
        .flat_map(|(i, a)| {
            partials[i..]
                .iter()
                .filter(move |b| a.number + b.number <= PHANTOM_ORDER)
                .map(move |b| {
                    let decay = a.sustain + b.sustain;
                    Mode {
                        amplitude: strength * a.amplitude * b.amplitude,
                        hz: a.hz + b.hz,
                        decay,
                        damped: decay + damp,
                    }
                })
        })
        .filter(|mode| mode.hz < HIGHEST)
        .collect()
}

/// The string's lengthways ring.
pub(super) fn longitudinal(note: MidiNote, force: f32, damp: f32) -> Vec<Mode> {
    let strength = LONGITUDINAL * force * force * presence(note);
    if strength <= 0.0 {
        return Vec::new();
    }
    let lowest = LONGITUDINAL_AT_A0_HZ
        * 2.0_f32.powf((key(note) - BOTTOM_KEY) / LONGITUDINAL_KEYS_PER_OCTAVE);
    LONGITUDINAL_HARMONICS
        .iter()
        .map(|(multiple, level)| {
            let hz = lowest * multiple;
            let decay = 8.0 + hz / 250.0;
            Mode {
                amplitude: strength * level,
                hz,
                decay,
                damped: decay + damp,
            }
        })
        .filter(|mode| mode.hz < HIGHEST)
        .collect()
}
