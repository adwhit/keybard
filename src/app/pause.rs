//! Pausing without leaving the piano. Three neighbouring keys held together
//! (C, C#, D, say) pause the song, and do it again to carry on. While
//! paused, a panel appears over the song with Resume, Restart, Inspect
//! (see [`super::inspect`]; and, in a drill, Exit drill) and the settings panel, each button with the chord that presses it, so speed,
//! mode, hands and the rest can all be changed from the keys.
//!
//! The cluster's own notes would otherwise count as wrong notes. Before
//! each key goes down the judge is copied, and pausing puts back the copy
//! from just before the cluster's first key.

use std::collections::HashMap;

use bevy::prelude::*;
use tracing::info;

use super::controls::Control;
use super::input::{HeldKeys, KeyEdge, NoteInput};
use super::inspect::Inspect;
use super::menu::Screen;
use super::section::SectionLoop;
use super::settings_panel::{row, spawn_settings_panel};
use super::transport::{PlayState, Transport};
use super::widgets::{button, panel_title};
use super::{Judge, Phase, fonts, palette};
use crate::chord_keys::pause_cluster;
use crate::music::MidiNote;
use crate::performance::Performance;

pub fn plugin(app: &mut App) {
    app.init_resource::<PauseHand>()
        .add_systems(
            Update,
            pause_by_cluster
                .in_set(Phase::Simulate)
                .before(super::transport::controls),
        )
        .add_systems(Startup, spawn_panel)
        .add_systems(Update, show.in_set(Phase::Present));
}

/// Keys held for the pause cluster, with the judge as it stood before each
/// went down.
#[derive(Resource, Debug, Default)]
struct PauseHand {
    held: HeldKeys,
    /// Per held key: when it went down (in key presses) and the judge just
    /// before it was judged.
    before: HashMap<MidiNote, (u64, Performance)>,
    presses: u64,
    /// The current cluster has already paused or resumed: let go first.
    fired: bool,
}

/// Runs before the press is judged, so the copy is taken in time and the
/// last key of the cluster, arriving once the song is paused, isn't judged
/// at all.
fn pause_by_cluster(
    mut inputs: MessageReader<NoteInput>,
    mut hand: ResMut<PauseHand>,
    mut judge: ResMut<Judge>,
    transport: Res<Transport>,
    screen: Res<Screen>,
    mut out: MessageWriter<Control>,
) {
    let playing = transport.state == PlayState::Playing;
    let mut struck = false;
    inputs.read().for_each(|input| match input.edge {
        KeyEdge::Down => {
            struck = true;
            hand.held.update(input);
            hand.presses += 1;
            if playing {
                let entry = (hand.presses, judge.0.clone());
                hand.before.entry(input.note).or_insert(entry);
            }
        }
        KeyEdge::Up => {
            hand.held.update(input);
            if !hand.held.0.contains(&input.note) {
                hand.before.remove(&input.note);
            }
        }
    });
    let held: Vec<MidiNote> = hand.held.0.iter().copied().collect();
    let Some(cluster) = pause_cluster(&held) else {
        hand.fired = false;
        return;
    };
    let in_song = *screen == Screen::Song && transport.state != PlayState::Finished;
    if !struck || hand.fired || !in_song {
        return;
    }
    hand.fired = true;
    if playing
        && let Some((_, before)) = cluster
            .iter()
            .filter_map(|key| hand.before.get(key))
            .min_by_key(|(at, _)| *at)
    {
        judge.0 = before.clone();
    }
    info!(?cluster, "pause cluster");
    out.write(Control::TogglePlay);
}

/// The panel over the song while it's paused.
#[derive(Component, Debug)]
pub struct PausePanel;

/// A button only there during a drill.
#[derive(Component, Debug)]
struct DrillOnly;

/// How to get going again.
const HINT: &str =
    "Hold three neighbouring keys (C C# D) again to carry on, or play a button's chord";

fn spawn_panel(mut commands: Commands) {
    commands
        .spawn((
            PausePanel,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::BLACK.with_alpha(0.55)),
            GlobalZIndex(20),
            Visibility::Hidden,
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Start,
                        row_gap: Val::Px(14.0),
                        padding: UiRect::axes(Val::Px(28.0), Val::Px(22.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(palette::PANEL.with_alpha(1.0)),
                    BorderColor::all(palette::ACCENT.with_alpha(0.7)),
                ))
                .with_children(|card| {
                    card.spawn(panel_title("PAUSED"));
                    card.spawn((
                        Text::new(HINT),
                        fonts::regular(13.0),
                        TextColor(palette::HUD_DIM),
                    ));
                    card.spawn(row(())).with_children(|actions| {
                        actions.spawn(button(Control::TogglePlay, "Resume", 20.0));
                        actions.spawn(button(Control::Restart, "Restart", 16.0));
                        actions.spawn(button(Control::Inspect, "Inspect", 16.0));
                        actions.spawn((DrillOnly, button(Control::ExitDrill, "Exit drill", 16.0)));
                        // No "Next song": too easy to hit by mistake. PgDn
                        // and the Song menu still switch songs.
                        actions.spawn(button(Control::OpenMenu, "Start screen", 16.0));
                    });
                    spawn_settings_panel(card, Display::Flex);
                });
        });
}

type DrillButtons<'w, 's> = Query<
    'w,
    's,
    (&'static mut Visibility, &'static mut Node),
    (With<DrillOnly>, Without<PausePanel>),
>;

fn show(
    screen: Res<Screen>,
    transport: Res<Transport>,
    section: Res<SectionLoop>,
    inspect: Res<Inspect>,
    mut panel: Single<&mut Visibility, With<PausePanel>>,
    mut drill_only: DrillButtons,
) {
    // Inspecting puts the panel aside.
    let paused =
        *screen == Screen::Song && transport.state == PlayState::Paused && !inspect.is_on();
    panel.set_if_neq(if paused {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    // Hidden so its chord can't press it, and out of the row.
    let (visibility, display) = if section.is_drilling() {
        (Visibility::Inherited, Display::Flex)
    } else {
        (Visibility::Hidden, Display::None)
    };
    drill_only.iter_mut().for_each(|(mut v, mut node)| {
        v.set_if_neq(visibility);
        if node.display != display {
            node.display = display;
        }
    });
}
