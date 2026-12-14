//! Note input from the computer keyboard and from MIDI devices.

use bevy::input::keyboard::{KeyboardFocusLost, KeyboardInput};
use std::collections::{HashMap, HashSet};
use std::thread;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use crossbeam_channel::{Receiver, Sender};
use tracing::{debug, info, warn};

use super::audio::PlayTone;
use super::controls::{Control, Typing, not_typing};
use super::transport::{PlayState, Transport};
use super::voices::{Pedal, PedalChange};
use super::{ActiveSong, Feedback, Judge, MidiInput, Phase};
use crate::dynamics::{self, Touch, Velocity};
use crate::midi_port::{MidiClock, PortAction, PortChoice, next_action};
use crate::music::MidiNote;
use crate::performance::PressOutcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEdge {
    Down,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputSource {
    ComputerKeyboard(KeyCode),
    Midi,
    Autopilot,
}

/// A piano key went down or up.
#[derive(Message, Debug, Clone, Copy)]
pub struct NoteInput {
    /// Elapsed playback time within this update, before speed scaling.
    pub frame_offset: Duration,
    pub note: MidiNote,
    pub edge: KeyEdge,
    pub source: InputSource,
    pub velocity: Velocity,
}

/// Keys the player is currently holding.
#[derive(Resource, Debug, Default)]
pub struct HeldKeys(pub HashSet<MidiNote>, HashSet<(InputSource, MidiNote)>);

impl HeldKeys {
    pub(super) fn update(&mut self, input: &NoteInput) {
        let key = (input.source, input.note);
        match input.edge {
            KeyEdge::Down => {
                self.1.insert(key);
                self.0.insert(input.note);
            }
            KeyEdge::Up => {
                self.1.remove(&key);
                if !self.1.iter().any(|(_, note)| *note == input.note) {
                    self.0.remove(&input.note);
                }
            }
        }
    }
}

/// Note that the bottom row of the computer keyboard maps to (`Z` key).
#[derive(Resource)]
struct ComputerKeyboardBase(MidiNote);

#[derive(Resource)]
struct MidiReceiver(Receiver<MidiEvent>);

enum MidiEvent {
    Key(TimedKey),
    Pedal(Pedal),
}

struct TimedKey {
    at: Instant,
    note: MidiNote,
    edge: KeyEdge,
    velocity: Velocity,
}

/// Two-row "tracker" layout: Z-row is one octave, Q-row the next.
const COMPUTER_KEYS: [(KeyCode, i16); 32] = [
    (KeyCode::KeyZ, 0),
    (KeyCode::KeyS, 1),
    (KeyCode::KeyX, 2),
    (KeyCode::KeyD, 3),
    (KeyCode::KeyC, 4),
    (KeyCode::KeyV, 5),
    (KeyCode::KeyG, 6),
    (KeyCode::KeyB, 7),
    (KeyCode::KeyH, 8),
    (KeyCode::KeyN, 9),
    (KeyCode::KeyJ, 10),
    (KeyCode::KeyM, 11),
    (KeyCode::Comma, 12),
    (KeyCode::KeyL, 13),
    (KeyCode::Period, 14),
    (KeyCode::Semicolon, 15),
    (KeyCode::KeyQ, 12),
    (KeyCode::Digit2, 13),
    (KeyCode::KeyW, 14),
    (KeyCode::Digit3, 15),
    (KeyCode::KeyE, 16),
    (KeyCode::KeyR, 17),
    (KeyCode::Digit5, 18),
    (KeyCode::KeyT, 19),
    (KeyCode::Digit6, 20),
    (KeyCode::KeyY, 21),
    (KeyCode::Digit7, 22),
    (KeyCode::KeyU, 23),
    (KeyCode::KeyI, 24),
    (KeyCode::Digit9, 25),
    (KeyCode::KeyO, 26),
    (KeyCode::KeyP, 28),
];

/// Whether notes from the MIDI keyboard also sound through keybard. A
/// keyboard with its own speakers sounds them already; muting stops the
/// doubled sound. Only your MIDI presses are muted: computer keys, and
/// everything the computer plays (the other hand, Listen mode, warm-ups),
/// still sound.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MidiEcho {
    #[default]
    Play,
    Mute,
}

