use keybard::midi_port::{PortChoice, select_port};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn first_port_by_default() {
    assert_eq!(
        select_port(&names(&["IAC Bus", "Piano"]), &PortChoice::First),
        Some(0)
    );
    assert_eq!(select_port(&[], &PortChoice::First), None);
}

#[test]
fn named_ports_match_case_insensitive_substrings() {
    let ports = names(&["IAC Driver Bus 1", "Yamaha P-125 Port 1", "Arturia KeyStep"]);
    let pick = |s: &str| select_port(&ports, &PortChoice::Named(s.to_owned()));
    assert_eq!(pick("yamaha"), Some(1));
    assert_eq!(pick("KEYSTEP"), Some(2));
    assert_eq!(pick("roland"), None);
}

mod watching {
    use keybard::midi_port::{PortAction, PortChoice, next_action};

    use super::names;

    #[test]
    fn connects_when_a_keyboard_appears() {
        assert_eq!(next_action(None, &[], &PortChoice::First), PortAction::Wait);
        assert_eq!(
            next_action(None, &names(&["Piano"]), &PortChoice::First),
            PortAction::Connect(0)
        );
    }

    #[test]
    fn stays_on_a_port_while_it_is_listed() {
        let ports = names(&["IAC Bus", "Piano"]);
        assert_eq!(
            next_action(Some("Piano"), &ports, &PortChoice::First),
            PortAction::Stay
        );
    }

    #[test]
    fn lets_go_when_the_keyboard_is_unplugged() {
        assert_eq!(
            next_action(Some("Piano"), &names(&["IAC Bus"]), &PortChoice::First),
            PortAction::Disconnect
        );
    }

    #[test]
    fn named_ports_wait_for_a_match() {
        let choice = PortChoice::Named("yamaha".into());
        assert_eq!(
            next_action(None, &names(&["IAC Bus"]), &choice),
            PortAction::Wait
        );
        assert_eq!(
            next_action(None, &names(&["IAC Bus", "Yamaha P-125"]), &choice),
            PortAction::Connect(1)
        );
    }
}

#[test]
fn device_timestamps_preserve_spacing_even_when_callbacks_are_batched() {
    use std::time::{Duration, Instant};
    let mut clock = keybard::midi_port::MidiClock::default();
    let origin = Instant::now();
    let batch = origin + Duration::from_millis(100);
    assert_eq!(clock.instant(500_000, origin), origin);
    let first = clock.instant(510_000, batch);
    let second = clock.instant(570_000, batch);
    assert_eq!(second - first, Duration::from_millis(60));
    assert_eq!(clock.instant(1, batch), batch, "device clock restarted");
}

#[test]
fn calibration_ignores_warmup_duplicates_and_outliers() {
    use keybard::app::calibration::MidiOffset;
    let taps = (0..20).flat_map(|beat| {
        let t = beat * 600 + if beat < 6 { 200 } else { 65 };
        [t, t + 10]
    });
    assert_eq!(MidiOffset::estimate(taps).unwrap().milliseconds(), 65);
    assert_eq!(
        MidiOffset::estimate((4..20).map(|i| i * 600 - 36))
            .unwrap()
            .milliseconds(),
        -36
    );
    assert!(MidiOffset::estimate([2400; 16]).is_err());
    assert!(
        MidiOffset::estimate((4..20).map(|i| i * 600 + if i % 2 == 0 { 75 } else { -75 })).is_err()
    );
    assert!(MidiOffset::estimate((4..20).map(|i| i * 600 + 175)).is_err());
}

#[test]
fn calibration_subtracts_output_compensation_once() {
    use keybard::app::calibration::MidiOffset;
    use keybard_clock::OutputOffset;
    let taps = (4..20).map(|beat| beat * 600 + 75);
    let corrected = MidiOffset::estimate_with_output(taps, OutputOffset::new(40).unwrap()).unwrap();
    assert_eq!(corrected.milliseconds(), 35);
}

#[test]
fn calibration_reports_variance_and_rejected_taps() {
    use keybard::app::calibration::TapReport;
    let report = TapReport::measure(
        (4..19)
            .map(|beat| beat * 600 + if beat == 7 { 180 } else { 40 })
            .chain([2450]),
    );
    assert_eq!((report.median_ms, report.mad_ms), (Some(40), Some(0)));
    assert_eq!(
        (report.recorded, report.outliers, report.duplicates),
        (15, 1, 1)
    );
    assert_eq!(
        report.offset(Default::default()).unwrap().milliseconds(),
        40
    );
}

#[test]
fn calibration_is_scoped_to_the_pair_and_explicit_zero_overrides_it() {
    use keybard::app::calibration::{MidiOffset, Routes};
    use keybard::saves::Saves;
    use keybard_clock::OutputOffset;
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let midi = MidiOffset::new(25).unwrap();
    let output = OutputOffset::new(15).unwrap();
    saves.store_offsets("Keys", "DAC", midi, output).unwrap();
    let mut routes = Routes {
        saves,
        midi: None,
        output: None,
    };
    let pair = Some(("Keys", "DAC"));
    assert_eq!(routes.resolve(pair), (midi, output));
    for other in [None, Some(("Keys", "Speaker")), Some(("Other", "DAC"))] {
        assert_eq!(routes.resolve(other), Default::default());
    }
    routes.output = Some(OutputOffset::default());
    assert_eq!(routes.resolve(pair).0.milliseconds(), 40);
    routes.midi = Some(MidiOffset::default());
    assert_eq!(routes.resolve(pair), Default::default());
}
