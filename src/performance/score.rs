//! Timing tiers, combo/points bookkeeping and end-of-song grades.

use super::Speed;
use crate::song::Seconds;

/// How far (either side) from a note's start a press still counts as a hit.
pub const HIT_WINDOW: Seconds = Seconds(0.2);
const PERFECT_WINDOW: Seconds = Seconds(0.05);
const GREAT_WINDOW: Seconds = Seconds(0.12);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Timing {
    Perfect,
    Great,
    Good,
}

impl Timing {
    pub const ALL: [Self; 3] = [Self::Perfect, Self::Great, Self::Good];

    /// Early and late limits relative to the written onset, in score seconds.
    /// Keep one rounding allowance for matching, expiry and grading.
    pub(super) fn bounds(self, speed: Speed, shift: Seconds) -> (Seconds, Seconds) {
        const EPSILON: f32 = 1e-4;
        let radius = match self {
            Self::Perfect => PERFECT_WINDOW,
            Self::Great => GREAT_WINDOW,
            Self::Good => HIT_WINDOW,
        }
        .0 + EPSILON;
        (
            Seconds((shift.0 - radius) * speed.get()),
            Seconds((shift.0 + radius) * speed.get()),
        )
    }

    /// Compare on the score clock so rounding a long timestamp cannot
    /// demote a press exactly at a tier boundary.
    pub(super) fn at(onset: Seconds, press: Seconds, speed: Speed, shift: Seconds) -> Option<Self> {
        Self::ALL.into_iter().find(|tier| {
            let (early, late) = tier.bounds(speed, shift);
            onset + early <= press && press <= onset + late
        })
    }

    /// Grade a press `offset` seconds from the note start (negative = early).
    pub fn from_offset(offset: Seconds) -> Option<Self> {
        Self::at(Seconds(0.), offset, Speed::FULL, Seconds(0.))
    }

    pub fn points(self) -> u32 {
        match self {
            Self::Perfect => 300,
            Self::Great => 200,
            Self::Good => 100,
        }
    }

    /// Contribution to accuracy, 0..=1.
    pub fn weight(self) -> f32 {
        match self {
            Self::Perfect => 1.0,
            Self::Great => 0.7,
            Self::Good => 0.4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Perfect => "PERFECT",
            Self::Great => "GREAT",
            Self::Good => "GOOD",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    S,
    A,
    B,
    C,
    D,
}

impl Grade {
    pub fn label(self) -> &'static str {
        match self {
            Self::S => "S",
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
        }
    }

    pub fn from_accuracy(accuracy: f32) -> Self {
        match accuracy {
            a if a >= 0.95 => Self::S,
            a if a >= 0.85 => Self::A,
            a if a >= 0.65 => Self::B,
            a if a >= 0.45 => Self::C,
            _ => Self::D,
        }
    }
}

/// How hot the current streak is, one step per multiplier level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Heat {
    Cold,
    Warm,
    Hot,
    OnFire,
}

impl Heat {
    /// 0 (cold) to 1 (on fire), for blending visuals.
    pub fn intensity(self) -> f32 {
        match self {
            Self::Cold => 0.0,
            Self::Warm => 1.0 / 3.0,
            Self::Hot => 2.0 / 3.0,
            Self::OnFire => 1.0,
        }
    }
}

/// Every this many combo, the multiplier goes up by one.
const COMBO_PER_MULTIPLIER: u32 = 10;
const MAX_MULTIPLIER: u32 = 4;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Score {
    pub perfect: usize,
    pub great: usize,
    pub good: usize,
    pub missed: usize,
    /// Presses that matched no note.
    pub wrong: usize,
    pub points: u32,
    pub combo: u32,
    pub max_combo: u32,
}

impl Score {
    pub fn multiplier(&self) -> u32 {
        (1 + self.combo / COMBO_PER_MULTIPLIER).min(MAX_MULTIPLIER)
    }

    pub fn heat(&self) -> Heat {
        match self.multiplier() {
            0 | 1 => Heat::Cold,
            2 => Heat::Warm,
            3 => Heat::Hot,
            _ => Heat::OnFire,
        }
    }

    pub fn hits(&self) -> usize {
        self.perfect + self.great + self.good
    }

    pub fn count(&self, timing: Timing) -> usize {
        match timing {
            Timing::Perfect => self.perfect,
            Timing::Great => self.great,
            Timing::Good => self.good,
        }
    }

    /// Notes that have been decided either way.
    pub fn judged(&self) -> usize {
        self.hits() + self.missed
    }

    pub fn accuracy(&self) -> Option<f32> {
        let judged = self.judged();
        (judged > 0).then(|| {
            let earned: f32 = Timing::ALL
                .iter()
                .map(|t| t.weight() * self.count(*t) as f32)
                .sum();
            earned / judged as f32
        })
    }

    pub fn grade(&self) -> Option<Grade> {
        self.accuracy().map(Grade::from_accuracy)
    }

    pub fn is_full_combo(&self) -> bool {
        self.judged() > 0 && self.missed == 0 && self.wrong == 0
    }

    pub(super) fn record_hit(&mut self, timing: Timing, speed: Speed) {
        match timing {
            Timing::Perfect => self.perfect += 1,
            Timing::Great => self.great += 1,
            Timing::Good => self.good += 1,
        }
        self.combo += 1;
        self.max_combo = self.max_combo.max(self.combo);
        self.points += speed.scale_points(timing.points() * self.multiplier());
    }

    pub(super) fn record_miss(&mut self) {
        self.missed += 1;
        self.combo = 0;
    }

    pub(super) fn record_wrong(&mut self) {
        self.wrong += 1;
        self.combo = 0;
    }
}
