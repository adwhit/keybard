//! Compact time ruler beside the existing Inspect controls.
use super::{Action, ActiveSong, Inspect, Judge, Phase, Profile, Timeline, Transport, Typing};
use crate::app::{fonts, palette};
use crate::history::{History, HistoryError, Passage};
use crate::lesson::{self, Lesson, Review};
use crate::performance::{Hands, PlayMode, Speed};
use crate::saves::SaveFile;
use crate::streak::Day;
use bevy::picking::{events::PointerClick, hover::PickingInteraction};
use bevy::prelude::*;
use bevy::tasks::{IoTaskPool, Task, block_on, poll_once};
use bevy::ui::RelativeCursorPosition;

#[derive(Component)]
struct Panel;
#[derive(Component)]
struct Caption;
#[derive(Component)]
struct Ruler;
#[derive(Component)]
struct Playhead;
#[derive(Component)]
struct Selection;
#[derive(Component)]
struct Cell(usize);

const CELLS: usize = 96;

type HistoryRows = Result<(Vec<Passage>, Vec<Review>), HistoryError>;

#[derive(Default, Resource)]
pub(super) struct Past {
    task: Option<Task<HistoryRows>>,
    bars: Vec<Option<f32>>,
    filter: Option<(PlayMode, Hands, Speed, Day)>,
    pub(super) lesson: Option<Lesson>,
}

impl Past {
    pub(super) fn label(&self) -> String {
        if self.task.is_some() || self.filter.is_none() {
            "Loading lesson…".into()
        } else {
            self.lesson
                .map_or_else(|| "History unavailable".into(), Lesson::label)
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Past>()
        .add_systems(Startup, spawn)
        .add_observer(click)
        .add_systems(Update, scrub.in_set(Phase::Input))
        .add_systems(
            Update,
            load.in_set(Phase::Simulate)
                .after(super::inspect::steer)
                .before(super::apply),
        )
        .add_systems(Update, (show, paint).chain().in_set(Phase::Present));
}

fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Panel,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.),
                right: Val::Px(292.),
                bottom: Val::Percent(21.),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.),
                padding: UiRect::all(Val::Px(8.)),
                ..default()
            },
            GlobalZIndex(20),
            BackgroundColor(palette::PANEL),
            Visibility::Hidden,
        ))
        .with_children(|panel| {
            panel.spawn((
                Caption,
                Text::new(""),
                fonts::bold(13.),
                TextColor(palette::HUD_TEXT),
            ));
            panel
                .spawn((
                    Ruler,
                    RelativeCursorPosition::default(),
                    PickingInteraction::default(),
                    Node {
                        width: Val::Percent(100.),
                        height: Val::Px(22.),
                        ..default()
                    },
                    BackgroundColor(palette::BUTTON),
                ))
                .with_children(|track| {
                    for i in 0..CELLS {
                        track.spawn((
                            Cell(i),
                            Node {
                                flex_grow: 1.,
                                flex_basis: Val::Px(0.),
                                height: Val::Px(16.),
                                ..default()
                            },
                            BackgroundColor(palette::BUTTON),
                            Pickable::IGNORE,
                            bevy::ui::FocusPolicy::Pass,
                        ));
                    }
                    track.spawn((
                        Selection,
                        Node {
                            position_type: PositionType::Absolute,
                            bottom: Val::Px(0.),
                            height: Val::Px(4.),
                            ..default()
                        },
                        BackgroundColor(palette::ACCENT),
                        Pickable::IGNORE,
                        bevy::ui::FocusPolicy::Pass,
                    ));
                    track.spawn((
                        Playhead,
                        Node {
                            position_type: PositionType::Absolute,
                            width: Val::Px(2.),
                            height: Val::Percent(100.),
                            ..default()
                        },
                        BackgroundColor(Color::WHITE),
                        Pickable::IGNORE,
                        bevy::ui::FocusPolicy::Pass,
                    ));
                });
            panel
                .spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: Val::Px(4.),
                    row_gap: Val::Px(3.),
                    ..default()
                })
                .with_children(|row| {
                    for (label, action) in [
                        ("−", Action::ZoomOut),
                        ("+", Action::ZoomIn),
                        ("Snap", Action::Snap),
                        ("Set start", Action::Start),
                        ("Set end", Action::End),
                        ("Save as", Action::Save),
                        ("Recall", Action::Recall),
                        ("Drill", Action::Drill),
                        ("Transition", Action::Transition),
                        ("Build up", Action::BuildUp),
                        ("Hands", Action::Hands),
                        ("Daily lesson", Action::Lesson),
                    ] {
                        row.spawn((
                            action,
                            PickingInteraction::default(),
                            Node {
                                padding: UiRect::axes(Val::Px(9.), Val::Px(4.)),
                                ..default()
                            },
                            BackgroundColor(palette::BUTTON),
                            children![(
                                Text::new(label),
                                fonts::bold(13.),
                                TextColor(palette::HUD_TEXT)
                            )],
                        ));
                    }
                });
        });
}

fn click(mut event: On<PointerClick>, buttons: Query<&Action>, mut out: MessageWriter<Action>) {
    if event.button == PointerButton::Primary
        && let Ok(action) = buttons.get(event.entity)
    {
        event.propagate(false);
        out.write(*action);
    }
}

fn scrub(
    inspect: Res<Inspect>,
    track: Single<(&RelativeCursorPosition, &PickingInteraction), With<Ruler>>,
    mut out: MessageWriter<Action>,
) {
    let (cursor, interaction) = *track;
    if inspect.is_on()
        && *interaction == PickingInteraction::Pressed
        && let Some(pos) = cursor.normalized
    {
        out.write(Action::Seek(pos.x + 0.5));
    }
}

