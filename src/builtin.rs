//! The song book: built-in public-domain songs, written in the notation
//! parsed by [`crate::song::parse_voice`], from easiest to hardest.

mod scores;

use crate::error::Error;
use crate::song::{Beats, Hand, Song, Tempo, bar_beats, parse_voice};

/// In playlist order: easiest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, clap::ValueEnum)]
pub enum BuiltinSong {
    Mary,
    Twinkle,
    OdeToJoy,
    AuClairDeLaLune,
    LondonBridge,
    FrereJacques,
    RowYourBoat,
    Scale,
    JingleBells,
    Saints,
    AmazingGrace,
    TwinkleFull,
    Lullaby,
    OdeToJoyFull,
    JingleBellsFull,
    Minuet,
    FurElise,
}

/// A rough difficulty out of ten, for someone learning: 1 is one hand's
/// five fingers on five keys, 10 a concert piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Difficulty(u8);

impl Difficulty {
    pub const fn new(rank: u8) -> Option<Self> {
        if rank >= 1 && rank <= 10 {
            Some(Self(rank))
        } else {
            None
        }
    }

    /// For the scores: out of range doesn't compile.
    const fn of(rank: u8) -> Self {
        match Self::new(rank) {
            Some(d) => d,
            None => panic!("difficulty is out of ten"),
        }
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl std::fmt::Display for Difficulty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/10", self.0)
    }
}

struct Score {
    title: &'static str,
    difficulty: Difficulty,
    bpm: f32,
    beats_per_bar: u8,
    /// Beats per beam group.
    beam_group: f32,
    right: &'static str,
    left: &'static str,
}

/// Every bar of a written voice must be a whole bar, so a slip in a score
/// can't shift the rest of the song.
pub fn check_bars(song: &str, hand: Hand, voice: &str, tempo: Tempo) -> Result<(), Error> {
    let wanted = tempo.beats_per_bar;
    bar_beats(voice)?
        .into_iter()
        .enumerate()
        .find(|(_, beats)| (beats.0 - f32::from(wanted)).abs() > 1e-3)
        .map_or(Ok(()), |(i, beats)| {
            Err(Error::BarLength {
                song: song.to_owned(),
                hand,
                bar: i + 1,
                beats: beats.0,
                wanted,
            })
        })
}

impl BuiltinSong {
    fn score(self) -> &'static Score {
        use scores::*;
        match self {
            Self::Mary => &MARY,
            Self::Twinkle => &TWINKLE,
            Self::OdeToJoy => &ODE_TO_JOY,
            Self::AuClairDeLaLune => &AU_CLAIR_DE_LA_LUNE,
            Self::LondonBridge => &LONDON_BRIDGE,
            Self::FrereJacques => &FRERE_JACQUES,
            Self::RowYourBoat => &ROW_YOUR_BOAT,
            Self::Scale => &SCALE,
            Self::JingleBells => &JINGLE_BELLS,
            Self::Saints => &SAINTS,
            Self::AmazingGrace => &AMAZING_GRACE,
            Self::TwinkleFull => &TWINKLE_FULL,
            Self::Lullaby => &LULLABY,
            Self::OdeToJoyFull => &ODE_TO_JOY_FULL,
            Self::JingleBellsFull => &JINGLE_BELLS_FULL,
            Self::Minuet => &MINUET,
            Self::FurElise => &FUR_ELISE,
        }
    }

    pub fn title(self) -> &'static str {
        self.score().title
    }

    pub fn difficulty(self) -> Difficulty {
        self.score().difficulty
    }

    pub fn load(self) -> Result<Song, Error> {
        let score = self.score();
        let tempo = Tempo::from_bpm(score.bpm, score.beats_per_bar)
            .with_beam_group(Beats(score.beam_group));
        check_bars(score.title, Hand::Right, score.right, tempo)?;
        check_bars(score.title, Hand::Left, score.left, tempo)?;
        let right = parse_voice(score.right, Hand::Right, tempo)?;
        let left = parse_voice(score.left, Hand::Left, tempo)?;
        Song::new(score.title, tempo, right.into_iter().chain(left).collect())
    }
}
