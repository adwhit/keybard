use keybard::music::MidiNote;
use keybard::performance::{
    Grade, HIT_WINDOW, Hands, NoteStatus, Performance, PlayMode, PressOutcome, Run, Score, Speed,
    Timing, Wait,
};
use keybard::song::{Hand, NoteId, Seconds, Song, Tempo, parse_voice};

fn n(v: u8) -> MidiNote {
    MidiNote::new(v).expect("valid note")
}

fn song_from(voice: &str) -> Song {
    let tempo = Tempo::from_bpm(60.0, 4);
    Song::new(
        "test",
        tempo,
        parse_voice(voice, Hand::Right, tempo).unwrap(),
    )
    .unwrap()
}

/// C4 at 0s, E4 at 1s, G4 at 2s (one beat per second).
fn song() -> Song {
    song_from("C4 E4 G4")
}

fn hit(outcome: PressOutcome) -> (NoteId, Timing) {
    match outcome {
        PressOutcome::Hit(j) => (j.note, j.timing),
        PressOutcome::Wrong => panic!("expected a hit"),
    }
}

#[test]
fn timing_tiers_by_offset() {
    assert_eq!(Timing::from_offset(Seconds(0.0)), Some(Timing::Perfect));
    assert_eq!(Timing::from_offset(Seconds(-0.05)), Some(Timing::Perfect));
    assert_eq!(Timing::from_offset(Seconds(0.08)), Some(Timing::Great));
    assert_eq!(Timing::from_offset(Seconds(-0.15)), Some(Timing::Good));
    assert_eq!(Timing::from_offset(Seconds(HIT_WINDOW.0 + 0.01)), None);
}

#[test]
fn listen_mode_auto_plays_each_note_once_without_scoring() {
    let song = song();
    let mut perf = Performance::new(&song);
    let a = perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Listen,
        Seconds(-1.0),
        Seconds(0.5),
    );
    assert_eq!(a.auto_played, vec![NoteId(0)]);
    assert_eq!(a.time, Seconds(0.5));
    let b = perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Listen,
        Seconds(0.5),
        Seconds(0.9),
    );
    assert!(b.auto_played.is_empty());
    let c = perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Listen,
        Seconds(0.9),
        Seconds(5.0),
    );
    assert_eq!(c.auto_played, vec![NoteId(1), NoteId(2)]);
    assert_eq!(perf.status(NoteId(2)), NoteStatus::AutoPlayed);
    assert_eq!(perf.score(), &Score::default());
}

#[test]
fn wait_mode_stops_at_each_note_until_played() {
    let song = song();
    let mut perf = Performance::new(&song);
    let a = perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Wait,
        Seconds(-1.0),
        Seconds(0.5),
    );
    assert_eq!(a.time, Seconds(0.0), "gated at the first note");
    let b = perf.advance(&song, Speed::FULL, PlayMode::Wait, a.time, Seconds(0.3));
    assert_eq!(b.time, Seconds(0.0), "still waiting");

    assert_eq!(
        hit(perf.press(&song, n(60), b.time, Speed::FULL)).0,
        NoteId(0)
    );
    let c = perf.advance(&song, Speed::FULL, PlayMode::Wait, b.time, Seconds(1.5));
    assert_eq!(c.time, Seconds(1.0), "released, then gated at E4");
}

#[test]
fn wait_mode_grades_by_how_long_it_waited() {
    let song = song();
    let mut perf = Performance::new(&song);
    // Arrive exactly on time and press immediately: perfect.
    perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Wait,
        Seconds(-0.5),
        Seconds(0.0),
    );
    assert_eq!(
        hit(perf.press(&song, n(60), Seconds(0.0), Speed::FULL)).1,
        Timing::Perfect
    );
    // Arrive at E4 but dawdle for a long time: still a hit, but only Good.
    let t = perf
        .advance(
            &song,
            Speed::FULL,
            PlayMode::Wait,
            Seconds(0.0),
            Seconds(1.2),
        )
        .time;
    let t = perf
        .advance(&song, Speed::FULL, PlayMode::Wait, t, Seconds(3.0))
        .time;
    assert_eq!(t, Seconds(1.0));
    let (id, timing) = hit(perf.press(&song, n(64), t, Speed::FULL));
    assert_eq!((id, timing), (NoteId(1), Timing::Good));
    // The stall doesn't leak into the next note.
    let t = perf
        .advance(&song, Speed::FULL, PlayMode::Wait, t, Seconds(2.0))
        .time;
    assert_eq!(
        hit(perf.press(&song, n(67), t, Speed::FULL)).1,
        Timing::Perfect
    );
}

