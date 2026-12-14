use keybard_clock::{OutputOffset, SAMPLE_RATE, SampleAnchor, Seconds, Speed};
#[test]
fn deadlines_do_not_follow_render_jitter_or_accumulate_rounding_error() {
    let rate = u64::from(SAMPLE_RATE);
    let mut clock = SampleAnchor::new(Seconds(0.), 0, Speed::FULL);
    for beat in 1..=7200u64 {
        let time = Seconds(beat as f32 * 0.5);
        let exact = beat * rate / 2;
        let jitter = if beat % 2 == 0 { 500 } else { 0 };
        clock.observe(time, exact + jitter);
        assert_eq!(clock.deadline(time, OutputOffset::default()), exact);
    }
}

#[test]
fn output_compensation_is_in_real_milliseconds() {
    for speed in [Speed::MIN, Speed::FULL, Speed::MAX] {
        let clock = SampleAnchor::new(Seconds(-speed.get()), 0, speed);
        assert_eq!(
            clock.deadline(Seconds(0.), OutputOffset::new(50).unwrap()),
            45600
        );
        assert_eq!(
            clock.deadline(Seconds(0.), OutputOffset::new(-50).unwrap()),
            50400
        );
    }
}

#[test]
fn a_queued_attack_starts_on_the_exact_sample_without_another_video_frame() {
    use keybard_clock::Scheduled;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    };
    let clock = Arc::new(AtomicU64::new(0));
    let active = Arc::new(AtomicBool::new(true));
    let mut source = Scheduled::new([0.5, 0.25].into_iter(), clock.clone(), 9600, active.clone());
    let mut future = Scheduled::new([0.1].into_iter(), clock.clone(), 11000, active.clone());
    for sample in 0..9600 {
        clock.store(sample, Ordering::Relaxed);
        assert_eq!(source.next(), Some(0.));
    }
    clock.store(9600, Ordering::Relaxed);
    assert_eq!(source.next(), Some(0.5));
    active.store(false, Ordering::Relaxed);
    assert_eq!(source.next(), Some(0.25));
    assert_eq!(future.next(), None);
}

#[test]
fn a_backwards_device_timestamp_cannot_reorder_key_events() {
    use std::time::{Duration, Instant};
    let mut clock = keybard_clock::MidiClock::default();
    let start = Instant::now();
    let batch = start + Duration::from_millis(50);
    assert_eq!(clock.instant(1000, start), start);
    assert_eq!(
        clock.instant(41_000, batch),
        start + Duration::from_millis(40)
    );
    assert_eq!(clock.instant(21_000, batch), batch);
    assert_eq!(
        clock.instant(31_000, batch + Duration::from_millis(18)),
        batch + Duration::from_millis(10)
    );
}

#[test]
fn subframe_steps_keep_time_for_an_hour_and_reanchor_at_wait_gates() {
    use keybard_clock::ScoreClock;
    use std::time::Duration;
    let mut clock = ScoreClock::default();
    let mut at = Seconds(0.);
    for _ in 0..360_000 {
        at = clock.advance(at, Duration::from_micros(100), Speed::FULL);
        at = clock.advance(at, Duration::from_micros(9900), Speed::FULL);
    }
    assert_eq!(at, Seconds(3600.));
    assert_eq!(
        clock.advance(Seconds(1.), Duration::from_millis(50), Speed::MAX),
        Seconds(1.1)
    );
    assert_eq!(
        clock.advance(Seconds(1.), Duration::from_millis(100), Speed::MIN),
        Seconds(1.025)
    );
}

#[test]
fn metrics_count_only_started_voices_and_measure_sample_error_once() {
    use keybard_clock::{AttackStats, Scheduled};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    };
    let clock = Arc::new(AtomicU64::new(0));
    let metrics = Arc::new(AttackStats::default());
    let mut voice = Scheduled::new(
        [1., 0.5].into_iter(),
        clock.clone(),
        100,
        Arc::new(AtomicBool::new(true)),
    )
    .with_metrics(metrics.clone());
    assert_eq!(voice.next(), Some(0.));
    assert_eq!(metrics.snapshot(), (0, 0, 0));
    clock.store(124, Ordering::Relaxed);
    assert_eq!(voice.next(), Some(1.));
    assert_eq!(voice.next(), Some(0.5));
    assert_eq!(metrics.snapshot(), (1, 24, 24));
    let anchor = SampleAnchor::new(Seconds(0.), 0, Speed::FULL);
    assert_eq!(anchor.drift_ms(Seconds(1.), 48024), 0.5);
}

#[test]
fn projection_is_bounded_and_resets_at_wait_seek_and_speed_changes() {
    use keybard_clock::pacing::Projection;
    use std::time::Duration;
    let mut display = Projection::default();
    let mut project = |from, now, speed| {
        display.project(
            Seconds(from),
            Seconds(now),
            speed,
            Duration::from_millis(10),
            Duration::from_millis(16),
            Duration::from_millis(16),
        )
    };
    assert_eq!(project(0., 0.01, Speed::FULL), Seconds(0.01));
    assert!((project(0.01, 0.02, Speed::FULL).0 - 0.026).abs() < 1e-6);
    project(0.02, 0.03, Speed::FULL);
    assert!((project(0.03, 0.04, Speed::FULL).0 - 0.056).abs() < 1e-6);
    assert_eq!(project(0.04, 0.045, Speed::FULL), Seconds(0.045));
    assert_eq!(project(0.045, 0.045, Speed::FULL), Seconds(0.045));
    project(0.045, 0.055, Speed::FULL);
    assert_eq!(project(1., 1.01, Speed::FULL), Seconds(1.01));
    let slower = 1.01 + Speed::MIN.get() * 0.01;
    assert_eq!(project(1.01, slower, Speed::MIN), Seconds(slower));
}
