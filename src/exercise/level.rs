//! A recommendation changes the next generated score, never an existing take.
use crate::builtin::BuiltinSong;
use crate::performance::{PlayMode, Score};
use crate::records::{RecordKey, Records};
use crate::song::SongId;
use clap::ValueEnum;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Level {
    Easy,
    Standard,
    Hard,
}

impl Level {
    pub fn bpm(self) -> u8 {
        match self {
            Self::Easy => 60,
            Self::Standard => 80,
            Self::Hard => 96,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Standard => "standard",
            Self::Hard => "hard",
        }
    }
    pub fn harder(self) -> Self {
        match self {
            Self::Easy => Self::Standard,
            _ => Self::Hard,
        }
    }
    pub fn easier(self) -> Self {
        match self {
            Self::Hard => Self::Standard,
            _ => Self::Easy,
        }
    }

    /// Share the challenge system's built-in song grades and one-hand adjustment.
    pub fn starting(records: &Records) -> Self {
        static IDS: OnceLock<HashMap<BuiltinSong, SongId>> = OnceLock::new();
        let ids = IDS.get_or_init(|| {
            BuiltinSong::value_variants()
                .iter()
                .filter_map(|&s| Some((s, s.load().ok()?.id())))
                .collect()
        });
        let rank = crate::challenge::skill(
            |song, hands| {
                records
                    .best(&RecordKey {
                        song: *ids.get(&song)?,
                        mode: PlayMode::Play,
                        hands,
                    })
                    .map(|b| b.accuracy)
            },
            &[],
        );
        match rank {
            1..=2 => Self::Easy,
            3..=4 => Self::Standard,
            _ => Self::Hard,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Trend {
    Steady,
    Strong,
    Struggling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Progress {
    pub level: Level,
    pub trend: Trend,
}

impl Progress {
    pub fn observe(&mut self, score: &Score) {
        let Some(accuracy) = score.accuracy() else {
            return;
        };
        let quality = accuracy * score.judged() as f32 / (score.judged() + score.wrong) as f32;
        let trend = if quality >= 0.90 {
            Trend::Strong
        } else if quality < 0.70 {
            Trend::Struggling
        } else {
            Trend::Steady
        };
        if trend == self.trend {
            self.level = match trend {
                Trend::Strong => self.level.harder(),
                Trend::Struggling => self.level.easier(),
                Trend::Steady => self.level,
            };
            self.trend = Trend::Steady;
        } else {
            self.trend = trend;
        }
    }
}
