use keybard::performance::{NoteStatus, Performance, PlayMode, PressOutcome, Speed, Timing};
use keybard::song::{Hand, NoteId, Seconds, Song, Tempo, parse_voice};

fn repeats() -> Song {
    let tempo = Tempo::from_bpm(60., 4);
    let mut notes = parse_voice("C4 C4", Hand::Right, tempo).unwrap();
    notes[0].duration = Seconds(0.08);
    notes[1].start = Seconds(0.1);
    Song::new("repeats", tempo, notes).unwrap()
}

#[test]
fn regression_wait_targets_the_blocking_note_before_a_calibrated_repeat() {
    let song = repeats();
    for arrival in [0., 0.01] {
        let mut p = Performance::new(&song);
        p.set_midi_offset(-100);
        let now = p
            .advance(
                &song,
                Speed::FULL,
                PlayMode::Wait,
                Seconds(-0.1),
                Seconds(arrival),
            )
            .time;
        let PressOutcome::Hit(hit) = p.press_midi(&song, song.notes()[0].pitch, now, Speed::FULL)
        else {
            panic!("missed first note")
        };
        assert_eq!(hit.note, NoteId(0));
        assert_eq!(hit.timing, Timing::Great);
        assert_eq!(p.status(NoteId(1)), NoteStatus::Pending);
        assert_eq!(
            p.advance(&song, Speed::FULL, PlayMode::Wait, now, Seconds(0.05))
                .time,
            Seconds(0.05)
        );
    }
}

#[test]
fn regression_play_keeps_nearest_calibrated_repeat() {
    let song = repeats();
    let mut p = Performance::new(&song);
    p.set_midi_offset(-100);
    p.advance(
        &song,
        Speed::FULL,
        PlayMode::Play,
        Seconds(-0.1),
        Seconds(0.),
    );
    let PressOutcome::Hit(hit) =
        p.press_midi(&song, song.notes()[0].pitch, Seconds(0.), Speed::FULL)
    else {
        panic!("missed repeat")
    };
    assert_eq!(hit.note, NoteId(1));
    assert_eq!(hit.timing, Timing::Perfect);
}

#[test]
fn regression_inclusive_windows_are_symmetric_at_varied_tempos_and_offsets() {
    let tempo = Tempo::from_bpm(60., 4);
    let song = Song::new(
        "edges",
        tempo,
        parse_voice("C4 D4", Hand::Right, tempo).unwrap(),
    )
    .unwrap();
    for speed in [Speed::FULL, Speed::MIN, Speed::MAX, Speed::new(0.7)] {
        for ms in [0_i16, 100, -100] {
            for delta in [-201_i16, -200, 200, 201] {
                let mut p = Performance::new(&song);
                p.set_midi_offset(ms);
                let t = Seconds(1. + f32::from(ms + delta) / 1000. * speed.get());
                p.advance(&song, speed, PlayMode::Play, Seconds(0.), t);
                let pitch = song.notes()[1].pitch;
                let hit = p.press_midi(&song, pitch, t, speed);
                assert_eq!(
                    matches!(hit, PressOutcome::Hit(_)),
                    delta.abs() == 200,
                    "{speed:?} {ms} {delta} {hit:?}"
                );
                if delta == 201 && ms >= 0 {
                    assert_eq!(p.status(NoteId(1)), NoteStatus::Missed);
                }
            }
        }
    }
}

#[test]
fn regression_boundary_comparisons_survive_large_song_timestamps() {
    let tempo = Tempo::from_bpm(60., 4);
    let mut notes = parse_voice("C4", Hand::Right, tempo).unwrap();
    notes[0].start = Seconds(3600.);
    let song = Song::new("late edges", tempo, notes).unwrap();
    for speed in [Speed::MIN, Speed::FULL, Speed::MAX] {
        for (offset, expected) in [
            (0.05, Timing::Perfect),
            (0.12, Timing::Great),
            (0.2, Timing::Good),
        ] {
            for offset in [-offset, offset] {
                let mut p = Performance::new(&song);
                let time = Seconds(3600. + offset * speed.get());
                p.advance(&song, speed, PlayMode::Play, Seconds(3599.), time);
                let hit = p.press(&song, song.notes()[0].pitch, time, speed);
                assert!(
                    matches!(hit, PressOutcome::Hit(j) if j.timing==expected),
                    "{speed:?} {offset} {hit:?}"
                );
            }
        }
    }
}