#[test]
fn wait_mode_waits_for_every_note_of_a_chord() {
    let song = song_from("C4+E4 G4");
    let mut perf = Performance::new(&song);
    let t = perf
        .advance(
            &song,
            Speed::FULL,
            PlayMode::Wait,
            Seconds(-1.0),
            Seconds(0.5),
        )
        .time;
    perf.press(&song, n(60), t, Speed::FULL);
    assert_eq!(
        perf.advance(&song, Speed::FULL, PlayMode::Wait, t, Seconds(0.5))
            .time,
        Seconds(0.0)
    );
    perf.press(&song, n(64), t, Speed::FULL);
    assert_eq!(
        perf.advance(&song, Speed::FULL, PlayMode::Wait, t, Seconds(0.5))
            .time,
        Seconds(0.5)
    );
}

#[test]
fn play_mode_misses_notes_after_the_window() {
    let song = song();
    let mut perf = Performance::new(&song);
    perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Play,
        Seconds(-1.0),
        Seconds(0.1),
    );
    assert_eq!(
        perf.status(NoteId(0)),
        NoteStatus::Pending,
        "still in window"
    );
    let t = Seconds(HIT_WINDOW.0 + 0.01);
    let a = perf.advance(&song, Speed::FULL, PlayMode::Play, Seconds(0.1), t);
    assert_eq!(a.missed, vec![NoteId(0)]);
    assert_eq!(perf.status(NoteId(0)), NoteStatus::Missed);
    assert_eq!(
        perf.press(&song, n(60), t, Speed::FULL),
        PressOutcome::Wrong,
        "too late"
    );
    let score = perf.score();
    assert_eq!((score.missed, score.wrong), (1, 1));
}

#[test]
fn presses_are_judged_by_pitch_and_window() {
    let song = song();
    let mut perf = Performance::new(&song);
    assert_eq!(
        perf.press(&song, n(62), Seconds(0.0), Speed::FULL),
        PressOutcome::Wrong
    );
    assert_eq!(
        perf.press(&song, n(64), Seconds(0.0), Speed::FULL),
        PressOutcome::Wrong
    );
    let judged = match perf.press(&song, n(64), Seconds(0.88), Speed::FULL) {
        PressOutcome::Hit(j) => j,
        PressOutcome::Wrong => panic!("should hit"),
    };
    assert_eq!(judged.note, NoteId(1));
    assert_eq!(judged.timing, Timing::Great);
    assert!((judged.offset.0 + 0.12).abs() < 1e-5, "12ms early");
    assert_eq!(
        perf.press(&song, n(64), Seconds(0.9), Speed::FULL),
        PressOutcome::Wrong
    );
    assert_eq!(perf.status(NoteId(1)), NoteStatus::Hit(Timing::Great));
}

#[test]
fn combos_grow_multiply_points_and_break() {
    let song = song_from(&"C4 ".repeat(25));
    let mut perf = Performance::new(&song);
    (0..12).for_each(|i| {
        hit(perf.press(&song, n(60), Seconds(i as f32), Speed::FULL));
    });
    let score = perf.score().clone();
    assert_eq!((score.combo, score.max_combo, score.perfect), (12, 12, 12));
    // 9 hits at x1, then x2 from the 10th hit on.
    assert_eq!(score.points, 9 * 300 + 3 * 600);
    assert_eq!(score.multiplier(), 2);

    perf.press(&song, n(61), Seconds(12.0), Speed::FULL);
    assert_eq!(perf.score().combo, 0, "wrong notes break the combo");
    assert_eq!(perf.score().max_combo, 12);

    hit(perf.press(&song, n(60), Seconds(12.0), Speed::FULL));
    perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Play,
        Seconds(12.0),
        Seconds(13.5),
    );
    assert_eq!(perf.score().combo, 0, "misses break the combo");
}

#[test]
fn multiplier_is_capped() {
    let score = Score {
        combo: 500,
        ..Score::default()
    };
    assert_eq!(score.multiplier(), 4);
}

