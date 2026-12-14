//! Queue completed attempts without doing file or database I/O on a frame.
use super::audio_clock::OutputTiming;
use super::calibration::MidiOffset;
use super::falling::View;
use super::players::Profile;
use super::transport::{Metronome, Transport};
use super::{ActiveSong, Judge};
use crate::achievements::Achievement;
use crate::history::{History, Summary, Take};
use crate::saves::SaveFile;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use crossbeam_channel::{Receiver, Sender, bounded};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use tracing::warn;

struct Job {
    pending: Arc<()>,
    path: PathBuf,
    take: Take,
    reply: Option<Sender<Summary>>,
}

#[derive(Resource)]
pub(super) struct Comparison(pub Receiver<Summary>);

#[derive(Default, Resource)]
pub(super) struct Writer {
    pending: Arc<()>,
    sender: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    /// Each queued or in-flight job owns a token until the transaction ends.
    /// Readers can defer to the next frame without blocking the clock.
    pub(super) fn is_pending(&self) -> bool {
        Arc::strong_count(&self.pending) > 1
    }

    pub(super) fn new(enabled: bool) -> Self {
        if !enabled {
            return Self::default();
        }
        let (sender, receiver) = bounded::<Job>(16);
        let thread = std::thread::Builder::new()
            .name("practice-history".into())
            .spawn(move || {
                let mut current: Option<(PathBuf, History)> = None;
                for Job {
                    path,
                    take,
                    reply,
                    pending: _pending,
                } in receiver
                {
                    if current.as_ref().is_none_or(|(p, _)| *p != path) {
                        match History::open(&path) {
                            Ok(db) => current = Some((path, db)),
                            Err(error) => {
                                warn!(%error,"could not open practice history");
                                continue;
                            }
                        }
                    }
                    let Some((_, db)) = &mut current else {
                        continue;
                    };
                    match db.record(&take) {
                        Ok(id) => {
                            if let Some(reply) = reply {
                                match db.through(id, 1) {
                                    Ok(mut rows) => {
                                        if let Some(summary) = rows.pop() {
                                            let _ = reply.send(summary);
                                        }
                                    }
                                    Err(error) => {
                                        warn!(%error,"could not compare practice history")
                                    }
                                }
                            }
                        }
                        Err(error) => warn!(%error,"could not save practice history"),
                    }
                }
            });
        match thread {
            Ok(thread) => Self {
                sender: Some(sender),
                pending: Arc::default(),
                thread: Some(thread),
            },
            Err(error) => {
                warn!(%error,"practice history unavailable");
                Self::default()
            }
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            warn!("practice writer failed");
        }
    }
}

#[derive(SystemParam)]
pub(super) struct Recorder<'w> {
    writer: Res<'w, Writer>,
    profile: Res<'w, Profile>,
    view: Res<'w, View>,
    metronome: Res<'w, Metronome>,
    midi: Res<'w, MidiOffset>,
    output: Option<Res<'w, OutputTiming>>,
}

impl Recorder<'_> {
    pub(super) fn finish(
        &self,
        song: &ActiveSong,
        judge: &Judge,
        transport: &Transport,
        wrong: usize,
        awards: &[Achievement],
    ) -> Option<Comparison> {
        let sender = self.writer.sender.as_ref()?;
        let path = self
            .profile
            .saves
            .file(&self.profile.player, SaveFile::History)?;
        let mut take = Take::capture(&song.0, &judge.0, transport.mode(), transport.speed, wrong)?;
        take.awards = awards.to_vec();
        take.preferences = format!(
            "sight_reading={}\nmetronome={}\nmidi_offset_ms={}\noutput_offset_ms={}\n",
            *self.view == View::SightReading,
            *self.metronome == Metronome::On,
            self.midi.milliseconds(),
            self.output.as_ref().map_or(0, |o| o.0.milliseconds())
        );
        let (reply, comparison) = if judge.0.focus().is_none() && judge.0.complete_run(&song.0) {
            let (tx, rx) = bounded(1);
            (Some(tx), Some(Comparison(rx)))
        } else {
            (None, None)
        };
        if let Err(error) = sender.try_send(Job {
            path,
            take,
            reply,
            pending: self.writer.pending.clone(),
        }) {
            warn!(%error,"practice history queue unavailable, dropped take");
            return None;
        }
        comparison
    }
}
