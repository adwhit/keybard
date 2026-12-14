//! Map score events onto the mono mixer clock. A rolling window supplies
//! future attacks, so two beats needn't be separated by whole video frames.
use super::audio::PlayTone;
use super::transport::{Metronome, PlayState, Transport};
use crate::performance::{Hands, NoteStatus, Performance, PlayMode, Speed};
use crate::practice::LoopRegion;
use crate::song::{NoteId, Seconds, Song, SongId};
use bevy::prelude::Resource;
use keybard_clock::{OutputOffset, SampleAnchor};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const LOOKAHEAD: f32 = 0.25;

/// Device configuration attached to the Bevy world.
#[derive(Resource, Default)]
pub struct OutputTiming(pub OutputOffset);

#[derive(PartialEq)]
struct Setup {
    song: SongId,
    mode: PlayMode,
    hands: Hands,
    speed: Speed,
    click: Metronome,
    focus: Option<LoopRegion>,
    offset: OutputOffset,
}

pub(super) struct Plan {
    setup: Setup,
    time: Seconds,
    through: Seconds,
    anchor: SampleAnchor,
    drift_ms: Option<f64>,
    active: Arc<AtomicBool>,
}

impl Drop for Plan {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub struct Planner(Option<Plan>);

impl Planner {
    pub(super) fn drift_ms(&self) -> Option<f64> {
        self.0.as_ref()?.drift_ms
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "playback snapshot and sample sink"
    )]
    pub fn update(
        &mut self,
        song: &Song,
        transport: &Transport,
        judge: &Performance,
        click: Metronome,
        offset: OutputOffset,
        sample: u64,
        mut send: impl FnMut(PlayTone, u64, Arc<AtomicBool>),
    ) {
        if transport.state != PlayState::Playing {
            self.0 = None;
            return;
        }
        let now = transport.time;
        let speed = transport.speed;
        let mode = transport.mode();
        let setup = Setup {
            song: song.id(),
            mode,
            hands: judge.hands(),
            speed,
            click,
            focus: judge.focus(),
            offset,
        };
        let from = transport.frame_start;
        if self
            .0
            .as_ref()
            .is_none_or(|p| p.setup != setup || p.time != from || now < from)
        {
            let start = if now < from { now } else { from };
            self.0 = Some(Plan {
                setup,
                time: now,
                through: Seconds(start.0.next_down()),
                drift_ms: None,
                anchor: SampleAnchor::new(now, sample, speed),
                active: Arc::new(AtomicBool::new(true)),
            });
        }
        let plan = self.0.as_mut().expect("playing has a plan");
        plan.time = now;
        if now == from && mode == PlayMode::Wait {
            plan.drift_ms = None;
            plan.anchor = SampleAnchor::new(now, sample, speed);
        } else {
            plan.drift_ms = Some(plan.anchor.drift_ms(now, sample));
            plan.anchor.observe(now, sample);
        }
        let mut until = Seconds(
            now.0 + (LOOKAHEAD + f32::from(offset.milliseconds().max(0)) / 1000.) * speed.get(),
        );
        if let Some(region) = judge.focus() {
            until.0 = until.0.min(region.end.0.next_down());
        }
        let notes = song.notes();
        if mode == PlayMode::Wait {
            let first = notes.partition_point(|n| n.start < now);
            if let Some((_, gate)) = notes
                .iter()
                .enumerate()
                .skip(first)
                .take_while(|(_, n)| n.start <= until)
                .find(|(i, _)| {
                    judge.is_players(song, NoteId(*i))
                        && judge.status(NoteId(*i)) == NoteStatus::Pending
                })
            {
                until = gate.start;
            }
        }
        if until <= plan.through {
            return;
        }
        let mut queue =
            |at: Seconds, tone| send(tone, plan.anchor.deadline(at, offset), plan.active.clone());
        song.tempo.count_in(plan.through, until).for_each(|beat| {
            queue(
                beat.at,
                PlayTone::click(beat.remaining == song.tempo.beats_per_bar),
            )
        });
        if click == Metronome::On {
            song.beats_between(plan.through, until)
                .for_each(|beat| queue(beat.at, PlayTone::click(beat.downbeat)));
        }
        let first = notes.partition_point(|n| n.start <= plan.through);
        notes
            .iter()
            .enumerate()
            .skip(first)
            .take_while(|(_, n)| n.start <= until)
            .filter(|(i, _)| mode == PlayMode::Listen || !judge.is_players(song, NoteId(*i)))
            .for_each(|(_, note)| queue(note.start, PlayTone::score(note, speed)));
        plan.through = until;
    }
}
