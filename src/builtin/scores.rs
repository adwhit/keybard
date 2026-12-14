//! The song book's scores, easiest first. Each is a public-domain tune;
//! the "full" arrangements are our own.
//!
//! Fingering is written in (`@n`) for the simple tunes, as they're taught;
//! where a tune has no settled teaching fingering (Amazing Grace, the
//! lullaby, the full arrangements) the fingering model chooses.

use super::{Difficulty, Score};

pub(super) const ODE_TO_JOY: Score = Score {
    difficulty: Difficulty::of(2),
    title: "Ode to Joy (Beethoven)",
    bpm: 116.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    // Fingering: the right hand stays in C position (thumb on middle C),
    // the thumb dropping to the low G that ends the middle section.
    // Left-hand fifths and octaves take the pinky and thumb.
    right: "
        !mf
        E4@3 E4@3 F4@4 G4@5 | G4@5 F4@4 E4@3 D4@2 | C4@1 C4@1 D4@2 E4@3 | E4@3/1.5 D4@2/0.5 D4@2/2 |
        E4@3 E4@3 F4@4 G4@5 | G4@5 F4@4 E4@3 D4@2 | C4@1 C4@1 D4@2 E4@3 | D4@2/1.5 C4@1/0.5 C4@1/2 |
        !f D4@2 D4@2 E4@3 C4@1 | D4@2 E4@3/0.5 F4@4/0.5 E4@3 C4@1 | D4@2 E4@3/0.5 F4@4/0.5 E4@3 D4@2 | C4@1 D4@2 G3@1/2 |
        !mf E4@3 E4@3 F4@4 G4@5 | G4@5 F4@4 E4@3 D4@2 | C4@1 C4@1 D4@2 E4@3 | D4@2/1.5 C4@1/0.5 C4@1/2 |
    ",
    left: "
        !mf
        C3@5+G3@1/4 | G2@5+G3@1/4 | C3@5+G3@1/4 | G2@5+G3@1/4 |
        C3@5+G3@1/4 | G2@5+G3@1/4 | C3@5+G3@1/2 A2@5+E3@1/2 | G2@5+D3@1/2 C3@5+G3@1/2 |
        !f G2@5+D3@1/4 | C3@5+G3@1/4 | G2@5+D3@1/4 | C3@2/2 B2@3/2 |
        !mf C3@5+G3@1/4 | G2@5+G3@1/4 | C3@5+G3@1/2 A2@5+E3@1/2 | G2@5+D3@1/2 C3@5+G3@1/2 |
    ",
};

pub(super) const TWINKLE: Score = Score {
    difficulty: Difficulty::of(2),
    title: "Twinkle, Twinkle, Little Star",
    bpm: 110.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    // Fingering: the standard teaching fingering for the right hand (thumb on
    // middle C, ring finger on G, pinky reaching to A). The left-hand bass
    // stays around C position, the pinky reaching down to the low G.
    right: "
        !p
        C4@1 C4@1 G4@4 G4@4 | A4@5 A4@5 G4@4/2 | F4@4 F4@4 E4@3 E4@3 | D4@2 D4@2 C4@1/2 |
        G4@5 G4@5 F4@4 F4@4 | E4@3 E4@3 D4@2/2 | G4@5 G4@5 F4@4 F4@4 | E4@3 E4@3 D4@2/2 |
        C4@1 C4@1 G4@4 G4@4 | A4@5 A4@5 G4@4/2 | F4@4 F4@4 E4@3 E4@3 | D4@2 D4@2 C4@1/2 |
    ",
    left: "
        !p
        C3@5/2 E3@3/2 | F3@2/2 E3@3/2 | D3@4/2 C3@5/2 | G2@5/2 C3@2/2 |
        E3@1/2 D3@2/2 | C3@3/2 G2@5/2 | E3@1/2 D3@2/2 | C3@3/2 G2@5/2 |
        C3@5/2 E3@3/2 | F3@2/2 E3@3/2 | D3@4/2 C3@5/2 | G2@5/2 C3@2/2 |
    ",
};

