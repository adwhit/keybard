//! The rows of settings buttons (speed, mode, hands, options) shared by the
//! pause panel and the results card, each button pressable by its chord.

use bevy::prelude::*;

use super::controls::Control;
use super::transport::Transport;
use super::widgets::{button, capitalise, section_label};
use super::{Phase, fonts, palette};
use crate::performance::{Hands, PlayMode};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, show_speed.in_set(Phase::Present));
}

/// Whether the options row offers "Loop 4 bars". The results card has its
/// own "Drill weakest bars" for that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopButton {
    Shown,
    Omitted,
}

/// The speed, between the Slower and Faster buttons.
#[derive(Component, Debug)]
struct SpeedReadout;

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
                column_gap: Val::Px(8.0),
                ..default()
            },
            buttons,
        )),
    )),))
}

/// Spawn the speed, mode, hands and options rows into `card`.
pub fn spawn_settings(card: &mut ChildSpawnerCommands, loop_button: LoopButton) {
    let modes = PlayMode::ALL.map(|m| button(Control::SetMode(m), capitalise(m.label()), 15.0));
    let hands = Hands::ALL.map(|h| button(Control::SetHands(h), capitalise(h.label()), 15.0));
    card.spawn(section(
        "SPEED",
        Children::spawn((
            Spawn(button(Control::Slower, "Slower", 15.0)),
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
            Spawn(button(Control::Faster, "Faster", 15.0)),
        )),
    ));
    card.spawn(section(
        "MODE",
        Children::spawn(SpawnIter(modes.into_iter())),
    ));
    card.spawn(section(
        "HANDS",
        Children::spawn(SpawnIter(hands.into_iter())),
    ));
    let options = [
        (loop_button == LoopButton::Shown).then_some((Control::ToggleLoop, "Loop 4 bars")),
        Some((Control::ToggleMetronome, "Metronome")),
        Some((Control::ToggleSightReading, "Sight-reading")),
        Some((Control::CycleLabels, "Bar labels")),
        Some((Control::ToggleMidiEcho, "Mute MIDI")),
    ]
    .into_iter()
    .flatten()
    .map(|(control, label)| button(control, label, 15.0));
    card.spawn(section("OPTIONS", Children::spawn(SpawnIter(options))));
}

fn show_speed(transport: Res<Transport>, mut readouts: Query<&mut Text, With<SpeedReadout>>) {
    let wanted = transport.speed.label();
    readouts.iter_mut().for_each(|mut readout| {
        if readout.0 != wanted {
            readout.0 = wanted.clone();
        }
    });
}
