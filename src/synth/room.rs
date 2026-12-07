//! A small room around the piano: a mono Schroeder–Moorer reverb (the
//! "Freeverb" arrangement of eight damped feedback combs into four
//! allpasses) mixed quietly under the direct sound.

use crate::song::Seconds;

use super::SAMPLE_RATE;

/// How long the room rings on after its input ends.
pub const ROOM_TAIL: Seconds = Seconds(1.2);
/// Comb and allpass lengths from Freeverb (tuned at 44.1 kHz).
const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASSES: [usize; 4] = [556, 441, 341, 225];
/// How much each pass round a comb keeps: the room's size.
const FEEDBACK: f32 = 0.82;
/// High frequencies soak into the walls faster than low ones.
const DAMPING: f32 = 0.25;
const ALLPASS_FEEDBACK: f32 = 0.5;
/// Into the combs, which add up eight-fold.
const INPUT_GAIN: f32 = 0.015;
/// Reverb level under the unchanged direct sound.
const WET: f32 = 0.35;
/// Share of the tail faded out at its end, so it never stops abruptly.
const FADE_SHARE: f32 = 0.25;

fn scaled(length: usize) -> usize {
    length * SAMPLE_RATE as usize / 44_100
}

#[derive(Debug, Clone)]
struct Comb {
    buffer: Vec<f32>,
    at: usize,
    /// The one-pole low-pass inside the loop.
    store: f32,
}

impl Comb {
    fn new(length: usize) -> Self {
        Self {
            buffer: vec![0.0; scaled(length)],
            at: 0,
            store: 0.0,
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let output = self.buffer[self.at];
        self.store = output * (1.0 - DAMPING) + self.store * DAMPING;
        self.buffer[self.at] = input + self.store * FEEDBACK;
        self.at = (self.at + 1) % self.buffer.len();
        output
    }
}

#[derive(Debug, Clone)]
struct Allpass {
    buffer: Vec<f32>,
    at: usize,
}

impl Allpass {
    fn new(length: usize) -> Self {
        Self {
            buffer: vec![0.0; scaled(length)],
            at: 0,
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let delayed = self.buffer[self.at];
        self.buffer[self.at] = input + delayed * ALLPASS_FEEDBACK;
        self.at = (self.at + 1) % self.buffer.len();
        delayed - input
    }
}

/// Where the input is up to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Playing,
    /// The input has ended; this many samples of tail are left.
    Tail(u32),
}

/// Adds the room to a mono stream at [`SAMPLE_RATE`]. When the input ends
/// the room rings on for [`ROOM_TAIL`], fading out.
#[derive(Debug, Clone)]
pub struct Room<I> {
    input: I,
    combs: Vec<Comb>,
    allpasses: Vec<Allpass>,
    flow: Flow,
}

fn tail_samples() -> u32 {
    (ROOM_TAIL.0 * SAMPLE_RATE as f32).round() as u32
}

impl<I: Iterator<Item = f32>> Room<I> {
    pub fn new(input: I) -> Self {
        Self {
            input,
            combs: COMBS.into_iter().map(Comb::new).collect(),
            allpasses: ALLPASSES.into_iter().map(Allpass::new).collect(),
            flow: Flow::Playing,
        }
    }

    fn reverberate(&mut self, dry: f32) -> f32 {
        let into = dry * INPUT_GAIN;
        let combed: f32 = self.combs.iter_mut().map(|c| c.process(into)).sum();
        self.allpasses
            .iter_mut()
            .fold(combed, |signal, allpass| allpass.process(signal))
    }
}

impl<I: Iterator<Item = f32>> Iterator for Room<I> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        match self.flow {
            Flow::Playing => match self.input.next() {
                Some(dry) => Some(dry + WET * self.reverberate(dry)),
                None => {
                    self.flow = Flow::Tail(tail_samples());
                    self.next()
                }
            },
            Flow::Tail(0) => None,
            Flow::Tail(left) => {
                self.flow = Flow::Tail(left - 1);
                let fade_len = tail_samples() as f32 * FADE_SHARE;
                let fade = ((left - 1) as f32 / fade_len).min(1.0);
                Some(WET * self.reverberate(0.0) * fade)
            }
        }
    }
}
