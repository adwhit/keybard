//! Plays notes through the modelled piano in [`crate::synth`]. Every note
//! goes into one mixer that runs through the soundboard and the room on its
//! way out.

use std::time::{Duration, Instant};

use bevy::prelude::*;
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::cpal::{self, BufferSize, Device, DeviceId, Host};
use rodio::mixer::{Mixer, MixerSource};
use rodio::source::Zero;
use rodio::stream::DeviceSinkError;
use rodio::{ChannelCount, DeviceSinkBuilder, MixerDeviceSink, Sample, SampleRate, Source};

use super::audio_clock::{OutputTiming, Planner};
use super::input::{InputSource, KeyEdge, MidiEcho, NoteInput};
use super::transport::{Metronome, Transport};
use super::voices::{LiveKeys, PedalChange};
use super::{ActiveSong, Judge, Phase};
use crate::dynamics::Velocity;
use crate::music::MidiNote;
use crate::song::Seconds;
use crate::synth::{self, Instrument, Room, Soundboard};
use keybard_clock::{CountSamples, Scheduled};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

/// Request to sound a note.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlayTone {
    pub note: MidiNote,
    /// Live attacks last until the key or sustain pedal is released.
    pub duration: Option<Seconds>,
    pub velocity: Velocity,
}

/// A mezzo-forte note comes out at about a third of full scale.
const VOLUME: f32 = 0.58;
const MIN_DURATION: Seconds = Seconds(0.08);

// About 5 ms at 48 kHz. The device can reject the request.
const BUFFER_FRAMES: u32 = 256;
const OUTPUT_CHECK_INTERVAL: Duration = Duration::from_millis(500);

fn sample_rate() -> SampleRate {
    SampleRate::new(synth::SAMPLE_RATE).unwrap_or(SampleRate::MIN)
}

/// Adapts the pure synth iterators to the audio backend: a single note, or
/// the room around all of them.
struct Synthesised<I>(I);

impl<I: Iterator<Item = Sample>> Iterator for Synthesised<I> {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        self.0.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl<I: Iterator<Item = Sample>> Source for Synthesised<I> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::MIN
    }

    fn sample_rate(&self) -> SampleRate {
        sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        match self.0.size_hint() {
            (low, Some(high)) if low == high => Some(Duration::from_secs_f32(
                high as f32 / synth::SAMPLE_RATE as f32,
            )),
            _ => None,
        }
    }
}

/// An open device with the piano's mixer feeding it through the soundboard
/// and the room.
struct Output {
    id: Option<DeviceId>,
    /// Kept alive: dropping it closes the device.
    _sink: MixerDeviceSink,
    piano: Mixer,
    clock: Arc<AtomicU64>,
    planner: Planner,
    metrics: Arc<keybard_clock::AttackStats>,
    score_pool: synth::VoicePool<64>,
    live_pool: synth::VoicePool<64>,
    live: LiveKeys,
    open: synth::OpenStrings,
}

impl Output {
    fn new(id: Option<DeviceId>, sink: MixerDeviceSink) -> Self {
        let (piano, notes): (Mixer, MixerSource) =
            rodio::mixer::mixer(ChannelCount::MIN, sample_rate());
        // Silence keeps the mixer, and so the room, going between notes.
        piano.add(Zero::new(ChannelCount::MIN, sample_rate()));
        let clock = Arc::new(AtomicU64::new(0));
        let open = synth::OpenStrings::default();
        let bridge = synth::Sympathetic::new(CountSamples(notes, clock.clone()), open.clone());
        sink.mixer().add(Synthesised(
            Room::new(Soundboard::new(bridge)).map(synth::limit),
        ));
        Self {
            id,
            _sink: sink,
            piano,
            clock,
            planner: Planner::default(),
            metrics: default(),
            score_pool: Default::default(),
            live_pool: Default::default(),
            live: LiveKeys::default(),
            open,
        }
    }
}

struct AudioOutput {
    host: Host,
    next_check: Instant,
    stream: Option<Output>,
}

impl AudioOutput {
    fn refresh(&mut self) {
        let now = Instant::now();
        if now < self.next_check {
            return;
        }
        self.next_check = now + OUTPUT_CHECK_INTERVAL;

        let Some(device) = self.host.default_output_device() else {
            self.stream = None;
            return;
        };
        let id = device.id().ok();
        if self.stream.as_ref().is_some_and(|output| output.id == id) {
            return;
        }

        self.stream = None;
        match open_output(device) {
            Ok(stream) => {
                tracing::debug!(?id, "opened default audio output");
                self.stream = Some(Output::new(id, stream));
            }
            Err(error) => {
                tracing::debug!(%error, "could not open default audio output, will retry")
            }
        }
    }
}

