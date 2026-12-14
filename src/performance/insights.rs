//! Coaching insights for the results card: per-hand accuracy, timing
//! tendency, the notes missed most and, with a touch-sensitive keyboard,
//! how well loudness follows the dynamics.

use crate::dynamics::Touch;
use crate::music::MidiNote;
use crate::song::Seconds;

/// Average timing beyond this counts as consistently early or late.
const LEAN: Seconds = Seconds(0.02);
/// How many trouble notes to report.
pub const MOST_MISSED: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tendency {
    Early,
    OnTime,
    Late,
}

/// How closely touch-sensitive hits followed the marked dynamics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Expression {
    /// Fraction of hits within one dynamic level of the marking.
    pub as_marked: f32,
    /// Which way the average strays from the markings.
    pub lean: Touch,
}

/// Average levels (pp..ff steps) beyond this count as a lean.
pub const LOUDNESS_LEAN: f32 = 0.5;

/// Offsets are real seconds. Chords contribute once per written onset with
/// at least two hits, regardless of the number of fingers involved.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TimingSpread {
    pub early: usize,
    pub centred: usize,
    pub late: usize,
    pub mean_absolute: Seconds,
    pub chord_span: Option<Seconds>,
}

impl TimingSpread {
    pub(super) fn measure(hits: &[(Seconds, f32)]) -> Option<Self> {
        if hits.is_empty() {
            return None;
        }
        let mut spread = Self::default();
        let mut spans = 0;
        let mut total = 0.;
        for group in hits.chunk_by(|a, b| a.0 == b.0) {
            let mut low = f32::INFINITY;
            let mut high = f32::NEG_INFINITY;
            for &(_, offset) in group {
                if offset < -LEAN.0 {
                    spread.early += 1;
                } else if offset > LEAN.0 {
                    spread.late += 1;
                } else {
                    spread.centred += 1;
                }
                spread.mean_absolute.0 += offset.abs();
                low = low.min(offset);
                high = high.max(offset);
            }
            if group.len() > 1 {
                total += high - low;
                spans += 1;
            }
        }
        spread.mean_absolute.0 /= hits.len() as f32;
        spread.chord_span = (spans > 0).then(|| Seconds(total / spans as f32));
        Some(spread)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Insights {
    pub spread: Option<TimingSpread>,
    /// Total measured key-down time divided by the written duration of those notes.
    pub held_fraction: Option<f32>,
    pub right_accuracy: Option<f32>,
    pub left_accuracy: Option<f32>,
    /// Average offset of hits (negative = early).
    pub mean_offset: Option<Seconds>,
    /// Pitches missed most often, worst first, with their miss counts.
    pub most_missed: Vec<(MidiNote, usize)>,
    /// Only when hits came with velocity (a MIDI keyboard).
    pub dynamics: Option<Expression>,
}

impl Insights {
    /// Short coaching lines for the results card.
    pub fn summary(&self) -> Vec<String> {
        let percent = |a: f32| format!("{:.0}%", a * 100.0);
        let hands = [
            ("Right hand", self.right_accuracy),
            ("Left hand", self.left_accuracy),
        ]
        .into_iter()
        .filter_map(|(name, accuracy)| accuracy.map(|a| format!("{name} {}", percent(a))))
        .collect::<Vec<_>>()
        .join(" | ");
        let ms = |s: Seconds| (s.0.abs() * 1000.0).round() as u32;
        let timing = self.mean_offset.map(|m| match self.tendency() {
            Tendency::Early => format!("You rush: hits average {} ms early", ms(m)),
            Tendency::Late => format!("You drag: hits average {} ms late", ms(m)),
            Tendency::OnTime if self.spread.is_some_and(|s| s.mean_absolute > LEAN) => {
                "Mixed early and late hits".to_owned()
            }
            Tendency::OnTime => format!("Steady timing: {} ms average", ms(m)),
        });
        let distribution = self.spread.map(|s| {
            let mut line = format!(
                "{} early · {} within 20 ms · {} late · {} ms avg error",
                s.early,
                s.centred,
                s.late,
                ms(s.mean_absolute)
            );
            if let Some(span) = s.chord_span {
                line.push_str(&format!(" · {} ms chord spread", ms(span)));
            }
            line
        });
        let lengths = self
            .held_fraction
            .map(|ratio| format!("Key holds averaged {} of written length", percent(ratio)));
        let missed = (!self.most_missed.is_empty()).then(|| {
            let list = self
                .most_missed
                .iter()
                .map(|(pitch, count)| format!("{pitch} x{count}"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("Most missed: {list}")
        });
        let dynamics = self.dynamics.map(|e| {
            let marked = format!("Dynamics {} as marked", percent(e.as_marked));
            match e.lean {
                Touch::AsMarked => marked,
                Touch::TooLoud => format!("{marked}: mostly too loud"),
                Touch::TooSoft => format!("{marked}: mostly too soft"),
            }
        });
        [
            (!hands.is_empty()).then_some(hands),
            timing,
            distribution,
            lengths,
            missed,
            dynamics,
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub fn tendency(&self) -> Tendency {
        match self.mean_offset {
            Some(m) if m.0 < -LEAN.0 => Tendency::Early,
            Some(m) if m.0 > LEAN.0 => Tendency::Late,
            _ => Tendency::OnTime,
        }
    }
}