pub(super) const SCALE: Score = Score {
    difficulty: Difficulty::of(3),
    title: "C major scale, hands together",
    bpm: 90.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    // Fingering: the standard one-octave C major scale fingering for each
    // hand, then the black keys in their groups of two and three.
    right: "
        C4@1 D4@2 E4@3 F4@1 | G4@2 A4@3 B4@4 C5@5 | B4@4 A4@3 G4@2 F4@1 | E4@3 D4@2 C4@1/2 |
        C#4@2 D#4@3 F#4@2 G#4@3 | A#4@4/4 |
    ",
    left: "
        C3@5 D3@4 E3@3 F3@2 | G3@1 A3@3 B3@2 C4@1 | B3@2 A3@3 G3@1 F3@2 | E3@3 D3@4 C3@5/2 |
        C#3@3 D#3@2 F#3@4 G#3@3 | A#3@2/4 |
    ",
};

/// Beat = eighth note, so the sixteenths read as flagged notes.
pub(super) const FUR_ELISE: Score = Score {
    difficulty: Difficulty::of(6),
    title: "Fur Elise, opening (Beethoven)",
    bpm: 140.0,
    beats_per_bar: 3,
    // 3/8: the printed score beams each bar's sixteenths together.
    beam_group: 3.0,
    right: "
        !pp
        R/2 E5@5/0.5 D#5@4/0.5 |
        E5@5/0.5 D#5@4/0.5 E5@5/0.5 B4@2/0.5 D5@4/0.5 C5@3/0.5 |
        A4@1 R/0.5 C4@1/0.5 E4@2/0.5 A4@3/0.5 |
        B4@4 R/0.5 E4@1/0.5 G#4@3/0.5 B4@4/0.5 |
        C5@5 R/0.5 E4@1/0.5 E5@5/0.5 D#5@4/0.5 |
        E5@5/0.5 D#5@4/0.5 E5@5/0.5 B4@2/0.5 D5@4/0.5 C5@3/0.5 |
        A4@1 R/0.5 C4@1/0.5 E4@2/0.5 A4@3/0.5 |
        B4@4 R/0.5 E4@1/0.5 C5@4/0.5 B4@3/0.5 |
        A4@2/3 |
    ",
    left: "
        !pp
        R/3 | R/3 |
        A2@5/0.5 E3@2/0.5 A3@1/0.5 R/1.5 |
        E2@5/0.5 E3@2/0.5 G#3@1/0.5 R/1.5 |
        A2@5/0.5 E3@2/0.5 A3@1/0.5 R/1.5 |
        R/3 |
        A2@5/0.5 E3@2/0.5 A3@1/0.5 R/1.5 |
        E2@5/0.5 E3@2/0.5 G#3@1/0.5 R/1.5 |
        A2@5/3 |
    ",
};

/// The opening phrase twice, as written: the first time it stops on A, the
/// second time it comes home to G. The repeat is fingered as the first
/// time; the closing A B A G F# G stays put, 2 3 2 1, with the index
/// crossing over the thumb to the F# (no thumb on the black key) and the
/// thumb back on G.
pub(super) const MINUET: Score = Score {
    difficulty: Difficulty::of(6),
    title: "Minuet in G (Petzold), simplified",
    bpm: 120.0,
    beats_per_bar: 3,
    beam_group: 1.0,
    right: "
        !mf
        D5@5 G4@1/0.5 A4@2/0.5 B4@3/0.5 C5@4/0.5 | D5@5 G4@1 G4@1 |
        E5@3 C5@1/0.5 D5@2/0.5 E5@3/0.5 F#5@4/0.5 | G5@5 G4@1 G4@1 |
        C5@4 D5@5/0.5 C5@4/0.5 B4@3/0.5 A4@2/0.5 | B4@3 C5@4/0.5 B4@3/0.5 A4@2/0.5 G4@1/0.5 |
        F#4@2 G4@1/0.5 A4@2/0.5 B4@3/0.5 G4@1/0.5 | A4@2/3 |
        D5@5 G4@1/0.5 A4@2/0.5 B4@3/0.5 C5@4/0.5 | D5@5 G4@1 G4@1 |
        E5@3 C5@1/0.5 D5@2/0.5 E5@3/0.5 F#5@4/0.5 | G5@5 G4@1 G4@1 |
        C5@4 D5@5/0.5 C5@4/0.5 B4@3/0.5 A4@2/0.5 | B4@3 C5@4/0.5 B4@3/0.5 A4@2/0.5 G4@1/0.5 |
        A4@2 B4@3/0.5 A4@2/0.5 G4@1/0.5 F#4@2/0.5 | G4@1/3 |
    ",
    left: "
        !mf
        G3@5+B3@3/2 A3@4 | B3@3/3 |
        C4@2/3 | B3@3/3 |
        A3@4/3 | G3@5/3 |
        D4@1 B3@3 G3@5 | D4@1 D3@5/2 |
        G3@5+B3@3/2 A3@4 | B3@3/3 |
        C4@2/3 | B3@3/3 |
        A3@4/3 | G3@5/3 |
        C4@2 D4@1 D3@5 | G3@1/2 G2@5 |
    ",
};

