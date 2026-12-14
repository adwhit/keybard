//! Local-day spacing for one song, hand selection, mode and speed.
use crate::{performance::Hands, song::Song, streak::Day};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct Review {
    pub day: Day,
    pub bar: usize,
    pub judged: usize,
    pub perfect: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson {
    Retry(usize),
    Review(usize),
    New(usize),
    Rest(u32),
    Empty,
}

impl Lesson {
    pub fn bar(self) -> Option<usize> {
        match self {
            Self::Retry(i) | Self::Review(i) | Self::New(i) => Some(i),
            Self::Rest(_) | Self::Empty => None,
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Retry(i) => format!("Retry bar {}", i + 1),
            Self::Review(i) => format!("Review bar {}", i + 1),
            Self::New(i) => format!("New bar {}", i + 1),
            Self::Rest(1) => "Done · review tomorrow".into(),
            Self::Rest(n) => format!("Done · review in {n} days"),
            Self::Empty => "No notes for these hands".into(),
        }
    }
}

const INTERVALS: [u32; 5] = [1, 3, 7, 14, 30];

/// Attempts arrive in recording order. Collapse retries to the final complete
/// performance per local date before advancing the interval.
pub fn plan(song: &Song, hands: Hands, today: Day, reviews: &[Review]) -> Lesson {
    let mut bars = BTreeMap::new();
    for note in song.notes().iter().filter(|n| hands.includes(n.hand)) {
        bars.entry(song.bar_index(note.start))
            .or_insert((0, BTreeMap::new()))
            .0 += 1;
    }
    for r in reviews {
        if r.day <= today
            && let Some((count, days)) = bars.get_mut(&r.bar)
            && *count == r.judged
        {
            days.insert(r.day, r.perfect);
        }
    }
    bars.into_iter()
        .map(|(bar, (_, days))| {
            let mut level = 0;
            let mut due = 0;
            for (day, perfect) in days {
                if !perfect {
                    level = 0;
                    due = day.0;
                } else if day.0 >= due {
                    due = day.0.saturating_add(INTERVALS[level]);
                    level = (level + 1).min(INTERVALS.len() - 1);
                }
            }
            let (rank, lesson) = if due > today.0 {
                (3, Lesson::Rest(due - today.0))
            } else if due == 0 {
                (2, Lesson::New(bar))
            } else if level == 0 {
                (0, Lesson::Retry(bar))
            } else {
                (1, Lesson::Review(bar))
            };
            ((rank, due, bar), lesson)
        })
        .min_by_key(|(key, _)| *key)
        .map_or(Lesson::Empty, |(_, l)| l)
}