impl MidiEcho {
    pub(super) fn sounds(self, source: InputSource) -> bool {
        !(self == Self::Mute && source == InputSource::Midi)
    }
}

pub fn plugin(midi_input: MidiInput, echo: MidiEcho) -> impl Fn(&mut App) {
    move |app: &mut App| {
        app.add_message::<NoteInput>()
            .add_message::<PedalChange>()
            .init_resource::<HeldKeys>()
            .insert_resource(echo)
            .add_systems(Update, toggle_echo.in_set(Phase::Input))
            .insert_resource(ComputerKeyboardBase(
                MidiNote::new(48).unwrap_or(MidiNote::MIDDLE_C),
            ))
            .add_systems(
                Update,
                (shift_octave.run_if(not_typing), computer_keyboard)
                    .chain()
                    .in_set(Phase::Input),
            );
        match &midi_input {
            MidiInput::Enabled(choice) => {
                let (tx, rx) = crossbeam_channel::unbounded();
                let (status_tx, status_rx) = crossbeam_channel::unbounded();
                spawn_midi_listener(tx, status_tx, choice.clone());
                app.insert_resource(MidiReceiver(rx))
                    .insert_resource(MidiStatusReceiver(status_rx))
                    .insert_resource(MidiStatus::Connecting)
                    .add_systems(Update, (midi_keyboard, midi_status).in_set(Phase::Input));
            }
            MidiInput::Disabled => {
                app.insert_resource(MidiStatus::Off);
            }
        }
    }
}

fn shift_octave(keys: Res<ButtonInput<KeyCode>>, mut base: ResMut<ComputerKeyboardBase>) {
    let shift = [(KeyCode::Minus, -12), (KeyCode::Equal, 12)]
        .into_iter()
        .filter(|(k, _)| keys.just_pressed(*k))
        .map(|(_, d)| d)
        .sum::<i16>();
    if shift != 0
        && let Some(note) = base.0.offset(shift).filter(|n| n.offset(28).is_some())
    {
        base.0 = note;
        info!(base = %note, "computer keyboard octave shifted");
    }
}

fn computer_keyboard(
    mut keys: MessageReader<KeyboardInput>,
    mut focus: MessageReader<KeyboardFocusLost>,
    typing: Res<Typing>,
    base: Res<ComputerKeyboardBase>,
    mut pressed: Local<HashMap<KeyCode, MidiNote>>,
    mut out: MessageWriter<NoteInput>,
) {
    let event = |code, note, edge| NoteInput {
        frame_offset: Duration::ZERO,
        note,
        edge,
        source: InputSource::ComputerKeyboard(code),
        velocity: Velocity::DEFAULT,
    };
    if focus.read().count() > 0 || typing.0.is_some() {
        keys.clear();
        out.write_batch(
            pressed
                .drain()
                .map(|(code, note)| event(code, note, KeyEdge::Up)),
        );
        return;
    }
    // Resolve pitch once at key-down. A later octave change only affects new presses.
    for key in keys.read() {
        let code = key.key_code;
        if !key.state.is_pressed() {
            if let Some(note) = pressed.remove(&code) {
                out.write(event(code, note, KeyEdge::Up));
            }
        } else if !key.repeat
            && !pressed.contains_key(&code)
            && let Some((_, offset)) = COMPUTER_KEYS.iter().find(|(k, _)| *k == code)
            && let Some(note) = base.0.offset(*offset)
        {
            pressed.insert(code, note);
            out.write(event(code, note, KeyEdge::Down));
        }
    }
}

/// What the MIDI listener is up to, for the HUD.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub enum MidiStatus {
    Off,
    Connecting,
    Connected(String),
    NoDevices,
    NoMatch(String),
    Unplugged(String),
    Failed(String),
}

impl MidiStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Off => "MIDI off".to_owned(),
            Self::Connecting => "MIDI: looking for a keyboard".to_owned(),
            Self::Connected(name) => format!("MIDI: {name}"),
            Self::NoDevices => "MIDI: no keyboard yet (plug one in any time)".to_owned(),
            Self::NoMatch(wanted) => format!("MIDI: no port matching \"{wanted}\""),
            Self::Unplugged(name) => format!("MIDI: {name} unplugged, waiting for it"),
            Self::Failed(err) => format!("MIDI error: {err}"),
        }
    }
}

