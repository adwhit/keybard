//! Scrolling grand-staff notation at the top of the screen (the middle when
//! sight-reading). Notes scroll from right to left and are "played" as they
//! cross the playhead.
//!
//! Everything on the notation panel is laid out for the top
//! ([`staff`]'s coordinates): its entities hang off a [`PanelRoot`] that
//! moves to wherever the panel is placed, and the lines drawn each frame are
//! moved by the same amount.

mod glyphs;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

use super::falling::View;
use super::frame_pacing::VisualClock;
use super::section::SectionLoop;
use super::songs::{SongLoad, SongScoped};
use super::{ActiveSong, Judge, Phase, palette};
use crate::chords::progression;
use crate::dynamics::markings;
use crate::glyph;
use crate::layout::{self, staff};
use crate::music::{Clef, StaffPosition, StemDirection};
use crate::notation::{Rest, RestShape, beams, rests};
use crate::performance::NoteStatus;
use crate::song::{Beats, Hand, Note, NoteId, Seconds, Song};

#[derive(Default, Reflect, GizmoConfigGroup)]
struct NotationGizmos;

#[derive(Default, Reflect, GizmoConfigGroup)]
struct ClefGizmos;

#[derive(Component, Debug, Clone, Copy)]
pub struct NoteHead(pub NoteId);

/// The entity the notation panel's sprites, meshes and text hang off: the
/// paper, clefs, notes, symbols and the progress strip. Moving it moves the
/// whole panel.
#[derive(Resource, Debug, Clone, Copy)]
pub struct PanelRoot(pub Entity);

impl PanelRoot {
    /// Put an entity on the panel (in [`staff`]'s top-of-screen coordinates).
    pub fn holds(self) -> ChildOf {
        ChildOf(self.0)
    }
}

/// A clef drawn at the start of its staff.
#[derive(Component, Debug, Clone, Copy)]
pub struct ClefGlyph(pub Clef);

/// A beamed group: its notes, staff and shared stem direction.
#[derive(Debug, Clone)]
pub struct BeamGroup {
    pub notes: Vec<NoteId>,
    pub clef: Clef,
    pub direction: StemDirection,
}

/// Beam groups for the current song.
#[derive(Resource, Debug, Default, Clone)]
pub struct SongBeams {
    pub groups: Vec<BeamGroup>,
    last: Vec<Seconds>,
    member: std::collections::HashMap<NoteId, usize>,
}

/// Shortest stem a beamed note may have.
const MIN_BEAMED_STEM: f32 = 24.0;
/// Most a beam may rise or fall end to end.
const MAX_BEAM_SLOPE: f32 = 10.0;
const BEAM_THICKNESS: f32 = 4.0;

/// A chord symbol above the treble staff, at the time its harmony starts.
#[derive(Component, Debug, Clone, Copy)]
pub struct ChordSymbol {
    pub at: Seconds,
}

/// A dynamic marking (p, mf, f...) between the staves.
#[derive(Component, Debug, Clone, Copy)]
pub struct DynamicMark {
    pub at: Seconds,
}

/// Height of dynamic markings, between the staves.
const DYNAMIC_Y: f32 = 262.0;

/// Height of chord symbols, above the treble staff.
const CHORD_Y: f32 = 358.0;

/// Rests for the current song, with the staff each belongs on.
#[derive(Resource, Debug, Default, Clone)]
pub struct SongRests(pub Vec<(Clef, Rest)>);

/// The recommended-finger digit beside a notehead.
#[derive(Component, Debug, Clone, Copy)]
pub struct HeadFinger;

/// The staff's finger digits follow the Fingering setting. Runs every
/// frame, so a new song's digits follow suit too.
fn show_head_fingers(
    fingering: Res<super::falling::Fingering>,
    mut digits: Query<&mut Visibility, With<HeadFinger>>,
) {
    let wanted = if fingering.is_shown() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    digits.iter_mut().for_each(|mut v| {
        v.set_if_neq(wanted);
    });
}

/// Gap between a notehead's centre and its finger digit.
const FINGER_OFFSET: f32 = 13.0;

