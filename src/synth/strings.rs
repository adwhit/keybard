//! What a struck piano string sounds like, as a list of decaying sine
//! "modes", using per-key data fitted to or tuned against real pianos
//! ([`super::tables`]):
//!
//! - Stiff strings stretch their overtones sharp (Rigaud's inharmonicity
//!   model, fitted to concert grands). Even the wound bass strings stretch;
//!   the top octave most of all.
//! - Pianos are tuned stretched to match, so octaves don't beat: bass a few
//!   cents flat, top C tens of cents sharp, A4 at 440.
//! - The felt hammer is a four-pole low-pass, per key, opened up by a harder
//!   touch (Faust-STK's poles), its cutoff rising with pitch. It strikes about an eighth of the way along,
//!   silencing the overtones with a node there.
//! - Each key decays at Faust-STK's rate for one string, the aftersound at
//!   half that, and higher overtones faster still, so the tone mellows as it
//!   rings.
//! - The lowest keys have one string, the next two, the rest three, a hair
//!   out of tune with each other. The strings moving together lose energy to
//!   the bridge quickly; what's left rings on as a long, gently beating
//!   aftersound.
//! - The soundboard barely radiates the lowest fundamentals.
//! - Felt dampers stop the strings on release, heavy bass strings slowest.
//!   The top keys have no dampers.

mod nonlinear;

use std::f32::consts::{LN_10, TAU};

use crate::dynamics::Velocity;
use crate::music::MidiNote;

use super::SAMPLE_RATE;
use super::tables::{
    DETUNING_HZ, FAUST_SAMPLE_RATE, LOUD_POLE, RELEASE_LOOP_GAIN, SINGLE_STRING_DECAY_DB,
    SOFT_POLE, VELOCITY_CURVE,
};

/// Overtones above this are inaudible or would alias.
const HIGHEST: f32 = 0.45 * SAMPLE_RATE as f32;
/// Enough for a bright bass note; treble notes run out of room first.
const MAX_PARTIALS: u32 = 64;
/// Quieter overtones aren't worth computing.
const AUDIBLE: f32 = 2e-4;
/// Overtones of a struck string also weaken with their number, before the
/// hammer: a little, to keep the middle warm.
const ROLLOFF: f32 = 0.5;
/// The aftersound's decay as a share of a single string's.
const AFTERSOUND: f32 = 0.4;
/// The hammer poles hold for this note's fundamental and slide with pitch
/// elsewhere: strongly up the keyboard, gently down it.
const HAMMER_REFERENCE_HZ: f32 = 262.0;
const HAMMER_TRACKING_UP: f32 = 0.65;
const HAMMER_TRACKING_DOWN: f32 = 0.25;
/// How far overtones' levels (in dB) and decay rates (as a share) scatter.
const UNEVEN_LEVEL_DB: f32 = 6.0;
const UNEVEN_DECAY: f32 = 0.4;
/// A single string's two planes of swing, in Hz apart.
const PLANES_APART_HZ: f32 = 0.08;
/// Extra decay per Hz² of overtone frequency above the fundamental.
const AIR_LOSS: f32 = 4e-7;
/// The soundboard's weak low end.
const BOARD_CORNER_HZ: f32 = 60.0;
/// The highest key with a damper (E6); above it strings ring on.
const TOP_DAMPED_KEY: u8 = 88;
/// Rigaud's two-line model of ln B against key, as fitted in DDSP-Piano:
/// (slope, intercept) for the treble and the bass asymptotes.
const TREBLE_STIFFNESS: (f32, f32) = (9.26e-2, -13.64);
const BASS_STIFFNESS: (f32, f32) = (-8.47e-2, -5.82);
/// DDSP-Piano's stretched tuning: which partial each note's octaves are
/// matched on (`K`), around which key, and how fast that changes.
const TUNING_PARTIAL_RANGE: f32 = 3.51;
const TUNING_CENTRE_KEY: f32 = 64.0;
const TUNING_SPREAD_KEYS: f32 = 24.0;
const CONCERT_A: u8 = 69;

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

fn key(note: MidiNote) -> f32 {
    f32::from(note.value())
}

/// String stiffness B: about 5e-4 at A0, 3e-4 at middle C, 2.6e-2 at C8.
fn inharmonicity(key: f32) -> f32 {
    let line = |(slope, intercept): (f32, f32)| (slope * key + intercept).exp();
    line(TREBLE_STIFFNESS) + line(BASS_STIFFNESS)
}

