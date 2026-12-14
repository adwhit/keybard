//! Playback speed, which also scales the points each hit earns.

/// Playback speed multiplier, kept within sensible bounds.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Speed(f32);

impl Speed {
    pub const MIN: Self = Self(0.25);
    pub const MAX: Self = Self(2.0);
    pub const FULL: Self = Self(1.0);
    /// Speed changes in steps of 1/20 (5%).
    const STEPS_PER_UNIT: f32 = 20.0;

    pub fn new(value: f32) -> Self {
        Self(value.clamp(Self::MIN.0, Self::MAX.0))
    }

    pub fn get(self) -> f32 {
        self.0
    }

    /// Step faster (positive) or slower (negative), snapped to the step grid.
    pub fn nudge(self, steps: f32) -> Self {
        Self::new(((self.0 * Self::STEPS_PER_UNIT).round() + steps) / Self::STEPS_PER_UNIT)
    }

    /// Scale `points` by the speed: slower earns less, faster earns more.
    pub fn scale_points(self, points: u32) -> u32 {
        (points as f32 * self.0).round() as u32
    }

    /// For display, e.g. "75% · x0.75 pts"; full speed is plain "100%".
    pub fn label(self) -> String {
        let percent = format!("{:.0}%", self.0 * 100.0);
        if self == Self::FULL {
            percent
        } else {
            format!("{percent} · {} pts", self.points_label())
        }
    }

    /// The points multiplier, e.g. "x0.75".
    pub fn points_label(self) -> String {
        let label = format!("{:.2}", self.0);
        format!("x{}", label.trim_end_matches('0').trim_end_matches('.'))
    }
}

impl Default for Speed {
    fn default() -> Self {
        Self::FULL
    }
}
