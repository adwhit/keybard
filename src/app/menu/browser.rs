//! Jump to a matching row without reordering the playlist or chord shortcuts.
pub(super) mod picker;
use super::{ActiveSong, Control, Phase, Playlist, Profile, Screen, Titles};
use crate::app::controls::{ReadControls, Typing};
use crate::app::results::Bests;
use crate::app::songs::{SongSource, switch};
use crate::exercise::{Exercise, Level, Study};
use crate::music::PitchClass;
use crate::saves::Collection;
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use clap::ValueEnum;

#[derive(Component)]
pub(super) struct Heading;

#[derive(Resource, Default)]
enum Browser {
    #[default]
    Idle,
    Search(usize),
    Generate(Study),
}

fn adjust(study: &mut Study, key: KeyCode) {
    match key {
        KeyCode::ArrowLeft | KeyCode::ArrowRight => {
            let kinds = Exercise::value_variants();
            let index = kinds
                .iter()
                .position(|&k| k == study.kind)
                .expect("exercise variant");
            let delta = if key == KeyCode::ArrowRight {
                1
            } else {
                kinds.len() - 1
            };
            study.kind = kinds[(index + delta) % kinds.len()];
        }
        KeyCode::ArrowUp | KeyCode::ArrowDown => {
            let delta = if key == KeyCode::ArrowUp { 1 } else { 11 };
            study.tonic = PitchClass::from_semitone(study.tonic.semitone() + delta);
        }
        KeyCode::BracketLeft => study.level = study.level.easier(),
        KeyCode::BracketRight => study.level = study.level.harder(),
        KeyCode::Space if study.kind.varies() => study.seed = study.seed.wrapping_add(1),
        KeyCode::Backspace if study.kind.varies() => study.seed = study.seed.wrapping_sub(1),
        _ => {}
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Browser>()
        .add_plugins(picker::plugin)
        .add_systems(Update, browse.after(ReadControls).before(switch))
        .add_systems(Update, show.in_set(Phase::Present))
        .add_systems(Last, remember_played);
}

fn remember_played(
    screen: Res<Screen>,
    song: Res<ActiveSong>,
    profile: Res<Profile>,
    mut collection: ResMut<Collection>,
) {
    if *screen == Screen::Song
        && (screen.is_changed() || song.is_changed())
        && collection.recent.first() != Some(&song.0.id())
    {
        collection.visit(song.0.id());
        collection.save(&profile.saves, &profile.player);
    }
}

fn matches(titles: &Titles, query: &str) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    titles
        .0
        .iter()
        .enumerate()
        .filter_map(|(i, title)| title.title.to_lowercase().contains(&needle).then_some(i))
        .collect()
}