/// The string's nominal frequency F0, stretched so that each note's
/// partials line up with A4's: about -9 cents at A0, +38 at C8 (and its
/// stiff string sounds sharper still).
fn tuned(note: MidiNote) -> f32 {
    let m = key(note);
    let partial = 1.0
        + TUNING_PARTIAL_RANGE / 2.0
            * (1.0 - ((m - TUNING_CENTRE_KEY) / TUNING_SPREAD_KEYS).tanh());
    let ratio = 2.0_f32.powf((m - f32::from(CONCERT_A)) / 12.0);
    let reference = inharmonicity(f32::from(CONCERT_A));
    let stretch = ((1.0 + reference * (ratio * partial).powi(2))
        / (1.0 + inharmonicity(m) * partial * partial))
        .sqrt();
    note.frequency() * stretch
}

/// Hammer strike point along the string, a little nearer the end up high.
fn strike_point(fundamental: f32) -> f32 {
    0.125 / (1.0 + 0.01 * (fundamental / 27.5).ln().powi(2))
}

/// How hard the key went down, 0 to 1, on Faust-STK's touch curve.
fn touch(velocity: Velocity) -> f32 {
    VELOCITY_CURVE.at(f32::from(velocity.value()) / 127.0)
}

/// The felt's four cascaded one-pole low-passes, at `hz`. Faust's poles
/// cut off at much the same pitch on every key, which leaves the treble
/// without overtones, so they're slid up with the note: lighter, harder
/// hammers higher up reach further. Heavy bass hammers are softer too, but
/// only a little, or the bass loses the growl of its many overtones.
fn hammer(note: MidiNote, velocity: Velocity, fundamental: f32, hz: f32) -> f32 {
    let m = key(note);
    let soft = SOFT_POLE.at(m);
    let pole = soft + (LOUD_POLE.at(m) + 0.02 - soft) * touch(velocity);
    let tracking = if fundamental > HAMMER_REFERENCE_HZ {
        HAMMER_TRACKING_UP
    } else {
        HAMMER_TRACKING_DOWN
    };
    let relative = hz * (HAMMER_REFERENCE_HZ / fundamental).powf(tracking);
    let w = TAU * relative / FAUST_SAMPLE_RATE;
    let one = (1.0 - pole) / (1.0 - 2.0 * pole * w.cos() + pole * pole).sqrt();
    one.powi(4)
}

/// Per second, for the key's aftersound at its fundamental: slower than one
/// string alone, as the unisons settle into swinging against each other and
/// barely move the bridge.
fn aftersound_decay(note: MidiNote) -> f32 {
    -SINGLE_STRING_DECAY_DB.at(key(note)) * LN_10 / 20.0 * AFTERSOUND
}

/// How much faster, per second, the dampers silence a string.
fn damper(note: MidiNote, fundamental: f32) -> f32 {
    if note.value() > TOP_DAMPED_KEY {
        0.0
    } else {
        -fundamental * (0.9 * RELEASE_LOOP_GAIN.at(key(note))).ln()
    }
}

/// How many strings a key has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Strings {
    One,
    Two,
    Three,
}

impl Strings {
    fn of(note: MidiNote) -> Self {
        match note.value() {
            0..=30 => Self::One,
            31..=40 => Self::Two,
            _ => Self::Three,
        }
    }

    /// Each string's share of the aftersound and its tuning offset as a
    /// fraction of the detuning. A single string still swings in two planes
    /// a hair apart. Uneven shares, as nothing couples to the bridge
    /// equally, keep the beating gentle.
    fn shares(self) -> &'static [(f32, f32)] {
        match self {
            Self::One => &[(0.7, -0.5), (0.3, 0.5)],
            Self::Two => &[(0.6, -0.5), (0.4, 0.5)],
            Self::Three => &[(0.45, -0.5), (0.33, 0.1), (0.22, 0.5)],
        }
    }

    /// Hz between the outermost strings (or planes) at the fundamental.
    fn detuning(self, note: MidiNote) -> f32 {
        match self {
            Self::One => PLANES_APART_HZ,
            Self::Two | Self::Three => DETUNING_HZ.at(key(note)),
        }
    }
}

