//! Just play: no song, no score. Noodle on the piano and see what chord
//! you're holding, with the bass note after a slash ("C/E"), and the chords
//! you've played so far.
//!
//! Chords press no buttons here, so any chord can be played. Three
//! neighbouring keys held together (the pause cluster, C C# D say) is the
//! magic chord back to the start screen; so are Esc and the Back button.

use bevy::prelude::*;
use tracing::info;

use super::controls::Control;
use super::input::HeldKeys;
use super::menu::Screen;
use super::widgets::{button, label_text};
use super::{Phase, fonts, palette};
use crate::chord_keys::pause_cluster;
use crate::chords;
use crate::key::KeySignature;
use crate::layout;
use crate::music::MidiNote;

/// What's been played since Just play opened.
#[derive(Resource, Debug, Default)]
pub struct Noodle {
    /// Chords held long enough to count, oldest first.
    recent: Vec<String>,
    /// The chord held now and how long it has been held (seconds).
    holding: Option<(String, f32)>,
}

/// A chord counts once held this long, so the in-between shapes of a chord
/// played a note at a time (C, then C G, then C E G) don't.
const SETTLE: f32 = 0.15;
/// How many past chords to list.
const RECENT: usize = 8;

impl Noodle {
    /// Note what's held for `dt` more seconds.
    fn hold(&mut self, chord: Option<String>, dt: f32) {
        self.holding = match (self.holding.take(), chord) {
            (Some((was, held)), Some(now)) if was == now => Some((now, held + dt)),
            (_, now) => now.map(|c| (c, 0.0)),
        };
        if let Some((chord, held)) = &self.holding
            && *held >= SETTLE
            && self.recent.last() != Some(chord)
        {
            info!(chord, "just play: chord");
            self.recent.push(chord.clone());
            let excess = self.recent.len().saturating_sub(RECENT);
            self.recent.drain(..excess);
        }
    }
}

#[derive(Component, Debug)]
struct JustPlayPage;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Chord,
    Notes,
    Recent,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Noodle>()
        .add_systems(Startup, spawn_page)
        .add_systems(Update, leave_by_cluster.in_set(Phase::Input))
        .add_systems(Update, (listen, show).chain().in_set(Phase::Present));
}

fn spawn_page(mut commands: Commands) {
    commands.spawn((
        JustPlayPage,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            // Down to the keyboard, which stays in view.
            height: Val::Percent((1.0 - layout::WHITE_KEY_HEIGHT / layout::CANVAS_HEIGHT) * 100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::top(Val::Percent(5.0)),
            row_gap: Val::Px(12.0),
            ..default()
        },
        BackgroundColor(palette::BACKGROUND),
        GlobalZIndex(30),
        Visibility::Hidden,
        children![
            (
                Text::new("JUST PLAY"),
                fonts::bold(16.0),
                TextColor(palette::HUD_DIM),
            ),
            label_text("Play anything: the chord you hold is named here.", 15.0),
            // Fixed heights, so nothing below moves as these fill and empty.
            (
                Line::Chord,
                Text::new(""),
                fonts::bold(96.0),
                TextColor(palette::ACCENT),
                fixed_height(130.0),
            ),
            (
                Line::Notes,
                Text::new(""),
                fonts::regular(20.0),
                TextColor(palette::HUD_TEXT),
                fixed_height(28.0),
            ),
            (
                Line::Recent,
                Text::new(""),
                fonts::regular(16.0),
                TextColor(palette::HUD_DIM),
                fixed_height(24.0),
            ),
            (
                Node {
                    margin: UiRect::top(Val::Px(16.0)),
                    ..default()
                },
                children![button(Control::LeaveJustPlay, "Back", 16.0)],
            ),
            label_text(
                "Hold three neighbouring keys (C C# D) to go back  ·  Esc goes back",
                12.0,
            ),
        ],
    ));
}

fn fixed_height(px: f32) -> Node {
    Node {
        height: Val::Px(px),
        ..default()
    }
}

/// The magic chord: the pause cluster leaves for the start screen.
fn leave_by_cluster(held: Res<HeldKeys>, mut screen: ResMut<Screen>) {
    if *screen != Screen::JustPlay {
        return;
    }
    let notes: Vec<MidiNote> = held.0.iter().copied().collect();
    if let Some(cluster) = pause_cluster(&notes) {
        info!(?cluster, "magic chord: leaving just play");
        *screen = Screen::Menu;
    }
}

fn held_notes(held: &HeldKeys) -> Vec<MidiNote> {
    let mut notes: Vec<MidiNote> = held.0.iter().copied().collect();
    notes.sort();
    notes
}

/// Name what's held, and start afresh each time the screen opens.
fn listen(
    screen: Res<Screen>,
    held: Res<HeldKeys>,
    time: Res<Time>,
    mut noodle: ResMut<Noodle>,
    mut was_open: Local<bool>,
) {
    let open = *screen == Screen::JustPlay;
    if open && !*was_open {
        *noodle = Noodle::default();
    }
    *was_open = open;
    if open {
        let chord = chords::with_bass(&held_notes(&held), KeySignature::new(0));
        noodle.hold(chord, time.delta_secs());
    }
}

fn show(
    screen: Res<Screen>,
    held: Res<HeldKeys>,
    noodle: Res<Noodle>,
    mut page: Single<&mut Visibility, With<JustPlayPage>>,
    mut lines: Query<(&Line, &mut Text)>,
) {
    let open = *screen == Screen::JustPlay;
    page.set_if_neq(if open {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if !open {
        return;
    }
    let notes = held_notes(&held);
    lines.iter_mut().for_each(|(line, mut text)| {
        let wanted = match line {
            Line::Chord => noodle
                .holding
                .as_ref()
                .map(|(chord, _)| chord.clone())
                .unwrap_or_default(),
            Line::Notes => notes
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" "),
            Line::Recent if noodle.recent.is_empty() => String::new(),
            Line::Recent => format!("Played:  {}", noodle.recent.join("  ·  ")),
        };
        if text.0 != wanted {
            text.0 = wanted;
        }
    });
}
