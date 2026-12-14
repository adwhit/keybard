use clap::ValueEnum;
use keybard::exercise::{Exercise, Study};
use keybard::music::PitchClass;
use keybard::song::Hand;

#[test]
fn every_exercise_transposes_without_changing_timing_or_fingering_hand() {
    for &kind in Exercise::value_variants() {
        let study = Study {
            kind,
            tonic: PitchClass::C,
            level: keybard::exercise::Level::Standard,
            seed: 42,
        };
        let c = study.load().unwrap();
        let b = Study {
            tonic: PitchClass::B,
            ..study
        }
        .load()
        .unwrap();
        assert_eq!(c.notes().len(), b.notes().len());
        assert_ne!(c.id(), b.id());
        assert_eq!(c.id(), study.load().unwrap().id());
        for (a, z) in c.notes().iter().zip(b.notes()) {
            assert_eq!(a.pitch.offset(11), Some(z.pitch));
            assert_eq!((a.start, a.duration, a.hand), (z.start, z.duration, z.hand));
        }
    }
}

#[test]
fn inversion_basses_rise_and_voicings_split_across_hands() {
    let study = Study {
        kind: Exercise::Inversions,
        tonic: PitchClass::C,
        level: keybard::exercise::Level::Standard,
        seed: 5,
    };
    let song = study.load().unwrap();
    let bass: Vec<_> = song
        .notes()
        .iter()
        .step_by(3)
        .map(|n| n.pitch.value())
        .collect();
    assert_eq!(bass, [60, 64, 67, 72, 67, 64, 60]);
    let split = Study {
        kind: Exercise::Voicings,
        ..study
    }
    .load()
    .unwrap();
    assert!(split.notes().iter().any(|n| n.hand == Hand::Left));
    assert!(split.notes().iter().any(|n| n.hand == Hand::Right));
}

#[test]
fn generated_reading_varies_by_seed_and_rhythm_includes_offbeats() {
    let study = Study {
        kind: Exercise::Reading,
        tonic: PitchClass::C,
        level: keybard::exercise::Level::Standard,
        seed: 1,
    };
    let a = study.load().unwrap();
    let b = Study { seed: 2, ..study }.load().unwrap();
    assert_ne!(a.id(), b.id());
    assert_eq!(a.bar_count(), 8);
    let rhythm = Study {
        kind: Exercise::Rhythm,
        ..study
    }
    .load()
    .unwrap();
    assert!(rhythm.notes().iter().all(|n| n.pitch.value() == 60));
    assert!(
        rhythm
            .notes()
            .iter()
            .any(|n| (n.start.0 / rhythm.tempo.seconds_per_beat.0).fract() == 0.5)
    );
}