#[test]
fn accuracy_and_grades() {
    assert_eq!(Score::default().accuracy(), None);
    assert_eq!(Score::default().grade(), None);
    let score = |perfect, great, good, missed| Score {
        perfect,
        great,
        good,
        missed,
        ..Score::default()
    };
    assert_eq!(score(10, 0, 0, 0).accuracy(), Some(1.0));
    assert_eq!(score(10, 0, 0, 0).grade(), Some(Grade::S));
    assert_eq!(score(9, 0, 0, 1).grade(), Some(Grade::A));
    assert_eq!(score(0, 10, 0, 0).grade(), Some(Grade::B));
    assert_eq!(score(0, 0, 10, 0).grade(), Some(Grade::D));
    assert_eq!(score(5, 0, 0, 5).grade(), Some(Grade::C));
    assert!(score(10, 0, 0, 0).is_full_combo());
    assert!(!score(9, 0, 0, 1).is_full_combo());
}

#[test]
fn seeking_skips_unplayed_notes_and_rearms_later_ones() {
    let song = song();
    let mut perf = Performance::new(&song);
    perf.press(&song, n(60), Seconds(0.0), Speed::FULL);
    perf.seek(&song, Seconds(1.5));
    assert_eq!(perf.status(NoteId(0)), NoteStatus::Hit(Timing::Perfect));
    assert_eq!(perf.status(NoteId(1)), NoteStatus::Skipped);
    assert_eq!(perf.status(NoteId(2)), NoteStatus::Pending);
    let a = perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Wait,
        Seconds(1.5),
        Seconds(1.8),
    );
    assert_eq!(a.time, Seconds(1.8), "wait mode ignores skipped notes");

    perf.seek(&song, Seconds(0.0));
    assert_eq!(perf.status(NoteId(0)), NoteStatus::Pending);
    perf.reset(&song);
    assert_eq!(perf.score(), &Score::default());
}

#[test]
fn a_run_and_the_wait_toggle_make_the_mode() {
    assert_eq!(PlayMode::of(Run::Play, Wait::Off), PlayMode::Play);
    assert_eq!(PlayMode::of(Run::Play, Wait::On), PlayMode::Wait);
    // Listening plays itself, whatever the toggle says.
    assert_eq!(PlayMode::of(Run::Listen, Wait::On), PlayMode::Listen);
    assert_eq!(PlayMode::of(Run::Listen, Wait::Off), PlayMode::Listen);
    PlayMode::ALL
        .into_iter()
        .for_each(|m| assert_eq!(PlayMode::of(m.split().0, m.split().1), m));
    assert_eq!(Wait::Off.toggled(), Wait::On);
    assert_eq!(Wait::On.toggled(), Wait::Off);
}

/// Right hand C4 E4 at 0s and 1s; left hand C3 at 0s and G2 at 1s.
fn two_hands() -> Song {
    let tempo = Tempo::from_bpm(60.0, 4);
    let notes = parse_voice("C4 E4", Hand::Right, tempo)
        .unwrap()
        .into_iter()
        .chain(parse_voice("C3 G2", Hand::Left, tempo).unwrap())
        .collect();
    Song::new("hands", tempo, notes).unwrap()
}

#[test]
fn hands_cycle_and_include() {
    assert!(Hands::Both.includes(Hand::Left) && Hands::Both.includes(Hand::Right));
    assert!(Hands::Right.includes(Hand::Right) && !Hands::Right.includes(Hand::Left));
    assert_eq!(Hands::Both.next(), Hands::Right);
    assert_eq!(Hands::Right.next(), Hands::Left);
    assert_eq!(Hands::Left.next(), Hands::Both);
}

#[test]
fn the_other_hand_plays_itself_in_wait_mode() {
    let song = two_hands();
    let mut perf = Performance::new(&song);
    perf.set_hands(Hands::Right);
    let a = perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Wait,
        Seconds(-1.0),
        Seconds(0.5),
    );
    assert_eq!(a.time, Seconds(0.0), "still waits for the right hand");
    let c3 = song.iter().find(|(_, note)| note.pitch == n(48)).unwrap().0;
    assert_eq!(a.auto_played, vec![c3], "left hand sounded by the computer");
    assert_eq!(perf.status(c3), NoteStatus::AutoPlayed);

    // Pressing the left-hand note is not a hit: it isn't yours.
    assert_eq!(
        perf.press(&song, n(48), Seconds(0.0), Speed::FULL),
        PressOutcome::Wrong
    );
    hit(perf.press(&song, n(60), Seconds(0.0), Speed::FULL));
    let b = perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Wait,
        Seconds(0.0),
        Seconds(0.7),
    );
    assert_eq!(b.time, Seconds(0.7), "left hand never gates");
}

