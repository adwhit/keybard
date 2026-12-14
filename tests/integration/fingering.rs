use keybard::builtin::BuiltinSong;
use keybard::fingering::Finger;
use keybard::song::{Hand, Song, Tempo, parse_voice};

fn fingers(voice: &str, hand: Hand) -> Vec<u8> {
    let tempo = Tempo::from_bpm(120.0, 4);
    let song = Song::new("f", tempo, parse_voice(voice, hand, tempo).unwrap()).unwrap();
    song.iter()
        .map(|(id, _)| song.finger(id).number())
        .collect()
}

#[test]
fn five_finger_position() {
    assert_eq!(fingers("C4 D4 E4 F4 G4", Hand::Right), vec![1, 2, 3, 4, 5]);
    assert_eq!(fingers("G4 F4 E4 D4 C4", Hand::Right), vec![5, 4, 3, 2, 1]);
}

#[test]
fn the_left_hand_is_mirrored() {
    assert_eq!(fingers("C3 D3 E3 F3 G3", Hand::Left), vec![5, 4, 3, 2, 1]);
}

#[test]
fn thumb_passes_under_on_a_scale() {
    assert_eq!(
        fingers("C4 D4 E4 F4 G4 A4 B4 C5", Hand::Right),
        vec![1, 2, 3, 1, 2, 3, 4, 5]
    );
}

#[test]
fn fingers_cross_over_the_thumb_coming_down() {
    assert_eq!(
        fingers("C5 B4 A4 G4 F4 E4 D4 C4", Hand::Right),
        vec![5, 4, 3, 2, 1, 3, 2, 1]
    );
}

#[test]
fn a_finger_crosses_over_the_thumb_onto_a_black_key() {
    // The Minuet in G's close: B C B A G (thumb on G), then A B A G F# G.
    // The index crosses over the thumb onto the F#; the thumb on F# would
    // mean the hand shifting down a key mid-phrase and the thumb reaching
    // in between two white keys. (The last G can go either way.)
    let close = fingers(
        "B4@3 C5/0.5 B4/0.5 A4/0.5 G4/0.5 A4 B4/0.5 A4/0.5 G4/0.5 F#4/0.5 G4/3",
        Hand::Right,
    );
    assert_eq!(close[..10], [3, 4, 3, 2, 1, 2, 3, 2, 1, 2]);
}

#[test]
fn the_thumb_still_takes_a_black_key_in_a_black_key_run() {
    // Crossing onto black keys is easier, but a scale on the black keys
    // still runs 1 2 3, thumb under, 1 2: no crossing on every note.
    assert_eq!(
        fingers("C#4 D#4 F#4 G#4 A#4", Hand::Right),
        vec![1, 2, 3, 4, 5]
    );
}

#[test]
fn a_held_note_lets_the_hand_reposition_for_what_comes_next() {
    // The scale should come down 5 4 3 2 1 3 2 1, back to the thumb on C,
    // rather than ending 4 3 2 to set up the black keys that follow. The
    // half note on C gives time to move the hand.
    assert_eq!(
        fingers("C5 B4 A4 G4 F4 E4 D4 C4/2 C#4 D#4 F#4 G#4 A#4", Hand::Right)[..8],
        [5, 4, 3, 2, 1, 3, 2, 1]
    );
}

#[test]
fn the_builtin_scale_starts_and_ends_on_the_thumb() {
    let song = BuiltinSong::Scale.load().unwrap();
    let right: Vec<u8> = song
        .iter()
        .filter(|(_, n)| n.hand == Hand::Right)
        .map(|(id, _)| song.finger(id).number())
        .take(15)
        .collect();
    // Up C D E F G A B C, then down B A G F E D C.
    assert_eq!(right, [1, 2, 3, 1, 2, 3, 4, 5, 4, 3, 2, 1, 3, 2, 1]);
}

