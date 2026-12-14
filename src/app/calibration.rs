//! Tap along to a sample-spaced click track. The estimate includes the player's
//! timing bias as well as the MIDI and audio paths.
use std::time::{Duration, Instant};

use crate::midi_port::{MidiClock, PortChoice, select_port};
use crate::synth::SAMPLE_RATE;
use bevy::prelude::Resource;
use keybard_clock::OutputOffset;
use rodio::buffer::SamplesBuffer;
use rodio::cpal::{
    self,
    traits::{DeviceTrait, HostTrait},
};
use rodio::{ChannelCount, SampleRate};
use thiserror::Error;

const PERIOD_MS: i32 = 600;
const WARMUP: i32 = 4;
const TAPS: i32 = 16;

#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiOffset(i16);

impl MidiOffset {
    pub fn new(ms: i16) -> Option<Self> {
        (-150..=150).contains(&ms).then_some(Self(ms))
    }

    pub fn milliseconds(self) -> i16 {
        self.0
    }

    /// One tap per beat. Ignore warm-up, flams and isolated outliers.
    pub fn estimate(taps: impl IntoIterator<Item = i32>) -> Result<Self, CalibrationError> {
        Self::estimate_with_output(taps, OutputOffset::default())
    }

    /// The test clicks play directly. Account for any advance the player
    /// will already apply to accompaniment before correcting input.
    pub fn estimate_with_output(
        taps: impl IntoIterator<Item = i32>,
        output: OutputOffset,
    ) -> Result<Self, CalibrationError> {
        TapReport::measure(taps).offset(output)
    }
}

#[derive(Debug, Default)]
pub struct TapReport {
    pub median_ms: Option<i32>,
    pub mad_ms: Option<i32>,
    pub recorded: usize,
    pub duplicates: usize,
    pub outliers: usize,
}

fn median(values: &mut [i32]) -> Option<i32> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    Some((values[values.len() / 2] + values[(values.len() - 1) / 2]) / 2)
}

impl TapReport {
    pub fn measure(taps: impl IntoIterator<Item = i32>) -> Self {
        let mut duplicates = 0;
        let mut beats = [None; TAPS as usize];
        for t in taps {
            if !(0..(WARMUP + TAPS + 1) * PERIOD_MS).contains(&t) {
                continue;
            }
            let beat = (t + PERIOD_MS / 2) / PERIOD_MS;
            if let Some(slot) = beats.get_mut((beat - WARMUP) as usize) {
                if slot.is_some() {
                    duplicates += 1;
                } else {
                    *slot = Some(t - beat * PERIOD_MS);
                }
            }
        }
        let mut offsets: Vec<_> = beats.into_iter().flatten().collect();
        let median_ms = median(&mut offsets);
        let mut deviations = offsets
            .iter()
            .map(|t| (t - median_ms.unwrap_or_default()).abs())
            .collect::<Vec<_>>();
        Self {
            median_ms,
            mad_ms: median(&mut deviations),
            recorded: offsets.len(),
            duplicates,
            outliers: deviations.iter().filter(|&&d| d > 50).count(),
        }
    }

    pub fn offset(&self, output: OutputOffset) -> Result<MidiOffset, CalibrationError> {
        if self.recorded < 10 {
            return Err(CalibrationError::TooFew);
        }
        if self.outliers * 4 > self.recorded {
            return Err(CalibrationError::Uneven);
        }
        MidiOffset::new(
            self.median_ms.ok_or(CalibrationError::TooFew)? as i16 - output.milliseconds(),
        )
        .ok_or(CalibrationError::Range)
    }
}