#[derive(Resource)]
struct HeadMaterials {
    ink: Handle<ColorMaterial>,
    missed: Handle<ColorMaterial>,
    played: Handle<ColorMaterial>,
    right: Handle<ColorMaterial>,
    left: Handle<ColorMaterial>,
    context: Handle<ColorMaterial>,
}

impl HeadMaterials {
    fn for_hand(&self, hand: Hand) -> Handle<ColorMaterial> {
        match hand {
            Hand::Right => self.right.clone(),
            Hand::Left => self.left.clone(),
        }
    }
}

/// How a note's length is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoteShape {
    /// Hollow head, no stem.
    Whole,
    /// Hollow head with stem.
    Half,
    /// Filled head with stem.
    Quarter,
    /// Filled head, stem and flag.
    Eighth,
}

impl NoteShape {
    fn from_beats(beats: Beats) -> Self {
        match beats.0 {
            b if b >= 3.5 => Self::Whole,
            b if b >= 1.75 => Self::Half,
            b if b >= 0.75 => Self::Quarter,
            _ => Self::Eighth,
        }
    }

    fn is_hollow(self) -> bool {
        matches!(self, Self::Whole | Self::Half)
    }

    fn has_stem(self) -> bool {
        self != Self::Whole
    }
}

const HEAD_HALF_SIZE: Vec2 = Vec2::new(6.0, 4.4);
const HEAD_TILT: f32 = 0.35;
const HEAD_Z: f32 = 6.0;
const STEM_LENGTH: f32 = 34.0;
const LEDGER_HALF_WIDTH: f32 = 10.0;
const SHARP_OFFSET: f32 = 16.0;
/// Where the key signature starts, after the clef.
const KEY_SIGNATURE_X: f32 = 52.0;

pub fn plugin(app: &mut App) {
    let root = app
        .world_mut()
        .spawn((Transform::default(), Visibility::default()))
        .id();
    app.insert_resource(PanelRoot(root))
        .add_systems(
            Update,
            (place_panel, show_head_fingers).in_set(Phase::Present),
        )
        .init_gizmo_group::<NotationGizmos>()
        .init_gizmo_group::<ClefGizmos>()
        .add_systems(
            Startup,
            (configure_gizmos, (create_head_assets, spawn_clefs).chain()),
        )
        .add_systems(
            Update,
            (spawn_heads, populate_labels).in_set(super::window::Populate),
        )
        .init_resource::<SongRests>()
        .init_resource::<SongBeams>()
        .add_systems(Update, (find_rests, find_beams).in_set(SongLoad))
        .add_systems(
            Update,
            (
                update_heads,
                draw_staves,
                draw_note_marks,
                draw_rests,
                draw_beams,
                move_chords,
                move_dynamics,
            )
                .in_set(Phase::Present),
        );
}

/// Move the panel to where the view wants it.
fn place_panel(view: Res<View>, root: Res<PanelRoot>, mut transforms: Query<&mut Transform>) {
    let Ok(mut transform) = transforms.get_mut(root.0) else {
        return;
    };
    let wanted = view.placement().drop();
    if transform.translation.y != wanted {
        transform.translation.y = wanted;
    }
}

fn configure_gizmos(mut store: ResMut<GizmoConfigStore>) {
    store.config_mut::<NotationGizmos>().0.line.width = 1.5;
    store.config_mut::<ClefGizmos>().0.line.width = 2.5;
}

fn clef_for(hand: Hand) -> Clef {
    match hand {
        Hand::Right => Clef::Treble,
        Hand::Left => Clef::Bass,
    }
}

fn head_position(song: &Song, note: &Note) -> (Clef, StaffPosition) {
    let clef = clef_for(note.hand);
    (clef, clef.position_of(song.key().spell(note.pitch)))
}

fn shape_of(song: &Song, note: &Note) -> NoteShape {
    NoteShape::from_beats(Beats(
        song.quarters(note.end()).0 - song.quarters(note.start).0,
    ))
}

/// Meshes for noteheads, shared by every song.
#[derive(Resource)]
struct HeadMeshes {
    head: Handle<Mesh>,
    hole: Handle<Mesh>,
    paper: Handle<ColorMaterial>,
}