#[test]
fn ode_to_joy_sits_in_c_position() {
    assert_eq!(
        fingers("E4 E4 F4 G4 G4 F4 E4 D4 C4 C4 D4 E4 E4 D4 D4", Hand::Right),
        vec![3, 3, 4, 5, 5, 4, 3, 2, 1, 1, 2, 3, 3, 2, 2]
    );
}

#[test]
fn twinkle_reaches_up_with_four_then_five() {
    assert_eq!(
        fingers("C4 C4 G4 G4 A4 A4 G4", Hand::Right),
        vec![1, 1, 4, 4, 5, 5, 4]
    );
}

#[test]
fn chords_spread_across_the_hand() {
    // The triad (sorted by pitch) takes 1-3-5.
    assert_eq!(fingers("C4+E4+G4", Hand::Right), vec![1, 3, 5]);
    // Left hand: lowest note gets the pinky.
    assert_eq!(fingers("C3+G3", Hand::Left), vec![5, 1]);
}

#[test]
fn every_note_of_every_builtin_gets_a_finger() {
    use clap::ValueEnum;
    BuiltinSong::value_variants().iter().for_each(|b| {
        let song = b.load().unwrap();
        song.iter().for_each(|(id, _)| {
            let n = song.finger(id).number();
            assert!((1..=5).contains(&n), "{b:?}");
        });
    });
}

#[test]
fn every_finger_written_into_a_builtin_is_the_one_shown() {
    use clap::ValueEnum;
    BuiltinSong::value_variants().iter().for_each(|b| {
        let song = b.load().unwrap();
        song.iter()
            .filter_map(|(id, note)| note.finger.map(|pin| (id, note, pin)))
            .for_each(|(id, note, pin)| {
                assert_eq!(song.finger(id), pin, "{b:?} {:?}", note.pitch);
            });
    });
}

#[test]
fn twinkle_uses_the_standard_teaching_fingering() {
    let song = BuiltinSong::Twinkle.load().unwrap();
    let right: Vec<u8> = song
        .iter()
        .filter(|(_, n)| n.hand == Hand::Right)
        .map(|(id, _)| song.finger(id).number())
        .collect();
    let opening = [1, 1, 4, 4, 5, 5, 4, 4, 4, 3, 3, 2, 2, 1];
    let middle = [5, 5, 4, 4, 3, 3, 2];
    let expected: Vec<u8> = [&opening[..], &middle, &middle, &opening].concat();
    assert_eq!(right, expected);
}

#[test]
fn finger_numbers_round_trip() {
    assert_eq!(Finger::Thumb.number(), 1);
    assert_eq!(Finger::Pinky.number(), 5);
    assert_eq!(Finger::ALL.len(), 5);
}

#[test]
fn annotations_pin_fingers_and_the_rest_adapts() {
    // Unannotated, C D E F G takes 1-2-3-4-5. Pin E to 1 and the hand must
    // shift: the notes after it follow on from the thumb.
    let pinned = fingers("C4 D4 E4@1 F4 G4", Hand::Right);
    assert_eq!(pinned[2], 1, "the pin holds");
    assert_eq!(pinned[3..], [2, 3], "the hand carries on from the thumb");
    // ...and the thumb passes under from the middle finger, the classic pivot.
    assert_eq!(pinned[..2], [2, 3]);
    // Chord members can be pinned individually.
    assert_eq!(fingers("C4@1+E4@2+G4", Hand::Right)[..2], [1, 2]);
}

#[test]
fn annotations_parse_with_durations_and_reject_bad_fingers() {
    use keybard::song::parse_voice;
    let tempo = Tempo::from_bpm(60.0, 4);
    let notes = parse_voice("E4@3/2 C4", Hand::Right, tempo).unwrap();
    assert_eq!(notes[0].finger, Some(Finger::Middle));
    assert!((notes[0].duration.0 - 2.0).abs() < 1e-6);
    assert_eq!(notes[1].finger, None);
    assert!(parse_voice("E4@6", Hand::Right, tempo).is_err());
    assert!(parse_voice("E4@x", Hand::Right, tempo).is_err());
}