#[derive(Resource)]
struct MidiStatusReceiver(Receiver<MidiStatus>);

fn midi_status(rx: Res<MidiStatusReceiver>, mut status: ResMut<MidiStatus>) {
    if let Some(latest) = rx.0.try_iter().last() {
        *status = latest;
    }
}

fn midi_keyboard(
    rx: Res<MidiReceiver>,
    mut age: ResMut<super::diagnostics::MidiAge>,
    frame: Option<Res<super::frame_pacing::FrameStart>>,
    time: Res<Time<Real>>,
    mut out: MessageWriter<NoteInput>,
    mut pedals: MessageWriter<PedalChange>,
) {
    let now = frame.and_then(|f| f.at).unwrap_or_else(Instant::now);
    let mut after_notes = 0;
    for event in rx.0.try_iter() {
        match event {
            MidiEvent::Pedal(pedal) => {
                pedals.write(PedalChange { pedal, after_notes });
            }
            MidiEvent::Key(key) => {
                age.0 = Some(Instant::now().saturating_duration_since(key.at));
                out.write(NoteInput {
                    frame_offset: time
                        .delta()
                        .saturating_sub(now.saturating_duration_since(key.at)),
                    note: key.note,
                    edge: key.edge,
                    velocity: key.velocity,
                    source: InputSource::Midi,
                });
                after_notes += 1;
            }
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "shared playback state and event sinks"
)]
pub(super) fn apply_input(
    input: &NoteInput,
    held: &mut HeldKeys,
    judge: &mut Judge,
    transport: &Transport,
    song: &ActiveSong,
    tones: &mut MessageWriter<PlayTone>,
    feedback: &mut MessageWriter<Feedback>,
    echo: MidiEcho,
) {
    held.update(input);
    match input.edge {
        KeyEdge::Down => {
            if echo.sounds(input.source) {
                tones.write(PlayTone {
                    note: input.note,
                    duration: None,
                    velocity: input.velocity,
                });
            }
            let judging = transport.mode().is_scored() && transport.state == PlayState::Playing;
            if judging {
                let outcome = if input.source == InputSource::Midi {
                    judge
                        .0
                        .press_midi(&song.0, input.note, transport.time, transport.speed)
                } else {
                    judge
                        .0
                        .press(&song.0, input.note, transport.time, transport.speed)
                };
                debug!(note = %input.note, source = ?input.source, ?outcome, "judged press");
                // Only a MIDI keyboard knows how hard the key went down.
                if let (PressOutcome::Hit(judgement), InputSource::Midi) = (outcome, input.source) {
                    judge.0.touch(judgement.note, input.velocity);
                    let marked = song.0.note(judgement.note).velocity;
                    match dynamics::compare(input.velocity, marked) {
                        Touch::AsMarked => {}
                        touch => {
                            feedback.write(Feedback::Touch {
                                note: judgement.note,
                                touch,
                            });
                        }
                    }
                }
                feedback.write(match outcome {
                    PressOutcome::Hit(judgement) => Feedback::Hit(judgement),
                    PressOutcome::Wrong => Feedback::Wrong {
                        pressed: input.note,
                        expected: judge
                            .0
                            .expected_near(&song.0, transport.speed, input.note, transport.time)
                            .map(|id| song.0.note(id).pitch),
                    },
                });
            }
        }
        KeyEdge::Up => {
            if !held.0.contains(&input.note)
                && transport.mode() == crate::performance::PlayMode::Play
            {
                judge.0.release(input.note, transport.time);
            }
        }
    }
}

fn toggle_echo(mut controls: MessageReader<Control>, mut echo: ResMut<MidiEcho>) {
    controls
        .read()
        .filter(|c| **c == Control::ToggleMidiEcho)
        .for_each(|_| {
            *echo = match *echo {
                MidiEcho::Play => MidiEcho::Mute,
                MidiEcho::Mute => MidiEcho::Play,
            };
            info!(echo = ?*echo, "toggled MIDI keyboard sound");
        });
}

fn parse_midi_message(bytes: &[u8]) -> Option<(MidiNote, KeyEdge, Velocity)> {
    match *bytes {
        [status, key, velocity, ..] => {
            let note = MidiNote::new(key).ok()?;
            let velocity_of = Velocity::new(velocity);
            match status & 0xF0 {
                0x90 if velocity > 0 => Some((note, KeyEdge::Down, velocity_of)),
                0x90 | 0x80 => Some((note, KeyEdge::Up, velocity_of)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// How often the watcher re-checks the port list for keyboards coming and
/// going.
const PORT_POLL: Duration = Duration::from_secs(1);

/// Watch MIDI input ports on a background thread: connect to the chosen
/// keyboard whenever it's plugged in, and let go when it's unplugged. The
/// thread owns the connection for the lifetime of the app.
fn spawn_midi_listener(tx: Sender<MidiEvent>, status: Sender<MidiStatus>, choice: PortChoice) {
    let spawned = thread::Builder::new()
        .name("midi-input".into())
        .spawn(move || {
            let mut connection: Option<(String, midir::MidiInputConnection<HashSet<MidiNote>>)> =
                None;
            let mut reported: Option<MidiStatus> = None;
            // The app may already be gone; status updates are best-effort.
            let mut report = |s: MidiStatus| {
                if reported.as_ref() != Some(&s) {
                    info!(status = s.label(), "MIDI");
                    let _ = status.send(s.clone());
                    reported = Some(s);
                }
            };
            loop {
                let input = match midir::MidiInput::new("keybard") {
                    Ok(input) => input,
                    Err(err) => {
                        warn!(%err, "MIDI unavailable");
                        report(MidiStatus::Failed(err.to_string()));
                        return;
                    }
                };
                let ports = input.ports();
                let names: Vec<String> = ports
                    .iter()
                    .map(|p| input.port_name(p).unwrap_or_else(|_| "unknown".into()))
                    .collect();
                let current = connection.as_ref().map(|(name, _)| name.as_str());
                match next_action(current, &names, &choice) {
                    PortAction::Stay => {}
                    PortAction::Wait => report(match &choice {
                        PortChoice::First => MidiStatus::NoDevices,
                        PortChoice::Named(wanted) => MidiStatus::NoMatch(wanted.clone()),
                    }),
                    PortAction::Disconnect => {
                        if let Some((name, open)) = connection.take() {
                            // Closing joins the callback, so releases are queued after all its notes.
                            let (_, held) = open.close();
                            let _ = tx.send(MidiEvent::Pedal(Pedal::Up));
                            let at = Instant::now();
                            for note in held {
                                let _ = tx.send(MidiEvent::Key(TimedKey {
                                    at,
                                    note,
                                    edge: KeyEdge::Up,
                                    velocity: Velocity::DEFAULT,
                                }));
                            }
                            report(MidiStatus::Unplugged(name));
                        }
                    }
                    PortAction::Connect(index) => {
                        let name = names[index].clone();
                        let tx = tx.clone();
                        let mut clock = MidiClock::default();
                        let opened = input.connect(
                            &ports[index],
                            "keybard-input",
                            move |stamp, bytes, held: &mut HashSet<MidiNote>| {
                                if let Some(pedal) = Pedal::parse(bytes) {
                                    let _ = tx.send(MidiEvent::Pedal(pedal));
                                } else if let Some((note, edge, velocity)) =
                                    parse_midi_message(bytes)
                                {
                                    match edge {
                                        KeyEdge::Down => held.insert(note),
                                        KeyEdge::Up => held.remove(&note),
                                    };
                                    let at = clock.instant(stamp, Instant::now());
                                    // The receiver only disappears when the app exits.
                                    let _ = tx.send(MidiEvent::Key(TimedKey {
                                        at,
                                        note,
                                        edge,
                                        velocity,
                                    }));
                                }
                            },
                            HashSet::new(),
                        );
                        match opened {
                            Ok(open) => {
                                report(MidiStatus::Connected(name.clone()));
                                connection = Some((name, open));
                            }
                            Err(err) => {
                                warn!(port = %name, %err, "could not open MIDI input");
                                report(MidiStatus::Failed(err.to_string()));
                            }
                        }
                    }
                }
                thread::sleep(PORT_POLL);
            }
        });
    if let Err(err) = spawned {
        warn!(%err, "could not start MIDI thread");
    }
}
