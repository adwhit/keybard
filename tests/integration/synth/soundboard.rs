//! The soundboard: the wooden body every string drives, which colours the
//! sound with a dense, short-lived resonance.

use keybard::synth::Soundboard;

use super::*;

fn impulse(seconds: f32) -> Vec<f32> {
    std::iter::once(1.0)
        .chain(std::iter::repeat_n(0.0, ms(seconds * 1000.0)))
        .collect()
}

/// What the body adds on top of what goes in.
fn body_of(dry: &[f32]) -> Vec<f32> {
    Soundboard::new(dry.iter().copied())
        .zip(dry)
        .map(|(out, d)| out - d)
        .collect()
}

#[test]
fn a_tap_rings_briefly_in_the_wood() {
    let body = body_of(&impulse(0.8));
    let early = rms(window(&body, 20.0, 70.0));
    let middle = rms(window(&body, 100.0, 150.0));
    let late = rms(window(&body, 400.0, 450.0));
    assert!(middle > 0.0 && middle < early, "{early} {middle}");
    assert!(db(early / late) > 15.0, "dies away: {early} -> {late}");
}

#[test]
fn the_body_colours_rather_than_drowns_the_strings() {
    let dry = render(60, 0.6);
    let body = body_of(&dry);
    let ratio = rms(&body) / rms(&dry);
    assert!(
        ratio > 0.05 && ratio < 0.6,
        "body at {ratio} of the strings"
    );
}

#[test]
fn the_soundboard_passes_every_sample_through() {
    let dry = render(60, 0.2);
    assert_eq!(Soundboard::new(dry.iter().copied()).count(), dry.len());
}

#[test]
fn a_silent_soundboard_stays_silent() {
    assert!(
        Soundboard::new(std::iter::repeat_n(0.0, 4800)).all(|s| s == 0.0),
        "no self-noise"
    );
}
