//! Jump to a matching row without reordering the playlist or chord shortcuts.
use super::{ActiveSong, Control, Phase, Playlist, Profile, Screen, Titles};
use crate::app::controls::{ReadControls, Typing};
use crate::app::songs::switch;
use crate::saves::Collection;
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;

#[derive(Component)]
pub(super) struct Heading;

#[derive(Resource, Default)]
struct Search {
    active: bool,
    index: usize,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Search>()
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
    mut typing: ResMut<Typing>,
    mut search: ResMut<Search>,
    mut collection: ResMut<Collection>,
    profile: Res<Profile>,
    playlist: Res<Playlist>,
    titles: Res<Titles>,
    mut controls: MessageWriter<Control>,
) {
    if *screen != Screen::Menu {
        if search.active {
            typing.0 = None;
            search.active = false;
        }
        events.clear();
        return;
    }
    let current = playlist.current();
    let id = titles.0.get(current).and_then(|t| t.id);
    for key in events.read().filter(|k| k.state.is_pressed()) {
        if search.active
            && let Some(query) = typing.0.as_mut()
        {
            match key.key_code {
                KeyCode::Escape => {
                    typing.0 = None;
                    search.active = false;
                }
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    let found = matches(&titles, query);
                    if !found.is_empty() {
                        controls.write(Control::SelectSong(found[search.index % found.len()]));
                        typing.0 = None;
                        search.active = false;
                    }
                }
                KeyCode::Tab => search.index = search.index.wrapping_add(1),
                KeyCode::Backspace => {
                    query.pop();
                    search.index = 0;
                }
                _ => {
                    if let Some(text) = &key.text {
                        query.extend(
                            text.chars()
                                .filter(|c| !c.is_control())
                                .take(32usize.saturating_sub(query.chars().count())),
                        );
                        search.index = 0;
                    }
                }
            }
            continue;
        }
        if key.repeat {
            continue;
        }
        match key.key_code {
            KeyCode::Slash => {
                typing.0 = Some(String::new());
                *search = Search {
                    active: true,
                    index: 0,
                };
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
    search: Res<Search>,
    typing: Res<Typing>,
    titles: Res<Titles>,
    collection: Res<Collection>,
    song: Res<ActiveSong>,
) {
    let text = if search.active
        && let Some(query) = &typing.0
    {
        let found = matches(&titles, query);
        if found.is_empty() {
            format!("Find {query}_ · no match · Esc to cancel")
        } else {
            let i = search.index % found.len();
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
        format!("/ Find · F10 {action} · F11 Favourites · F12 Recent")
    };
    if label.0 != text {
        label.0 = text;
    }
}
