//! Clickable buttons: how they look, and which ones show as selected.

use bevy::picking::hover::PickingInteraction;
use bevy::prelude::*;

use super::controls::{Control, ControlButton};
use super::falling::{Fingering, NoteNames, View};
use super::input::{HeldKeys, MidiEcho};
use super::results::ResultsSettings;
use super::section::SectionLoop;
use super::songs::Playlist;
use super::transport::{Metronome, Transport};
use super::{Judge, Phase, fonts, palette};
use crate::chord_keys::ChordKey;
use crate::music::MidiNote;

/// A button sending `control`, with a text label and, if the command has a
/// chord shortcut, a badge naming it.
pub fn button(control: Control, label: impl Into<String>, size: f32) -> impl Bundle {
    (
        ControlButton(control),
        ChordBadges(control.chord()),
        PickingInteraction::default(),
        Node {
            padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
            border: UiRect::all(Val::Px(1.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: button_radius(),
            ..default()
        },
        BackgroundColor(palette::BUTTON),
        BorderColor::all(palette::BUTTON_BORDER),
        children![(
            Text::new(label),
            fonts::bold(size),
            TextColor(palette::HUD_TEXT),
        )],
    )
}

/// Buttons are plain rectangles with barely softened corners.
pub fn button_radius() -> BorderRadius {
    BorderRadius::all(Val::Px(3.0))
}

/// The big heading on a card: "PAUSED".
pub fn panel_title(value: &str) -> impl Bundle {
    (
        Text::new(value),
        fonts::bold(36.0),
        TextColor(palette::ACCENT),
    )
}

/// The small caps label at the start of a row of buttons.
pub fn section_label(value: &str) -> impl Bundle {
    (
        Text::new(value),
        fonts::bold(12.0),
        TextColor(palette::HUD_DIM),
        Node {
            min_width: Val::Px(76.0),
            ..default()
        },
    )
}

/// The chord to badge a button with, added once the button exists.
#[derive(Component, Debug, Clone)]
struct ChordBadges(Option<ChordKey>);

/// The little chord name in a button's corner. It lights up while the held
/// keys are heading for its chord.
#[derive(Component, Debug)]
pub struct ChordBadge(ChordKey);

/// Badges go on as soon as a button exists, so no frame shows it bare.
fn add_badge(added: On<Add<ChordBadges>>, badges: Query<&ChordBadges>, mut commands: Commands) {
    let button = added.entity;
    if let Ok(ChordBadges(Some(chord))) = badges.get(button) {
        commands.entity(button).with_child((
            ChordBadge(*chord),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(-7.0),
                right: Val::Px(-7.0),
                padding: UiRect::axes(Val::Px(4.0), Val::Px(0.0)),
                border_radius: BorderRadius::all(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(palette::CHORD_BADGE),
            children![(
                Text::new(chord.label()),
                fonts::bold(11.0),
                TextColor(palette::DARK_INK),
            )],
        ));
    }
}

pub fn label_text(value: impl Into<String>, size: f32) -> impl Bundle {
    (
        Text::new(value),
        fonts::regular(size),
        TextColor(palette::HUD_TEXT),
    )
}

/// "both hands" -> "Both hands".
pub fn capitalise(label: &str) -> String {
    let mut chars = label.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Whether a button's setting is the one currently in effect.
#[derive(Debug, Clone, Copy)]
struct Settings {
    wait: crate::performance::Wait,
    hands: crate::performance::Hands,
    song: usize,
    sight_reading: bool,
    metronome: bool,
    midi_muted: bool,
    fingering: bool,
    note_names: bool,
    looping: bool,
    results_settings: bool,
}

impl Settings {
    fn selects(self, control: Control) -> bool {
        match control {
            Control::ToggleWait => self.wait == crate::performance::Wait::On,
            Control::SetHands(hands) => hands == self.hands,
            Control::SelectSong(i) => i == self.song,
            Control::ToggleSightReading => self.sight_reading,
            Control::ToggleMetronome => self.metronome,
            Control::ToggleMidiEcho => self.midi_muted,
            Control::ToggleFingering => self.fingering,
            Control::ToggleNoteNames => self.note_names,
            Control::ToggleLoop => self.looping,
            Control::ToggleSettings => self.results_settings,
            // The main action always stands out.
            Control::Play | Control::TogglePlay => true,
            _ => false,
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_observer(add_badge)
        .add_systems(Update, (style_buttons, hint_badges).in_set(Phase::Present));
}

/// Light the badges of the chords the held keys are heading for: hold a
/// root and every chord on it lights; add a note and only those with it
/// stay lit.
fn hint_badges(held: Res<HeldKeys>, mut badges: Query<(&ChordBadge, &mut BackgroundColor)>) {
    let held: Vec<MidiNote> = held.0.iter().copied().collect();
    badges.iter_mut().for_each(|(badge, mut fill)| {
        let wanted = if badge.0.is_hinted_by(&held) {
            palette::CHORD_HINT
        } else {
            palette::CHORD_BADGE
        };
        fill.set_if_neq(BackgroundColor(wanted));
    });
}

#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
fn style_buttons(
    mut buttons: Query<(
        &ControlButton,
        &PickingInteraction,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    transport: Res<Transport>,
    judge: Res<Judge>,
    playlist: Res<Playlist>,
    view: Res<View>,
    metronome: Res<Metronome>,
    echo: Res<MidiEcho>,
    section: Res<SectionLoop>,
    results_settings: Res<ResultsSettings>,
    labels: (Res<Fingering>, Res<NoteNames>),
) {
    let settings = Settings {
        wait: transport.wait,
        hands: judge.0.hands(),
        song: playlist.current(),
        sight_reading: *view == View::SightReading,
        metronome: *metronome == Metronome::On,
        midi_muted: *echo == MidiEcho::Mute,
        fingering: labels.0.is_shown(),
        note_names: labels.1.is_shown(),
        looping: section.is_drilling(),
        results_settings: results_settings.is_shown(),
    };
    buttons
        .iter_mut()
        .for_each(|(button, interaction, mut background, mut border)| {
            let selected = settings.selects(button.0);
            let fill = match (interaction, selected) {
                (PickingInteraction::Pressed, _) => palette::BUTTON_PRESSED,
                (PickingInteraction::Hovered, true) => palette::BUTTON_SELECTED.lighter(0.06),
                (PickingInteraction::Hovered, false) => palette::BUTTON_HOVER,
                (PickingInteraction::None, true) => palette::BUTTON_SELECTED,
                (PickingInteraction::None, false) => palette::BUTTON,
            };
            background.set_if_neq(BackgroundColor(fill));
            let edge = if selected {
                palette::ACCENT
            } else {
                palette::BUTTON_BORDER
            };
            border.set_if_neq(BorderColor::all(edge));
        });
}
