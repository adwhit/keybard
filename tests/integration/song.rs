use keybard::Error;
use keybard::builtin::BuiltinSong;
use keybard::music::MidiNote;
use keybard::song::{Hand, Note, Seconds, Song, Tempo, parse_pitch, parse_voice};

fn n(v: u8) -> MidiNote {
    MidiNote::new(v).expect("valid note")
}

fn approx(a: Seconds, b: f32) -> bool {
    (a.0 - b).abs() < 1e-4
}

#[test]
fn parses_pitches() {
    assert_eq!(parse_pitch("C4").unwrap(), n(60));
    assert_eq!(parse_pitch("c4").unwrap(), n(60));
    assert_eq!(parse_pitch("F#3").unwrap(), n(54));
    assert_eq!(parse_pitch("A0").unwrap(), n(21));
    assert_eq!(parse_pitch("C-1").unwrap(), n(0));
    for bad in ["", "H4", "C", "C#", "Cx4", "B#9"] {
        assert!(parse_pitch(bad).is_err(), "{bad} should fail");
    }
}

#[test]
fn parses_voice_timing_rests_and_chords() {
    let tempo = Tempo::from_bpm(120.0, 4); // half a second per beat
    let notes = parse_voice("C4 | E4/0.5 R/1.5 C3+G3/2", Hand::Left, tempo).unwrap();
    let summary: Vec<(u8, f32, f32)> = notes
        .iter()
        .map(|n| (n.pitch.value(), n.start.0, n.duration.0))
        .collect();
    assert_eq!(
        summary,
        vec![
            (60, 0.0, 0.5),
            (64, 0.5, 0.25),
            (48, 1.5, 1.0),
            (55, 1.5, 1.0)
        ]
    );
    assert!(notes.iter().all(|n| n.hand == Hand::Left));
}