#[test]
fn the_other_hand_is_never_missed_in_play_mode() {
    let song = two_hands();
    let mut perf = Performance::new(&song);
    perf.set_hands(Hands::Left);
    let a = perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Play,
        Seconds(-1.0),
        Seconds(3.0),
    );
    let score = perf.score();
    assert_eq!(score.missed, 2, "only the two left-hand notes count");
    assert_eq!(a.auto_played.len(), 2, "right hand auto-played");
    assert_eq!(a.missed.len(), 2);
}

#[test]
fn listen_mode_plays_everything_whatever_the_hands() {
    let song = two_hands();
    let mut perf = Performance::new(&song);
    perf.set_hands(Hands::Left);
    let a = perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Listen,
        Seconds(-1.0),
        Seconds(3.0),
    );
    assert_eq!(a.auto_played.len(), 4);
}

#[test]
fn heat_follows_the_multiplier() {
    use keybard::performance::Heat;
    let heat = |combo| {
        Score {
            combo,
            ..Score::default()
        }
        .heat()
    };
    assert_eq!(heat(0), Heat::Cold);
    assert_eq!(heat(9), Heat::Cold);
    assert_eq!(heat(10), Heat::Warm);
    assert_eq!(heat(20), Heat::Hot);
    assert_eq!(heat(30), Heat::OnFire);
    assert_eq!(heat(300), Heat::OnFire);
    assert!(Heat::Cold < Heat::Warm && Heat::Hot < Heat::OnFire);
    assert_eq!(Heat::Cold.intensity(), 0.0);
    assert_eq!(Heat::OnFire.intensity(), 1.0);
}

#[test]
fn per_bar_accuracy_scores_each_bar_separately() {
    // 60bpm 2/4: 2s bars. Bar 1: C4 D4, bar 2: E4 F4, bar 3: G4 (unplayed so far).
    let tempo = Tempo::from_bpm(60.0, 2);
    let song = Song::new(
        "bars",
        tempo,
        parse_voice("C4 D4 E4 F4 G4", Hand::Right, tempo).unwrap(),
    )
    .unwrap();
    let mut perf = Performance::new(&song);
    hit(perf.press(&song, n(60), Seconds(0.0), Speed::FULL));
    hit(perf.press(&song, n(62), Seconds(1.0), Speed::FULL));
    hit(perf.press(&song, n(64), Seconds(2.15), Speed::FULL)); // Good
    perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Play,
        Seconds(0.0),
        Seconds(3.5),
    ); // F4 missed
    let bars = perf.bar_accuracy(&song);
    assert_eq!(bars.len(), 3);
    assert_eq!(bars[0], Some(1.0));
    assert!(
        (bars[1].unwrap() - 0.2).abs() < 1e-5,
        "good (0.4) + miss (0) over 2"
    );
    assert_eq!(bars[2], None, "nothing judged yet");
}

#[test]
fn insights_split_accuracy_by_hand_and_find_tendencies() {
    use keybard::performance::Tendency;
    // Right: C4 E4 at 0s/1s; left: C3 G2 at 0s/1s.
    let song = two_hands();
    let mut perf = Performance::new(&song);
    hit(perf.press(&song, n(60), Seconds(-0.04), Speed::FULL));
    hit(perf.press(&song, n(64), Seconds(0.96), Speed::FULL));
    hit(perf.press(&song, n(48), Seconds(-0.03), Speed::FULL));
    perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Play,
        Seconds(-1.0),
        Seconds(3.0),
    ); // G2 missed
    let insights = perf.insights(&song);
    assert_eq!(insights.right_accuracy, Some(1.0));
    assert!((insights.left_accuracy.unwrap() - 0.5).abs() < 1e-6);
    assert!((insights.mean_offset.unwrap().0 + 0.0367).abs() < 1e-3);
    assert_eq!(insights.tendency(), Tendency::Early);
    assert_eq!(insights.most_missed, vec![(n(43), 1)]);
}