fn create_head_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.insert_resource(HeadMeshes {
        head: meshes.add(Ellipse::new(HEAD_HALF_SIZE.x, HEAD_HALF_SIZE.y)),
        hole: meshes.add(Ellipse::new(
            HEAD_HALF_SIZE.x * 0.62,
            HEAD_HALF_SIZE.y * 0.5,
        )),
        paper: materials.add(palette::PAPER),
    });
    commands.insert_resource(HeadMaterials {
        ink: materials.add(palette::INK),
        missed: materials.add(palette::MISSED),
        played: materials.add(palette::PLAYED_INK),
        right: materials.add(palette::hand(Hand::Right)),
        left: materials.add(palette::hand(Hand::Left)),
        context: materials.add(palette::DRILL_CONTEXT),
    });
}

/// Where each clef's glyph starts, left of the key signature.
const CLEF_X: f32 = 12.0;

/// A filled glyph outline as a mesh, in staff steps.
fn outline_mesh(outline: &glyph::Outline) -> Mesh {
    let positions: Vec<[f32; 3]> = outline
        .triangles
        .iter()
        .flatten()
        .map(|p| [p.x, p.y, 0.0])
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
}

/// Clefs are filled shapes, drawn once: one per staff.
fn spawn_clefs(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Res<HeadMaterials>,
    root: Res<PanelRoot>,
) {
    Clef::ALL.into_iter().for_each(|clef| {
        commands.spawn((
            ClefGlyph(clef),
            root.holds(),
            Mesh2d(meshes.add(outline_mesh(&glyph::clef(clef)))),
            MeshMaterial2d(materials.ink.clone()),
            Transform::from_xyz(staff::LEFT_EDGE + CLEF_X, staff::bottom_line(clef), HEAD_Z)
                .with_scale(Vec3::new(staff::STEP, staff::STEP, 1.0)),
        ));
    });
}

fn spawn_heads(
    window: Res<super::window::NoteWindow>,
    mut pool: Local<super::window::Pool>,
    mut commands: Commands,
    meshes: Res<HeadMeshes>,
    materials: Res<HeadMaterials>,
    song: Res<ActiveSong>,
    root: Res<PanelRoot>,
) {
    pool.sync(&mut commands, &song, &window, |mut head, id, note| {
        let song = &song.0;
        head.insert((
            SongScoped,
            NoteHead(id),
            root.holds(),
            Mesh2d(meshes.head.clone()),
            MeshMaterial2d(materials.ink.clone()),
            Transform::from_xyz(0.0, 0.0, HEAD_Z).with_rotation(Quat::from_rotation_z(HEAD_TILT)),
            Visibility::Hidden,
        ));
        // Put the digit on the side away from the stem.
        let (_, position) = head_position(song, note);
        let side = match position.stem_direction() {
            StemDirection::Up => -1.0,
            StemDirection::Down => 1.0,
        };
        head.with_child((
            HeadFinger,
            Text2d::new(song.finger(id).number().to_string()),
            TextFont {
                font_size: FontSize::Px(9.0),
                ..default()
            },
            TextColor(palette::STAFF_LINE),
            // Undo the head's tilt so the digit stands upright.
            Transform::from_rotation(Quat::from_rotation_z(-HEAD_TILT)).with_translation(
                Quat::from_rotation_z(-HEAD_TILT) * Vec3::new(0.0, side * FINGER_OFFSET, 0.2),
            ),
        ));
        if shape_of(song, note).is_hollow() {
            head.with_child((
                Mesh2d(meshes.hole.clone()),
                MeshMaterial2d(meshes.paper.clone()),
                Transform::from_xyz(0.0, 0.0, 0.1),
            ));
        }
    });
}

/// Range of song time currently visible on the staff.
pub(super) fn visible_window(now: Seconds) -> (Seconds, Seconds) {
    let behind = (staff::PLAYHEAD_X - staff::CLEF_AREA_RIGHT) / staff::PIXELS_PER_SECOND;
    let ahead = (layout::RIGHT - staff::PLAYHEAD_X) / staff::PIXELS_PER_SECOND;
    (Seconds(now.0 - behind), Seconds(now.0 + ahead))
}