pub(super) const JINGLE_BELLS: Score = Score {
    difficulty: Difficulty::of(3),
    title: "Jingle Bells, chorus (Pierpont)",
    bpm: 144.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    // Fingering: the right hand stays in C position (thumb on middle C).
    // Left-hand fifths take the pinky and thumb; G with B takes 5 and 3.
    right: "
        !f
        E4@3 E4@3 E4@3/2 | E4@3 E4@3 E4@3/2 | E4@3 G4@5 C4@1/1.5 D4@2/0.5 | E4@3/4 |
        F4@4 F4@4 F4@4/1.5 F4@4/0.5 | F4@4 E4@3 E4@3 E4@3/0.5 E4@3/0.5 | E4@3 D4@2 D4@2 E4@3 | D4@2/2 G4@5/2 |
        E4@3 E4@3 E4@3/2 | E4@3 E4@3 E4@3/2 | E4@3 G4@5 C4@1/1.5 D4@2/0.5 | E4@3/4 |
        F4@4 F4@4 F4@4 F4@4 | F4@4 E4@3 E4@3 E4@3/0.5 E4@3/0.5 | G4@5 G4@5 F4@4 D4@2 | C4@1/4 |
    ",
    left: "
        !f
        C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+G3@1/4 |
        F2@5+C3@1/4 | C3@5+G3@1/4 | G2@5+D3@1/4 | G2@5+B2@3/4 |
        C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+G3@1/4 |
        F2@5+C3@1/4 | C3@5+G3@1/4 | G2@5+D3@1/4 | C3@5+G3@1/4 |
    ",
};

pub(super) const MARY: Score = Score {
    title: "Mary Had a Little Lamb",
    difficulty: Difficulty::of(1),
    bpm: 116.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    // Fingering: right hand in C position (thumb on middle C); the left
    // hand's fifths take the pinky and thumb.
    right: "
        !mf
        E4@3 D4@2 C4@1 D4@2 | E4@3 E4@3 E4@3/2 | D4@2 D4@2 D4@2/2 | E4@3 G4@5 G4@5/2 |
        E4@3 D4@2 C4@1 D4@2 | E4@3 E4@3 E4@3 E4@3 | D4@2 D4@2 E4@3 D4@2 | C4@1/4 |
    ",
    left: "
        !mf
        C3@5+G3@1/4 | C3@5+G3@1/4 | G2@5+D3@1/4 | C3@5+G3@1/4 |
        C3@5+G3@1/4 | C3@5+G3@1/4 | G2@5+D3@1/4 | C3@5+G3@1/4 |
    ",
};

