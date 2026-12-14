//! The modelled piano voice and the room. `measured` checks what was
//! ported from fitted and measured piano data, `soundboard` the body.

use keybard::dynamics::Velocity;
use keybard::music::MidiNote;
use keybard::song::Seconds;
mod measured;
mod soundboard;
mod texture;

use keybard::synth::{PianoVoice, RELEASE, ROOM_TAIL, Room, SAMPLE_RATE};

fn key(number: u8) -> MidiNote {
    MidiNote::new(number).unwrap()
}

fn render_at(number: u8, held: f32, velocity: Velocity) -> Vec<f32> {
    PianoVoice::new(key(number), Seconds(held), velocity).collect()
}

fn render(number: u8, held: f32) -> Vec<f32> {
    render_at(number, held, Velocity::DEFAULT)
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

fn ms(n: f32) -> usize {
    (n / 1000.0 * SAMPLE_RATE as f32) as usize
}

fn window(samples: &[f32], from_ms: f32, to_ms: f32) -> &[f32] {
    &samples[ms(from_ms)..ms(to_ms)]
}

fn db(ratio: f32) -> f32 {
    20.0 * ratio.log10()
}

/// How much of a window's energy is in its fast wiggles: the first
/// difference boosts high frequencies, so brighter sounds score higher.
fn brightness(samples: &[f32]) -> f32 {
    let diff: Vec<f32> = samples.windows(2).map(|w| w[1] - w[0]).collect();
    rms(&diff) / rms(samples)
}

/// The RMS frequency of a stretch, as a multiple of `fundamental`: where
/// the tone's energy sits, from how fast the waveform moves for its level.
fn centre(samples: &[f32], fundamental: f32) -> f32 {
    brightness(samples) * SAMPLE_RATE as f32 / std::f32::consts::TAU / fundamental
}

/// Power at one frequency (Goertzel), over a Hann-windowed stretch.
fn power_at(samples: &[f32], hz: f32) -> f32 {
    let n = samples.len() as f32;
    let coeff = 2.0 * (std::f32::consts::TAU * hz / SAMPLE_RATE as f32).cos();
    let (s1, s2) = samples
        .iter()
        .enumerate()
        .fold((0.0_f32, 0.0_f32), |(s1, s2), (i, x)| {
            let hann = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n).cos();
            (x * hann + coeff * s1 - s2, s1)
        });
    s1 * s1 + s2 * s2 - coeff * s1 * s2
}

#[test]
fn length_is_the_held_time_plus_release() {
    let samples = render(69, 0.5);
    let expected = ((0.5_f32 + RELEASE.0) * SAMPLE_RATE as f32).round() as usize;
    assert!(
        (samples.len() as i64 - expected as i64).abs() <= 1,
        "{}",
        samples.len()
    );
}

#[test]
fn starts_and_ends_silently_to_avoid_clicks() {
    [21, 60, 108].into_iter().for_each(|n| {
        let samples = render_at(n, 0.4, Velocity::new(127));
        assert!(samples[0].abs() < 1e-3, "{n} starts at {}", samples[0]);
        assert!(samples.last().unwrap().abs() < 1e-3, "{n} ends loud");
    });
    // No jump anywhere big enough to click (a high note's own waveform is
    // steep, so this holds for the middle and bass).
    [21, 60].into_iter().for_each(|n| {
        let max_step = render(n, 0.4)
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(max_step < 0.2, "{n}: max step {max_step}");
    });
}

#[test]
fn every_key_stays_within_full_scale_even_played_hard() {
    (21..=108).for_each(|n| {
        let peak = render_at(n, 0.15, Velocity::new(127))
            .iter()
            .map(|s| s.abs())
            .fold(0.0, f32::max);
        assert!(peak <= 1.0, "key {n} peaks at {peak}");
        assert!(peak > 0.1, "key {n} is too quiet: {peak}");
    });
}

#[test]
fn harder_notes_are_louder() {
    let level = |v: u8| rms(window(&render_at(60, 0.5, Velocity::new(v)), 10.0, 200.0));
    assert!(level(110) > 2.0 * level(40), "{} {}", level(110), level(40));
}

#[test]
fn harder_notes_are_brighter() {
    let bright = |v: u8| brightness(window(&render_at(60, 0.5, Velocity::new(v)), 20.0, 150.0));
    assert!(
        bright(120) > 1.2 * bright(30),
        "{} vs {}",
        bright(120),
        bright(30)
    );
}

#[test]
fn a_mezzo_forte_middle_c_is_warm_not_twangy() {
    // A felt hammer leaves most of the energy in the first few partials;
    // a plucked harpsichord string keeps far more up high.
    let samples = render(60, 1.0);
    let c4 = key(60).frequency();
    let early = centre(window(&samples, 5.0, 100.0), c4);
    let later = centre(window(&samples, 600.0, 900.0), c4);
    assert!(early < 2.5, "strike centred on partial {early}");
    assert!(later < 1.8, "ring centred on partial {later}");
}

#[test]
fn the_tone_mellows_as_it_rings() {
    let samples = render(60, 2.0);
    let early = brightness(window(&samples, 20.0, 120.0));
    let late = brightness(window(&samples, 1500.0, 1600.0));
    assert!(early > 1.2 * late, "{early} -> {late}");
}

#[test]
fn strikes_then_decays_like_a_struck_string() {
    let samples = render(60, 1.5);
    let early = rms(window(&samples, 10.0, 60.0));
    let middle = rms(window(&samples, 600.0, 650.0));
    let late = rms(window(&samples, 1400.0, 1450.0));
    assert!(early > middle && middle > late, "{early} {middle} {late}");
    assert!(late > 0.0, "still ringing while held");
}

