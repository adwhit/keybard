//! Strings with raised dampers pick up vibrations through the bridge.
//! Filter the dry mix once so there is no regenerative feedback.
use super::{soundboard::Resonance, strings};
use crate::music::MidiNote;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

/// Snapshot of the raised dampers, shared with the mixer thread.
#[derive(Clone, Default)]
pub struct OpenStrings(Arc<[AtomicU64; 2]>);

impl OpenStrings {
    pub fn set(&self, held: impl IntoIterator<Item = MidiNote>, pedal: bool) {
        let mut words = [0u64; 2];
        if pedal {
            words.fill(u64::MAX);
        } else {
            for pitch in held {
                let index = usize::from(pitch.value());
                words[index / 64] |= 1 << (index % 64);
            }
        }
        self.0
            .iter()
            .zip(words)
            .for_each(|(slot, value)| slot.store(value, Ordering::Relaxed));
    }
}

struct StringMode {
    index: usize,
    modes: [Resonance; 2],
    gain: f32,
    open: bool,
}

impl StringMode {
    fn new(note: MidiNote) -> Self {
        let modes = [1., 2.].map(|n| Resonance::new(strings::partial_hz(note, n), 1.8, 0.035 / n));
        Self {
            index: usize::from(note.value()),
            modes,
            gain: 0.,
            open: false,
        }
    }

    fn process(&mut self, sample: f32) -> f32 {
        self.gain = if self.open { 1. } else { self.gain * 0.997 };
        self.modes
            .iter_mut()
            .map(|mode| mode.process(if self.open { sample } else { 0. }))
            .sum::<f32>()
            * self.gain
    }
}

/// Mono bridge response. Refresh the active list in 64-sample blocks,
/// using storage allocated before the audio callback starts.
pub struct Sympathetic<I> {
    input: I,
    open: OpenStrings,
    strings: Vec<StringMode>,
    active: Vec<usize>,
    remaining: u8,
}

impl<I> Sympathetic<I> {
    pub fn new(input: I, open: OpenStrings) -> Self {
        let strings = (21..=108)
            .filter_map(|key| MidiNote::new(key).ok())
            .map(StringMode::new)
            .collect();
        Self {
            input,
            open,
            strings,
            active: Vec::with_capacity(88),
            remaining: 0,
        }
    }

    fn refresh(&mut self) {
        let words = self
            .open
            .0
            .each_ref()
            .map(|word| word.load(Ordering::Relaxed));
        self.active.clear();
        for (i, string) in self.strings.iter_mut().enumerate() {
            string.open = words[string.index / 64] & (1 << (string.index % 64)) != 0;
            if string.open || string.gain > 1e-5 {
                self.active.push(i);
            } else if string.gain > 0. {
                string.gain = 0.;
                string.modes.iter_mut().for_each(Resonance::reset);
            }
        }
        self.remaining = 64;
    }
}

impl<I: Iterator<Item = f32>> Iterator for Sympathetic<I> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let sample = self.input.next()?;
        if self.remaining == 0 {
            self.refresh();
        }
        self.remaining -= 1;
        let response = self
            .active
            .iter()
            .map(|i| self.strings[*i].process(sample))
            .sum::<f32>();
        Some(sample + response)
    }
}
