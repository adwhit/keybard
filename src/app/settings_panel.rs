//! The settings panel: speed, mode, hands, view and sound, each button
//! pressable by its chord. The same panel appears on the start screen, on
//! the pause panel and, behind its Settings button, on the results card.

use bevy::ecs::system::EntityCommands;
use bevy::prelude::*;

use super::controls::Control;
use super::transport::Transport;
use super::widgets::{button, capitalise, section_label};
use super::{Phase, fonts, palette};
use crate::performance::{Hands, PlayMode, Timing};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (show_speed, show_mode_hint).in_set(Phase::Present));
}

/// The settings panel's root.
#[derive(Component, Debug)]
pub struct SettingsPanel;

/// The speed, between the Slower and Faster buttons.
#[derive(Component, Debug)]
struct SpeedReadout;

/// What the chosen mode does, under the mode buttons.
#[derive(Component, Debug)]
struct ModeHint;

const BUTTON_SIZE: f32 = 15.0;
/// The section labels' width plus the gap after them: where buttons start.
const BUTTONS_INDENT: f32 = 84.0;

pub fn row(children: impl Bundle) -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        },
        children,
    )
}

/// A labelled row of buttons: "MODE  [Play] [Listen] [Wait]".
fn section(label: &str, buttons: impl Bundle) -> impl Bundle {
    row((Children::spawn((
        Spawn(section_label(label)),
        Spawn((
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                ..default()
            },
            buttons,
        )),
    )),))
}

fn toggles(controls: [(Control, &'static str); 2]) -> impl Bundle {
    Children::spawn(SpawnIter(
        controls
            .into_iter()
            .map(|(control, label)| button(control, label, BUTTON_SIZE)),
    ))
}

/// Spawn the settings panel into `parent`, laid out with `display`. The
/// caller can add its own markers (or a starting visibility) to the result.
pub fn spawn_settings_panel<'a>(
    parent: &'a mut ChildSpawnerCommands,
    display: Display,
) -> EntityCommands<'a> {
    let modes =
        PlayMode::ALL.map(|m| button(Control::SetMode(m), capitalise(m.label()), BUTTON_SIZE));
    let hands =
        Hands::ALL.map(|h| button(Control::SetHands(h), capitalise(h.label()), BUTTON_SIZE));
    let mut panel = parent.spawn((
        SettingsPanel,
        Node {
            display,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Start,
            row_gap: Val::Px(10.0),
            padding: UiRect::axes(Val::Px(14.0), Val::Px(12.0)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(palette::PANEL),
        BorderColor::all(palette::BUTTON_BORDER),
    ));
    panel.with_children(|panel| {
        panel.spawn((
            Text::new("SETTINGS"),
            fonts::bold(16.0),
            TextColor(palette::timing(Timing::Perfect)),
        ));
        panel.spawn(section(
            "SPEED",
            Children::spawn((
                Spawn(button(Control::Slower, "Slower", BUTTON_SIZE)),
                Spawn((
                    SpeedReadout,
                    Text::new("100%"),
                    fonts::numbers(22.0),
                    TextColor(palette::HUD_TEXT),
                    Node {
                        min_width: Val::Px(170.0),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    TextLayout::justify(Justify::Center),
                )),
                Spawn(button(Control::Faster, "Faster", BUTTON_SIZE)),
            )),
        ));
        panel.spawn(section(
            "MODE",
            Children::spawn(SpawnIter(modes.into_iter())),
        ));
        panel.spawn((
            ModeHint,
            Text::new(mode_hint(PlayMode::Play)),
            fonts::regular(13.0),
            TextColor(palette::HUD_DIM),
            Node {
                margin: UiRect::left(Val::Px(BUTTONS_INDENT)),
                ..default()
            },
        ));
        panel.spawn(section(
            "HANDS",
            Children::spawn(SpawnIter(hands.into_iter())),
        ));
        panel.spawn(section(
            "VIEW",
            toggles([
                (Control::ToggleSightReading, "Sight-reading"),
                (Control::CycleLabels, "Bar labels"),
            ]),
        ));
        panel.spawn(section(
            "SOUND",
            toggles([
                (Control::ToggleMetronome, "Metronome"),
                (Control::ToggleMidiEcho, "Mute MIDI keyboard"),
            ]),
        ));
    });
    panel
}

fn mode_hint(mode: PlayMode) -> &'static str {
    match mode {
        PlayMode::Listen => "Listen: watch and hear the song; nothing is scored.",
        PlayMode::Wait => "Wait: the music waits until you play each right note.",
        PlayMode::Play => "Play: keep up in time; scored and graded.",
    }
}

fn show_speed(transport: Res<Transport>, mut readouts: Query<&mut Text, With<SpeedReadout>>) {
    let wanted = transport.speed.label();
    readouts.iter_mut().for_each(|mut readout| {
        if readout.0 != wanted {
            readout.0 = wanted.clone();
        }
    });
}

fn show_mode_hint(
    transport: Res<Transport>,
    mut hints: Query<&mut Text, (With<ModeHint>, Without<SpeedReadout>)>,
) {
    let wanted = mode_hint(transport.mode);
    hints.iter_mut().for_each(|mut hint| {
        if hint.0 != wanted {
            hint.0 = wanted.to_owned();
        }
    });
}