#[test]
fn generated_exercise_runs_headlessly() {
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_keybard"))
        .args([
            "--headless",
            "--no-midi",
            "--autopilot",
            "--exercise",
            "reading",
            "--tonic",
            "F#",
            "--seed",
            "29",
        ])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn ear_intervals_cover_one_octave_without_replacement() {
    use keybard::ear::Ear;
    let questions = Ear::Intervals.questions(29);
    let mut distances = Vec::new();
    for q in questions {
        let notes = q.pitches();
        let step = notes[1].value() - notes[0].value();
        distances.push(step);
        assert_eq!(q.grade(&step.to_string()), Some(true));
        assert_eq!(q.grade(&(step % 12 + 1).to_string()), Some(false));
        assert_eq!(q.grade("13"), None);
        assert!(q.solution().contains("semitones"));
    }
    distances.sort();
    assert_eq!(distances, (1..=12).collect::<Vec<_>>());
}

#[test]
fn echo_grades_pitch_and_order_and_renders_the_written_sequence() {
    use keybard::ear::Ear;
    let questions = Ear::Echo.questions(17);
    assert_eq!(questions, Ear::Echo.questions(17));
    assert_ne!(questions, Ear::Echo.questions(18));
    for q in &questions {
        assert_eq!(q.grade(&q.solution()), Some(true));
        assert_eq!(q.grade("C3 E4 F4 A4"), Some(false));
        assert_eq!(q.grade("C4 E4"), None);
        let song = q.song().unwrap();
        assert_eq!(song.notes().len(), 4);
        for (i, n) in song.notes().iter().enumerate() {
            assert_eq!(n.pitch, q.pitches()[i]);
            assert_eq!(n.start.0, i as f32 * 0.5);
        }
    }
    let samples = keybard::render::render_song(&questions[0].song().unwrap());
    assert!(samples.iter().any(|s| s.abs() > 0.1));
}

#[test]
fn generated_drills_are_repeatable_complete_and_playable() {
    for kind in [
        Exercise::Intervals,
        Exercise::Syncopation,
        Exercise::ContraryMotion,
        Exercise::Independence,
        Exercise::Alberti,
    ] {
        let mut ids = std::collections::HashSet::new();
        for seed in [0, 1, 2, 29, u32::MAX] {
            let study = Study {
                kind,
                tonic: PitchClass::FSharp,
                level: keybard::exercise::Level::Standard,
                seed,
            };
            let song = study.load().unwrap();
            assert!(ids.insert(song.id()), "{kind:?} seed {seed}");
            assert_eq!(song.id(), study.load().unwrap().id());
            assert_eq!(song.bar_count(), 8);
            assert_eq!(song.duration(), song.bar_start(8));
            let eighth = song.tempo.seconds_per_beat.0 / 2.;
            for hand in [Hand::Right, Hand::Left] {
                let line = song
                    .notes()
                    .iter()
                    .filter(|n| n.hand == hand)
                    .collect::<Vec<_>>();
                if hand == Hand::Left && matches!(kind, Exercise::Intervals | Exercise::Syncopation)
                {
                    assert!(line.is_empty());
                    continue;
                }
                assert!(!line.is_empty());
                assert!(line.windows(2).all(|n| n[0].end() <= n[1].start));
                for note in line {
                    assert_eq!((note.start.0 / eighth).fract(), 0.);
                    assert!(note.duration.0 > 0.);
                    assert!(
                        song.key()
                            .contains_pitch_class(note.pitch.pitch_class().semitone())
                    );
                }
            }
        }
    }
}

#[test]
fn hand_patterns_and_offbeats_match_the_exercise() {
    let drill = |kind| {
        Study {
            kind,
            tonic: PitchClass::C,
            level: keybard::exercise::Level::Standard,
            seed: 17,
        }
        .load()
        .unwrap()
    };
    let contrary = drill(Exercise::ContraryMotion);
    for pair in contrary.notes().as_chunks::<2>().0 {
        assert_eq!(pair[0].start, pair[1].start);
        assert_eq!(
            pair[0].pitch.diatonic_step() + pair[1].pitch.diatonic_step(),
            2 * keybard::music::MidiNote::MIDDLE_C.diatonic_step() - 7
        );
    }
    let sync = drill(Exercise::Syncopation);
    assert!(
        sync.notes()
            .iter()
            .any(|n| n.start.0 % 0.75 == 0.375 && n.duration.0 >= 0.75)
    );
    let independent = drill(Exercise::Independence);
    assert!(independent.notes().iter().any(|a| {
        a.hand == Hand::Left
            && independent
                .notes()
                .iter()
                .any(|b| b.hand == Hand::Right && b.start > a.start && b.start < a.end())
    }));
    let alberti = drill(Exercise::Alberti);
    let bass = alberti
        .notes()
        .iter()
        .filter(|n| n.hand == Hand::Left)
        .collect::<Vec<_>>();
    assert_eq!(bass.len(), 64);
    for group in bass.as_chunks::<4>().0 {
        assert!(group[0].pitch < group[2].pitch && group[2].pitch < group[1].pitch);
        assert_eq!(group[1].pitch, group[3].pitch);
    }
}

#[test]
fn only_the_selected_study_is_saved_and_restores_with_its_seed() {
    use keybard::app::songs::{Playlist, SongSource};
    use keybard::saves::Saves;
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let entry = |kind| {
        SongSource::Study(Study {
            kind,
            tonic: PitchClass::ASharp,
            level: keybard::exercise::Level::Standard,
            seed: 29,
        })
    };
    let playlist = Playlist::new(
        vec![entry(Exercise::Intervals), entry(Exercise::Alberti)],
        1,
    );
    playlist.remember_files(&saves).unwrap();
    playlist.remember_files(&saves).unwrap();
    let mut restored = Playlist::default();
    restored.restore_files(&saves);
    assert_eq!(restored.entries(), [entry(Exercise::Alberti)]);
    let song = playlist.entries()[1].load().unwrap();
    assert_eq!(restored.select_id(song.id()), Some(song));
}

#[test]
fn contrary_motion_closes_on_both_tonics_and_intervals_cover_the_octave() {
    for seed in 0..16 {
        let exercise = |kind| {
            Study {
                kind,
                tonic: PitchClass::C,
                level: keybard::exercise::Level::Standard,
                seed,
            }
            .load()
            .unwrap()
        };
        let contrary = exercise(Exercise::ContraryMotion);
        let last = contrary
            .notes()
            .iter()
            .rev()
            .take(2)
            .map(|note| note.pitch.value())
            .collect::<Vec<_>>();
        assert_eq!(last, [60, 48]);
        let intervals = exercise(Exercise::Intervals);
        let mut spans = intervals.notes()[..28]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|group| (group[0].pitch.diatonic_step() - group[1].pitch.diatonic_step()).abs())
            .collect::<Vec<_>>();
        spans.sort_unstable();
        assert_eq!(spans, [1, 2, 3, 4, 5, 6, 7]);
    }
}