/// A fixed scramble in [0, 1) for each key, overtone and purpose.
fn scatter(note: MidiNote, partial: u32, purpose: u32) -> f32 {
    let seed = u32::from(note.value())
        .wrapping_mul(2_654_435_761)
        .wrapping_add(partial.wrapping_mul(40_503))
        .wrapping_add(purpose.wrapping_mul(2_246_822_519));
    let mixed = (seed ^ (seed >> 15)).wrapping_mul(2_246_822_519);
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(3_266_489_917);
    (mixed >> 8) as f32 / (1u32 << 24) as f32
}

/// Purposes for [`scatter`].
const LEVEL: u32 = 1;
const DECAY: u32 = 2;
const PROMPT: u32 = 3;
const SPREAD: u32 = 4;

/// One overtone before it's shared among the strings.
#[derive(Debug, Clone, Copy)]
struct Partial {
    number: u32,
    hz: f32,
    amplitude: f32,
    /// The aftersound's decay per second.
    sustain: f32,
}

/// The note's overtones, each meeting the soundboard a little differently:
/// levels and decays scatter around the trend. Amplitudes sum to 1.
fn partials(note: MidiNote, velocity: Velocity) -> Vec<Partial> {
    let fundamental = tuned(note);
    let stiffness = inharmonicity(key(note));
    let strike = strike_point(fundamental);
    let base = aftersound_decay(note);
    let raw: Vec<Partial> = (1..=MAX_PARTIALS)
        .map(|number| {
            let n = number as f32;
            (
                number,
                n,
                n * fundamental * (1.0 + stiffness * n * n).sqrt(),
            )
        })
        .take_while(|(_, _, hz)| *hz < HIGHEST)
        .map(|(number, n, hz)| {
            let node = (std::f32::consts::PI * n * strike).sin().abs();
            let board = hz * hz / (hz * hz + BOARD_CORNER_HZ * BOARD_CORNER_HZ);
            let uneven =
                10.0_f32.powf((scatter(note, number, LEVEL) - 0.5) * UNEVEN_LEVEL_DB / 20.0);
            let trend = base + AIR_LOSS * (hz * hz - fundamental * fundamental);
            let decay_scatter = 1.0 + UNEVEN_DECAY * 2.0 * (scatter(note, number, DECAY) - 0.5);
            Partial {
                number,
                hz,
                amplitude: node * hammer(note, velocity, fundamental, hz) * board * uneven
                    / n.powf(ROLLOFF),
                sustain: trend * decay_scatter,
            }
        })
        .collect();
    let total: f32 = raw.iter().map(|p| p.amplitude).sum();
    raw.into_iter()
        .map(|p| Partial {
            amplitude: p.amplitude / total,
            ..p
        })
        .filter(|p| p.amplitude > AUDIBLE)
        .collect()
}

/// The modes of one note: its overtones on each string, plus what a hard
/// blow adds in the bass ([`nonlinear`]).
pub fn modes(note: MidiNote, velocity: Velocity) -> Vec<Mode> {
    let fundamental = tuned(note);
    let damp = damper(note, fundamental);
    let strings = Strings::of(note);
    let detune = strings.detuning(note) / fundamental;
    let overtones = partials(note, velocity);
    let on_strings = overtones.iter().flat_map(|p| {
        let prompt_share = 0.45 + 0.3 * scatter(note, p.number, PROMPT);
        let spread = detune * (0.5 + scatter(note, p.number, SPREAD));
        let prompt = 3.0 * p.sustain + 2.0;
        let together = Mode {
            amplitude: p.amplitude * prompt_share,
            hz: p.hz,
            decay: prompt,
            damped: prompt + damp,
        };
        let apart = strings.shares().iter().map(move |(share, offset)| Mode {
            amplitude: p.amplitude * (1.0 - prompt_share) * share,
            hz: p.hz * (1.0 + spread * offset),
            decay: p.sustain,
            damped: p.sustain + damp,
        });
        std::iter::once(together).chain(apart)
    });
    let force = touch(velocity);
    on_strings
        .chain(nonlinear::phantoms(note, force, &overtones, damp))
        .chain(nonlinear::longitudinal(note, force, damp))
        .collect()
}

/// Stretched frequency for the corresponding sympathetic mode.
pub(super) fn partial_hz(note: MidiNote, n: f32) -> f32 {
    n * tuned(note) * (1. + inharmonicity(key(note)) * n * n).sqrt()
}
