//! Bound the number of sustained voices and soften peaks without introducing
//! an audio buffer. All bookkeeping for new voices stays on the producer.
use super::SAMPLE_RATE;
use std::collections::VecDeque;
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};

const FADE: u32 = SAMPLE_RATE / 200;

/// Unity gain up to −1.94 dBFS, then smoothly approach full scale.
pub fn limit(sample: f32) -> f32 {
    const KNEE: f32 = 0.8;
    if sample.abs() <= KNEE {
        return sample;
    }
    let headroom = 1. - KNEE;
    (KNEE + headroom * ((sample.abs() - KNEE) / headroom).tanh()).copysign(sample)
}

#[derive(Default)]
pub struct VoicePool<const N: usize> {
    voices: VecDeque<Weak<AtomicBool>>,
}

impl<const N: usize> VoicePool<N> {
    pub fn start<I: Iterator<Item = f32>>(
        &mut self,
        source: I,
    ) -> impl Iterator<Item = f32> + use<I, N> {
        const {
            assert!(N > 0);
        }
        self.voices.retain(|entry| entry.strong_count() > 0);
        if self.voices.len() >= N
            && let Some(old) = self.voices.pop_front().and_then(|v| v.upgrade())
        {
            old.store(true, Ordering::Relaxed);
        }
        let retire = Arc::new(AtomicBool::new(false));
        self.voices.push_back(Arc::downgrade(&retire));
        Limited {
            source,
            retire,
            remaining: FADE,
            started: false,
        }
    }
}

struct Limited<I> {
    source: I,
    retire: Arc<AtomicBool>,
    remaining: u32,
    started: bool,
}
impl<I: Iterator<Item = f32>> Iterator for Limited<I> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.retire.load(Ordering::Relaxed) {
            if !self.started || self.remaining == 0 {
                return None;
            }
            let level = self.remaining as f32 / FADE as f32;
            self.remaining -= 1;
            return Some(self.source.next()? * level);
        }
        let sample = self.source.next()?;
        self.started |= sample != 0.;
        Some(sample)
    }
}