#[derive(Error, Debug)]
pub enum CalibrationError {
    #[error("No matching MIDI keyboard. Check --list-midi-ports.")]
    Keyboard,
    #[error("Could not save calibration: {0}")]
    Save(#[from] std::io::Error),
    #[error("Unable to open the default audio device.")]
    Audio,
    #[error("Too few taps. Play a separate note with at least ten of the sixteen clicks.")]
    TooFew,
    #[error("Timing varied too much. Try again with a steady pulse.")]
    Uneven,
    #[error("The measured offset exceeds 150 ms. Check your audio route and retry.")]
    Range,
}

fn clicks() -> SamplesBuffer {
    let period = SAMPLE_RATE as usize * PERIOD_MS as usize / 1000;
    let samples = (0..(WARMUP + TAPS) as usize * period)
        .map(|i| {
            let t = (i % period) as f32 / SAMPLE_RATE as f32;
            let frequency = if i / period < WARMUP as usize {
                660.
            } else {
                990.
            };
            if t < 0.04 {
                0.16 * (std::f32::consts::TAU * frequency * t).sin() * (-110. * t).exp()
            } else {
                0.
            }
        })
        .collect::<Vec<_>>();
    SamplesBuffer::new(
        ChannelCount::MIN,
        SampleRate::new(SAMPLE_RATE).expect("positive sample rate"),
        samples,
    )
}

pub fn run(
    saves: &crate::saves::Saves,
    choice: &PortChoice,
    output: OutputOffset,
) -> Result<MidiOffset, CalibrationError> {
    let input =
        midir::MidiInput::new("keybard-calibration").map_err(|_| CalibrationError::Keyboard)?;
    let ports = input.ports();
    let names = ports
        .iter()
        .map(|p| input.port_name(p).unwrap_or_default())
        .collect::<Vec<_>>();
    let index = select_port(&names, choice).ok_or(CalibrationError::Keyboard)?;
    let device = cpal::default_host()
        .default_output_device()
        .ok_or(CalibrationError::Audio)?;
    let device_id = device.id().ok();
    let sink = super::audio::open_output(device).map_err(|_| CalibrationError::Audio)?;
    let (tx, rx) = crossbeam_channel::bounded(128);
    let connection = input
        .connect(
            &ports[index],
            "keybard-calibration",
            move |stamp, bytes, clock| {
                if matches!(bytes,[status,_,velocity,..] if status&0xf0==0x90 && *velocity>0) {
                    let _ = tx.try_send(clock.instant(stamp, Instant::now()));
                }
            },
            MidiClock::default(),
        )
        .map_err(|_| CalibrationError::Keyboard)?;
    let track = clicks();
    println!(
        "Using {}. Listen to four low clicks, then tap any single key with each of the sixteen higher clicks.",
        names[index]
    );
    std::thread::sleep(Duration::from_secs(2));
    let start = Instant::now();
    sink.mixer().add(track);
    std::thread::sleep(Duration::from_millis(((WARMUP + TAPS) * PERIOD_MS) as u64));
    connection.close();
    let report = TapReport::measure(
        rx.try_iter()
            .filter_map(|at| at.checked_duration_since(start))
            .map(|d| d.as_millis() as i32),
    );
    let result = report.offset(output);
    let show = |v: Option<i32>| v.map_or_else(|| "—".to_string(), |n| format!("{n} ms"));
    println!(
        "Median {} · median absolute deviation {} · {} missing · {} duplicate · {} outlier · {}",
        show(report.median_ms),
        show(report.mad_ms),
        TAPS as usize - report.recorded,
        report.duplicates,
        report.outliers,
        if result.is_ok() {
            "reliable"
        } else {
            "unreliable"
        }
    );
    let offset = result?;
    if let Some(id) = device_id
        && !names[index].is_empty()
        && saves.store_offsets(&names[index], &id.to_string(), offset, output)?
    {
        println!("Saved for this keyboard and audio output.");
    } else {
        println!("No persistent route available. Use the flags below.");
    }
    Ok(offset)
}

#[derive(Resource)]
pub struct Routes {
    pub saves: crate::saves::Saves,
    pub midi: Option<MidiOffset>,
    pub output: Option<OutputOffset>,
}

impl Routes {
    pub fn resolve(&self, pair: Option<(&str, &str)>) -> (MidiOffset, OutputOffset) {
        let saved = pair.and_then(|(name, id)| self.saves.offsets(name, id));
        let output = self.output.or(saved.map(|(_, o)| o)).unwrap_or_default();
        let midi = self
            .midi
            .or_else(|| {
                saved.and_then(|(m, o)| {
                    MidiOffset::new(m.milliseconds() + o.milliseconds() - output.milliseconds())
                })
            })
            .unwrap_or_default();
        (midi, output)
    }
}
