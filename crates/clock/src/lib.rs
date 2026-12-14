//! Shared time units, MIDI timestamps and sample scheduling.
//! Independent of rendering, storage, device backends and the game engine.
pub mod pacing;
mod speed;
pub use speed::Speed;
use std::ops::{Add, Sub};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

/// Internal mono mixer rate. The device backend handles resampling.
pub const SAMPLE_RATE: u32 = 48_000;
const RATE: f64 = SAMPLE_RATE as f64;

/// A point in (or span of) song time, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Seconds(pub f32);

impl Add for Seconds {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0)
    }
}

impl Sub for Seconds {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0)
    }
}

/// MIDI timestamps are microseconds from a device-specific origin.
/// Measure deltas from the last mapped event. This preserves spacing through
/// callback jitter and detects a device reset even above its initial stamp.
#[derive(Default)]
pub struct MidiClock(Option<(u64, Instant)>);

impl MidiClock {
    pub fn instant(&mut self, stamp: u64, now: Instant) -> Instant {
        if let Some((base, origin)) = self.0
            && let Some(delta) = stamp.checked_sub(base)
            && let Some(at) = origin.checked_add(Duration::from_micros(delta))
            && at <= now
            && now.duration_since(at) < Duration::from_secs(1)
        {
            self.0 = Some((stamp, at));
            return at;
        }
        self.0 = Some((stamp, now));
        now
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct OutputOffset(i16);

impl OutputOffset {
    pub fn milliseconds(self) -> i16 {
        self.0
    }

    pub fn new(ms: i16) -> Option<Self> {
        (-150..=150).contains(&ms).then_some(Self(ms))
    }
}

#[derive(Debug)]
pub struct SampleAnchor {
    time: Seconds,
    sample: u64,
    speed: Speed,
}

impl SampleAnchor {
    pub fn new(time: Seconds, sample: u64, speed: Speed) -> Self {
        Self {
            time,
            sample,
            speed,
        }
    }

    fn position(&self, time: Seconds) -> f64 {
        self.sample as f64
            + (f64::from(time.0) - f64::from(self.time.0)) * RATE / f64::from(self.speed.get())
    }

    /// Signed mixer lead relative to the current score anchor.
    pub fn drift_ms(&self, time: Seconds, sample: u64) -> f64 {
        (sample as f64 - self.position(time)) * 1000. / RATE
    }

    /// Ignore ordinary buffer jitter. Re-anchor on device drift or a Wait stop.
    pub fn observe(&mut self, time: Seconds, sample: u64) {
        if (self.position(time) - sample as f64).abs() > RATE * 0.025 {
            self.sample = sample;
            self.time = time;
        }
    }

    pub fn deadline(&self, time: Seconds, offset: OutputOffset) -> u64 {
        (self.position(time) - RATE * f64::from(offset.0) / 1000.).round() as u64
    }
}

/// Advance exactly once per sample pulled through the soundboard.
pub struct CountSamples<I>(pub I, pub Arc<AtomicU64>);
impl<I: Iterator<Item = f32>> Iterator for CountSamples<I> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let value = self.0.next()?;
        self.1.fetch_add(1, Ordering::Relaxed);
        Some(value)
    }
}

/// Deadline errors at first sample consumption. Only the mixer writes.
#[derive(Default)]
pub struct AttackStats {
    count: AtomicU64,
    last: AtomicU64,
    maximum: AtomicU64,
}

impl AttackStats {
    /// Number of starts, latest and largest lateness in samples.
    pub fn snapshot(&self) -> (u64, u64, u64) {
        (
            self.count.load(Ordering::Acquire),
            self.last.load(Ordering::Relaxed),
            self.maximum.load(Ordering::Relaxed),
        )
    }
}

/// An invalidated plan silences pending attacks. A voice already sounding
/// continues its natural release without polling the clock.
pub struct Scheduled<I> {
    source: I,
    clock: Arc<AtomicU64>,
    start: u64,
    active: Option<Arc<AtomicBool>>,
    metrics: Option<Arc<AttackStats>>,
}
impl<I> Scheduled<I> {
    pub fn with_metrics(mut self, metrics: Arc<AttackStats>) -> Self {
        self.metrics = Some(metrics);
        self
    }

    pub fn new(source: I, clock: Arc<AtomicU64>, start: u64, active: Arc<AtomicBool>) -> Self {
        Self {
            source,
            clock,
            start,
            active: Some(active),
            metrics: None,
        }
    }
}
impl<I: Iterator<Item = f32>> Iterator for Scheduled<I> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(active) = &self.active {
            if !active.load(Ordering::Relaxed) {
                return None;
            }
            let now = self.clock.load(Ordering::Relaxed);
            if now < self.start {
                return Some(0.);
            }
            self.active = None;
            let first = self.source.next()?;
            if let Some(stats) = &self.metrics {
                let late = now - self.start;
                stats.last.store(late, Ordering::Relaxed);
                stats.maximum.fetch_max(late, Ordering::Relaxed);
                stats.count.fetch_add(1, Ordering::Release);
            }
            return Some(first);
        }
        self.source.next()
    }
}

/// Integrate elapsed time in double precision. The renderer and score use
/// f32 seconds, but each MIDI event within a frame must keep its remainder.
#[derive(Debug, Default)]
pub struct ScoreClock(f64);

impl ScoreClock {
    pub fn advance(&mut self, from: Seconds, delta: Duration, speed: Speed) -> Seconds {
        // A seek, loop or Wait gate replaced the last proposed position.
        if self.0 as f32 != from.0 {
            self.0 = f64::from(from.0);
        }
        self.0 += delta.as_secs_f64() * f64::from(speed.get());
        Seconds(self.0 as f32)
    }
}