#[test]
fn adaptive_levels_require_consistent_results_and_reset_between_players() {
    use keybard::exercise::Level;
    use keybard::performance::Score;
    use keybard::saves::{Collection, PlayerName, Saves};
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let a = PlayerName::new("Alice").unwrap();
    let b = PlayerName::new("Ben").unwrap();
    let mut player = Collection::default();
    let mut study = Study {
        kind: Exercise::Reading,
        tonic: PitchClass::C,
        seed: 12,
        level: Level::Easy,
    };
    let high = Score {
        perfect: 19,
        missed: 1,
        ..Default::default()
    };
    let low = Score {
        perfect: 8,
        missed: 12,
        ..Default::default()
    };
    assert_eq!(player.record_study(study, &high, Level::Easy), Level::Easy);
    player.save(&saves, &a);
    let mut player = Collection::load(&saves, &a);
    assert_eq!(
        player.record_study(study, &high, Level::Easy),
        Level::Standard
    );
    assert_eq!(
        player.study_level(Exercise::Intervals, Level::Easy),
        Level::Easy
    );
    player.save(&saves, &a);
    assert_eq!(
        Collection::load(&saves, &b).study_level(Exercise::Reading, Level::Easy),
        Level::Easy
    );
    study.level = Level::Standard;
    assert_eq!(
        player.record_study(study, &low, Level::Easy),
        Level::Standard
    );
    assert_eq!(
        player.record_study(study, &high, Level::Easy),
        Level::Standard
    );
    assert_eq!(
        player.record_study(study, &low, Level::Easy),
        Level::Standard
    );
    assert_eq!(player.record_study(study, &low, Level::Easy), Level::Easy);
}

#[test]
fn adaptive_levels_change_tempo_and_note_density_without_changing_saved_material() {
    use keybard::exercise::Level;
    let load = |level| {
        Study {
            kind: Exercise::Independence,
            tonic: PitchClass::G,
            seed: 7,
            level,
        }
        .load()
        .unwrap()
    };
    let easy = load(Level::Easy);
    let normal = load(Level::Standard);
    let hard = load(Level::Hard);
    assert!(easy.duration() > normal.duration() && normal.duration() > hard.duration());
    assert!(easy.notes().len() < normal.notes().len() && normal.notes().len() < hard.notes().len());
    assert_eq!(easy.id(), load(Level::Easy).id());
    assert_ne!(easy.id(), hard.id());
    assert_eq!(hard.bar_count(), 8);
}

#[test]
fn starting_level_uses_scored_builtin_results() {
    use keybard::{
        builtin::BuiltinSong,
        exercise::Level,
        performance::{Hands, PlayMode, Score},
        records::{RecordKey, Records},
    };
    let mut records = Records::default();
    let song = BuiltinSong::FurElise.load().unwrap().id();
    let best = Score {
        perfect: 30,
        points: 15000,
        ..Default::default()
    };
    assert_eq!(Level::starting(&records), Level::Easy);
    records.submit(
        RecordKey {
            song,
            mode: PlayMode::Wait,
            hands: Hands::Both,
        },
        &best,
    );
    assert_eq!(Level::starting(&records), Level::Easy);
    records.submit(
        RecordKey {
            song,
            mode: PlayMode::Play,
            hands: Hands::Both,
        },
        &best,
    );
    assert_eq!(Level::starting(&records), Level::Hard);
}

#[test]
fn all_exercise_levels_keep_the_beat_grid_and_remain_in_range() {
    use keybard::exercise::Level;
    for &kind in Exercise::value_variants() {
        for level in [Level::Easy, Level::Standard, Level::Hard] {
            for tonic in [PitchClass::C, PitchClass::B] {
                let study = Study {
                    kind,
                    tonic,
                    level,
                    seed: 31,
                };
                let song = study.load().unwrap();
                let tick = song.tempo.seconds_per_beat.0 / 2.;
                assert!(song.notes().iter().all(|n| (n.start.0 / tick).fract() == 0.
                    && n.duration.0 > 0.
                    && (21..=108).contains(&n.pitch.value())));
                if kind.varies() {
                    assert_eq!(song.duration(), song.bar_start(8));
                }
            }
        }
    }
}
