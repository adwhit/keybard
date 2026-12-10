use std::time::Duration;

use keybard::pacing::FramePacer;

/// Frame times measured in the windowed app at 60 Hz: they average a
/// refresh but wander either side of it (and once arrive in a 30 + 3 pair),
/// though every frame is shown for exactly one refresh.
const MEASURED_MS: [f32; 40] = [
    14.1, 18.1, 17.5, 16.7, 15.0, 17.7, 19.2, 12.4, 18.8, 15.6, 17.8, 15.2, 17.1, 15.3, 24.2, 11.1,
    15.1, 16.3, 16.5, 17.7, 16.1, 15.6, 20.2, 17.4, 12.2, 18.9, 17.3, 17.7, 17.1, 16.0, 16.7, 15.8,
    15.4, 21.2, 12.7, 30.3, 2.6, 17.3, 14.5, 17.5,
];

const REFRESH: f32 = 1000.0 / 60.0;

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0
}

fn step(pacer: &mut FramePacer, raw_ms: f32) -> f32 {
    ms(pacer.step(Duration::from_secs_f32(raw_ms / 1000.0)))
}

#[test]
fn jittery_frames_each_advance_one_refresh() {
    let mut pacer = FramePacer::new();
    // Even the 30.3 ms frame: the 2.6 ms one after it shows the pair shared
    // two refreshes, so neither missed one.
    MEASURED_MS.iter().enumerate().for_each(|(i, &raw)| {
        let s = step(&mut pacer, raw);
        assert!(
            (s - REFRESH).abs() < 0.5,
            "frame {i}: {raw:.1} ms became {s:.2} ms"
        );
    });
}

#[test]
fn a_missed_refresh_is_made_up_unnoticeably() {
    let mut pacer = FramePacer::new();
    (0..30).for_each(|_| {
        step(&mut pacer, REFRESH);
    });
    let (mut real, mut paced) = (0.0, 0.0);
    (0..100).for_each(|i| {
        let raw = if i == 0 { 2.0 * REFRESH } else { REFRESH };
        let s = step(&mut pacer, raw);
        assert!((s - REFRESH).abs() < 0.5, "frame {i}: {s}");
        real += raw;
        paced += s;
    });
    assert!(
        (real - paced).abs() < 1.0,
        "caught up: {:.1} ms",
        real - paced
    );
}

#[test]
fn a_slow_machine_moves_on_two_refreshes_a_frame() {
    let mut pacer = FramePacer::new();
    let steps: Vec<f32> = (0..60).map(|_| step(&mut pacer, 2.0 * REFRESH)).collect();
    steps[5..]
        .iter()
        .for_each(|&s| assert!((s - 2.0 * REFRESH).abs() < 0.5, "{s}"));
}

#[test]
fn the_paced_clock_keeps_up_with_the_real_one() {
    let mut pacer = FramePacer::new();
    let (mut real, mut paced) = (0.0, 0.0);
    // Ten seconds of jitter, with a missed refresh now and then.
    (0..600).for_each(|i| {
        let raw = MEASURED_MS[i % MEASURED_MS.len()] + if i % 97 == 0 { REFRESH } else { 0.0 };
        real += raw;
        paced += step(&mut pacer, raw);
    });
    assert!(
        (real - paced).abs() < REFRESH,
        "drifted {:.1} ms from real time",
        paced - real
    );
}

#[test]
fn it_learns_the_display_rate() {
    let mut pacer = FramePacer::new();
    let refresh_120 = 1000.0 / 120.0;
    (0..600).for_each(|i| {
        step(
            &mut pacer,
            refresh_120 + if i % 2 == 0 { 1.5 } else { -1.5 },
        );
    });
    assert!(
        (ms(pacer.interval()) - refresh_120).abs() < 0.2,
        "{:?}",
        pacer.interval()
    );
    let s = step(&mut pacer, refresh_120 + 2.0);
    assert!((s - refresh_120).abs() < 0.3, "{s}");
}

#[test]
fn a_long_stall_is_taken_in_one_go() {
    let mut pacer = FramePacer::new();
    (0..30).for_each(|_| {
        step(&mut pacer, REFRESH);
    });
    let s = step(&mut pacer, 500.0);
    assert!((s - 500.0).abs() < 1.0, "{s}");
    let next = step(&mut pacer, REFRESH);
    assert!((next - REFRESH).abs() < 0.5, "{next}");
}