pub(super) const AU_CLAIR_DE_LA_LUNE: Score = Score {
    title: "Au Clair de la Lune",
    difficulty: Difficulty::of(2),
    bpm: 100.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    // Fingering: C position, except the middle line, which sits a fourth
    // lower with the thumb on G (pinky on D).
    right: "
        !p
        C4@1 C4@1 C4@1 D4@2 | E4@3/2 D4@2/2 | C4@1 E4@3 D4@2 D4@2 | C4@1/4 |
        C4@1 C4@1 C4@1 D4@2 | E4@3/2 D4@2/2 | C4@1 E4@3 D4@2 D4@2 | C4@1/4 |
        !mf D4@5 D4@5 D4@5 D4@5 | A3@2/2 A3@2/2 | D4@5 C4@4 B3@3 A3@2 | G3@1/4 |
        !p C4@1 C4@1 C4@1 D4@2 | E4@3/2 D4@2/2 | C4@1 E4@3 D4@2 D4@2 | C4@1/4 |
    ",
    left: "
        !p
        C3@5+G3@1/4 | C3@5+G3@1/2 G2@5+D3@1/2 | C3@5+G3@1/2 G2@5+D3@1/2 | C3@5+G3@1/4 |
        C3@5+G3@1/4 | C3@5+G3@1/2 G2@5+D3@1/2 | C3@5+G3@1/2 G2@5+D3@1/2 | C3@5+G3@1/4 |
        !mf G2@5+D3@1/4 | D3@5+F3@3/4 | G2@5+D3@1/4 | G2@5+B2@3/4 |
        !p C3@5+G3@1/4 | C3@5+G3@1/2 G2@5+D3@1/2 | C3@5+G3@1/2 G2@5+D3@1/2 | C3@5+G3@1/4 |
    ",
};

pub(super) const LONDON_BRIDGE: Score = Score {
    title: "London Bridge",
    difficulty: Difficulty::of(2),
    bpm: 120.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    // Fingering: thumb on D, so the pinky reaches the A; the thumb steps
    // down to C for the last note. Twice through, the second time louder.
    right: "
        !mp
        G4@4/1.5 A4@5/0.5 G4@4 F4@3 | E4@2 F4@3 G4@4/2 | D4@1 E4@2 F4@3/2 | E4@2 F4@3 G4@4/2 |
        G4@4/1.5 A4@5/0.5 G4@4 F4@3 | E4@2 F4@3 G4@4/2 | D4@1/2 G4@4/2 | E4@2/2 C4@1/2 |
        !mf
        G4@4/1.5 A4@5/0.5 G4@4 F4@3 | E4@2 F4@3 G4@4/2 | D4@1 E4@2 F4@3/2 | E4@2 F4@3 G4@4/2 |
        G4@4/1.5 A4@5/0.5 G4@4 F4@3 | E4@2 F4@3 G4@4/2 | D4@1/2 G4@4/2 | E4@2/2 C4@1/2 |
    ",
    left: "
        !mp
        C3@5+G3@1/4 | C3@5+G3@1/4 | G2@5+D3@1/4 | C3@5+G3@1/4 |
        C3@5+G3@1/4 | C3@5+G3@1/4 | G2@5+D3@1/4 | C3@5+G3@1/4 |
        !mf
        C3@5+G3@1/4 | C3@5+G3@1/4 | G2@5+D3@1/4 | C3@5+G3@1/4 |
        C3@5+G3@1/4 | C3@5+G3@1/4 | G2@5+D3@1/4 | C3@5+G3@1/4 |
    ",
};

pub(super) const FRERE_JACQUES: Score = Score {
    title: "Frere Jacques",
    difficulty: Difficulty::of(3),
    bpm: 112.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    // Fingering: C position, then thumb on D for "G A G F E C", and thumb
    // on G for the "ding, dang, dong" C G C.
    right: "
        !mf
        C4@1 D4@2 E4@3 C4@1 | C4@1 D4@2 E4@3 C4@1 | E4@3 F4@4 G4@5/2 | E4@3 F4@4 G4@5/2 |
        G4@4/0.5 A4@5/0.5 G4@4/0.5 F4@3/0.5 E4@2 C4@1 | G4@4/0.5 A4@5/0.5 G4@4/0.5 F4@3/0.5 E4@2 C4@1 |
        C4@4 G3@1 C4@4/2 | C4@4 G3@1 C4@4/2 |
    ",
    left: "
        !mf
        C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+G3@1/4 |
        C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+E3@3/4 | C3@5+E3@3/4 |
    ",
};

