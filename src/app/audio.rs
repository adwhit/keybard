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

use super::Phase;
use crate::dynamics::Velocity;
use crate::music::MidiNote;
use crate::song::Seconds;
use crate::synth::{self, PianoVoice, Room, Soundboard};

/// Request to sound a note.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlayTone {
    pub note: MidiNote,
    pub duration: Seconds,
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
}

impl Output {
    fn new(id: Option<DeviceId>, sink: MixerDeviceSink) -> Self {
        let (piano, notes): (Mixer, MixerSource) =
            rodio::mixer::mixer(ChannelCount::MIN, sample_rate());
        // Silence keeps the mixer, and so the room, going between notes.
        piano.add(Zero::new(ChannelCount::MIN, sample_rate()));
        sink.mixer()
            .add(Synthesised(Room::new(Soundboard::new(notes))));
        Self {
            id,
            _sink: sink,
            piano,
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

fn open_output(device: Device) -> Result<MixerDeviceSink, DeviceSinkError> {
    DeviceSinkBuilder::from_device(device.clone())?
        .with_buffer_size(BufferSize::Fixed(BUFFER_FRAMES))
        .open_stream()
        .or_else(|error| {
            tracing::debug!(%error, "low-latency audio unavailable, trying standard output");
            DeviceSinkBuilder::from_device(device)?.open_sink_or_fallback()
        })
}

pub fn plugin(app: &mut App) {
    app.insert_non_send(AudioOutput {
        host: cpal::default_host(),
        next_check: Instant::now(),
        stream: None,
    })
    .add_systems(Update, play_tones.in_set(Phase::Present));
}

fn play_tones(mut requests: MessageReader<PlayTone>, mut output: NonSendMut<AudioOutput>) {
    output.refresh();
    let Some(Output { piano, .. }) = &output.stream else {
        requests.clear();
        return;
    };
    requests.read().for_each(|tone| {
        let held = Seconds(tone.duration.0.max(MIN_DURATION.0));
        let voice = Synthesised(PianoVoice::new(tone.note, held, tone.velocity));
        piano.add(voice.amplify(VOLUME));
    });
}
