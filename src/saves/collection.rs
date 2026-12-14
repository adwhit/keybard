//! Player-specific song choices, keyed by musical content.
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use bevy::prelude::Resource;
use tracing::warn;

use super::{PlayerName, SaveFile, Saves, Settings, write_atomic};
use crate::performance::{Hands, Speed, Wait};
use crate::song::SongId;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preferences {
    pub hands: Hands,
    pub speed: Speed,
    pub wait: Wait,
}

#[derive(Resource, Default, Debug, PartialEq)]
pub struct Collection {
    pub favourites: BTreeSet<SongId>,
    pub recent: Vec<SongId>,
    pub preferences: BTreeMap<SongId, Preferences>,
}

impl Collection {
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
