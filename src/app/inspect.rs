//! Inspecting: from the pause panel, put it aside and step through the
//! song a beat at a time to look closely at a passage. The music stays
//! paused, and the piano can be played freely meanwhile: it sounds but is
//! never scored, as whenever the song is paused. Its buttons take sus4
//! chords, which the tunes hardly ever play, so trying out the passage
//! doesn't press them by accident.
//!
//! Done brings back the pause panel; Resume then carries on from the
//! place you were looking at.

use bevy::prelude::*;
use tracing::info;

use super::controls::Control;
use super::menu::Screen;
use super::transport::{PlayState, Transport};
use super::widgets::button;
use super::{ActiveSong, Judge, Phase, fonts, palette};
use crate::song::{Seconds, Song};

/// Whether the paused song is being inspected.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Inspect {
    #[default]
    Off,
    On,
}

impl Inspect {
    pub fn is_on(self) -> bool {
        self == Self::On
    }
}

/// The bar of buttons while inspecting.
#[derive(Component, Debug)]
pub struct InspectBar;

/// Where you're looking: "bar 3, beat 2".
#[derive(Component, Debug)]
struct Whereabouts;

pub fn plugin(app: &mut App) {
    app.add_plugins(super::timeline::plugin)
        .init_resource::<Inspect>()
        .add_systems(Startup, spawn_bar)
        .add_systems(
            Update,
            steer
                .in_set(Phase::Simulate)
                .after(super::transport::controls),
        )
        .add_systems(Update, show.in_set(Phase::Present));
}

/// Nudge `beats` so a time a hair off a beat counts as on it.
const ON_BEAT: f32 = 1e-3;

/// The beat after `time` (`later`) or before it, within `start..=end`.
pub fn step(time: Seconds, song: &Song, later: bool, (start, end): (Seconds, Seconds)) -> Seconds {
    let beats = song.pulse_position(time);
    let target = if later {
        (beats + ON_BEAT).floor() + 1.0
    } else {
        (beats - ON_BEAT).ceil() - 1.0
    };
    Seconds(song.pulse_at(target as i32).0.clamp(start.0, end.0))
}

pub(super) fn steer(
    mut controls: MessageReader<Control>,
    mut inspect: ResMut<Inspect>,
    mut transport: ResMut<Transport>,
    mut judge: ResMut<Judge>,
    song: Res<ActiveSong>,
    screen: Res<Screen>,
) {
    let paused = *screen == Screen::Song && transport.state == PlayState::Paused;
    controls
        .read()
        .for_each(|control| match (*control, *inspect) {
            (Control::Inspect, Inspect::Off) if paused => {
                *inspect = Inspect::On;
                info!(time = transport.time.0, "inspecting");
            }
            (Control::EndInspect, Inspect::On) => {
                *inspect = Inspect::Off;
                info!(time = transport.time.0, "done inspecting");
            }
            (Control::InspectEarlier | Control::InspectLater, Inspect::On) if paused => {
                let later = *control == Control::InspectLater;
                let song = &song.0;
                transport.time = step(
                    transport.time,
                    song,
                    later,
                    (transport.start, song.duration()),
                );
                judge.0.seek(song, transport.time);
            }
            _ => {}
        });
    // Carrying on, finishing or leaving the song ends it.
    if !paused && inspect.is_on() {
        *inspect = Inspect::Off;
    }
}

fn spawn_bar(mut commands: Commands) {
    commands
        .spawn((
            InspectBar,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(10.0),
                // Just above the keyboard, over the high keys tunes rarely
                // reach.
                bottom: Val::Percent(21.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::End,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(palette::PANEL.with_alpha(0.9)),
            BorderColor::all(palette::ACCENT.with_alpha(0.7)),
            GlobalZIndex(20),
            Visibility::Hidden,
        ))
        .with_children(|bar| {
            bar.spawn((
                Whereabouts,
                Text::new("INSPECTING"),
                fonts::bold(14.0),
                TextColor(palette::ACCENT),
            ));
            bar.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn(button(Control::InspectEarlier, "< Beat", 14.0));
                row.spawn(button(Control::InspectLater, "Beat >", 14.0));
                row.spawn(button(Control::EndInspect, "Done", 14.0));
            });
        });
}

/// "INSPECTING  ·  bar 3, beat 2", or the count-in before the music.
fn whereabouts(time: Seconds, song: &Song) -> String {
    let beat = (song.pulse_position(time) + ON_BEAT).floor();
    if beat < 0.0 {
        return "INSPECTING  ·  count-in".to_owned();
    }
    let bar = song.bar_index(song.pulse_at(beat as i32)) + 1;
    let in_bar = beat as u32 - song.pulse_position(song.bar_start(bar - 1)).round() as u32 + 1;
    format!("INSPECTING  ·  bar {bar}, beat {in_bar}")
}

fn show(
    inspect: Res<Inspect>,
    transport: Res<Transport>,
    song: Res<ActiveSong>,
    mut bar: Single<&mut Visibility, With<InspectBar>>,
    mut text: Single<&mut Text, With<Whereabouts>>,
) {
    bar.set_if_neq(if inspect.is_on() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if inspect.is_on() {
        let wanted = whereabouts(transport.time, &song.0);
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}
