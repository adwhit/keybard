//! Player-specific song choices, keyed by musical content.
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use bevy::prelude::Resource;
use tracing::warn;

use super::{PlayerName, SaveFile, Saves, Settings, write_atomic};
use crate::exercise::{Exercise, Level, Progress, Study, Trend};
use crate::performance::{Hands, Speed, Wait};
use crate::song::SongId;
use clap::ValueEnum;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preferences {
    pub hands: Hands,
    pub speed: Speed,
    pub wait: Wait,
}

#[derive(Resource, Default, Debug, PartialEq)]
pub struct Collection {
    studies: BTreeMap<Exercise, Progress>,
    pub favourites: BTreeSet<SongId>,
    pub recent: Vec<SongId>,
    pub preferences: BTreeMap<SongId, Preferences>,
}

impl Collection {
    pub fn study_level(&self, kind: Exercise, starting: Level) -> Level {
        self.studies.get(&kind).map_or(starting, |p| p.level)
    }

    pub fn record_study(
        &mut self,
        study: Study,
        score: &crate::performance::Score,
        starting: Level,
    ) -> Level {
        let level = self.study_level(study.kind, starting);
        if study.level != level || score.judged() == 0 {
            return level;
        }
        let progress = self.studies.entry(study.kind).or_insert(Progress {
            level,
            trend: Trend::Steady,
        });
        progress.observe(score);
        progress.level
    }

    pub fn visit(&mut self, id: SongId) {
        self.recent.retain(|item| *item != id);
        self.recent.insert(0, id);
        self.recent.truncate(20);
    }

    pub fn apply(&self, id: SongId, settings: &mut Settings) {
        if let Some(prefs) = self.preferences.get(&id) {
            settings.hands = prefs.hands;
            settings.wait = prefs.wait;
            settings.speed = prefs.speed;
        }
    }

    pub fn load(saves: &Saves, player: &PlayerName) -> Self {
        let mut result = Self::default();
        let Some(text) = saves
            .file(player, SaveFile::Collection)
            .and_then(|p| std::fs::read_to_string(p).ok())
        else {
            return result;
        };
        for line in text.lines() {
            let fields = line.split('\t').collect::<Vec<_>>();
            if let ["exercise", kind, level, trend] = fields.as_slice() {
                if let (Ok(kind), Ok(level), Ok(trend)) = (
                    Exercise::from_str(kind, false),
                    Level::from_str(level, false),
                    Trend::from_str(trend, false),
                ) {
                    result.studies.insert(kind, Progress { level, trend });
                }
                continue;
            }
            let Some(id) = fields.get(1).and_then(|text| text.parse::<SongId>().ok()) else {
                continue;
            };
            match fields.as_slice() {
                ["favourite", _] => {
                    result.favourites.insert(id);
                }
                ["recent", _] if result.recent.len() < 20 && !result.recent.contains(&id) => {
                    result.recent.push(id)
                }
                ["settings", _, side, rate, wait] => {
                    if let Some(hands) = Hands::ALL.into_iter().find(|h| h.label() == *side)
                        && let Ok(speed) = rate.parse::<f32>()
                        && speed.is_finite()
                        && let Ok(enabled) = wait.parse::<bool>()
                    {
                        result.preferences.insert(
                            id,
                            Preferences {
                                hands,
                                speed: Speed::new(speed),
                                wait: if enabled { Wait::On } else { Wait::Off },
                            },
                        );
                    }
                }
                _ => {}
            }
        }
        result
    }

    pub fn save(&self, saves: &Saves, player: &PlayerName) {
        let Some(path) = saves.file(player, SaveFile::Collection) else {
            return;
        };
        let mut text = String::new();
        for (kind, p) in &self.studies {
            let kind = kind.to_possible_value().expect("exercise variant");
            let trend = p.trend.to_possible_value().expect("trend variant");
            writeln!(
                text,
                "exercise\t{}\t{}\t{}",
                kind.get_name(),
                p.level.label(),
                trend.get_name()
            )
            .unwrap();
        }
        for id in &self.favourites {
            writeln!(text, "favourite\t{id}").unwrap();
        }
        for id in &self.recent {
            writeln!(text, "recent\t{id}").unwrap();
        }
        for (id, p) in &self.preferences {
            writeln!(
                text,
                "settings\t{id}\t{}\t{}\t{}",
                p.hands.label(),
                p.speed.get(),
                p.wait == Wait::On
            )
            .unwrap();
        }
        if let Err(error) = write_atomic(&path, &text) {
            warn!(%error,"could not save song preferences");
        }
    }
}
