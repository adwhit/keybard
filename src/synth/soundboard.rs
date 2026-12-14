//! The soundboard: the wooden body every string drives through the bridge.
//! It's one shared, linear filter, so it runs once on the mix of all the
//! strings: a bank of damped resonances, dense through the middle, ringing
//! for about half a second in the bass and much less up high. It adds the
//! woody "body" that strings alone lack.

use std::f32::consts::{LN_2, TAU};

use super::SAMPLE_RATE;

/// Body resonances: enough to blur into a colour rather than ring as notes.
const RESONANCES: u32 = 64;
const LOWEST_HZ: f32 = 80.0;
const HIGHEST_HZ: f32 = 4000.0;
/// How long the lowest resonance rings (to -60 dB); higher ones ring less.
const LOW_RING: f32 = 0.45;
const HIGH_RING: f32 = 0.12;
/// The body under the strings.
const MIX: f32 = 1.5;

/// One two-pole resonance, normalised to about unity gain at its peak.
#[derive(Debug, Clone, Copy)]
pub(super) struct Resonance {
    gain: f32,
    a1: f32,
    a2: f32,
    y1: f32,
    y2: f32,
}

impl Resonance {
    pub(super) fn new(hz: f32, ring: f32, level: f32) -> Self {
        let decay = 3.0 * std::f32::consts::LN_10 / ring;
        let radius = (-decay / SAMPLE_RATE as f32).exp();
        let angle = TAU * hz / SAMPLE_RATE as f32;
        Self {
            gain: level * (1.0 - radius) * 2.0 * angle.sin(),
            a1: 2.0 * radius * angle.cos(),
            a2: -radius * radius,
            y1: 0.0,
            y2: 0.0,
        }
    }

    pub(super) fn reset(&mut self) {
        self.y1 = 0.;
        self.y2 = 0.;
    }

    pub(super) fn process(&mut self, input: f32) -> f32 {
        let y = self.gain * input + self.a1 * self.y1 + self.a2 * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// A fixed scramble in [-0.5, 0.5) so the resonances aren't evenly spaced.
fn jitter(i: u32) -> f32 {
    let mixed = i.wrapping_mul(2_654_435_761) ^ 0x5bd1_e995;
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
    (mixed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
}

fn resonances() -> Vec<Resonance> {
    let octaves = (HIGHEST_HZ / LOWEST_HZ).log2();
    let ring_slope = (HIGH_RING / LOW_RING).ln() / (octaves * LN_2);
    (0..RESONANCES)
        .map(|i| {
            let place = (i as f32 + 0.5 + 0.6 * jitter(i)) / RESONANCES as f32;
            let hz = LOWEST_HZ * 2.0_f32.powf(place * octaves);
            let ring = LOW_RING * (hz / LOWEST_HZ).powf(ring_slope);
            // Spread evenly, so together they're about as loud as one.
            Resonance::new(hz, ring, 1.0 / (RESONANCES as f32).sqrt())
        })
        .collect()
}

/// Adds the body to a mono stream at [`SAMPLE_RATE`], sample for sample.
#[derive(Debug, Clone)]
pub struct Soundboard<I> {
    input: I,
    body: Vec<Resonance>,
}

impl<I: Iterator<Item = f32>> Soundboard<I> {
    pub fn new(input: I) -> Self {
        Self {
            input,
            body: resonances(),
        }
    }
}

impl<I: Iterator<Item = f32>> Iterator for Soundboard<I> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let dry = self.input.next()?;
        let body: f32 = self.body.iter_mut().map(|r| r.process(dry)).sum();
        Some(dry + MIX * body)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.input.size_hint()
    }
}
