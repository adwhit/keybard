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
