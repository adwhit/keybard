use super::{KeyCode, KeyboardInput, MessageReader, Profile, Song, Timeline, Typing};
use crate::saves::write_atomic;
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Default)]
pub(super) struct Sections {
    entries: BTreeMap<String, (usize, usize)>,
    current: Option<String>,
    path: Option<PathBuf>,
}

impl Sections {
    pub fn load(profile: &Profile, song: &Song) -> Self {
        let path = profile.saves.sections_path(&profile.player, song.id());
        let mut result = Self {
            path,
            ..Default::default()
        };
        let Some(text) = result
            .path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
        else {
            return result;
        };
        let count = song.bar_count();
        for line in text.lines() {
            let Some((a, rest)) = line.split_once('\t') else {
                continue;
            };
            let Some((b, name)) = rest.split_once('\t') else {
                continue;
            };
            if let (Ok(first), Ok(last)) = (a.parse::<usize>(), b.parse::<usize>())
                && first <= last
                && last < count
                && !name.is_empty()
                && !name.chars().any(char::is_control)
            {
                result.entries.insert(name.to_owned(), (first, last));
            }
        }
        result
    }

    fn save(&mut self, name: &str, first: usize, last: usize) -> std::io::Result<()> {
        let mut next = self.entries.clone();
        next.insert(name.to_owned(), (first, last));
        if let Some(path) = &self.path {
            let text = next
                .iter()
                .map(|(title, (a, b))| format!("{a}\t{b}\t{title}\n"))
                .collect::<String>();
            write_atomic(path, &text)?;
        }
        self.entries = next;
        self.current = Some(name.to_owned());
        Ok(())
    }

    pub fn next(&mut self) -> Option<(usize, usize)> {
        let (name, &bounds) = self
            .entries
            .iter()
            .find(|(n, _)| self.current.as_ref().is_none_or(|key| *n > key))
            .or_else(|| self.entries.first_key_value())?;
        self.current = Some(name.clone());
        Some(bounds)
    }

    pub fn label(&self, first: usize, last: usize) -> Option<&str> {
        let matches = |name: &String| self.entries.get(name) == Some(&(first, last));
        self.current
            .as_ref()
            .filter(|n| matches(n))
            .or_else(|| self.entries.keys().find(|n| matches(n)))
            .map(String::as_str)
    }
}

impl Timeline {
    pub(super) fn edit(&mut self, keys: &mut MessageReader<KeyboardInput>, typing: &mut Typing) {
        let Some(name) = typing.0.as_mut() else {
            self.editing = false;
            return;
        };
        let mut done = false;
        for key in keys.read().filter(|k| k.state.is_pressed()) {
            match key.key_code {
                KeyCode::Escape => {
                    done = true;
                    break;
                }
                KeyCode::Enter | KeyCode::NumpadEnter if !name.trim().is_empty() => {
                    if let Err(error) = self.sections.save(name.trim(), self.first, self.last) {
                        tracing::warn!(%error,"cannot save section");
                        self.notice = Some("Could not save section".into());
                    }
                    done = true;
                    break;
                }
                KeyCode::Backspace => {
                    name.pop();
                }
                _ => {
                    if let Some(text) = &key.text {
                        name.extend(
                            text.chars()
                                .filter(|c| !c.is_control())
                                .take(24usize.saturating_sub(name.chars().count())),
                        );
                    }
                }
            }
        }
        if done {
            typing.0 = None;
            self.editing = false;
        }
    }
}
