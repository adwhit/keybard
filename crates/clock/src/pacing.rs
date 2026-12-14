//! Frame pacing: a steady clock for smooth motion.
//!
//! With vsync every frame is shown for exactly one display refresh, but the
//! moments the app wakes to make them wander: at 60 Hz, 11 ms after the last
//! one, then 24 ms, then 15 ms. Moving the song on by those raw times makes
//! the falling notes step unevenly between evenly spaced refreshes, which
//! reads as judder. The pacer instead moves time on by whole refreshes: one
//! per frame, more only when a refresh was clearly missed, nudging gently
//! back towards the real clock so it never drifts.
//!
//! The refresh interval comes from the display when it says (see
//! [`FramePacer::know_refresh`]); otherwise it's learnt from the frames.
//! Learning is a fallback: the burst of frames at launch can throw it for
//! seconds, and while it's off the notes creep then jump.

use std::time::Duration;

/// What the display is assumed to run at until the pacer has learnt better.
const DEFAULT_INTERVAL: f32 = 1.0 / 60.0;
/// How quickly the refresh interval is learnt, once past the first frames.
const LEARN: f32 = 0.01;
/// Frames averaged outright before settling to [`LEARN`], and how many
/// frames' worth the default counts for, so one odd early frame can't throw
/// it.
const WARM_UP_FRAMES: f32 = 100.0;
const PRIOR_FRAMES: f32 = 10.0;
/// How quickly the usual frame period follows the frames.
const FOLLOW: f32 = 0.2;
/// Only this many refreshes off is a frame surely short of (or over) the
/// usual number. A late frame alone isn't: the next usually comes early to
/// make up for it.
const CLEARLY_OFF: f32 = 1.5;
/// The share of the gap to the real clock made up each frame...
const CATCH_UP: f32 = 0.05;
/// ...but never more than this a frame (2% at 60 Hz): unnoticeable.
const MAX_NUDGE: f32 = 0.0003;
/// A burst of redraws can arrive faster than the advertised refresh rate.
/// Once a whole extra frame is owed, stop borrowing time from future frames.
const MAX_AHEAD: f32 = 1.0;
/// A stall this long (a hidden window, loading) is taken in one step.
const STALL: f32 = 0.25;

/// Where the refresh interval comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Rate {
    /// Learnt from the frames, this many seen so far.
    Learning { frames: f32 },
    /// Told by the display.
    Known,
}

#[derive(Debug, Clone)]
pub struct FramePacer {
    /// The display's refresh interval, in seconds.
    interval: f32,
    rate: Rate,
    /// How long frames have been taking lately: one refresh, or two on a
    /// machine that can't keep up.
    period: f32,
    /// Real time not yet passed on (negative when running ahead).
    behind: f32,
}

impl Default for FramePacer {
    fn default() -> Self {
        Self::new()
    }
}

impl FramePacer {
    pub fn new() -> Self {
        Self {
            interval: DEFAULT_INTERVAL,
            rate: Rate::Learning {
                frames: PRIOR_FRAMES,
            },
            period: DEFAULT_INTERVAL,
            behind: 0.0,
        }
    }

    /// The display's refresh interval, as known or learnt so far.
    pub fn interval(&self) -> Duration {
        Duration::from_secs_f32(self.interval)
    }

    /// The display says it refreshes every `interval`: use that from now on
    /// rather than learning it. Again if the window moves to another screen.
    pub fn know_refresh(&mut self, interval: Duration) {
        let interval = interval.as_secs_f32();
        if interval > 0.0 {
            self.interval = interval;
            self.rate = Rate::Known;
        }
    }

    /// How far to move time on for a frame that came `raw` after the last.
    pub fn step(&mut self, raw: Duration) -> Duration {
        let raw = raw.as_secs_f32();
        self.learn(raw);
        self.behind += raw;
        if self.behind > STALL {
            let all = std::mem::take(&mut self.behind);
            return Duration::from_secs_f32(all);
        }
        self.period += (raw - self.period) * FOLLOW;
        let interval = self.interval;
        let usual = (self.period / interval).round().max(1.0);
        let owed = self.behind / interval;
        let refreshes = if owed >= usual + CLEARLY_OFF {
            usual + 1.0
        } else if owed <= usual - CLEARLY_OFF {
            (usual - 1.0).max(1.0)
        } else {
            usual
        };
        let whole = refreshes * interval;
        let nudge = ((self.behind - whole) * CATCH_UP).clamp(-MAX_NUDGE, MAX_NUDGE);
        let budget = (self.behind + MAX_AHEAD * interval).max(0.);
        let step = (whole + nudge).min(budget);
        self.behind -= step;
        Duration::from_secs_f32(step)
    }

    /// Under vsync frames average one refresh apart, so the interval is
    /// their mean. Stalls, missed refreshes and doubled-up frames say
    /// nothing about it.
    fn learn(&mut self, raw: f32) {
        let Rate::Learning { frames } = &mut self.rate else {
            return;
        };
        if !(0.4 * self.interval..1.6 * self.interval).contains(&raw) {
            return;
        }
        *frames += 1.0;
        // Warming up: a plain average, so a 120 Hz display is found fast.
        let rate = if *frames <= WARM_UP_FRAMES {
            1.0 / *frames
        } else {
            LEARN
        };
        self.interval += (raw - self.interval) * rate;
    }
}

/// A visual correction in real seconds. The transport never reads it.
/// Integrate only the difference so long songs don't accumulate f32 rounding.
#[derive(Default)]
pub struct Projection {
    previous: Option<(crate::Seconds, crate::Speed)>,
    correction: f64,
}

impl Projection {
    pub fn project(
        &mut self,
        from: crate::Seconds,
        now: crate::Seconds,
        speed: crate::Speed,
        raw: Duration,
        step: Duration,
        interval: Duration,
    ) -> crate::Seconds {
        let previous = self.previous.replace((now, speed));
        let tolerance = 0.00001 + now.0.abs() * f32::EPSILON;
        if previous != Some((from, speed))
            || now <= from
            || ((now - from).0 - raw.as_secs_f32() * speed.get()).abs() > tolerance
        {
            self.correction = 0.;
        } else {
            let bound = interval.as_secs_f64();
            self.correction =
                (self.correction + step.as_secs_f64() - raw.as_secs_f64()).clamp(-bound, bound);
        }
        crate::Seconds(now.0 + self.correction as f32 * speed.get())
    }
}
