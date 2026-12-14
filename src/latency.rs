//! Isolated trigger / response pairs captured on the same recorder clock.
use hound::{SampleFormat, WavReader};
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("Cannot read WAV: {0}")]
    Read(#[from] hound::Error),
    #[error("Use a stereo WAV with a left trigger and right response.")]
    Format,
    #[error(
        "No isolated pairs detected. Leave 100 ms of quiet before each trigger and check both channels."
    )]
    Empty,
}

#[derive(Debug)]
pub struct Report {
    pub pairs: usize,
    pub rejected: usize,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
}

pub fn analyse(path: &Path) -> Result<Report, Error> {
    let mut wav = WavReader::open(path)?;
    let spec = wav.spec();
    if spec.channels != 2
        || spec.sample_rate < 1000
        || spec.bits_per_sample == 0
        || spec.bits_per_sample > 32
    {
        return Err(Error::Format);
    }
    let rate = u64::from(spec.sample_rate);
    let scale = 2f32.powi(i32::from(spec.bits_per_sample) - 1);
    match spec.sample_format {
        SampleFormat::Float => measure(rate, wav.samples::<f32>()),
        SampleFormat::Int => measure(
            rate,
            wav.samples::<i32>()
                .map(|sample| sample.map(|v| v as f32 / scale)),
        ),
    }
}

fn measure(
    rate: u64,
    mut samples: impl Iterator<Item = Result<f32, hound::Error>>,
) -> Result<Report, Error> {
    let mut quiet = [0u64; 2];
    let mut pending = None;
    let mut rejected = 0;
    let mut delays = Vec::new();
    let mut frame = 0u64;
    while let Some(left) = samples.next() {
        let right = samples.next().ok_or(Error::Format)??;
        let values = [left?, right];
        if !values.iter().all(|v| v.is_finite()) {
            return Err(Error::Format);
        }
        let high = values.map(|v| v.abs() >= 0.02);
        if pending.is_some_and(|start| frame - start > rate / 4) {
            rejected += 1;
            pending = None;
        }
        if high[0] && quiet[0] >= rate / 10 {
            if pending.take().is_some() {
                rejected += 1;
            }
            if quiet[1] >= rate / 10 {
                pending = Some(frame);
            } else {
                rejected += 1;
            }
        }
        if high[1]
            && let Some(start) = pending.take()
        {
            delays.push((frame - start) as f64 * 1000. / rate as f64);
        }
        for (quiet, high) in quiet.iter_mut().zip(high) {
            *quiet = if high { 0 } else { *quiet + 1 };
        }
        frame += 1;
    }
    rejected += usize::from(pending.is_some());
    delays.sort_unstable_by(f64::total_cmp);
    let pairs = delays.len();
    if pairs == 0 {
        return Err(Error::Empty);
    }
    let percentile = |p: usize| delays[(p * pairs).div_ceil(100) - 1];
    Ok(Report {
        pairs,
        rejected,
        median_ms: (delays[pairs / 2] + delays[(pairs - 1) / 2]) / 2.,
        p95_ms: percentile(95),
        p99_ms: percentile(99),
    })
}
