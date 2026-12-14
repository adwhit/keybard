//! A modelled piano voice: dozens of decaying, gently beating overtones from
//! [`strings`] (built on per-key data from real pianos, in [`tables`]), a
//! soft knock of hammer on string, and dampers on release. All the voices
//! share one [`Soundboard`] and a small [`Room`] to play in. Pure sample
//! generation, no audio I/O.

mod instrument;
pub use instrument::{Instrument, Preset, SampleError, Voice};
mod polyphony;
pub use polyphony::{VoicePool, limit};
mod room;
mod soundboard;
mod strings;
mod sympathetic;
mod tables;
pub use sympathetic::{OpenStrings, Sympathetic};

use std::f32::consts::TAU;

pub use room::{ROOM_TAIL, Room};
pub use soundboard::Soundboard;

use crate::dynamics::Velocity;
use crate::music::MidiNote;
use crate::song::Seconds;

pub use keybard_clock::SAMPLE_RATE;
/// How long a note sounds on after it's released, while the dampers work.
pub const RELEASE: Seconds = Seconds(0.4);
/// A hammer strike is near-instant; this only keeps the very start smooth.
const ATTACK: Seconds = Seconds(0.002);
/// The very end of the release fades to nothing so nothing is cut off.
const FADE: Seconds = Seconds(0.08);
/// Full scale for the hardest blow; overtones rarely peak together.
const GAIN: f32 = 0.95;
/// The hammer's knock, relative to the string.
const KNOCK: f32 = 0.12;

fn samples_in(duration: Seconds) -> u32 {
    (duration.0.max(0.0) * SAMPLE_RATE as f32).round() as u32
}

/// Multiplying by this each sample turns and shrinks a phasor.
#[derive(Debug, Clone, Copy)]
struct Rotation {
    re: f32,
    im: f32,
}

impl Rotation {
    fn new(hz: f32, decay: f32) -> Self {
        let shrink = (-decay / SAMPLE_RATE as f32).exp();
        let turn = TAU * hz / SAMPLE_RATE as f32;
        Self {
            re: shrink * turn.cos(),
            im: shrink * turn.sin(),
        }
    }
}

/// One mode as a decaying phasor: two multiply-adds a sample instead of an
/// `exp` and a `sin`.
#[derive(Debug, Clone, Copy)]
struct Oscillator {
    re: f32,
    im: f32,
    rotation: Rotation,
    damped: Rotation,
}

impl Oscillator {
    fn new(mode: strings::Mode) -> Self {
        Self {
            re: mode.amplitude,
            im: 0.0,
            rotation: Rotation::new(mode.hz, mode.decay),
            damped: Rotation::new(mode.hz, mode.damped),
        }
    }

    /// The sine part, starting at zero so notes don't click in.
    fn step(&mut self) -> f32 {
        let out = self.im;
        let Rotation { re: wr, im: wi } = self.rotation;
        let re = self.re * wr - self.im * wi;
        self.im = self.re * wi + self.im * wr;
        self.re = re;
        out
    }

    fn release(&mut self) {
        self.rotation = self.damped;
    }
}

/// The felt hitting the string: a brief burst of filtered noise.
#[derive(Debug, Clone)]
struct Knock {
    noise: u32,
    smoothed: f32,
    /// One-pole low-pass coefficient.
    tone: f32,
    level: f32,
    fall: f32,
}

impl Knock {
    fn new(note: MidiNote, force: f32) -> Self {
        // A thud more than a click.
        let cutoff = 400.0 + 1500.0 * force + note.frequency();
        // Heavy bass hammers knock longer and louder.
        let low = (1.0 - (f32::from(note.value()) - 21.0) / 87.0).clamp(0.0, 1.0);
        let length = 0.003 + 0.012 * low;
        Self {
            noise: 0x9E37_79B9 ^ u32::from(note.value()),
            smoothed: 0.0,
            tone: 1.0 - (-TAU * cutoff / SAMPLE_RATE as f32).exp(),
            level: KNOCK * force * (1.0 + 1.5 * low),
            fall: (-1.0 / (length * SAMPLE_RATE as f32)).exp(),
        }
    }

    fn next(&mut self) -> f32 {
        // xorshift32: deterministic, cheap, good enough for a thud.
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        let white = self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
        self.smoothed += self.tone * (white - self.smoothed);
        let out = self.smoothed * self.level;
        self.level *= self.fall;
        out
    }
}

/// One note, rendered as an iterator of mono samples at [`SAMPLE_RATE`].
#[derive(Debug, Clone)]
pub struct PianoVoice {
    oscillators: Vec<Oscillator>,
    knock: Knock,
    level: f32,
    sample: u32,
    held: u32,
    total: u32,
}

impl PianoVoice {
    pub fn new(note: MidiNote, held: Seconds, velocity: Velocity) -> Self {
        let oscillators = strings::modes(note, velocity)
            .into_iter()
            .map(Oscillator::new)
            .collect();
        let held = samples_in(held);
        Self {
            oscillators,
            knock: Knock::new(note, f32::from(velocity.value()) / 127.0),
            level: GAIN * velocity.gain(),
            sample: 0,
            held,
            total: held.saturating_add(samples_in(RELEASE)),
        }
    }

    /// Start the normal damper envelope at key-up. Preserve the hammer
    /// transient even for a very short tap received in a single video frame.
    pub(crate) fn release_now(&mut self) {
        if self.sample <= self.held {
            self.held = self.sample.max(samples_in(Seconds(0.01))).min(self.held);
            self.total = self.held + samples_in(RELEASE);
        }
    }

    /// Smooth edges at the very start and very end.
    fn envelope(&self) -> f32 {
        let attack = self.sample as f32 / samples_in(ATTACK) as f32;
        let fade = (self.total - self.sample) as f32 / samples_in(FADE) as f32;
        attack.min(fade).min(1.0)
    }
}

impl Iterator for PianoVoice {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.sample >= self.total {
            return None;
        }
        if self.sample == self.held {
            self.oscillators.iter_mut().for_each(Oscillator::release);
        }
        let strings: f32 = self.oscillators.iter_mut().map(Oscillator::step).sum();
        let value = self.envelope() * self.level * (strings + self.knock.next());
        self.sample += 1;
        Some(value)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = (self.total - self.sample) as usize;
        (left, Some(left))
    }
}

impl ExactSizeIterator for PianoVoice {}