#[expect(clippy::too_many_arguments, reason = "Bevy history resources")]
fn load(
    writer: Res<crate::app::history::Writer>,
    inspect: Res<Inspect>,
    song: Res<ActiveSong>,
    profile: Res<Profile>,
    transport: Res<Transport>,
    judge: Res<Judge>,
    practice: Res<crate::app::practice::Practice>,
    mut past: ResMut<Past>,
) {
    if !inspect.is_on() {
        return;
    }
    if writer.is_pending() {
        *past = Past::default();
        return;
    }
    let mode = transport.play_mode();
    let hands = judge.0.preferred_hands();
    let speed = transport.speed;
    let filter = (mode, hands, speed, practice.today);
    if inspect.is_changed()
        || song.is_changed()
        || profile.is_changed()
        || past.filter != Some(filter)
    {
        *past = Past {
            filter: Some(filter),
            ..default()
        };
        if let Some(path) = profile.saves.file(&profile.player, SaveFile::History) {
            let id = song.0.id();
            past.task = Some(IoTaskPool::get().spawn(async move {
                if !path.is_file() {
                    return Ok((vec![], vec![]));
                }
                let mut db = History::open(&path)?;
                Ok((db.mastery(id)?, db.reviews(id, mode, hands, speed)?))
            }));
        } else {
            past.lesson = Some(lesson::plan(&song.0, hands, practice.today, &[]));
        }
    }
    if let Some(result) = past.task.as_mut().and_then(|job| block_on(poll_once(job))) {
        past.task = None;
        let (rows, reviews) = match result {
            Ok(rows) => rows,
            Err(error) => {
                tracing::warn!(%error,"could not load bar history");
                return;
            }
        };
        past.lesson = Some(lesson::plan(&song.0, hands, practice.today, &reviews));
        let mut bars = vec![None; song.0.bar_count()];
        for row in rows {
            if row.mode == mode.label()
                && row.hands == hands.label()
                && (row.speed - speed.get() as f64).abs() < 0.0001
                && let Some(bar) = bars.get_mut(row.bar.saturating_sub(1) as usize)
            {
                *bar = Some(row.accuracy as f32);
            }
        }
        past.bars = bars;
    }
}

#[expect(clippy::too_many_arguments, reason = "Bevy UI resources")]
fn show(
    inspect: Res<Inspect>,
    timeline: Res<Timeline>,
    typing: Res<Typing>,
    past: Res<Past>,
    song: Res<ActiveSong>,
    transport: Res<Transport>,
    mut panel: Single<&mut Visibility, With<Panel>>,
    mut text: Single<&mut Text, With<Caption>>,
    mut head: Single<&mut Node, With<Playhead>>,
    mut selection: Single<&mut Node, (With<Selection>, Without<Playhead>)>,
) {
    panel.set_if_neq(if inspect.is_on() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if !inspect.is_on() {
        return;
    }
    let t = &*timeline;
    let song = &song.0;
    let fraction =
        |time: f32| ((time - t.left) / t.width(song).max(f32::EPSILON)).clamp(0., 1.) * 100.;
    head.left = Val::Percent(fraction(transport.time.0));
    let region = t.region(song);
    let start = fraction(region.start.0);
    selection.left = Val::Percent(start);
    selection.width = Val::Percent(fraction(region.end.0) - start);
    let current = Timeline::bar(song, transport.time);
    let history = past.bars.get(current).copied().flatten().map_or_else(
        || "No history".into(),
        |a| format!("History {:.0}%", a * 100.),
    );
    let label = t.sections.label(t.first, t.last).unwrap_or("Selection");
    let wanted = if t.editing {
        format!(
            "Name  {}_   ·   Enter to save   ·   Esc to cancel",
            typing.0.as_deref().unwrap_or_default()
        )
    } else {
        format!(
            "{}×  ·  {:?} snap  ·  {}  {}–{}  ·  {}  ·  {}",
            1 << t.zoom,
            t.snap,
            label,
            t.first + 1,
            t.last + 1,
            t.notice.as_deref().unwrap_or(&history),
            past.label()
        )
    };
    if text.0 != wanted {
        text.0 = wanted;
    }
}

type TimelineButton = (With<Action>, Without<Cell>);
fn paint(
    inspect: Res<Inspect>,
    timeline: Res<Timeline>,
    past: Res<Past>,
    song: Res<ActiveSong>,
    mut cells: Query<(&Cell, &mut BackgroundColor)>,
    mut buttons: Query<(&PickingInteraction, &mut BackgroundColor), TimelineButton>,
) {
    if !inspect.is_on() {
        return;
    }
    for (interaction, mut bg) in &mut buttons {
        bg.set_if_neq(BackgroundColor(match interaction {
            PickingInteraction::Pressed => palette::BUTTON_PRESSED,
            PickingInteraction::Hovered => palette::BUTTON_HOVER,
            PickingInteraction::None => palette::BUTTON,
        }));
    }
    let song = &song.0;
    let step = timeline.width(song) / CELLS as f32;
    let count = song.bar_count();
    for (cell, mut bg) in &mut cells {
        let at = crate::song::Seconds(timeline.left + (cell.0 as f32 + 0.5) * step);
        let bar = song.bar_index(at).min(count - 1);
        let color = past.bars.get(bar).copied().flatten().map_or_else(
            || {
                if bar.is_multiple_of(2) {
                    palette::BUTTON_HOVER
                } else {
                    palette::BUTTON_BORDER
                }
            },
            |a| palette::bar_accuracy(Some(a)),
        );
        bg.set_if_neq(BackgroundColor(color));
    }
}