fn shifts(voice: &str, hand: Hand) -> Vec<bool> {
    let tempo = Tempo::from_bpm(120.0, 4);
    let song = Song::new("s", tempo, parse_voice(voice, hand, tempo).unwrap()).unwrap();
    song.iter()
        .map(|(id, _)| song.starts_new_position(id))
        .collect()
}

#[test]
fn shifts_mark_where_the_hand_moves() {
    // The scale moves once: the thumb passes under onto F.
    let scale = shifts("C4 D4 E4 F4 G4 A4 B4 C5", Hand::Right);
    assert_eq!(
        scale,
        vec![false, false, false, true, false, false, false, false]
    );
    // Ode to Joy stays put in C position.
    assert!(
        shifts("E4 E4 F4 G4 G4 F4 E4 D4 C4", Hand::Right)
            .iter()
            .all(|s| !s)
    );
    // Left hand mirrors.
    let left = shifts("G3 F3 E3 D3 C3 B2 A2 G2", Hand::Left);
    assert_eq!(left.iter().filter(|s| **s).count(), 1, "{left:?}");
}

/// The fingers of `hand`'s notes in bars `first..=last` (4/4).
fn bar_fingers(song: &Song, hand: Hand, first: u32, last: u32) -> Vec<(u8, u8)> {
    let bar = song.tempo.seconds_per_beat.0 * 4.0;
    song.iter()
        .filter(|(_, n)| n.hand == hand)
        .filter(|(_, n)| {
            let b = (n.start.0 / bar + 1e-3).floor() as u32 + 1;
            (first..=last).contains(&b)
        })
        .map(|(id, n)| (n.pitch.value(), song.finger(id).number()))
        .collect()
}

#[test]
fn a_repeated_passage_is_fingered_the_same_each_time() {
    // Twinkle's last four bars repeat its first four.
    let song = BuiltinSong::Twinkle.load().unwrap();
    [Hand::Right, Hand::Left].into_iter().for_each(|hand| {
        let opening = bar_fingers(&song, hand, 1, 4);
        let reprise = bar_fingers(&song, hand, 9, 12);
        assert!(!opening.is_empty());
        assert_eq!(opening, reprise, "{hand:?}");
    });
    // Whatever comes just before the repeat.
    let line = "C4 E4 F4 E4 D4 C4 | G4 B4 | C4 E4 F4 E4 D4 C4";
    let all = fingers(line, Hand::Right);
    assert_eq!(all[..6], all[8..], "{all:?}");
}

#[test]
fn written_fingers_still_win_in_a_repeat() {
    let all = fingers("C4 D4 E4 F4 G4 C4 D4 E4@1 F4 G4", Hand::Right);
    assert_eq!(all[..5], [1, 2, 3, 4, 5]);
    assert_eq!(all[7], 1, "the pin holds");
    assert_ne!(all[5..], all[..5], "an annotated copy isn't a repeat");
}

#[test]
fn a_motif_recurring_at_another_point_in_the_bar_is_not_a_repeat() {
    // Bar 5's "F F E E D" starts mid-bar; bar 3's starts on the downbeat. The
    // middle section keeps its own natural fingering from G with the pinky.
    let song = BuiltinSong::Twinkle.load().unwrap();
    assert_eq!(
        bar_fingers(&song, Hand::Right, 5, 6),
        vec![
            (67, 5),
            (67, 5),
            (65, 4),
            (65, 4),
            (64, 3),
            (64, 3),
            (62, 2)
        ]
    );
}

#[test]
fn every_builtin_note_has_its_fingering_written_in() {
    use clap::ValueEnum;
    BuiltinSong::value_variants().iter().for_each(|b| {
        let song = b.load().unwrap();
        let bare: Vec<String> = song
            .iter()
            .filter(|(_, n)| n.finger.is_none())
            .map(|(_, n)| format!("{:?} {}", n.hand, n.pitch))
            .collect();
        assert!(bare.is_empty(), "{b:?}: {bare:?}");
    });
}

