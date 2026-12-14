//! The song clock: play/pause, seeking, speed, and starting runs to play
//! or listen to.

use bevy::prelude::*;
use tracing::{debug, info};

use super::audio::PlayTone;
use super::controls::Control;
use super::input::{HeldKeys, MidiEcho, NoteInput, apply_input};
use super::results::LastResult;
use super::{ActiveSong, Feedback, Judge, Phase};
use crate::dynamics::Velocity;
use crate::layout;
use crate::music::MidiNote;
use crate::performance::{PlayMode, Run, Speed, Wait};
use crate::song::{CountIn, Seconds, Tempo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayState {
    Playing,
    Paused,
    Finished,
}

#[derive(Resource, Debug)]
pub struct Transport {
    pub time: Seconds,
    pub(super) clock: keybard_clock::ScoreClock,
    pub(super) frame_start: Seconds,
    pub state: PlayState,
    pub speed: Speed,
    /// Playing or listening, this run.
    pub run: Run,
    /// The Wait toggle: whether runs you play wait for each note.
    pub wait: Wait,
    /// Where the clock starts: long enough for the first notes to fall into
    /// view and for a full bar of count-in.
    pub start: Seconds,
}

/// Whether a click plays on every beat of the music (F4).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Metronome {
    #[default]
    Off,
    On,
}

/// A beat of the count-in, for display and the metronome click.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct CountInTick(pub CountIn);

const SEEK_STEP: Seconds = Seconds(5.0);
/// Linger this long after the last note before declaring the song finished.
const OUTRO: Seconds = Seconds(1.5);

impl Transport {
    pub fn new(run: Run, wait: Wait, tempo: Tempo) -> Self {
        let lead_in = layout::fall_lookahead().0.max(tempo.bar_length().0);
        let start = Seconds(-lead_in);
        Self {
            time: start,
            clock: default(),
            frame_start: start,
            state: PlayState::Playing,
            speed: Speed::FULL,
            run,
            wait,
            start,
        }
    }

    /// How this run plays: Listen, or Play/Wait by the toggle.
    pub fn mode(&self) -> PlayMode {
        PlayMode::of(self.run, self.wait)
    }

    /// The mode Play would start in now.
    pub fn play_mode(&self) -> PlayMode {
        PlayMode::of(Run::Play, self.wait)
    }

    /// Whether `run` is the run under way (or paused part-way), so asking
    /// for it again has nothing to do.
    fn is_running(&self, run: Run) -> bool {
        self.run == run && self.state != PlayState::Finished && self.time > self.start
    }
}

/// Metronome pitches: accented downbeat, then the other beats.
const CLICK_ACCENT: u8 = 93; // A6
const CLICK: u8 = 88; // E6
const CLICK_LENGTH: Seconds = Seconds(0.05);

impl PlayTone {
    pub(super) fn click(accent: bool) -> Self {
        Self {
            note: MidiNote::new(if accent { CLICK_ACCENT } else { CLICK })
                .unwrap_or(MidiNote::MIDDLE_C),
            duration: Some(CLICK_LENGTH),
            velocity: Velocity::DEFAULT,
        }
    }