/// Beat = eighth note: 6/8, beamed in threes (198 is a dotted quarter at 66).
pub(super) const ROW_YOUR_BOAT: Score = Score {
    title: "Row, Row, Row Your Boat",
    difficulty: Difficulty::of(3),
    bpm: 198.0,
    beats_per_bar: 6,
    beam_group: 3.0,
    // Fingering: C position; "merrily" moves the thumb to G (C C C on the
    // fourth finger), then 3 crosses over to E and the thumb returns to C.
    // Twice through, the second time softly.
    right: "
        !mf
        C4@1/3 C4@1/3 | C4@1/2 D4@2 E4@3/3 | E4@3/2 D4@2 E4@3/2 F4@4 | G4@5/6 |
        C5@4 C5@4 C5@4 G4@1 G4@1 G4@1 | E4@3 E4@3 E4@3 C4@1 C4@1 C4@1 | G4@5/2 F4@4 E4@3/2 D4@2 | C4@1/6 |
        !p
        C4@1/3 C4@1/3 | C4@1/2 D4@2 E4@3/3 | E4@3/2 D4@2 E4@3/2 F4@4 | G4@5/6 |
        C5@4 C5@4 C5@4 G4@1 G4@1 G4@1 | E4@3 E4@3 E4@3 C4@1 C4@1 C4@1 | G4@5/2 F4@4 E4@3/2 D4@2 | C4@1/6 |
    ",
    left: "
        !mf
        C3@5+G3@1/6 | C3@5+G3@1/6 | C3@5+G3@1/6 | C3@5+G3@1/6 |
        C3@5+G3@1/6 | C3@5+G3@1/6 | G2@5+D3@1/6 | C3@5+G3@1/6 |
        !p
        C3@5+G3@1/6 | C3@5+G3@1/6 | C3@5+G3@1/6 | C3@5+G3@1/6 |
        C3@5+G3@1/6 | C3@5+G3@1/6 | G2@5+D3@1/6 | C3@5+G3@1/6 |
    ",
};

pub(super) const SAINTS: Score = Score {
    title: "When the Saints Go Marching In",
    difficulty: Difficulty::of(3),
    bpm: 160.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    // Fingering: the right hand never leaves C position.
    right: "
        !mf
        R C4@1 E4@3 F4@4 | G4@5/4 | R C4@1 E4@3 F4@4 | G4@5/4 |
        R C4@1 E4@3 F4@4 | G4@5/2 E4@3/2 | C4@1/2 E4@3/2 | D4@2/4 |
        !f
        R E4@3 E4@3 D4@2 | C4@1/3 C4@1 | E4@3/2 G4@5 G4@5 | F4@4/4 |
        !mf
        R C4@1 E4@3 F4@4 | G4@5/2 E4@3/2 | C4@1/2 D4@2/2 | C4@1/4 |
    ",
    left: "
        !mf
        C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+G3@1/4 |
        C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+G3@1/4 | G2@5+D3@1/4 |
        !f
        C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+G3@1/4 | F2@5+C3@1/4 |
        !mf
        C3@5+G3@1/4 | C3@5+G3@1/4 | C3@5+G3@1/2 G2@5+D3@1/2 | C3@5+G3@1/4 |
    ",
};

/// The tune "New Britain", in 3/4 from its pickup.
pub(super) const AMAZING_GRACE: Score = Score {
    title: "Amazing Grace",
    difficulty: Difficulty::of(4),
    bpm: 84.0,
    beats_per_bar: 3,
    beam_group: 1.0,
    // Fingering: no settled teaching fingering for this range, so a
    // stretched position, G A C D E on 1 to 5; the hand moves up to C
    // position for the high G, and back down on its long note.
    right: "
        !mp
        R/2 G3@1 | C4@3/2 E4@5/0.5 C4@3/0.5 | E4@5/2 D4@4 | C4@3/2 A3@2 | G3@1/2 G3@1 |
        C4@3/2 E4@5/0.5 C4@3/0.5 | E4@5/2 D4@4 | G4@5/3 | R/2 E4@3 |
        !mf
        G4@5/2 E4@5/0.5 C4@3/0.5 | E4@5/2 D4@4 | C4@3/2 A3@2 | G3@1/2 G3@1 |
        !mp
        C4@3/2 E4@5/0.5 C4@3/0.5 | E4@5/2 D4@4 | C4@3/3 |
    ",
    left: "
        !mp
        R/3 | C3@5+G3@1/3 | C3@5+G3@1/3 | F2@5+C3@1/3 | C3@5+E3@3/3 |
        C3@5+G3@1/3 | G2@5+D3@1/3 | G2@5+D3@1/3 | G2@5+D3@1/3 |
        !mf
        C3@5+G3@1/3 | C3@5+G3@1/3 | F2@5+C3@1/3 | C3@5+E3@3/3 |
        !mp
        C3@5+G3@1/3 | G2@5+D3@1/3 | C3@5+G3@1/3 |
    ",
};