pub(super) fn open_output(device: Device) -> Result<MixerDeviceSink, DeviceSinkError> {
    DeviceSinkBuilder::from_device(device.clone())?
        .with_buffer_size(BufferSize::Fixed(BUFFER_FRAMES))
        .open_stream()
        .or_else(|error| {
            tracing::debug!(%error, "low-latency audio unavailable, trying standard output");
            DeviceSinkBuilder::from_device(device)?.open_sink_or_fallback()
        })
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Instrument>()
        .init_resource::<OutputTiming>()
        .add_systems(
            Update,
            refresh_route.after(Phase::Input).before(Phase::Simulate),
        )
        .insert_non_send(AudioOutput {
            host: cpal::default_host(),
            next_check: Instant::now(),
            stream: None,
        })
        .add_systems(
            Update,
            (play_tones, play_live).chain().in_set(Phase::Present),
        );
}

fn play_tones(
    mut output: NonSendMut<AudioOutput>,
    instrument: Res<Instrument>,
    song: Res<ActiveSong>,
    transport: Res<Transport>,
    judge: Res<Judge>,
    click: Res<Metronome>,
    (offset, mut stats): (Res<OutputTiming>, ResMut<super::diagnostics::AudioStats>),
) {
    let Some(Output {
        piano,
        clock,
        planner,
        metrics,
        _sink,
        score_pool,
        ..
    }) = &mut output.stream
    else {
        *stats = default();
        return;
    };
    let config = _sink.config();
    stats.config = Some((*config.buffer_size(), config.sample_rate().get()));
    stats.attacks = Some(metrics.snapshot());
    stats.drift_ms = planner.drift_ms();
    planner.update(
        &song.0,
        &transport,
        &judge.0,
        *click,
        offset.0,
        clock.load(Ordering::Relaxed),
        |tone, start, active| {
            let Some(duration) = tone.duration else {
                return;
            };
            let voice = instrument.voice(
                tone.note,
                Seconds(duration.0.max(MIN_DURATION.0)),
                tone.velocity,
            );
            let scheduled =
                Scheduled::new(voice, clock.clone(), start, active).with_metrics(metrics.clone());
            piano.add(Synthesised(score_pool.start(scheduled)).amplify(VOLUME));
        },
    );
}

fn play_live(
    mut output: NonSendMut<AudioOutput>,
    instrument: Res<Instrument>,
    mut notes: MessageReader<NoteInput>,
    mut changes: MessageReader<PedalChange>,
    echo: Res<MidiEcho>,
    transport: Res<Transport>,
    song: Res<ActiveSong>,
) {
    let Some(Output {
        live,
        piano,
        open,
        live_pool,
        ..
    }) = &mut output.stream
    else {
        notes.clear();
        changes.clear();
        return;
    };
    if *echo == MidiEcho::Mute {
        live.silence(InputSource::Midi);
    }
    if song.is_changed() || transport.state != super::transport::PlayState::Playing {
        live.silence(InputSource::Autopilot);
    }
    // Keep exact CC64/key order even when one callback batch contains both.
    let mut pedals = changes.read().peekable();
    let mut midi_count = 0;
    for input in notes.read() {
        if input.source == InputSource::Midi {
            while let Some(change) = pedals.next_if(|p| p.after_notes <= midi_count) {
                live.pedal(change.pedal);
            }
            midi_count += 1;
        }
        match input.edge {
            KeyEdge::Down if echo.sounds(input.source) => {
                let voice = live.press_with(&instrument, input.source, input.note, input.velocity);
                piano.add(Synthesised(live_pool.start(voice)).amplify(VOLUME));
            }
            KeyEdge::Up => live.release(input.source, input.note),
            KeyEdge::Down => {}
        }
    }
    pedals.for_each(|change| live.pedal(change.pedal));
    live.update_dampers(open, *echo == MidiEcho::Mute);
}

fn refresh_route(
    mut output: NonSendMut<AudioOutput>,
    status: Res<super::input::MidiStatus>,
    routes: Option<Res<super::calibration::Routes>>,
    mut midi: ResMut<super::calibration::MidiOffset>,
    mut timing: ResMut<OutputTiming>,
    mut last: Local<Option<DeviceId>>,
) {
    output.refresh();
    let Some(routes) = routes else {
        return;
    };
    let id = output.stream.as_ref().and_then(|s| s.id.as_ref());
    if !routes.is_changed() && !status.is_changed() && last.as_ref() == id {
        return;
    }
    *last = id.cloned();
    let name = match &*status {
        super::input::MidiStatus::Connected(name) => Some(name.as_str()),
        _ => None,
    };
    let device = id.map(ToString::to_string);
    (*midi, timing.0) = routes.resolve(name.zip(device.as_deref()));
}
