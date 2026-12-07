//! What keeps the bass from sounding electronic: a rich spectrum, overtones
//! that each decay in their own way, strings that never sit perfectly
//! still, and the metallic "zing" of a wound string struck hard.

use super::*;

/// Strongest power in `low..high` Hz, scanning every `step` Hz.
fn loudest(samples: &[f32], low: f32, high: f32, step: f32) -> f32 {
    let steps = ((high - low) / step) as usize;
    (0..=steps)
        .map(|i| power_at(samples, low + i as f32 * step))
        .fold(0.0, f32::max)
}

/// The level of the strongest component within 3% of `hz`, in dB.
fn partial_level(samples: &[f32], hz: f32) -> f32 {
    10.0 * loudest(samples, hz * 0.995, hz * 1.03, 0.25).log10()
}

#[test]
fn a_mezzo_forte_bass_note_is_rich_not_a_sine() {
    let samples = render(36, 1.0);
    let c2 = key(36).frequency();
    let strike = centre(window(&samples, 5.0, 100.0), c2);
    assert!(strike > 4.0, "C2 strike centred on partial {strike}");
}

#[test]
fn bass_overtones_each_decay_their_own_way() {
    // Each partial meets the soundboard differently, so real decay rates
    // scatter around the trend instead of following it exactly.
    let samples = render(26, 3.0);
    let d1 = key(26).frequency();
    let rates: Vec<(f32, f32)> = (3..=12)
        .map(|k| {
            let hz = k as f32 * d1;
            let early = partial_level(window(&samples, 300.0, 500.0), hz);
            let late = partial_level(window(&samples, 1500.0, 1700.0), hz);
            (k as f32, (early - late) / 1.2)
        })
        .collect();
    let n = rates.len() as f32;
    let mean_k = rates.iter().map(|(k, _)| k).sum::<f32>() / n;
    let mean_r = rates.iter().map(|(_, r)| r).sum::<f32>() / n;
    let slope = rates
        .iter()
        .map(|(k, r)| (k - mean_k) * (r - mean_r))
        .sum::<f32>()
        / rates.iter().map(|(k, _)| (k - mean_k).powi(2)).sum::<f32>();
    let scatter: Vec<f32> = rates
        .iter()
        .map(|(k, r)| r - (mean_r + slope * (k - mean_k)))
        .collect();
    let spread = rms(&scatter);
    assert!(
        spread > 1.0,
        "decay rates scatter by {spread} dB/s: {rates:?}"
    );
}

#[test]
fn a_wound_bass_string_struck_hard_zings() {
    // Hard blows stretch the string lengthways, ringing its metallic
    // longitudinal modes far above the hammer's reach.
    let samples = render_at(21, 1.0, Velocity::new(120));
    let stretch = window(&samples, 20.0, 300.0);
    let body = loudest(stretch, 40.0, 500.0, 2.0);
    let zing = loudest(stretch, 1000.0, 2500.0, 2.0);
    let below = 10.0 * (zing / body).log10();
    assert!(below > -40.0, "1-2.5 kHz is {below} dB under the body");
}