/// `hand`'s (pitch, finger) pairs in order.
fn written(song: BuiltinSong, hand: Hand) -> Vec<(u8, u8)> {
    let song = song.load().unwrap();
    song.iter()
        .filter(|(_, n)| n.hand == hand)
        .map(|(id, n)| (n.pitch.value(), song.finger(id).number()))
        .collect()
}

fn fingers_of(pairs: &[(u8, u8)]) -> Vec<u8> {
    pairs.iter().map(|(_, f)| *f).collect()
}

#[test]
fn textbook_fingerings_in_the_builtin_songs() {
    // The C major scale coming down: 5 4 3 2 1, the 3 over the thumb, 2 1.
    let scale = written(BuiltinSong::Scale, Hand::Right);
    assert_eq!(fingers_of(&scale[7..15]), [5, 4, 3, 2, 1, 3, 2, 1]);
    // Fur Elise: E D# E D# E B D C A = 5 4 5 4 5 2 4 3 1.
    let elise = written(BuiltinSong::FurElise, Hand::Right);
    assert_eq!(fingers_of(&elise[..9]), [5, 4, 5, 4, 5, 2, 4, 3, 1]);
    // Minuet in G, bars 5-8: 4 5 4 3 2 | 3 4 3 2 1 | 2 1 2 3 1 | 2, and the
    // repeat's ending 2 3 2 1 2 | 1: the index crosses over the thumb to
    // the F#, rather than the hand shifting to put the thumb on it.
    let minuet = written(BuiltinSong::Minuet, Hand::Right);
    assert_eq!(
        fingers_of(&minuet[16..32]),
        [4, 5, 4, 3, 2, 3, 4, 3, 2, 1, 2, 1, 2, 3, 1, 2]
    );
    assert_eq!(fingers_of(&minuet[minuet.len() - 6..]), [2, 3, 2, 1, 2, 1]);
    assert_eq!(
        minuet[..26],
        minuet[32..58],
        "the repeat matches the first time"
    );
    // Left-hand open fifths are 5 and 1 (lowest note first).
    let bass = written(BuiltinSong::JingleBells, Hand::Left);
    assert_eq!(bass[..2], [(48, 5), (55, 1)]);
}

#[test]
fn no_builtin_steps_to_the_next_key_with_the_same_finger() {
    use clap::ValueEnum;
    BuiltinSong::value_variants().iter().for_each(|b| {
        let song = b.load().unwrap();
        [Hand::Right, Hand::Left].into_iter().for_each(|hand| {
            // The hand's onsets in order: a single note, or a chord.
            let notes: Vec<_> = song.notes().iter().filter(|n| n.hand == hand).collect();
            let onsets: Vec<Vec<_>> = notes
                .chunk_by(|a, b| (a.start.0 - b.start.0).abs() < 1e-4)
                .map(<[_]>::to_vec)
                .collect();
            // Single notes straight after single notes.
            let slips: Vec<String> = onsets
                .windows(2)
                .filter_map(|w| match (w[0].as_slice(), w[1].as_slice()) {
                    ([a], [b]) => Some([*a, *b]),
                    _ => None,
                })
                .filter(|w| {
                    let step = w[0].pitch.value().abs_diff(w[1].pitch.value());
                    // A long note leaves time to move the hand: Twinkle's
                    // teaching fingering takes G then F with 4, after a
                    // half note.
                    let quick = song.tempo.to_beats(w[0].duration).0 < 2.0 - 1e-3;
                    (1..=2).contains(&step)
                        && quick
                        && w[0].finger.is_some()
                        && w[0].finger == w[1].finger
                })
                .map(|w| format!("{} then {} at {:.2}s", w[0].pitch, w[1].pitch, w[1].start.0))
                .collect();
            assert!(
                slips.is_empty(),
                "{b:?} {hand:?}: one finger steps {slips:?}"
            );
        });
    });
}
