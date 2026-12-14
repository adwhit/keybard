//! A built-in player that presses the right keys with a little human-like
//! timing jitter. Useful for demos, snapshots and end-to-end tests.

use std::collections::HashSet;

use bevy::prelude::*;

use super::input::{InputSource, KeyEdge, NoteInput};
use super::transport::{PlayState, Transport};
use super::{ActiveSong, Judge, Phase};
use crate::performance::PlayMode;
use crate::song::{NoteId, Seconds};

/// Maximum timing error either side of the beat.
const MAX_JITTER: f32 = 0.07;

#[derive(Resource, Debug, Default)]
struct Fingers {
    down: HashSet<NoteId>,
    latest: Option<Seconds>,
}

/// Deterministic per-note timing error in `-MAX_JITTER..MAX_JITTER`.
pub fn jitter(id: NoteId) -> Seconds {
    let hash = (id.0 as u32).wrapping_mul(2_654_435_761) >> 16;
    let unit = (hash % 1000) as f32 / 999.0;
    Seconds((unit * 2.0 - 1.0) * MAX_JITTER)
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Fingers>()
        .add_systems(Update, play.in_set(Phase::Input));
}

fn play(
    mut fingers: ResMut<Fingers>,
    transport: Res<Transport>,
    song: Res<ActiveSong>,
    judge: Res<Judge>,
    mut out: MessageWriter<NoteInput>,
) {
    if !transport.mode().is_scored() || transport.state != PlayState::Playing {
        return;
    }
    if song.is_changed() {
        *fingers = Fingers::default();
    }
    let now = transport.time;
    let jitter_window = Seconds(MAX_JITTER * transport.speed.get());
    // Forget everything when the clock goes back (restart / seek).
    if fingers.latest.is_some_and(|at| at > now + jitter_window) {
        *fingers = Fingers::default();
    }
    let releases: Vec<NoteId> = fingers
        .down
        .iter()
        .copied()
        .filter(|id| song.0.note(*id).end() <= now)
        .collect();
    releases.iter().for_each(|id| {
        fingers.down.remove(id);
        out.write(NoteInput {
            frame_offset: std::time::Duration::ZERO,
            note: song.0.note(*id).pitch,
            edge: KeyEdge::Up,
            source: InputSource::Autopilot,
            velocity: song.0.note(*id).velocity,
        });
    });
    let presses: Vec<NoteId> = song
        .0
        .overlapping(now, now + jitter_window)
        .filter(|(id, n)| {
            let due = n.start + Seconds(jitter(*id).0 * transport.speed.get());
            // In Wait mode the clock parks at the note, so don't wait for lateness.
            let ready = now >= due || (transport.mode() == PlayMode::Wait && now >= n.start);
            ready && !fingers.down.contains(id) && n.end() > now && judge.0.is_players(&song.0, *id)
        })
        .map(|(id, _)| id)
        .collect();
    presses.iter().for_each(|id| {
        let at = song.0.note(*id).start;
        if fingers.latest.is_none_or(|last| at > last) {
            fingers.latest = Some(at);
        }
        fingers.down.insert(*id);
        out.write(NoteInput {
            frame_offset: std::time::Duration::ZERO,
            note: song.0.note(*id).pitch,
            edge: KeyEdge::Down,
            source: InputSource::Autopilot,
            velocity: song.0.note(*id).velocity,
        });
    });
}