#[test]
fn bars_are_measured_between_bar_lines() {
    use keybard::song::bar_beats;
    let beats = |text| {
        bar_beats(text)
            .unwrap()
            .into_iter()
            .map(|b| b.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        beats("!mf C4 D4/0.5 R/0.5 | C3+G3/4 | E4/1.5 F4/0.5 !p G4/2 |"),
        vec![2.0, 4.0, 4.0]
    );
    // No closing bar line: the last bar still counts; dynamics alone don't.
    assert_eq!(beats("C4/3 | D4/3"), vec![3.0, 3.0]);
    assert_eq!(beats("C4/3 | !f"), vec![3.0]);
    assert!(bar_beats("C4/x |").is_err());
}

#[test]
fn every_builtin_bar_is_a_whole_bar() {
    use clap::ValueEnum;
    BuiltinSong::value_variants().iter().for_each(|b| {
        b.load().unwrap_or_else(|e| panic!("{b:?}: {e}"));
    });
    // A wrong bar is refused, naming the song, hand and bar.
    let tempo = Tempo::from_bpm(120.0, 4);
    match keybard::builtin::check_bars("Test", Hand::Left, "C4/4 | D4/3 |", tempo) {
        Err(Error::BarLength {
            bar: 2,
            beats,
            hand: Hand::Left,
            ..
        }) => assert_eq!(beats, 3.0),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn voice_errors_name_the_token() {
    let tempo = Tempo::from_bpm(120.0, 4);
    match parse_voice("C4 Q4", Hand::Right, tempo) {
        Err(Error::InvalidNoteToken(t)) => assert_eq!(t, "Q4"),
        other => panic!("unexpected {other:?}"),
    }
    assert!(parse_voice("C4/x", Hand::Right, tempo).is_err());
}

#[test]
fn songs_sort_notes_and_report_extent() {
    let tempo = Tempo::from_bpm(60.0, 4);
    let note = |pitch, start, duration| Note {
        pitch: n(pitch),
        start: Seconds(start),
        duration: Seconds(duration),
        hand: Hand::Right,
        finger: None,
        velocity: keybard::dynamics::Velocity::DEFAULT,
    };
    let song = Song::new(
        "t",
        tempo,
        vec![note(72, 2.0, 1.0), note(60, 0.0, 4.0), note(55, 0.0, 1.0)],
    )
    .unwrap();
    let order: Vec<u8> = song.notes().iter().map(|n| n.pitch.value()).collect();
    assert_eq!(order, vec![55, 60, 72]);
    assert!(approx(song.duration(), 4.0));
    assert_eq!(song.pitch_range(), (n(55), n(72)));
    assert!(song.notes()[1].is_sounding_at(Seconds(3.9)));
    assert!(!song.notes()[1].is_sounding_at(Seconds(4.0)));
}

#[test]
fn empty_songs_are_rejected() {
    let tempo = Tempo::from_bpm(60.0, 4);
    assert!(matches!(
        Song::new("t", tempo, vec![]),
        Err(Error::EmptySong)
    ));
}

#[test]
fn tempo_conversions() {
    let tempo = Tempo::from_bpm(100.0, 3);
    assert!(approx(tempo.seconds_per_beat, 0.6));
    assert!(approx(tempo.bar_length(), 1.8));
}

#[test]
fn builtin_songs_load_with_both_hands() {
    [
        BuiltinSong::OdeToJoy,
        BuiltinSong::Twinkle,
        BuiltinSong::Scale,
    ]
    .into_iter()
    .for_each(|b| {
        let song = b.load().unwrap_or_else(|e| panic!("{b:?}: {e}"));
        assert!(song.notes().iter().any(|n| n.hand == Hand::Left));
        assert!(song.notes().iter().any(|n| n.hand == Hand::Right));
    });
}

#[test]
fn ode_to_joy_is_sixteen_bars() {
    let song = BuiltinSong::OdeToJoy.load().unwrap();
    let bars = song.duration().0 / song.tempo.bar_length().0;
    assert!((bars - 16.0).abs() < 1e-3, "got {bars} bars");
    let right_end = song
        .notes()
        .iter()
        .filter(|n| n.hand == Hand::Right)
        .map(|n| n.end().0)
        .fold(0.0, f32::max);
    assert!((right_end - song.duration().0).abs() < 1e-3);
}

#[test]
fn count_in_beats_land_in_the_bar_before_the_music() {
    use keybard::song::CountIn;
    let tempo = Tempo::from_bpm(120.0, 4); // 0.5s beats
    let all: Vec<CountIn> = tempo.count_in(Seconds(-10.0), Seconds(0.0)).collect();
    let summary: Vec<(u8, f32)> = all.iter().map(|c| (c.remaining, c.at.0)).collect();
    assert_eq!(summary, vec![(4, -2.0), (3, -1.5), (2, -1.0), (1, -0.5)]);

    // Only beats crossed in (from, to] are reported, so each fires once.
    let some: Vec<u8> = tempo
        .count_in(Seconds(-1.6), Seconds(-1.0))
        .map(|c| c.remaining)
        .collect();
    assert_eq!(some, vec![3, 2]);
    assert_eq!(tempo.count_in(Seconds(-1.0), Seconds(-0.9)).count(), 0);
    assert_eq!(
        tempo.count_in(Seconds(0.0), Seconds(5.0)).count(),
        0,
        "none once playing"
    );
}

#[test]
fn count_in_follows_the_time_signature() {
    let waltz = Tempo::from_bpm(60.0, 3);
    let beats: Vec<u8> = waltz
        .count_in(Seconds(-10.0), Seconds(0.0))
        .map(|c| c.remaining)
        .collect();
    assert_eq!(beats, vec![3, 2, 1]);
}

#[test]
fn every_builtin_song_is_whole_bars_with_both_hands_ending_together() {
    use clap::ValueEnum;
    BuiltinSong::value_variants().iter().for_each(|b| {
        let song = b.load().unwrap_or_else(|e| panic!("{b:?}: {e}"));
        let end_of = |hand: Hand| {
            song.notes()
                .iter()
                .filter(|n| n.hand == hand)
                .map(|n| n.end().0)
                .fold(0.0, f32::max)
        };
        let (right, left) = (end_of(Hand::Right), end_of(Hand::Left));
        assert!(
            (right - left).abs() < 1e-3,
            "{b:?}: right ends {right}, left {left}"
        );
        let bars = song.duration().0 / song.tempo.bar_length().0;
        assert!((bars - bars.round()).abs() < 1e-3, "{b:?}: {bars} bars");
        assert!(song.notes().len() >= 20, "{b:?} is too short to be fun");
    });
}

#[test]
fn new_builtins_are_available() {
    let fur_elise = BuiltinSong::FurElise.load().unwrap();
    assert_eq!(fur_elise.tempo.beats_per_bar, 3);
    assert!(
        fur_elise
            .notes()
            .iter()
            .any(|n| n.pitch.to_string() == "D#5"),
        "the famous E-D# trill"
    );
    let minuet = BuiltinSong::Minuet.load().unwrap();
    assert_eq!(minuet.tempo.beats_per_bar, 3);
    let jingle = BuiltinSong::JingleBells.load().unwrap();
    assert_eq!(jingle.tempo.beats_per_bar, 4);
}

#[test]
fn the_minuet_plays_its_phrase_twice_and_comes_home_to_g() {
    let minuet = BuiltinSong::Minuet.load().unwrap();
    // Sixteen bars of 3/4 at 120 bpm.
    assert!(
        (minuet.duration().0 - 24.0).abs() < 1e-3,
        "{:?}",
        minuet.duration()
    );
    let last = |hand: Hand| {
        minuet
            .notes()
            .iter()
            .filter(|n| n.hand == hand)
            .max_by(|a, b| a.start.0.total_cmp(&b.start.0))
            .map(|n| n.pitch.to_string())
    };
    assert_eq!(last(Hand::Right).as_deref(), Some("G4"));
    assert_eq!(last(Hand::Left).as_deref(), Some("G2"));
}

#[test]
fn builtin_titles_are_plain_ascii_for_the_default_font() {
    use clap::ValueEnum;
    BuiltinSong::value_variants().iter().for_each(|b| {
        let title = b.load().unwrap().title;
        assert!(
            title.is_ascii(),
            "{title} has glyphs the bundled font lacks"
        );
    });
}

#[test]
fn beats_crossed_in_a_step_are_reported_once_with_downbeats() {
    use keybard::song::Beat;
    let tempo = Tempo::from_bpm(120.0, 3); // 0.5s beats, 3 per bar
    let beats: Vec<Beat> = tempo.beats_between(Seconds(-0.1), Seconds(1.6)).collect();
    let summary: Vec<(u32, bool)> = beats.iter().map(|b| (b.index, b.downbeat)).collect();
    assert_eq!(summary, vec![(0, true), (1, false), (2, false), (3, true)]);
    assert!((beats[3].at.0 - 1.5).abs() < 1e-6);
    // Half-open: a beat exactly at `from` was already reported last step.
    assert_eq!(tempo.beats_between(Seconds(0.5), Seconds(0.9)).count(), 0);
    assert_eq!(tempo.beats_between(Seconds(0.4), Seconds(0.5)).count(), 1);
    assert_eq!(
        tempo.beats_between(Seconds(-3.0), Seconds(-1.0)).count(),
        0,
        "none before the music"
    );
}

#[test]
fn the_song_book_runs_from_easiest_to_hardest() {
    use clap::ValueEnum;
    use keybard::builtin::Difficulty;
    let ranks: Vec<u8> = BuiltinSong::value_variants()
        .iter()
        .map(|b| b.difficulty().get())
        .collect();
    assert!(ranks.iter().all(|r| (1..=10).contains(r)));
    assert!(ranks.is_sorted(), "{ranks:?}");
    assert_eq!(ranks.first(), Some(&1), "something anyone can play");
    assert!(
        BuiltinSong::value_variants().len() >= 16,
        "a book, not a pamphlet"
    );
    assert_eq!(Difficulty::new(0), None);
    assert_eq!(Difficulty::new(11), None);
    assert_eq!(Difficulty::new(3).unwrap().to_string(), "3/10");
}

#[test]
fn full_arrangements_are_harder_and_play_triads() {
    let pairs = [
        (BuiltinSong::Twinkle, BuiltinSong::TwinkleFull),
        (BuiltinSong::OdeToJoy, BuiltinSong::OdeToJoyFull),
        (BuiltinSong::JingleBells, BuiltinSong::JingleBellsFull),
    ];
    pairs.into_iter().for_each(|(simple, full)| {
        assert!(full.difficulty() > simple.difficulty(), "{full:?}");
        let song = full.load().unwrap();
        let simple = simple.load().unwrap();
        assert!(
            song.notes().len() > simple.notes().len() * 3 / 2,
            "{full:?}"
        );
        // Somewhere three notes sound together in one hand.
        let triad = song.notes().iter().any(|a| {
            song.notes()
                .iter()
                .filter(|b| b.hand == a.hand && (b.start.0 - a.start.0).abs() < 1e-4)
                .count()
                >= 3
        });
        assert!(triad, "{full:?} has no triads");
        // Fuller, not slower: the same tune at the same tempo.
        assert_eq!(song.tempo, simple.tempo, "{full:?}");
    });
}

#[test]
fn hands_never_share_a_key_at_once() {
    use clap::ValueEnum;
    BuiltinSong::value_variants().iter().for_each(|b| {
        let song = b.load().unwrap();
        let notes = song.notes();
        notes
            .iter()
            .filter(|n| n.hand == Hand::Right)
            .for_each(|r| {
                let clash = notes.iter().find(|l| {
                    l.hand == Hand::Left
                        && l.pitch == r.pitch
                        && l.start.0 < r.end().0 - 1e-4
                        && r.start.0 < l.end().0 - 1e-4
                });
                assert!(
                    clash.is_none(),
                    "{b:?}: both hands on {} at {:?}",
                    r.pitch,
                    r.start
                );
            });
    });
}

#[test]
fn fixed_grid_bar_boundaries_round_trip_even_at_fractional_tempos() {
    let tempo = Tempo::from_bpm(137., 4);
    let song = Song::new(
        "boundaries",
        tempo,
        parse_voice("C4", Hand::Right, tempo).unwrap(),
    )
    .unwrap();
    for bar in 1..1000 {
        let start = song.bar_start(bar);
        assert_eq!(song.bar_index(start), bar);
        assert_eq!(song.bar_index(Seconds(start.0.next_down())), bar - 1);
    }
}