fn update_heads(
    mut heads: Query<(
        &NoteHead,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial2d<ColorMaterial>,
    )>,
    display: Res<VisualClock>,
    song: Res<ActiveSong>,
    judge: Res<Judge>,
    materials: Res<HeadMaterials>,
    section: Res<SectionLoop>,
) {
    let now = display.time;
    heads
        .iter_mut()
        .for_each(|(head, mut transform, mut visibility, mut material)| {
            let note = song.0.note(head.0);
            let x = staff::x(note.start - now);
            if !staff::is_visible(x) {
                *visibility = Visibility::Hidden;
                return;
            }
            *visibility = Visibility::Inherited;
            let (clef, position) = head_position(&song.0, note);
            transform.translation.x = x;
            transform.translation.y = staff::y(clef, position);
            let around_drill = section
                .looping()
                .is_some_and(|looping| !looping.region.contains(note.start));
            let wanted = if around_drill {
                // Warm-up and tail of a drilled section, as on the bars.
                materials.context.clone()
            } else if note.is_sounding_at(now) {
                materials.for_hand(note.hand)
            } else {
                match judge.0.status(head.0) {
                    NoteStatus::Missed => materials.missed.clone(),
                    NoteStatus::Hit(_) => materials.played.clone(),
                    NoteStatus::Pending | NoteStatus::AutoPlayed | NoteStatus::Skipped => {
                        materials.ink.clone()
                    }
                }
            };
            if material.0 != wanted {
                material.0 = wanted;
            }
        });
}

fn draw_staves(
    mut gizmos: Gizmos<NotationGizmos>,
    display: Res<VisualClock>,
    song: Res<ActiveSong>,
    view: Res<View>,
) {
    let drop = view.placement().drop();
    let right = layout::RIGHT - 10.0;
    Clef::ALL.into_iter().for_each(|clef| {
        (0..5).map(|i| StaffPosition(i * 2)).for_each(|p| {
            let y = staff::y(clef, p) + drop;
            gizmos.line_2d(
                Vec2::new(staff::LEFT_EDGE, y),
                Vec2::new(right, y),
                palette::STAFF_LINE,
            );
        });
        glyphs::draw_key_signature(
            &mut gizmos,
            song.0.key(),
            clef,
            Vec2::new(staff::LEFT_EDGE + KEY_SIGNATURE_X, drop),
            palette::INK,
        );
    });

    let top = staff::y(Clef::Treble, StaffPosition::TOP_LINE) + drop;
    let bottom = staff::y(Clef::Bass, StaffPosition::BOTTOM_LINE) + drop;
    // System barline joining the two staves.
    gizmos.line_2d(
        Vec2::new(staff::LEFT_EDGE, bottom),
        Vec2::new(staff::LEFT_EDGE, top),
        palette::INK,
    );

    // Bar lines scrolling with the music.
    let now = display.time;
    let (from, to) = visible_window(now);
    song.0
        .beats_between(Seconds(from.0.next_down()), to)
        .filter(|beat| beat.downbeat && beat.index > 0)
        .map(|beat| beat.at)
        // Bar lines sit just before the downbeat they introduce.
        .map(|t| staff::x(t - now) - 2.0 * HEAD_HALF_SIZE.x)
        .filter(|x| staff::is_visible(*x))
        .for_each(|x| {
            [Clef::Treble, Clef::Bass].into_iter().for_each(|clef| {
                gizmos.line_2d(
                    Vec2::new(x, staff::y(clef, StaffPosition::BOTTOM_LINE) + drop),
                    Vec2::new(x, staff::y(clef, StaffPosition::TOP_LINE) + drop),
                    palette::STAFF_LINE,
                );
            });
        });

    gizmos.line_2d(
        Vec2::new(staff::PLAYHEAD_X, bottom - 30.0),
        Vec2::new(staff::PLAYHEAD_X, top + 30.0),
        palette::PLAYHEAD,
    );
}

