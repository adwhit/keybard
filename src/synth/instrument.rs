//! Preload a user's numbered WAV files before opening the audio device.
//! Every note owns only a cursor and a shared reference to its recording.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{PianoVoice, RELEASE, SAMPLE_RATE, samples_in};
use crate::dynamics::Velocity;
use crate::music::MidiNote;
use crate::song::Seconds;
use bevy::prelude::Resource;
use thiserror::Error;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Preset {
    #[default]
    Grand,
    Mellow,
    Bright,
}

#[derive(Debug, Error)]
pub enum SampleError {
    #[error("cannot list samples in {0}: {1}")]
    Directory(PathBuf, #[source] std::io::Error),
    #[error("no MIDI-numbered WAV files (such as 60.wav) in {0}")]
    Empty(PathBuf),
    #[error("cannot decode {0}: {1}")]
    Decode(PathBuf, #[source] hound::Error),
    #[error("invalid sample {0}. Use a nonempty mono or stereo PCM/float WAV, 8–192 kHz")]
    Invalid(PathBuf),
    #[error("duplicate sample for MIDI note {0}")]
    Duplicate(u8),
    #[error("decoded sample bank exceeds 512 MiB")]
    TooLarge,
}

struct Recording {
    frames: Arc<[f32]>,
    rate: u32,
}

impl Recording {
    fn read(path: &Path, remaining: &mut usize) -> Result<Self, SampleError> {
        let decode = |error| SampleError::Decode(path.to_owned(), error);
        let mut reader = hound::WavReader::open(path).map_err(decode)?;
        let spec = reader.spec();
        if !(1..=2).contains(&spec.channels)
            || !(8000..=192000).contains(&spec.sample_rate)
            || reader.duration() == 0
        {
            return Err(SampleError::Invalid(path.to_owned()));
        }
        let len = reader.duration() as usize;
        *remaining = remaining.checked_sub(len).ok_or(SampleError::TooLarge)?;
        let scale = 2f32.powi(i32::from(spec.bits_per_sample) - 1);
        let mut frames = Vec::with_capacity(len);
        let mut sample = || {
            match spec.sample_format {
                hound::SampleFormat::Float => reader.samples::<f32>().next(),
                hound::SampleFormat::Int => reader
                    .samples::<i32>()
                    .next()
                    .map(|v| v.map(|s| s as f32 / scale)),
            }
            .ok_or_else(|| SampleError::Invalid(path.to_owned()))?
            .map_err(decode)
        };
        for _ in 0..len {
            let left = sample()?;
            let value = if spec.channels == 2 {
                (left + sample()?) * 0.5
            } else {
                left
            };
            if !value.is_finite() {
                return Err(SampleError::Invalid(path.to_owned()));
            }
            frames.push(value.clamp(-1., 1.));
        }
        Ok(Self {
            frames: frames.into(),
            rate: spec.sample_rate,
        })
    }
}

#[derive(Resource, Default)]
pub struct Instrument {
    preset: Preset,
    samples: BTreeMap<MidiNote, Recording>,
}

impl Instrument {
    pub fn new(preset: Preset) -> Self {
        Self {
            preset,
            ..Self::default()
        }
    }

    pub fn load(preset: Preset, folder: &Path) -> Result<Self, SampleError> {
        let mut bank = Self::new(preset);
        let mut remaining = 512 * 1024 * 1024 / size_of::<f32>();
        let directory = |e| SampleError::Directory(folder.to_owned(), e);
        for entry in std::fs::read_dir(folder).map_err(directory)? {
            let path = entry.map_err(directory)?.path();
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
            {
                continue;
            }
            let Some(note) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse::<u8>().ok())
                .and_then(|n| MidiNote::new(n).ok())
            else {
                continue;
            };
            if bank.samples.contains_key(&note) {
                return Err(SampleError::Duplicate(note.value()));
            }
            bank.samples
                .insert(note, Recording::read(&path, &mut remaining)?);
        }
        if bank.samples.is_empty() {
            return Err(SampleError::Empty(folder.to_owned()));
        }
        tracing::info!(count=bank.samples.len(),dir=%folder.display(),"loaded piano samples");
        Ok(bank)
    }

    pub fn voice(&self, note: MidiNote, held: Seconds, velocity: Velocity) -> Voice {
        let nearest = self
            .samples
            .iter()
            .min_by_key(|(key, _)| key.value().abs_diff(note.value()))
            .filter(|(key, _)| key.value().abs_diff(note.value()) <= 6);
        let source = match nearest {
            Some((root, recording)) => {
                let step = f64::from(recording.rate) / f64::from(SAMPLE_RATE)
                    * f64::from(note.frequency())
                    / f64::from(root.frequency());
                let end = (recording.frames.len() as f64 / step).ceil() as u32;
                Source::Recorded(SampleVoice {
                    frames: recording.frames.clone(),
                    step,
                    end,
                    cursor: 0,
                    held: samples_in(held),
                    gain: velocity.gain(),
                })
            }
            None => Source::Model(PianoVoice::new(note, held, velocity)),
        };
        Voice {
            source,
            preset: self.preset,
            low: 0.,
        }
    }
}

struct SampleVoice {
    frames: Arc<[f32]>,
    step: f64,
    end: u32,
    cursor: u32,
    held: u32,
    gain: f32,
}

impl Iterator for SampleVoice {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let end = self.end.min(self.held.saturating_add(samples_in(RELEASE)));
        if self.cursor >= end {
            return None;
        }
        let position = f64::from(self.cursor) * self.step;
        let i = position as usize;
        let first = *self.frames.get(i)?;
        let second = self.frames.get(i + 1).copied().unwrap_or(first);
        let value = first + (second - first) * position.fract() as f32;
        let edge = (self.cursor.min(end - self.cursor) as f32 / 96.).min(1.);
        let release =
            1. - self.cursor.saturating_sub(self.held) as f32 / samples_in(RELEASE) as f32;
        self.cursor += 1;
        Some(value * self.gain * edge * release.powi(3))
    }
}

enum Source {
    Model(PianoVoice),
    Recorded(SampleVoice),
}

pub struct Voice {
    source: Source,
    preset: Preset,
    low: f32,
}
impl Voice {
    pub(crate) fn release_now(&mut self) {
        match &mut self.source {
            Source::Model(voice) => voice.release_now(),
            Source::Recorded(voice) => {
                voice.held = voice.cursor.max(SAMPLE_RATE / 100).min(voice.held)
            }
        }
    }
}
impl Iterator for Voice {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let dry = match &mut self.source {
            Source::Model(v) => v.next()?,
            Source::Recorded(v) => v.next()?,
        };
        // One-pole tone control, no block buffering or look-ahead.
        self.low += 0.16 * (dry - self.low);
        Some(match self.preset {
            Preset::Grand => dry,
            Preset::Mellow => 0.8 * self.low + 0.2 * dry,
            Preset::Bright => dry + 0.4 * (dry - self.low),
        })
    }
}