/// Thirds and sixths under the tune, a bass-and-chord left hand, little
/// runs where the tune holds, and a closing flourish.
pub(super) const TWINKLE_FULL: Score = Score {
    title: "Twinkle, Twinkle, full arrangement",
    difficulty: Difficulty::of(4),
    bpm: 110.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    right: "
        !p
        C4@1 C4@1 E4@3+G4@5 E4@3+G4@5 | F4@3+A4@5 F4@3+A4@5 E4@2+G4@4/2 |
        D4@3+F4@5 D4@3+F4@5 C4@2+E4@4 C4@2+E4@4 | B3@1+D4@3 B3@1+D4@3 C4@2/2 |
        !mf
        E4@3+G4@5 E4@3+G4@5 D4@2+F4@4 D4@2+F4@4 | C4@1+E4@3 C4@1+E4@3 B3@1+D4@2/2 |
        E4@3+G4@5 E4@3+G4@5 D4@2+F4@4 D4@2+F4@4 | C4@1+E4@3 C4@1+E4@3 B3@1+D4@2/2 |
        !p
        C4@1 C4@1 E4@3+G4@5 E4@3+G4@5 | F4@3+A4@5 F4@3+A4@5 E4@2+G4@4/2 |
        D4@3+F4@5 D4@3+F4@5 C4@2+E4@4 C4@2+E4@4 | B3@1+D4@3 B3@1+D4@3 C4@2/2 |
        C4@1/0.5 E4@2/0.5 G4@3/0.5 C5@5/0.5 E4@1+G4@2+C5@5/2 |
    ",
    left: "
        !p
        C3@5 E3@3+G3@1 G2@5 E3@2+G3@1 | F2@5 A2@3+C3@1 C3@5 E3@2+G3@1 | F2@5 A2@3+C3@1 C3@5 E3@3+G3@1 | G2@5 B2@3+D3@1 C3@4/0.5 D3@3/0.5 E3@2/0.5 G3@1/0.5 |
        !mf
        C3@5 E3@3+G3@1 G2@5 B2@4+F3@1 | C3@5 E3@3+G3@1 G2@5/0.5 A2@4/0.5 B2@3/0.5 D3@1/0.5 |
        C3@5 E3@3+G3@1 G2@5 B2@4+F3@1 | C3@5 E3@3+G3@1 G2@5/0.5 A2@4/0.5 B2@3/0.5 D3@1/0.5 |
        !p
        C3@5 E3@3+G3@1 G2@5 E3@2+G3@1 | F2@5 A2@3+C3@1 C3@5 E3@2+G3@1 | F2@5 A2@3+C3@1 C3@5 E3@3+G3@1 | G2@5 B2@3+D3@1 C3@5+E3@3+G3@1/2 |
        C3@1/2 C2@5+C3@1/2 |
    ",
};