    pub(super) fn score(note: &crate::song::Note, speed: Speed) -> Self {
        Self {
            note: note.pitch,
            duration: Some(Seconds(note.duration.0 / speed.get())),
            velocity: note.velocity,
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_message::<CountInTick>()
        .init_resource::<Metronome>()
        .add_systems(Update, (controls, advance).chain().in_set(Phase::Simulate));
}

pub fn controls(
    mut controls: MessageReader<Control>,
    mut transport: ResMut<Transport>,
    song: Res<ActiveSong>,
    mut judge: ResMut<Judge>,
    mut metronome: ResMut<Metronome>,
    mut section: ResMut<super::section::SectionLoop>,
    mut commands: Commands,
) {
    let song = &song.0;
    controls.read().for_each(|control| match *control {
        Control::TogglePlay => {
            transport.state = match transport.state {
                PlayState::Playing => PlayState::Paused,
                PlayState::Paused => PlayState::Playing,
                PlayState::Finished => {
                    judge.0.reset(song);
                    transport.time = transport.start;
                    PlayState::Playing
                }
            };
            info!(state = ?transport.state, "toggled playback");
        }
        Control::Restart => {
            judge.0.reset(song);
            transport.time = transport.start;
            transport.state = PlayState::Playing;
            info!("restarted song");
        }
        Control::SeekBack | Control::SeekForward => {
            let step = if *control == Control::SeekBack {
                -SEEK_STEP.0
            } else {
                SEEK_STEP.0
            };
            let target = (transport.time.0 + step).clamp(transport.start.0, song.duration().0);
            transport.time = Seconds(target);
            judge.0.seek(song, transport.time);
            if transport.state == PlayState::Finished {
                transport.state = PlayState::Paused;
            }
            info!(time = target, "seeked");
        }
        Control::Slower | Control::Faster => {
            let steps = if *control == Control::Slower {
                -1.0
            } else {
                1.0
            };
            let speed = transport.speed.nudge(steps);
            if speed != transport.speed {
                judge.0.settings_changed(transport.time);
                transport.speed = speed;
            }
            info!(speed = transport.speed.get(), "changed speed");
        }
        Control::Play | Control::Listen => {
            let run = if *control == Control::Listen {
                Run::Listen
            } else {
                Run::Play
            };
            // Enter mid-song shouldn't throw away the run you're in.
            if transport.is_running(run) {
                return;
            }
            // A new full run has no relation to the score at loop entry.
            // Clear focus before reset so it cannot inherit practice status.
            section.stop(&mut transport);
            judge.0.set_focus(None);
            transport.run = run;
            judge.0.reset(song);
            transport.time = transport.start;
            transport.state = PlayState::Playing;
            commands.remove_resource::<LastResult>();
            info!(mode = transport.mode().label(), "started a run");
        }
        Control::ToggleSightReading => judge.0.settings_changed(transport.time),
        Control::ToggleWait => {
            transport.wait = transport.wait.toggled();
            // A run you're playing switches over where it is.
            judge.0.seek(song, transport.time);
            info!(wait = ?transport.wait, mode = transport.mode().label(), "toggled wait");
        }
        Control::ToggleMetronome => {
            *metronome = match *metronome {
                Metronome::Off => Metronome::On,
                Metronome::On => Metronome::Off,
            };
            info!(metronome = ?*metronome, "toggled metronome");
        }
        Control::CycleHands | Control::SetHands(_) => {
            let hands = match *control {
                Control::SetHands(hands) => hands,
                _ => judge.0.hands().next(),
            };
            judge.0.set_hands(hands);
            judge.0.seek(song, transport.time);
            info!(hands = hands.label(), "changed practised hands");
        }
        _ => {}
    });
}

#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
pub fn advance(
    time: Res<Time<Real>>,
    mut transport: ResMut<Transport>,
    song: Res<ActiveSong>,
    mut judge: ResMut<Judge>,
    mut tones: MessageWriter<PlayTone>,
    mut feedback: MessageWriter<Feedback>,
    mut ticks: MessageWriter<CountInTick>,
    metronome: Res<Metronome>,
    mut inputs: MessageReader<NoteInput>,
    mut held: ResMut<HeldKeys>,
    echo: Res<MidiEcho>,
    offset: Res<super::calibration::MidiOffset>,
) {
    transport.frame_start = transport.time;
    judge.0.set_midi_offset(offset.milliseconds());
    let mut ordered: Vec<_> = inputs.read().collect();
    ordered.sort_by_key(|input| input.frame_offset);
    let mut elapsed = std::time::Duration::ZERO;
    // Move through the frame in event order. A Wait gate can consume
    // part of the frame, then open again before the next press.
    for input in ordered {
        let offset = input.frame_offset.min(time.delta());
        if offset > elapsed {
            step(
                offset - elapsed,
                &mut transport,
                &song.0,
                &mut judge,
                &mut tones,
                &mut feedback,
                &mut ticks,
                *metronome,
            );
            elapsed = offset;
        }
        apply_input(
            input,
            &mut held,
            &mut judge,
            &transport,
            &song,
            &mut tones,
            &mut feedback,
            *echo,
        );
    }
    if elapsed < time.delta() {
        step(
            time.delta() - elapsed,
            &mut transport,
            &song.0,
            &mut judge,
            &mut tones,
            &mut feedback,
            &mut ticks,
            *metronome,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "transport state and playback outputs"
)]
fn step(
    delta: std::time::Duration,
    transport: &mut Transport,
    song: &crate::song::Song,
    judge: &mut Judge,
    tones: &mut MessageWriter<PlayTone>,
    feedback: &mut MessageWriter<Feedback>,
    ticks: &mut MessageWriter<CountInTick>,
    metronome: Metronome,
) {
    if transport.state != PlayState::Playing {
        return;
    }
    let from = transport.time;
    let to = transport.clock.advance(from, delta, transport.speed);
    let advance = judge
        .0
        .advance(song, transport.speed, transport.mode(), from, to);
    // Include the opening accent without shifting the transport's start.
    let count_from = if from == transport.start && advance.time > from {
        Seconds(from.0.next_down())
    } else {
        from
    };
    song.tempo
        .count_in(count_from, advance.time)
        .for_each(|beat| {
            let accent = beat.remaining == song.tempo.beats_per_bar;
            tones.write(PlayTone::click(accent));
            ticks.write(CountInTick(beat));
        });
    if metronome == Metronome::On {
        tones.write_batch(
            song.beats_between(
                from,
                judge.0.focus().map_or(advance.time, |r| {
                    Seconds(advance.time.0.min(r.end.0.next_down()))
                }),
            )
            .map(|beat| PlayTone::click(beat.downbeat)),
        );
    }
    transport.time = advance.time;
    tones.write_batch(
        advance
            .auto_played
            .iter()
            .map(|id| PlayTone::score(song.note(*id), transport.speed)),
    );
    if !advance.auto_played.is_empty() {
        debug!(count = advance.auto_played.len(), "auto-played notes");
    }
    feedback.write_batch(
        advance
            .auto_played
            .iter()
            .map(|id| Feedback::AutoPlayed(*id))
            .chain(advance.missed.iter().map(|id| Feedback::Missed(*id))),
    );
    if judge.0.focus().is_none() && transport.time > song.duration() + OUTRO {
        transport.state = PlayState::Finished;
        info!(score = ?judge.0.score(), "song finished");
    }
}
