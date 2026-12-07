//! Built-in public-domain songs, written in the notation parsed by
//! [`crate::song::parse_voice`].

use crate::error::Error;
use crate::song::{Beats, Hand, Song, Tempo, parse_voice};

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum BuiltinSong {
    OdeToJoy,
    Twinkle,
    Scale,
    FurElise,
    Minuet,
    JingleBells,
}

struct Score {
    title: &'static str,
    bpm: f32,
    beats_per_bar: u8,
    /// Beats per beam group.
    beam_group: f32,
    right: &'static str,
    left: &'static str,
}

const ODE_TO_JOY: Score = Score {
    title: "Ode to Joy (Beethoven)",
    bpm: 100.0,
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

const TWINKLE: Score = Score {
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

const SCALE: Score = Score {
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
const FUR_ELISE: Score = Score {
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
/// time; the closing A B A G F# G sits a finger higher, so F# takes the
/// thumb.
const MINUET: Score = Score {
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
        A4@3 B4@4/0.5 A4@3/0.5 G4@2/0.5 F#4@1/0.5 | G4@2/3 |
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

const JINGLE_BELLS: Score = Score {
    title: "Jingle Bells, chorus (Pierpont)",
    bpm: 132.0,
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

impl BuiltinSong {
    fn score(self) -> &'static Score {
        match self {
            Self::OdeToJoy => &ODE_TO_JOY,
            Self::Twinkle => &TWINKLE,
            Self::Scale => &SCALE,
            Self::FurElise => &FUR_ELISE,
            Self::Minuet => &MINUET,
            Self::JingleBells => &JINGLE_BELLS,
        }
    }

    pub fn load(self) -> Result<Song, Error> {
        let score = self.score();
        let tempo = Tempo::from_bpm(score.bpm, score.beats_per_bar)
            .with_beam_group(Beats(score.beam_group));
        let right = parse_voice(score.right, Hand::Right, tempo)?;
        let left = parse_voice(score.left, Hand::Left, tempo)?;
        Song::new(score.title, tempo, right.into_iter().chain(left).collect())
    }
}