/// Brahms's Wiegenlied, in C from its pickup, over an "oom-pah-pah" left
/// hand. Beat = quarter note, so the eighths are beamed in pairs.
pub(super) const LULLABY: Score = Score {
    title: "Lullaby (Brahms)",
    difficulty: Difficulty::of(5),
    bpm: 76.0,
    beats_per_bar: 3,
    beam_group: 1.0,
    // Fingering: no settled teaching fingering; this keeps five-finger
    // positions, moving the hand on long notes and between phrases. On
    // "B A G B | C" the hand drifts up as 4 reaches the B, so C falls
    // under 5 rather than the pinky stepping from B to C.
    right: "
        !p
        R/2 E4@1/0.5 E4@1/0.5 | G4@3/1.5 E4@1/0.5 E4@1 | G4@3/1.5 E4@1/0.5 G4@2 | C5@5 B4@4/1.5 A4@3/0.5 |
        A4@5 G4@4 D4@1/0.5 E4@2/0.5 | F4@3 D4@1 D4@1/0.5 E4@2/0.5 | F4@3/1.5 D4@1/0.5 F4@2 | B4@4/0.5 A4@3/0.5 G4@2 B4@4 |
        !mp
        C5@5/2 C4@1/0.5 C4@1/0.5 | C5@5/2 A4@3/0.5 F4@1/0.5 | G4@2/2 E4@3/0.5 C4@1/0.5 | F4@3 G4@4 A4@5 |
        !p
        G4@4/2 C4@1/0.5 C4@1/0.5 | C5@5/2 A4@3/0.5 F4@1/0.5 | G4@2/2 E4@3/0.5 C4@1/0.5 | F4@4 E4@3 D4@2 | C4@1/3 |
    ",
    left: "
        !p
        R/3 |
        C3@5 E3@3+G3@1 E3@3+G3@1 | C3@5 E3@3+G3@1 E3@3+G3@1 | G2@5 B2@3+F3@1 B2@3+F3@1 |
        G2@5 B2@3+F3@1 B2@3+F3@1 | G2@5 B2@3+F3@1 B2@3+F3@1 | G2@5 B2@3+F3@1 B2@3+F3@1 | G2@5 B2@3+D3@1 B2@3+D3@1 |
        !mp
        C3@5 E3@3+G3@1 E3@3+G3@1 | F2@5 A2@3+C3@1 A2@3+C3@1 | C3@5 E3@3+G3@1 E3@3+G3@1 | F2@5 A2@3+C3@1 A2@3+C3@1 |
        !p
        C3@5 E3@3+G3@1 E3@3+G3@1 | F2@5 A2@3+C3@1 A2@3+C3@1 | C3@5 E3@3+G3@1 E3@3+G3@1 | G2@5 B2@3+F3@1 B2@3+F3@1 | C3@5+E3@3+G3@1/3 |
    ",
};

/// The tune with harmony under it, a rolling (Alberti) left hand in
/// eighths, and a two-bar ending.
pub(super) const ODE_TO_JOY_FULL: Score = Score {
    title: "Ode to Joy, full arrangement",
    difficulty: Difficulty::of(5),
    bpm: 116.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    right: "
        !mf
        C4@1+E4@3 E4@3 F4@4 E4@3+G4@5 | E4@3+G4@5 F4@4 E4@3 B3@1+D4@2 | C4@1 C4@1 D4@2 C4@1+E4@3 | C4@1+E4@3/1.5 D4@2/0.5 B3@1+D4@2/2 |
        C4@1+E4@3 E4@3 F4@4 E4@3+G4@5 | E4@3+G4@5 F4@4 E4@3 B3@1+D4@2 | C4@1 C4@1 D4@2 C4@1+E4@3 | B3@1+D4@2/1.5 C4@1/0.5 C4@1/2 |
        !f
        B3@1+D4@3 B3@1+D4@3 C4@2+E4@4 C4@2 | B3@1+D4@3 E4@4/0.5 F4@5/0.5 C4@2+E4@4 C4@2 | B3@1+D4@3 E4@4/0.5 F4@5/0.5 C4@2+E4@4 B3@1+D4@3 | C4@2 D4@3 G3@1/2 |
        !mf
        C4@1+E4@3 E4@3 F4@4 E4@3+G4@5 | E4@3+G4@5 F4@4 E4@3 B3@1+D4@2 | C4@1 C4@1 D4@2 C4@1+E4@3 | B3@1+D4@2/1.5 C4@1/0.5 C4@1+E4@3+G4@5/2 |
        C5@5/0.5 G4@3/0.5 E4@2/0.5 C4@1/0.5 G4@5/0.5 E4@3/0.5 C4@2/0.5 G3@1/0.5 | C4@1+E4@2+G4@3+C5@5/4 |
    ",
    left: "
        !mf
        C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 |
        B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 |
        C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 |
        C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 |
        C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 |
        B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 |
        C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 A2@5/0.5 E3@1/0.5 C3@3/0.5 E3@1/0.5 |
        B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 |
        !f
        B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 |
        C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 |
        B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 |
        A2@5/0.5 E3@1/0.5 C3@3/0.5 E3@1/0.5 G2@5/0.5 D3@1/0.5 B2@3/0.5 D3@1/0.5 |
        !mf
        C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 |
        B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 |
        C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 A2@5/0.5 E3@1/0.5 C3@3/0.5 E3@1/0.5 |
        B2@5/0.5 G3@1/0.5 D3@3/0.5 G3@1/0.5 C3@5/0.5 G3@1/0.5 E3@3/0.5 G3@1/0.5 |
        C2@5/2 G2@1/2 | C2@5+C3@1/4 |
    ",
};

