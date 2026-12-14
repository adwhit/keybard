use std::time::Duration;

use keybard_clock::pacing::FramePacer;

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

/// Frame times from a real launch at 60 Hz: the window appears after a long
/// stall, a burst of frames fills the swapchain, then the usual cadence.
const LAUNCH_MS: [f32; 21] = [
    517.9, 58.0, 6.9, 32.8, 2.5, 2.8, 2.2, 1.6, 1.8, 4.1, 5.3, 1.8, 8.2, 3.7, 7.9, 7.8, 9.2, 37.5,
    3.2, 33.0, 14.9,
];

#[test]
fn told_the_display_rate_the_launch_burst_cant_throw_it() {
    let mut pacer = FramePacer::new();
    pacer.know_refresh(Duration::from_secs_f32(REFRESH / 1000.0));
    LAUNCH_MS.iter().for_each(|&raw| {
        step(&mut pacer, raw);
    });
    // Learning from that burst once made frames step 13.5 ms, then a
    // double step every so often to catch up: notes crept, then jumped.
    (0..5)
        .flat_map(|_| MEASURED_MS)
        .enumerate()
        .for_each(|(i, raw)| {
            let s = step(&mut pacer, raw);
            assert!(
                (s - REFRESH).abs() < 0.5,
                "frame {i} after launch: {raw:.1} ms became {s:.2} ms"
            );
        });
    assert!((ms(pacer.interval()) - REFRESH).abs() < 1e-3);
}

#[test]
fn a_known_rate_can_change_when_the_window_moves_screens() {
    let mut pacer = FramePacer::new();
    pacer.know_refresh(Duration::from_secs_f32(REFRESH / 1000.0));
    let refresh_120 = 1000.0 / 120.0;
    pacer.know_refresh(Duration::from_secs_f32(refresh_120 / 1000.0));
    (0..30).for_each(|_| {
        step(&mut pacer, refresh_120);
    });
    let s = step(&mut pacer, refresh_120 + 1.0);
    assert!((s - refresh_120).abs() < 0.3, "{s}");
}

#[test]
fn extra_redraws_cannot_double_song_speed() {
    let mut pacer = FramePacer::new();
    pacer.know_refresh(Duration::from_secs_f64(1. / 60.));
    // A 120 Hz window can report its monitor's nominal 60 Hz rate.
    let raw = Duration::from_secs_f64(1. / 120.);
    let total: Duration = (0..1200).map(|_| pacer.step(raw)).sum();
    assert!(
        (total.as_secs_f64() - 10.).abs() < 0.017,
        "advanced {total:?}"
    );
}

#[test]
fn repeated_redraw_bursts_do_not_forgive_time_debt() {
    let mut pacer = FramePacer::new();
    pacer.know_refresh(Duration::from_secs_f64(1. / 60.));
    let mut total = Duration::ZERO;
    for _ in 0..60 {
        for _ in 0..6 {
            total += pacer.step(Duration::from_millis(1));
        }
        total += pacer.step(Duration::from_millis(94));
    }
    assert!(
        (total.as_secs_f64() - 6.).abs() < 0.05,
        "advanced {total:?}"
    );
}