#[test]
fn tendencies_need_a_clear_lean() {
    use keybard::performance::{Insights, Tendency};
    let with = |ms: f32| Insights {
        mean_offset: Some(Seconds(ms / 1000.0)),
        ..Insights::default()
    };
    assert_eq!(with(5.0).tendency(), Tendency::OnTime);
    assert_eq!(with(-25.0).tendency(), Tendency::Early);
    assert_eq!(with(30.0).tendency(), Tendency::Late);
    assert_eq!(Insights::default().tendency(), Tendency::OnTime);
}

#[test]
fn most_missed_notes_are_ranked_and_capped() {
    let song = song_from("C4 D4 C4 D4 C4 E4 F4 G4");
    let mut perf = Performance::new(&song);
    perf.advance(
        &song,
        Speed::FULL,
        PlayMode::Play,
        Seconds(-1.0),
        Seconds(20.0),
    );
    let missed = perf.insights(&song).most_missed;
    assert_eq!(missed.len(), 3);
    assert_eq!(missed[0], (n(60), 3));
    assert_eq!(missed[1], (n(62), 2));
}

#[test]
fn insight_summaries_read_like_coaching() {
    use keybard::performance::Insights;
    let insights = Insights {
        right_accuracy: Some(0.96),
        left_accuracy: Some(0.714),
        mean_offset: Some(Seconds(-0.034)),
        most_missed: vec![(n(66), 3), (n(48), 2)],
        dynamics: None,
        held_fraction: None,
        spread: None,
    };
    assert_eq!(
        insights.summary(),
        vec![
            "Right hand 96% | Left hand 71%".to_owned(),
            "You rush: hits average 34 ms early".to_owned(),
            "Most missed: F#4 x3, C3 x2".to_owned(),
        ]
    );
    let steady = Insights {
        right_accuracy: Some(1.0),
        mean_offset: Some(Seconds(0.004)),
        ..Insights::default()
    };
    assert_eq!(
        steady.summary(),
        vec![
            "Right hand 100%".to_owned(),
            "Steady timing: 4 ms average".to_owned()
        ]
    );
    assert!(Insights::default().summary().is_empty());
}

#[test]
fn wrong_presses_point_at_the_nearest_expected_note() {
    let song = song_from("C4+G4 E4");
    let perf = Performance::new(&song);
    // Near time 0, C4 and G4 are due: F4 is closer to G4.
    assert_eq!(
        perf.expected_near(&song, Speed::FULL, n(65), Seconds(0.05))
            .map(|id| song.note(id).pitch),
        Some(n(67))
    );
    assert_eq!(
        perf.expected_near(&song, Speed::FULL, n(59), Seconds(0.0))
            .map(|id| song.note(id).pitch),
        Some(n(60))
    );
    // Nothing due in the window: no suggestion.
    assert_eq!(
        perf.expected_near(&song, Speed::FULL, n(60), Seconds(0.5)),
        None
    );
}

#[test]
fn wrong_notes_carry_the_suggestion() {
    let song = song_from("C4 E4");
    let mut perf = Performance::new(&song);
    match perf.press(&song, n(62), Seconds(1.0), Speed::FULL) {
        PressOutcome::Wrong => {}
        other => panic!("{other:?}"),
    }
    assert_eq!(
        perf.expected_near(&song, Speed::FULL, n(62), Seconds(1.0))
            .map(|id| song.note(id).pitch),
        Some(n(64))
    );
}

#[test]
fn perfect_bars_need_every_note_perfect() {
    // 60bpm 2/4: bar 1 = C4 D4, bar 2 = E4 F4.
    let tempo = Tempo::from_bpm(60.0, 2);
    let song = Song::new(
        "p",
        tempo,
        parse_voice("C4 D4 E4 F4", Hand::Right, tempo).unwrap(),
    )
    .unwrap();
    let mut perf = Performance::new(&song);
    assert!(!perf.bar_is_perfect(&song, 0), "nothing played yet");
    hit(perf.press(&song, n(60), Seconds(0.0), Speed::FULL));
    assert!(!perf.bar_is_perfect(&song, 0), "half the bar");
    hit(perf.press(&song, n(62), Seconds(1.02), Speed::FULL));
    assert!(perf.bar_is_perfect(&song, 0));
    hit(perf.press(&song, n(64), Seconds(2.0), Speed::FULL));
    hit(perf.press(&song, n(65), Seconds(3.1), Speed::FULL)); // Great, not Perfect
    assert!(!perf.bar_is_perfect(&song, 1));
    assert!(
        !perf.bar_is_perfect(&song, 7),
        "bars without notes never count"
    );
}