/// The chorus with harmony in the right hand and a bass-and-chord left
/// hand that walks down (and up) between phrases. Twice through, the
/// second time louder.
pub(super) const JINGLE_BELLS_FULL: Score = Score {
    title: "Jingle Bells, full arrangement",
    difficulty: Difficulty::of(5),
    bpm: 144.0,
    beats_per_bar: 4,
    beam_group: 1.0,
    right: "
        !mf
        C4@1+E4@3 C4@1+E4@3 C4@1+E4@3/2 | C4@1+E4@3 C4@1+E4@3 C4@1+E4@3/2 | C4@1+E4@3 E4@3+G4@5 C4@1/1.5 D4@2/0.5 | C4@1+E4@3/4 |
        A3@1+F4@5 A3@1+F4@5 A3@1+F4@5/1.5 A3@1+F4@5/0.5 | A3@1+F4@5 C4@2+E4@4 C4@2+E4@4 E4@4/0.5 E4@4/0.5 | C4@2+E4@4 B3@1+D4@3 B3@1+D4@3 C4@2+E4@4 | B3@1+D4@3/2 B3@1+F4@4+G4@5/2 |
        !f
        C4@1+E4@3 C4@1+E4@3 C4@1+E4@3/2 | C4@1+E4@3 C4@1+E4@3 C4@1+E4@3/2 | C4@1+E4@3 E4@3+G4@5 C4@1/1.5 D4@2/0.5 | C4@1+E4@3/4 |
        A3@1+F4@5 A3@1+F4@5 A3@1+F4@5 A3@1+F4@5 | A3@1+F4@5 C4@2+E4@4 C4@2+E4@4 E4@4/0.5 E4@4/0.5 | D4@2+G4@5 D4@2+G4@5 B3@1+F4@4 B3@1+D4@2 | C4@1+E4@2+G4@3+C5@5/4 |
    ",
    left: "
        !mf
        C3@5 E3@3+G3@1 G2@5 E3@3+G3@1 | C3@5 E3@3+G3@1 G2@5 E3@3+G3@1 | C3@5 E3@3+G3@1 G2@5 E3@3+G3@1 | C3@5 E3@3+G3@1 C3@1/0.5 B2@2/0.5 A2@3/0.5 G2@4/0.5 |
        F2@5 A2@3+C3@1 C3@1 A2@3+C3@1 | C3@5 E3@3+G3@1 G2@5 E3@2+G3@1 | A2@5 C3@3+E3@1 G2@5 B2@3+D3@1 | G2@5 B2@3+F3@1 G2@3/0.5 A2@2/0.5 B2@1 |
        !f
        C3@5 E3@3+G3@1 G2@5 E3@3+G3@1 | C3@5 E3@3+G3@1 G2@5 E3@3+G3@1 | C3@5 E3@3+G3@1 G2@5 E3@3+G3@1 | C3@5 E3@3+G3@1 C3@1/0.5 B2@2/0.5 A2@3/0.5 G2@4/0.5 |
        F2@5 A2@3+C3@1 C3@1 A2@3+C3@1 | C3@5 E3@3+G3@1 G2@5 E3@2+G3@1 | G2@5 B2@3+F3@1 D3@2 B2@3+F3@1 | C2@5+G2@2+C3@1/4 |
    ",
};
