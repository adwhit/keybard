//! Keep nearby artwork resident across frames and recycle roots on seeks.
use super::{ActiveSong, Phase, frame_pacing::VisualClock};
use crate::song::{Note, NoteId, Seconds, Song};
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Populate;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<NoteWindow>()
        .configure_sets(
            Update,
            Populate.after(Phase::Simulate).before(Phase::Present),
        )
        .add_systems(
            Update,
            (super::frame_pacing::project, refresh)
                .chain()
                .after(Phase::Simulate)
                .before(Populate),
        );
}

#[derive(Resource, Default)]
pub(super) struct NoteWindow {
    ids: Vec<NoteId>,
    center: f32,
    bounds: (Seconds, Seconds),
}

impl NoteWindow {
    pub fn bounds(&self) -> (Seconds, Seconds) {
        self.bounds
    }
    pub fn notes<'a>(&'a self, song: &'a Song) -> impl Iterator<Item = (NoteId, &'a Note)> {
        self.ids.iter().map(|&id| (id, song.note(id)))
    }
}

fn refresh(song: Res<ActiveSong>, clock: Res<VisualClock>, mut window: ResMut<NoteWindow>) {
    let notes = song.0.notes();
    let now = clock.time.0;
    if !song.is_changed() && (notes.len() <= 512 || (now - window.center).abs() < 1.) {
        return;
    }
    window.center = now;
    let (left, right) = super::notation::visible_window(Seconds(now));
    let from = left.0 - 2.;
    let to = right.0.max(now + crate::layout::fall_lookahead().0) + 2.;
    let window = &mut *window;
    window.ids.clear();
    if notes.len() <= 512 {
        window.bounds = (Seconds(f32::NEG_INFINITY), Seconds(f32::INFINITY));
        window.ids.extend((0..notes.len()).map(NoteId));
        return;
    }
    window.bounds = (Seconds(from), Seconds(to));
    window.ids.extend(
        song.0
            .overlapping(Seconds(from), Seconds(to))
            .map(|(id, _)| id),
    );
}

#[derive(Default)]
pub(super) struct Pool(HashMap<NoteId, Entity>);

impl Pool {
    pub fn sync(
        &mut self,
        commands: &mut Commands,
        song: &Res<ActiveSong>,
        window: &Res<NoteWindow>,
        mut draw: impl FnMut(EntityCommands, NoteId, &Note),
    ) {
        if !window.is_changed() {
            return;
        }
        if song.is_changed() {
            self.0.clear();
        }
        let mut spare = Vec::new();
        self.0.retain(|id, entity| {
            let keep = window.ids.binary_search_by_key(&id.0, |n| n.0).is_ok();
            if !keep {
                spare.push(*entity);
            }
            keep
        });
        for (id, note) in window.notes(&song.0) {
            self.0.entry(id).or_insert_with(|| {
                let entity = if let Some(old) = spare.pop() {
                    let mut slot = commands.entity(old);
                    slot.despawn_related::<Children>();
                    slot
                } else {
                    commands.spawn_empty()
                };
                let root = entity.id();
                draw(entity, id, note);
                root
            });
        }
        for entity in spare {
            commands.entity(entity).despawn();
        }
    }
}
