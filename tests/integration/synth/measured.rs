//! Behaviour ported from data fitted to, or measured from, real pianos:
//! Rigaud's inharmonicity and stretched tuning (as fitted in DDSP-Piano),
//! how many strings each key has, and the Faust-STK piano's per-key decay
//! and damper tables.

use super::*;

/// The strongest frequency between `low` and `high` Hz, to 0.05 Hz.
fn peak_between(samples: &[f32], low: f32, high: f32) -> f32 {
    let steps = ((high - low) / 0.05) as usize;
    (0..=steps)
        .map(|i| low + i as f32 * 0.05)
        .max_by(|a, b| power_at(samples, *a).total_cmp(&power_at(samples, *b)))
        .unwrap()
}

fn cents(hz: f32, reference: f32) -> f32 {
    1200.0 * (hz / reference).log2()
}

/// How much one partial's level wobbles (beats) around a steady decay, in
/// dB: its level in overlapping 200 ms windows from 1 s to 4 s, against the
/// best straight line through them.
fn wobble(samples: &[f32], hz: f32) -> f32 {
    let levels: Vec<(f32, f32)> = (0..)
        .map(|i| 1000.0 + 100.0 * i as f32)
        .take_while(|at| at + 200.0 <= 4000.0)
        .map(|at| (at, db(power_at(window(samples, at, at + 200.0), hz).sqrt())))
        .collect();
    let n = levels.len() as f32;
    let mean_x = levels.iter().map(|(x, _)| x).sum::<f32>() / n;
    let mean_y = levels.iter().map(|(_, y)| y).sum::<f32>() / n;
    let slope = levels
        .iter()
        .map(|(x, y)| (x - mean_x) * (y - mean_y))
        .sum::<f32>()
        / levels
            .iter()
            .map(|(x, _)| (x - mean_x).powi(2))
            .sum::<f32>();
    let off_line: Vec<f32> = levels
        .iter()
        .map(|(x, y)| y - (mean_y + slope * (x - mean_x)))
        .collect();
    rms(&off_line)
}

#[test]
fn the_treble_is_tuned_sharp_like_a_real_piano() {
    // Pianos are tuned "stretched" so octaves beat less against stiff
    // strings' sharp overtones: the top C sits tens of cents sharp.
    let c8 = key(108).frequency();
    let samples = render(108, 1.0);
    let heard = peak_between(window(&samples, 20.0, 520.0), c8, c8 * 1.05);
    assert!(cents(heard, c8) > 20.0, "C8 at {heard} Hz");
}

#[test]
fn concert_a_stays_at_440() {
    let samples = render(69, 2.0);
    let heard = peak_between(window(&samples, 100.0, 1600.0), 435.0, 445.0);
    assert!(cents(heard, 440.0).abs() < 2.0, "A4 at {heard} Hz");
}

#[test]
fn even_the_lowest_strings_are_stiff() {
    // Wound bass strings still stretch: A0's 10th partial rings well sharp
    // of 275 Hz. (Its 8th is silent: the hammer strikes at that node.)
    let samples = render(21, 2.0);
    let heard = peak_between(window(&samples, 50.0, 1550.0), 272.0, 290.0);
    assert!(
        cents(heard, 275.0) > 20.0,
        "10th partial of A0 at {heard} Hz"
    );
}

#[test]
fn single_bass_strings_ring_smoothly_but_unisons_shimmer() {
    // The lowest keys have one string each, swinging in two planes a hair
    // apart: they move, but slowly. From the tenor up two or three strings
    // a little further apart beat more.
    let third = |n: u8| wobble(&render(n, 4.0), 3.0 * key(n).frequency());
    let single = third(26);
    let unison = third(64);
    assert!(
        single < unison / 2.0,
        "D1 wobbles {single} dB, E4 {unison} dB"
    );
    assert!(unison > 1.0, "E4 wobbles {unison} dB");
}

#[test]
fn bass_dampers_take_longer_than_middle_ones() {
    // Heavy bass strings shrug off the felt: a released low note fades,
    // a released middle note stops.
    let after_release = |n: u8| {
        let damped = render(n, 0.3);
        let held = render(n, 1.0);
        rms(window(&damped, 400.0, 450.0)) / rms(window(&held, 400.0, 450.0))
    };
    assert!(
        after_release(28) > 3.0 * after_release(60),
        "{} vs {}",
        after_release(28),
        after_release(60)
    );
}

#[test]
fn the_treble_keeps_its_overtones() {
    // Lighter, harder treble hammers still excite overtones; without them
    // the top of the piano sounds muffled, like sine tones.
    let samples = render(84, 1.0);
    let c6 = key(84).frequency();
    let strike = centre(window(&samples, 5.0, 100.0), c6);
    assert!(strike > 1.2, "C6 strike centred on partial {strike}");
}

#[test]
fn middle_c_rings_on_for_seconds() {
    // The aftersound of coupled unison strings outlasts any one string's
    // own decay: a held middle C is still clearly ringing seconds later.
    let samples = render(60, 3.0);
    let level = |at: f32| rms(window(&samples, at, at + 100.0));
    let fall = db(level(1000.0) / level(2500.0));
    assert!(fall < 10.0, "fell {fall} dB from 1 s to 2.5 s");
}