fn find_rests(song: Res<ActiveSong>, mut found: ResMut<SongRests>) {
    found.0 = [Hand::Right, Hand::Left]
        .into_iter()
        .flat_map(|hand| {
            rests(&song.0, hand)
                .into_iter()
                .map(move |rest| (clef_for(hand), rest))
        })
        .collect();
    found
        .0
        .sort_by(|(_, a), (_, b)| rest_time(a).0.total_cmp(&rest_time(b).0));
}

fn rest_time(rest: &Rest) -> Seconds {
    if matches!(rest.shape, RestShape::WholeBar) {
        rest.start + Seconds(rest.duration.0 / 2.)
    } else {
        rest.start
    }
}

#[derive(Default)]
struct Labels {
    marks: Vec<(Seconds, String)>,
    slots: Vec<Entity>,
}

impl Labels {
    fn update<B: Bundle>(
        &mut self,
        commands: &mut Commands,
        range: (Seconds, Seconds),
        draw: impl Fn(Seconds, &str) -> B,
    ) {
        let first = self.marks.partition_point(|(at, _)| *at < range.0);
        let end = self.marks.partition_point(|(at, _)| *at <= range.1);
        for old in self.slots.drain((end - first).min(self.slots.len())..) {
            commands.entity(old).despawn();
        }
        for (i, (at, label)) in self.marks[first..end].iter().enumerate() {
            let bundle = draw(*at, label);
            if let Some(&slot) = self.slots.get(i) {
                commands.entity(slot).insert(bundle);
            } else {
                self.slots.push(commands.spawn(bundle).id());
            }
        }
    }
}

fn populate_labels(
    mut commands: Commands,
    song: Res<ActiveSong>,
    root: Res<PanelRoot>,
    window: Res<super::window::NoteWindow>,
    mut chords: Local<Labels>,
    mut dynamics: Local<Labels>,
) {
    if !window.is_changed() {
        return;
    }
    if song.is_changed() {
        *chords = Labels {
            marks: progression(&song.0),
            ..default()
        };
        *dynamics = Labels {
            marks: markings(&song.0)
                .into_iter()
                .map(|(at, l)| (at, l.label().to_owned()))
                .collect(),
            ..default()
        };
    }
    let range = window.bounds();
    chords.update(&mut commands, range, |at, label| {
        (
            SongScoped,
            ChordSymbol { at },
            root.holds(),
            Text2d::new(label),
            TextFont {
                font_size: FontSize::Px(17.),
                ..default()
            },
            TextColor(palette::INK),
            bevy::sprite::Anchor::BOTTOM_LEFT,
            Transform::from_xyz(0., CHORD_Y, HEAD_Z),
            Visibility::Hidden,
        )
    });
    dynamics.update(&mut commands, range, |at, label| {
        (
            SongScoped,
            DynamicMark { at },
            root.holds(),
            Text2d::new(label),
            TextFont {
                font_size: FontSize::Px(15.),
                ..default()
            },
            TextColor(palette::INK),
            bevy::sprite::Anchor::CENTER_LEFT,
            Transform::from_xyz(0., DYNAMIC_Y, HEAD_Z),
            Visibility::Hidden,
        )
    });
}

