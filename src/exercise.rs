//! Reproducible practice material. All onsets are integer eighth notes so
//! subdivisions and chords land on the same clock as the metronome.
mod generated;
mod level;
use crate::Error;
use crate::music::{MidiNote, PitchClass};
use crate::song::{Song, Tempo};
use generated::{Bass, Draw, Score};
pub use level::Level;
pub(crate) use level::{Progress, Trend};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd, clap::ValueEnum)]
pub enum Exercise {
    Scale,
    Arpeggio,
    Triads,
    Progression,
    Inversions,
    Voicings,
    Rhythm,
    Reading,
    /// Play seconds through octaves in shuffled order.
    Intervals,
    /// Hold offbeat attacks across the beat.
    Syncopation,
    /// Move the hands in opposite directions.
    ContraryMotion,
    /// Play varied rhythms over steady left-hand half notes.
    Independence,
    /// Play a melody above broken left-hand chords.
    Alberti,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Study {
    pub kind: Exercise,
    pub tonic: PitchClass,
    pub seed: u32,
    pub level: Level,
}

impl Exercise {
    pub fn varies(self) -> bool {
        matches!(
            self,
            Self::Reading
                | Self::Intervals
                | Self::Syncopation
                | Self::ContraryMotion
                | Self::Independence
                | Self::Alberti
        )
    }
}

const MAJOR: [i16; 8] = [0, 2, 4, 5, 7, 9, 11, 12];
const PATTERNS: [&[u8]; 4] = [
    &[2, 2, 2, 2],
    &[2, 1, 1, 2, 2],
    &[1, 2, 1, 2, 1, 1],
    &[3, 1, 2, 2],
];

impl Study {
    pub fn load(self) -> Result<Song, Error> {
        let tempo = Tempo::from_bpm(f32::from(self.level.bpm()), 4);
        let root = MidiNote::from_parts(self.tonic, 4)?;
        let mut score = Score::new(root, tempo, self.seed, self.level);
        let title = match self.kind {
            Exercise::Intervals => {
                score.intervals();
                "intervals".into()
            }
            Exercise::Syncopation => {
                score.syncopation();
                "syncopation".into()
            }
            Exercise::ContraryMotion => {
                score.contrary();
                "contrary motion".into()
            }
            Exercise::Independence => {
                score.accompany(Bass::Sustained);
                "hand independence".into()
            }
            Exercise::Alberti => {
                score.accompany(Bass::Alberti);
                "Alberti bass".into()
            }
            Exercise::Scale | Exercise::Arpeggio => {
                let (steps, title): (&[i16], _) = if self.kind == Exercise::Scale {
                    (&MAJOR, "major scale")
                } else {
                    (&[0, 4, 7, 12, 16, 19, 24], "major arpeggio")
                };
                for &step in steps.iter().chain(steps.iter().rev().skip(1)) {
                    score.chord(&[step], 2);
                }
                title.into()
            }
            Exercise::Triads => {
                for degree in 0..7 {
                    let triad = [0, 2, 4].map(|skip| {
                        let index = degree + skip;
                        MAJOR[index % 7] + if index >= 7 { 12 } else { 0 }
                    });
                    score.chord(&triad, 4);
                }
                score.chord(&[12, 16, 19], 4);
                "major · diatonic triads".into()
            }
            Exercise::Inversions => {
                for triad in [
                    [0, 4, 7],
                    [4, 7, 12],
                    [7, 12, 16],
                    [12, 16, 19],
                    [7, 12, 16],
                    [4, 7, 12],
                    [0, 4, 7],
                ] {
                    score.chord(&triad, 4);
                }
                "major · inversions".into()
            }
            Exercise::Progression | Exercise::Voicings => {
                let split = self.kind == Exercise::Voicings;
                for (bass, triad) in [
                    (-12, [0, 4, 7]),
                    (-3, [0, 4, 9]),
                    (-7, [0, 5, 9]),
                    (-5, [2, 7, 11]),
                    (-12, [0, 4, 7]),
                ] {
                    if split {
                        score.chord(&[bass, triad[0], triad[1], triad[2]], 8);
                    } else {
                        score.chord(&triad, 8);
                    }
                }
                let label = if split {
                    "split voicings"
                } else {
                    "progression"
                };
                format!("major · I vi IV V I · {label}")
            }
            Exercise::Rhythm | Exercise::Reading => {
                let reading = self.kind == Exercise::Reading;
                let mut draw = Draw::new(self.seed);
                let mut degree = 0;
                for bar in 0..8 {
                    let pattern = if reading {
                        match self.level {
                            Level::Easy => draw.index(2),
                            Level::Standard => draw.index(PATTERNS.len()),
                            Level::Hard => 1 + draw.index(3),
                        }
                    } else {
                        bar % PATTERNS.len()
                    };
                    for &length in PATTERNS[pattern] {
                        score.chord(&[MAJOR[degree]], length);
                        if reading {
                            let leap = match self.level {
                                Level::Easy => 1,
                                Level::Standard => 2,
                                Level::Hard => 3,
                            };
                            degree = (degree + draw.index(2 * leap + 1))
                                .saturating_sub(leap)
                                .min(if self.level == Level::Easy { 4 } else { 7 });
                        }
                    }
                }
                if reading {
                    "reading".into()
                } else {
                    "· rhythm".into()
                }
            }
        };
        let title = if self.kind.varies() {
            format!("major · {title} #{}", self.seed)
        } else {
            title
        };
        let title = match self.level {
            Level::Standard => title,
            level => format!("{title} · {}", level.label()),
        };
        let key = crate::key::KeySignature::major(self.tonic);
        Ok(Song::new(format!("{} {title}", self.tonic_name()), tempo, score.notes)?.with_key(key))
    }
    pub fn tonic_name(self) -> &'static str {
        [
            "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
        ][usize::from(self.tonic.semitone())]
    }
}