#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
fn browse(
    screen: Res<Screen>,
    mut events: MessageReader<KeyboardInput>,
    mut clicks: MessageReader<picker::Shortcut>,
    mut typing: ResMut<Typing>,
    mut browser: ResMut<Browser>,
    bests: Res<Bests>,
    mut collection: ResMut<Collection>,
    profile: Res<Profile>,
    mut playlist: ResMut<Playlist>,
    mut titles: ResMut<Titles>,
    mut controls: MessageWriter<Control>,
) {
    if *screen != Screen::Menu {
        if !matches!(*browser, Browser::Idle) {
            typing.0 = None;
            *browser = Browser::Idle;
        }
        events.clear();
        clicks.clear();
        return;
    }
    let current = playlist.current();
    let id = titles.0.get(current).and_then(|t| t.id);
    let keys = events
        .read()
        .filter(|k| k.state.is_pressed())
        .map(|k| (k.key_code, k.repeat, k.text.as_deref()));
    for (code, repeat, text) in keys.chain(clicks.read().map(|k| (k.0, false, None))) {
        if let Browser::Generate(study) = &mut *browser {
            if repeat {
                continue;
            }
            match code {
                KeyCode::Escape => {}
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    if !study.kind.varies() {
                        study.seed = 1;
                    }
                    match playlist.add_study(*study, &mut titles, &profile.saves) {
                        Ok(i) => {
                            controls.write(Control::SelectSong(i));
                        }
                        Err(error) => tracing::warn!(%error,"could not generate exercise"),
                    }
                }
                code => {
                    let recommended =
                        |kind| collection.study_level(kind, Level::starting(&bests.records));
                    let previous = study.kind;
                    adjust(study, code);
                    if previous != study.kind || code == KeyCode::Home {
                        study.level = recommended(study.kind);
                    }
                    continue;
                }
            }
            *browser = Browser::Idle;
            typing.0 = None;
            continue;
        }
        if let Browser::Search(index) = &mut *browser
            && let Some(query) = typing.0.as_mut()
        {
            match code {
                KeyCode::Escape => {
                    typing.0 = None;
                    *browser = Browser::Idle;
                }
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    let found = matches(&titles, query);
                    if !found.is_empty() {
                        controls.write(Control::SelectSong(found[*index % found.len()]));
                        typing.0 = None;
                        *browser = Browser::Idle;
                    }
                }
                KeyCode::Tab => *index = index.wrapping_add(1),
                KeyCode::Backspace => {
                    query.pop();
                    *index = 0;
                }
                _ => {
                    if let Some(text) = text {
                        query.extend(
                            text.chars()
                                .filter(|c| !c.is_control())
                                .take(32usize.saturating_sub(query.chars().count())),
                        );
                        *index = 0;
                    }
                }
            }
            continue;
        }
        if repeat {
            continue;
        }
        match code {
            KeyCode::Slash => {
                typing.0 = Some(String::new());
                *browser = Browser::Search(0);
            }
            KeyCode::Backslash | KeyCode::IntlBackslash => {
                typing.0 = Some(String::new());
                let mut next = match playlist.entries().get(current) {
                    Some(SongSource::Study(study)) => *study,
                    _ => Study {
                        kind: Exercise::Independence,
                        tonic: PitchClass::C,
                        seed: 1,
                        level: Level::Easy,
                    },
                };
                next.level = collection.study_level(next.kind, Level::starting(&bests.records));
                *browser = Browser::Generate(next);
            }
            KeyCode::F10 => {
                if let Some(id) = id {
                    if !collection.favourites.remove(&id) {
                        collection.favourites.insert(id);
                    }
                    collection.save(&profile.saves, &profile.player);
                }
            }
            KeyCode::F11 => {
                let len = titles.0.len();
                if let Some(i) = (1..=len).map(|n| (current + n) % len).find(|&i| {
                    titles.0[i]
                        .id
                        .is_some_and(|id| collection.favourites.contains(&id))
                }) {
                    controls.write(Control::SelectSong(i));
                }
            }
            KeyCode::F12 => {
                let recent = &collection.recent;
                let start = recent
                    .iter()
                    .position(|item| Some(*item) == id)
                    .map_or(0, |i| i + 1);
                if let Some(i) = recent
                    .iter()
                    .cycle()
                    .skip(start)
                    .take(recent.len())
                    .find_map(|item| titles.0.iter().position(|t| t.id == Some(*item)))
                {
                    controls.write(Control::SelectSong(i));
                }
            }
            _ => {}
        }
    }
}

fn show(
    mut label: Single<&mut Text, With<Heading>>,
    browser: Res<Browser>,
    bests: Res<Bests>,
    typing: Res<Typing>,
    titles: Res<Titles>,
    collection: Res<Collection>,
    song: Res<ActiveSong>,
) {
    let text = if let Browser::Generate(study) = &*browser {
        let kind = study.kind.to_possible_value().expect("exercise variant");
        let variation = if study.kind.varies() {
            format!(" · Space #{}", study.seed)
        } else {
            String::new()
        };
        let auto =
            if collection.study_level(study.kind, Level::starting(&bests.records)) == study.level {
                "Auto"
            } else {
                "Manual"
            };
        format!(
            "←→ {} · ↑↓ {}{variation} · {auto} {} · {} bpm",
            kind.get_name(),
            study.tonic_name(),
            study.level.label(),
            study.level.bpm()
        )
    } else if let Browser::Search(index) = &*browser
        && let Some(query) = &typing.0
    {
        let found = matches(&titles, query);
        if found.is_empty() {
            format!("Find {query}_ · no match · Esc to cancel")
        } else {
            let i = *index % found.len();
            let title = &titles.0[found[i]].title;
            format!(
                "Find {query}_ · {}/{} {title:.22} · Tab/Enter",
                i + 1,
                found.len()
            )
        }
    } else {
        let action = if collection.favourites.contains(&song.0.id()) {
            "Unstar"
        } else {
            "Star"
        };
        format!("/ Find · \\ Exercise · F10 {action} · F11 Stars · F12 Recent")
    };
    if label.0 != text {
        label.0 = text;
    }
}