fn move_dynamics(
    display: Res<VisualClock>,
    mut marks: Query<(&DynamicMark, &mut Transform, &mut Visibility)>,
) {
    let now = display.time;
    marks
        .iter_mut()
        .for_each(|(mark, mut transform, mut visibility)| {
            let x = staff::x(mark.at - now) - HEAD_HALF_SIZE.x;
            transform.translation.x = x;
            visibility.set_if_neq(if staff::is_visible(x) {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        });
}

fn move_chords(
    display: Res<VisualClock>,
    mut symbols: Query<(&ChordSymbol, &mut Transform, &mut Visibility)>,
) {
    let now = display.time;
    symbols
        .iter_mut()
        .for_each(|(chord, mut transform, mut visibility)| {
            // Symbols start just left of their first note.
            let x = staff::x(chord.at - now) - HEAD_HALF_SIZE.x;
            transform.translation.x = x;
            visibility.set_if_neq(if staff::is_visible(x) {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        });
}

fn find_beams(song: Res<ActiveSong>, mut found: ResMut<SongBeams>) {
    let song = &song.0;
    let mut groups: Vec<BeamGroup> = [Hand::Right, Hand::Left]
        .into_iter()
        .flat_map(|hand| {
            beams(song, hand).into_iter().map(move |notes| {
                let positions: Vec<i32> = notes
                    .iter()
                    .map(|id| head_position(song, song.note(*id)).1.0)
                    .collect();
                let mean = positions.iter().sum::<i32>() as f32 / positions.len() as f32;
                let direction = if mean >= StaffPosition::MIDDLE_LINE.0 as f32 {
                    StemDirection::Down
                } else {
                    StemDirection::Up
                };
                BeamGroup {
                    notes,
                    clef: clef_for(hand),
                    direction,
                }
            })
        })
        .collect();
    groups.sort_by(|a, b| {
        song.note(a.notes[0])
            .start
            .0
            .total_cmp(&song.note(b.notes[0]).start.0)
    });
    found.last = groups
        .iter()
        .scan(f32::NEG_INFINITY, |latest, g| {
            *latest = latest.max(song.note(*g.notes.last().expect("beam has notes")).start.0);
            Some(Seconds(*latest))
        })
        .collect();
    found.member = groups
        .iter()
        .enumerate()
        .flat_map(|(g, group)| group.notes.iter().map(move |id| (*id, g)))
        .collect();
    found.groups = groups;
}

/// Stems and beams for beamed groups: one stem per event reaching a shared,
/// gently sloped beam that clears every notehead.
fn draw_beams(
    mut gizmos: Gizmos<NotationGizmos>,
    display: Res<VisualClock>,
    song: Res<ActiveSong>,
    found: Res<SongBeams>,
    view: Res<View>,
) {
    let drop = view.placement().drop();
    let song = &song.0;
    let now = display.time;
    let (left, right) = visible_window(now);
    let first = found.last.partition_point(|end| end.0 < left.0 - 0.1);
    found.groups[first..]
        .iter()
        .take_while(|g| song.note(g.notes[0]).start.0 <= right.0 + 0.1)
        .for_each(|group| {
            // One entry per event: (stem x, outermost head y in stem direction).
            let dir = match group.direction {
                StemDirection::Up => 1.0,
                StemDirection::Down => -1.0,
            };
            let mut events: Vec<(f32, f32)> = Vec::new();
            group.notes.iter().for_each(|id| {
                let note = song.note(*id);
                let x = staff::x(note.start - now);
                let stem_x = x + dir * (HEAD_HALF_SIZE.x - 0.8);
                let y = staff::y(group.clef, head_position(song, note).1) + drop;
                match events.last_mut() {
                    Some(last) if (last.0 - stem_x).abs() < 0.5 => {
                        // Chords: the stem starts from the far head.
                        last.1 = if dir > 0.0 {
                            last.1.min(y)
                        } else {
                            last.1.max(y)
                        };
                    }
                    _ => events.push((stem_x, y)),
                }
            });
            let (Some(first), Some(last)) = (events.first().copied(), events.last().copied())
            else {
                return;
            };
            if !events.iter().any(|(x, _)| staff::is_visible(*x)) {
                return;
            }
            // Natural tips, then a slope limited to MAX_BEAM_SLOPE...
            let tip = |y: f32| y + dir * STEM_LENGTH;
            let rise = (tip(last.1) - tip(first.1)).clamp(-MAX_BEAM_SLOPE, MAX_BEAM_SLOPE);
            let span = (last.0 - first.0).max(1.0);
            let line = |x: f32, offset: f32| tip(first.1) + offset + rise * (x - first.0) / span;
            // ...shifted so every stem is at least MIN_BEAMED_STEM long.
            let offset = events
                .iter()
                .map(|(x, y)| {
                    let length = (line(*x, 0.0) - y) * dir;
                    (MIN_BEAMED_STEM - length).max(0.0) * dir
                })
                .fold(0.0_f32, |a, b| if dir > 0.0 { a.max(b) } else { a.min(b) });
            let visible = |x: f32| x.clamp(staff::CLEF_AREA_RIGHT, layout::RIGHT);
            events
                .iter()
                .filter(|(x, _)| staff::is_visible(*x))
                .for_each(|(x, y)| {
                    gizmos.line_2d(
                        Vec2::new(*x, *y),
                        Vec2::new(*x, line(*x, offset)),
                        palette::INK,
                    );
                });
            let (from, to) = (visible(first.0), visible(last.0));
            if to > from {
                let steps = (BEAM_THICKNESS * 2.0) as usize;
                (0..=steps).for_each(|i| {
                    let t = -dir * BEAM_THICKNESS * i as f32 / steps as f32;
                    gizmos.line_2d(
                        Vec2::new(from, line(from, offset) + t),
                        Vec2::new(to, line(to, offset) + t),
                        palette::INK,
                    );
                });
            }
        });
}

fn draw_rests(
    mut gizmos: Gizmos<ClefGizmos>,
    display: Res<VisualClock>,
    found: Res<SongRests>,
    view: Res<View>,
) {
    let drop = view.placement().drop();
    let now = display.time;
    let (left, right) = visible_window(now);
    let first = found.0.partition_point(|(_, r)| rest_time(r) < left);
    found.0[first..]
        .iter()
        .take_while(|(_, r)| rest_time(r) <= right)
        .for_each(|(clef, rest)| {
            // Whole-bar rests sit in the middle of their bar; others where they start.
            let at = rest_time(rest);
            let x = staff::x(at - now);
            if staff::is_visible(x) {
                glyphs::draw_rest(
                    &mut gizmos,
                    rest.shape,
                    x,
                    staff::bottom_line(*clef) + drop,
                    palette::INK,
                );
            }
        });
}

/// Ledger lines, stems, flags and accidentals for visible notes.
fn draw_note_marks(
    mut gizmos: Gizmos<NotationGizmos>,
    display: Res<VisualClock>,
    song: Res<ActiveSong>,
    beams: Res<SongBeams>,
    view: Res<View>,
) {
    let drop = view.placement().drop();
    let now = display.time;
    let (from, to) = visible_window(now);
    let song = &song.0;
    let notes = song.notes();
    let first = notes.partition_point(|n| n.start < from);
    notes[first..]
        .iter()
        .enumerate()
        .take_while(|(_, n)| n.start <= to)
        .for_each(|(offset, note)| {
            let id = NoteId(first + offset);
            let x = staff::x(note.start - now);
            let (clef, position) = head_position(song, note);
            let y = staff::y(clef, position) + drop;
            let shape = shape_of(song, note);

            position.ledger_lines().into_iter().for_each(|ledger| {
                let ly = staff::y(clef, ledger) + drop;
                gizmos.line_2d(
                    Vec2::new(x - LEDGER_HALF_WIDTH, ly),
                    Vec2::new(x + LEDGER_HALF_WIDTH, ly),
                    palette::INK,
                );
            });

            // Beamed notes get their stems from `draw_beams`.
            let beamed = beams.member.contains_key(&id);
            if shape.has_stem() && !beamed {
                let (stem_x, dir) = match position.stem_direction() {
                    StemDirection::Up => (x + HEAD_HALF_SIZE.x - 0.8, 1.0),
                    StemDirection::Down => (x - HEAD_HALF_SIZE.x + 0.8, -1.0),
                };
                let tip = Vec2::new(stem_x, y + dir * STEM_LENGTH);
                gizmos.line_2d(Vec2::new(stem_x, y), tip, palette::INK);
                if shape == NoteShape::Eighth {
                    gizmos.line_2d(tip, tip + Vec2::new(7.0, -dir * 12.0), palette::INK);
                }
            }

            let key = song.key();
            if let Some(accidental) = key.accidental_to_show(key.spell(note.pitch)) {
                glyphs::draw_accidental(
                    &mut gizmos,
                    accidental,
                    Vec2::new(x - SHARP_OFFSET, y),
                    palette::INK,
                );
            }
        });
}