mod expression {
    use keybard::dynamics::Touch;
    use keybard::dynamics::Velocity;
    use keybard::performance::{Expression, Insights, Performance, Speed};
    use keybard::song::Seconds;

    use super::{hit, n, song_from};

    #[test]
    fn needs_touch_sensitive_hits() {
        let song = song_from("!p C4 E4 G4");
        let mut perf = Performance::new(&song);
        hit(perf.press(&song, n(60), Seconds(0.0), Speed::FULL));
        assert_eq!(perf.insights(&song).dynamics, None);
    }

    #[test]
    fn compares_played_loudness_with_the_marking() {
        // Marked piano throughout; played forte, forte, then piano.
        let song = song_from("!p C4 E4 G4 C5");
        let mut perf = Performance::new(&song);
        [(60, 0.0, 100), (64, 1.0, 104), (67, 2.0, 45)]
            .into_iter()
            .for_each(|(pitch, at, velocity)| {
                let (id, _) = hit(perf.press(&song, n(pitch), Seconds(at), Speed::FULL));
                perf.touch(id, Velocity::new(velocity));
            });
        let dynamics = perf.insights(&song).dynamics.expect("touch recorded");
        assert!((dynamics.as_marked - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(dynamics.lean, Touch::TooLoud);
    }

    #[test]
    fn one_level_either_side_counts_as_marked() {
        let song = song_from("!mf C4 E4");
        let mut perf = Performance::new(&song);
        [(60, 0.0, 64), (64, 1.0, 100)]
            .into_iter()
            .for_each(|(pitch, at, velocity)| {
                let (id, _) = hit(perf.press(&song, n(pitch), Seconds(at), Speed::FULL));
                perf.touch(id, Velocity::new(velocity));
            });
        let dynamics = perf.insights(&song).dynamics.unwrap();
        assert_eq!(dynamics.as_marked, 1.0);
        assert_eq!(dynamics.lean, Touch::AsMarked);
    }

    #[test]
    fn summaries_say_which_way_to_go() {
        let line = |as_marked: f32, lean: Touch| {
            Insights {
                dynamics: Some(Expression { as_marked, lean }),
                ..Insights::default()
            }
            .summary()
        };
        assert_eq!(
            line(0.95, Touch::AsMarked),
            vec!["Dynamics 95% as marked".to_owned()]
        );
        assert_eq!(
            line(0.4, Touch::TooLoud),
            vec!["Dynamics 40% as marked: mostly too loud".to_owned()]
        );
        assert_eq!(
            line(0.25, Touch::TooSoft),
            vec!["Dynamics 25% as marked: mostly too soft".to_owned()]
        );
    }
}

mod focus {
    use keybard::performance::{NoteStatus, Performance, PlayMode, PressOutcome, Speed};
    use keybard::practice::LoopRegion;
    use keybard::song::{NoteId, Seconds};

    use super::{hit, n, song_from};

    /// C4 E4 G4 C5 at 0s, 1s, 2s and 3s; the focus is E4 and G4.
    fn focused() -> (keybard::song::Song, Performance) {
        let song = song_from("C4 E4 G4 C5");
        let mut perf = Performance::new(&song);
        perf.set_focus(Some(LoopRegion {
            start: Seconds(1.0),
            end: Seconds(3.0),
        }));
        (song, perf)
    }

    #[test]
    fn warm_up_notes_are_played_for_you_and_never_missed() {
        let (song, mut perf) = focused();
        let advance = perf.advance(
            &song,
            Speed::FULL,
            PlayMode::Play,
            Seconds(-1.0),
            Seconds(0.5),
        );
        assert_eq!(perf.status(NoteId(0)), NoteStatus::AutoPlayed);
        assert!(advance.missed.is_empty());
        assert!(!perf.is_players(&song, NoteId(0)));
        assert!(perf.is_players(&song, NoteId(1)));
        hit(perf.press(&song, n(64), Seconds(1.0), Speed::FULL));
    }

    #[test]
    fn notes_past_the_focus_are_not_yours_either() {
        let (song, mut perf) = focused();
        assert!(!perf.is_players(&song, NoteId(3)));
        assert_eq!(
            perf.press(&song, n(72), Seconds(3.0), Speed::FULL),
            PressOutcome::Wrong,
            "the tail is not to be played"
        );
    }

    #[test]
    fn wait_mode_does_not_wait_for_warm_up_notes() {
        let (song, mut perf) = focused();
        let advance = perf.advance(
            &song,
            Speed::FULL,
            PlayMode::Wait,
            Seconds(-1.0),
            Seconds(0.5),
        );
        assert_eq!(advance.time, Seconds(0.5), "kept going past C4");
        let held = perf.advance(
            &song,
            Speed::FULL,
            PlayMode::Wait,
            Seconds(0.5),
            Seconds(1.5),
        );
        assert_eq!(
            held.time,
            Seconds(1.0),
            "waits for E4, the first focus note"
        );
    }

    #[test]
    fn clearing_the_focus_gives_every_note_back() {
        let (song, mut perf) = focused();
        perf.set_focus(None);
        assert!(perf.is_players(&song, NoteId(0)));
        assert!(perf.is_players(&song, NoteId(3)));
    }
}

#[test]
fn play_comes_first_and_is_the_default() {
    assert_eq!(PlayMode::default(), PlayMode::Play);
    assert_eq!(
        PlayMode::ALL,
        [PlayMode::Play, PlayMode::Listen, PlayMode::Wait]
    );
}

#[test]
fn points_scale_with_play_speed() {
    let points_at = |speed: f32| {
        let song = song();
        let mut perf = Performance::new(&song);
        hit(perf.press(&song, n(60), Seconds(0.0), Speed::new(speed)));
        perf.score().points
    };
    assert_eq!(points_at(1.0), 300);
    assert_eq!(points_at(0.5), 150);
    assert_eq!(points_at(1.5), 450);
    assert_eq!(Speed::new(0.75).points_label(), "x0.75");
}

#[test]
fn speed_stays_within_bounds() {
    assert_eq!(Speed::new(10.0), Speed::MAX);
    assert_eq!(Speed::new(0.0), Speed::MIN);
    assert_eq!(Speed::FULL.nudge(1.0).get(), 1.05);
    assert_eq!(Speed::MAX.nudge(1.0), Speed::MAX);
}

#[test]
fn speed_label_shows_the_points_multiplier_off_full_speed() {
    assert_eq!(Speed::FULL.label(), "100%");
    assert_eq!(Speed::new(0.75).label(), "75% · x0.75 pts");
    assert_eq!(Speed::new(1.5).label(), "150% · x1.5 pts");
}

#[test]
fn grading_and_waiting_use_real_milliseconds_at_any_speed() {
    let song = song();
    for speed in [Speed::MIN, Speed::FULL, Speed::MAX] {
        for mode in [PlayMode::Wait, PlayMode::Play] {
            let mut perf = Performance::new(&song);
            let at = perf
                .advance(
                    &song,
                    speed,
                    mode,
                    Seconds(-0.1),
                    Seconds(0.09 * speed.get()),
                )
                .time;
            assert_eq!(hit(perf.press(&song, n(60), at, speed)).1, Timing::Great);
        }
        let mut perf = Performance::new(&song);
        let advance = perf.advance(
            &song,
            speed,
            PlayMode::Play,
            Seconds(0.),
            Seconds(0.21 * speed.get()),
        );
        assert_eq!(advance.missed, vec![NoteId(0)]);
    }
}

#[test]
fn generated_frame_stalls_and_duplicate_presses_cannot_inflate_a_complete_score() {
    let song = song_from(&"C4 E4 G4 ".repeat(24));
    for speed in [Speed::MIN, Speed::FULL, Speed::MAX] {
        let mut ceiling = Performance::new(&song);
        for note in song.notes() {
            ceiling.press(&song, note.pitch, note.start, speed);
        }
        for seed in 1..=16u32 {
            let mut state = seed;
            let mut perf = Performance::new(&song);
            let mut at = Seconds(-1.);
            while at < song.duration() + Seconds(1.) {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                let next = Seconds(at.0 + (1 + state % 350) as f32 * 0.001 * speed.get());
                at = perf.advance(&song, speed, PlayMode::Play, at, next).time;
                let pitch = n([60, 64, 67][(state as usize >> 16) % 3]);
                perf.press(&song, pitch, at, speed);
                perf.press(&song, pitch, at, speed);
            }
            assert!(perf.complete_run(&song));
            assert_eq!(perf.score().judged(), song.notes().len());
            assert!(perf.score().points <= ceiling.score().points);
            perf.seek(&song, Seconds(0.));
            assert!(!perf.complete_run(&song));
        }
    }
}

#[test]
fn midi_compensation_corrects_hits_and_deadlines_in_real_milliseconds() {
    let song = song();
    for speed in [Speed::MIN, Speed::FULL, Speed::MAX] {
        for mode in [PlayMode::Play, PlayMode::Wait] {
            let mut perf = Performance::new(&song);
            perf.set_midi_offset(100);
            let time = perf
                .advance(
                    &song,
                    speed,
                    mode,
                    Seconds(-0.1),
                    Seconds(0.1 * speed.get()),
                )
                .time;
            assert_eq!(
                hit(perf.press_midi(&song, n(60), time, speed)).1,
                Timing::Perfect
            );
        }
        let mut perf = Performance::new(&song);
        perf.set_midi_offset(100);
        let time = perf
            .advance(
                &song,
                speed,
                PlayMode::Play,
                Seconds(-0.1),
                Seconds(0.25 * speed.get()),
            )
            .time;
        assert_eq!(
            hit(perf.press_midi(&song, n(60), time, speed)).1,
            Timing::Good
        );
        let mut perf = Performance::new(&song);
        perf.set_midi_offset(-100);
        assert_eq!(
            hit(perf.press_midi(&song, n(60), Seconds(-0.1 * speed.get()), speed)).1,
            Timing::Perfect
        );
        assert_eq!(
            hit(perf.press(&song, n(64), Seconds(1.), speed)).1,
            Timing::Perfect
        );
    }
}

#[test]
fn note_length_feedback_uses_the_actual_press_and_release_and_discards_seeks() {
    let song = song();
    let mut performance = Performance::new(&song);
    for (i, pitch) in [60, 64, 67].into_iter().enumerate() {
        let at = Seconds(i as f32 + 0.1);
        hit(performance.press(&song, n(pitch), at, Speed::FULL));
        performance.release(n(pitch), at + Seconds(0.5));
    }
    let insights = performance.insights(&song);
    assert!((insights.held_fraction.unwrap() - 0.5).abs() < 0.001);
    assert!(insights.summary().iter().any(|s| s.contains("50%")));
    performance.seek(&song, Seconds(0.));
    assert_eq!(performance.insights(&song).held_fraction, None);
}

#[test]
fn opposite_timing_errors_do_not_cancel_out_in_feedback() {
    let song = two_hands();
    let mut perf = Performance::new(&song);
    let slow = Speed::new(0.5);
    hit(perf.press(&song, n(60), Seconds(-0.05), slow));
    hit(perf.press(&song, n(48), Seconds(0.05), slow));
    hit(perf.press(&song, n(64), Seconds(1.), slow));
    let insights = perf.insights(&song);
    let spread = insights.spread.unwrap();
    assert_eq!((spread.early, spread.centred, spread.late), (1, 1, 1));
    assert!((spread.mean_absolute.0 - 0.06667).abs() < 0.0001);
    assert!((spread.chord_span.unwrap().0 - 0.2).abs() < 0.0001);
    assert!(!insights.summary().join(" ").contains("Steady timing"));
    perf.set_hands(Hands::Right);
    let right = perf.insights(&song);
    assert_eq!(right.spread.unwrap().late, 0);
    assert_eq!(right.spread.unwrap().chord_span, None);
    assert!((right.mean_offset.unwrap().0 + 0.05).abs() < 0.0001);
}

#[test]
fn pitch_breakdown_uses_real_time_and_omits_unplayed_parts() {
    let piece = two_hands();
    let mut p = Performance::new(&piece);
    p.set_hands(Hands::Right);
    let speed = Speed::new(0.5);
    hit(p.press(&piece, n(60), Seconds(-0.025), speed));
    p.advance(&piece, speed, PlayMode::Play, Seconds(0.), Seconds(3.));
    let rows = p.pitches(&piece);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].pitch, n(64));
    assert_eq!(rows[0].total.missed, 1);
    assert_eq!(rows[0].bias(), None);
    assert_eq!(rows[1].pitch, n(60));
    assert_eq!(rows[1].bars[&0].hits, 1);
    assert!((rows[1].bias().unwrap().0 + 0.05).abs() < 1e-5);
    p.seek(&piece, Seconds(0.5));
    assert_eq!(p.pitches(&piece).len(), 1);
}