#[test]
fn decay_is_fast_at_first_then_slow() {
    // Unison strings and the bridge share energy: an early drop, then a
    // long quiet "aftersound".
    let samples = render(60, 4.0);
    let level = |at: f32| rms(window(&samples, at, at + 100.0));
    let early = db(level(100.0) / level(600.0)) / 0.5;
    let late = db(level(2500.0) / level(3000.0)) / 0.5;
    assert!(early > 2.0 * late, "early {early} dB/s, late {late} dB/s");
    assert!(late > 0.0, "still fading");
}

#[test]
fn high_notes_die_away_faster_than_low_ones() {
    let fade = |n: u8| {
        let s = render(n, 1.0);
        rms(window(&s, 800.0, 850.0)) / rms(window(&s, 10.0, 60.0))
    };
    assert!(fade(84) < fade(48));
}

#[test]
fn upper_partials_are_stretched_sharp() {
    // A stiff string's overtones sit above whole-number multiples: the
    // 12th partial of A1 (55 Hz) rings sharp of 660 Hz.
    let samples = render(33, 2.0);
    let stretch = window(&samples, 50.0, 1050.0);
    let peak = (6500..7200)
        .map(|tenth| tenth as f32 / 10.0)
        .max_by(|a, b| power_at(stretch, *a).total_cmp(&power_at(stretch, *b)))
        .unwrap();
    let cents = 1200.0 * (peak / 660.0).log2();
    assert!(cents > 5.0, "12th partial at {peak} Hz ({cents} cents)");
}

#[test]
fn letting_go_damps_the_string() {
    let damped = render(60, 0.3);
    let held = render(60, 1.0);
    let after = |s: &[f32]| rms(window(s, 450.0, 500.0));
    assert!(
        after(&damped) < 0.1 * after(&held),
        "{} vs {}",
        after(&damped),
        after(&held)
    );
}

#[test]
fn the_top_keys_have_no_dampers() {
    let damped = render(100, 0.3);
    let held = render(100, 1.0);
    let after = |s: &[f32]| rms(window(s, 450.0, 500.0));
    assert!(
        after(&damped) > 0.5 * after(&held),
        "{} vs {}",
        after(&damped),
        after(&held)
    );
}

#[test]
fn sounds_at_the_requested_pitch() {
    // The fundamental period is the lag where the waveform best matches
    // itself (harmonics add wiggles, so zero crossings would mislead).
    let samples = render(57, 1.0);
    let window = window(&samples, 100.0, 300.0);
    let correlation =
        |lag: usize| -> f32 { window.iter().zip(&window[lag..]).map(|(a, b)| a * b).sum() };
    let best_lag = (100..400)
        .max_by(|a, b| correlation(*a).total_cmp(&correlation(*b)))
        .unwrap();
    let hz = SAMPLE_RATE as f32 / best_lag as f32;
    assert!((hz - 220.0).abs() < 3.0, "measured {hz} Hz");
}

#[test]
fn is_deterministic() {
    assert_eq!(render(64, 0.2), render(64, 0.2));
}

#[test]
fn the_room_rings_on_after_the_sound_stops() {
    // A note cut off dead, so anything after it is the room.
    let dry: Vec<f32> = render(60, 2.0).into_iter().take(ms(300.0)).collect();
    let wet: Vec<f32> = Room::new(dry.clone().into_iter()).collect();
    let expected = dry.len() + ms(ROOM_TAIL.0 * 1000.0);
    assert!(
        (wet.len() as i64 - expected as i64).abs() <= 1,
        "{}",
        wet.len()
    );
    let level = rms(window(&dry, 100.0, 300.0));
    let tail = rms(window(&wet, 320.0, 500.0));
    assert!(tail > 0.02 * level, "reverberates: {tail} after {level}");
    assert!(tail < 0.5 * level, "but quietly: {tail} after {level}");
    assert!(wet.last().unwrap().abs() < 1e-4, "and fades out");
}

#[test]
fn the_room_keeps_the_direct_sound() {
    let dry = render(60, 0.2);
    let wet: Vec<f32> = Room::new(dry.clone().into_iter()).collect();
    // Before the first reflection arrives, it's just the piano.
    dry.iter()
        .zip(&wet)
        .take(ms(15.0))
        .for_each(|(d, w)| assert!((d - w).abs() < 1e-6));
}

#[test]
fn a_silent_room_stays_silent() {
    let quiet: Vec<f32> = Room::new(std::iter::repeat_n(0.0, 4800)).collect();
    assert!(quiet.iter().all(|s| *s == 0.0));
}

#[test]
fn open_strings_resonate_selectively_and_stop_when_damped() {
    use keybard::synth::{OpenStrings, Sympathetic};
    let ring = |note: u8, damp: bool| {
        let strings = OpenStrings::default();
        strings.set([key(note)], false);
        let drive = (0..9600)
            .map(|i| (std::f32::consts::TAU * 440. * i as f32 / SAMPLE_RATE as f32).sin() * 0.25);
        let mut sound =
            Sympathetic::new(drive.chain(std::iter::repeat_n(0., 9600)), strings.clone());
        sound.by_ref().take(9600).for_each(drop);
        if damp {
            strings.set([], false);
        }
        rms(&sound.skip(4800).collect::<Vec<_>>())
    };
    let tuned = ring(69, false);
    assert!(tuned > 0.0001);
    assert!(tuned > 10. * ring(70, false));
    assert!(tuned > 100. * ring(69, true));
}
