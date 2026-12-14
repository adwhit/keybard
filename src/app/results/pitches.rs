//! Paginated pitch-by-bar miss rates. Each occupied cell starts a drill.
use super::{BarCell, Control, LastResult, ResultsSettings, palette, text};
use crate::music::MidiNote;
use bevy::picking::events::PointerClick;
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::*;

const ROWS: usize = 6;
const BARS: usize = 12;

#[derive(Component)]
pub struct PitchCell {
    pub pitch: MidiNote,
    pub bar: usize,
    pub missed: usize,
}
#[derive(Component)]
pub(super) struct Map;

#[derive(Component, Clone, Copy)]
enum Page {
    Earlier,
    Later,
    Higher,
    Lower,
}

#[derive(Resource, Default)]
pub(super) struct Position {
    pitch: usize,
    bar: usize,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Position>().add_observer(click);
}

pub(super) fn spawn(card: &mut ChildSpawnerCommands) {
    card.spawn((
        Map,
        Visibility::Hidden,
        Node {
            display: Display::None,
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(3.),
            align_items: AlignItems::Center,
            ..default()
        },
    ));
}

#[expect(clippy::too_many_arguments, reason = "Bevy pointer dispatch")]
fn click(
    mut event: On<PointerClick>,
    pages: Query<&Page>,
    cells: Query<&PitchCell>,
    overview: Query<&BarCell>,
    result: Option<Res<LastResult>>,
    settings: Res<ResultsSettings>,
    mut position: ResMut<Position>,
    mut out: MessageWriter<Control>,
) {
    let Some(result) = result else { return };
    if event.button != PointerButton::Primary {
        return;
    }
    let target = event.entity;
    if *settings == ResultsSettings::Hidden
        && let Ok(bar) = overview.get(target)
    {
        event.propagate(false);
        out.write(Control::DrillBar(bar.0));
    } else if *settings == ResultsSettings::Pitches {
        if let Ok(cell) = cells.get(target) {
            event.propagate(false);
            out.write(Control::DrillBar(cell.bar));
        } else if let Ok(page) = pages.get(target) {
            event.propagate(false);
            match page {
                Page::Earlier => position.bar = position.bar.saturating_sub(BARS),
                Page::Later if position.bar + BARS < result.bars.len() => position.bar += BARS,
                Page::Higher => position.pitch = position.pitch.saturating_sub(ROWS),
                Page::Lower if position.pitch + ROWS < result.pitches.len() => {
                    position.pitch += ROWS
                }
                _ => {}
            }
        }
    }
}

pub(super) fn layout(
    mut commands: Commands,
    result: Option<Res<LastResult>>,
    settings: Res<ResultsSettings>,
    mut position: ResMut<Position>,
    mut map: Query<(Entity, &mut Node, &mut Visibility), With<Map>>,
) {
    let Some(result) = result else { return };
    let Ok((entity, mut node, mut visibility)) = map.single_mut() else {
        return;
    };
    if result.is_added() {
        let bar = result
            .pitches
            .first()
            .and_then(|row| row.bars.iter().find(|(_, count)| count.missed > 0))
            .map_or(0, |(i, _)| *i);
        *position = Position {
            pitch: 0,
            bar: bar / BARS * BARS,
        };
    }
    if !settings.is_changed() && !position.is_changed() && !result.is_added() {
        return;
    }
    if *settings != ResultsSettings::Pitches {
        node.display = Display::None;
        *visibility = Visibility::Hidden;
        return;
    }
    node.display = Display::Flex;
    *visibility = Visibility::Inherited;
    commands
        .entity(entity)
        .despawn_children()
        .with_children(|root| draw(root, &result, &position));
}

fn row() -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: Val::Px(3.),
        ..default()
    }
}

fn label(parent: &mut ChildSpawnerCommands, value: String, width: f32) {
    parent.spawn((
        text(value, 12., palette::HUD_TEXT),
        Node {
            width: Val::Px(width),
            ..default()
        },
    ));
}

fn draw(root: &mut ChildSpawnerCommands, result: &LastResult, pos: &Position) {
    if result.pitches.is_empty() {
        root.spawn(text("No pitches judged", 14., palette::HUD_DIM));
        return;
    }
    let end = (pos.bar + BARS).min(result.bars.len());
    let last = (pos.pitch + ROWS).min(result.pitches.len());
    root.spawn(text(
        "Red shows misses · Select a coloured bar to drill from there",
        13.,
        palette::ACCENT,
    ));
    root.spawn(row()).with_children(|header| {
        label(header, "Note".into(), 38.);
        label(header, "Miss/All".into(), 64.);
        label(header, "Bias".into(), 64.);
        for i in pos.bar..end {
            label(header, format!("{}", i + 1), 26.);
        }
    });
    for pitch in &result.pitches[pos.pitch..last] {
        root.spawn(row()).with_children(|line| {
            label(line, pitch.pitch.to_string(), 38.);
            label(
                line,
                format!("{}/{}", pitch.total.missed, pitch.total.judged()),
                64.,
            );
            label(
                line,
                pitch
                    .bias()
                    .map_or_else(|| "—".into(), |x| format!("{:+.0} ms", x.0 * 1000.)),
                64.,
            );
            for bar in pos.bar..end {
                let count = pitch.bars.get(&bar);
                let rate = count.map(|c| c.hits as f32 / c.judged() as f32);
                let mut cell = line.spawn((
                    Node {
                        width: Val::Px(26.),
                        height: Val::Px(19.),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(palette::bar_accuracy(rate)),
                ));
                if let Some(c) = count {
                    cell.insert(PitchCell {
                        pitch: pitch.pitch,
                        bar,
                        missed: c.missed,
                    });
                    if c.missed > 0 {
                        cell.with_child(text(c.missed.to_string(), 12., palette::BACKGROUND));
                    }
                }
            }
        });
    }
    root.spawn(row()).with_children(|controls| {
        for (action, label, enabled) in [
            (Page::Higher, "Prev notes", pos.pitch > 0),
            (Page::Lower, "Next notes", last < result.pitches.len()),
            (Page::Earlier, "Prev bars", pos.bar > 0),
            (Page::Later, "Next bars", end < result.bars.len()),
        ] {
            if enabled {
                controls
                    .spawn((
                        action,
                        PickingInteraction::default(),
                        Node {
                            padding: UiRect::axes(Val::Px(8.), Val::Px(4.)),
                            ..default()
                        },
                        BackgroundColor(palette::BUTTON),
                    ))
                    .with_child(text(label, 13., palette::HUD_TEXT));
            }
        }
    });
}
