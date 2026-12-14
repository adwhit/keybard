//! Reproducible practice material. All onsets are integer eighth notes so
//! subdivisions and chords land on the same clock as the metronome.
use crate::Error;
use crate::dynamics::Velocity;
use crate::music::{MidiNote, PitchClass};
use crate::song::{Hand, Note, Seconds, Song, Tempo};

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Exercise {
    Scale,
    Arpeggio,
    Triads,
    Progression,
    Inversions,
    Voicings,
    Rhythm,
    Reading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Study {
    pub kind: Exercise,
    pub tonic: PitchClass,
    pub seed: u32,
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
        let tempo = Tempo::from_bpm(80., 4);
        let root = MidiNote::from_parts(self.tonic, 4)?;
        let mut notes = Vec::new();
        let mut tick = 0_u16;
        let mut play = |pitches: &[i16], length: u8| {
            let eighth = tempo.seconds_per_beat.0 / 2.;
            notes.extend(pitches.iter().map(|&delta| {
                Note {
                    pitch: root
                        .offset(delta)
                        .expect("studies stay within two octaves of the tonic"),
                    hand: if delta < 0 { Hand::Left } else { Hand::Right },
                    start: Seconds(f32::from(tick) * eighth),
                    duration: Seconds(f32::from(length) * eighth),
                    finger: None,
                    velocity: Velocity::DEFAULT,
                }
            }));
            tick += u16::from(length);
        };
        let title = match self.kind {
            Exercise::Scale | Exercise::Arpeggio => {
                let (steps, title): (&[i16], _) = if self.kind == Exercise::Scale {
                    (&MAJOR, "major scale")
                } else {
                    (&[0, 4, 7, 12, 16, 19, 24], "major arpeggio")
                };
                for &step in steps.iter().chain(steps.iter().rev().skip(1)) {
                    play(&[step], 2);
                }
                title.into()
            }
            Exercise::Triads => {
                for degree in 0..7 {
                    let triad = [0, 2, 4].map(|skip| {
                        let index = degree + skip;
                        MAJOR[index % 7] + if index >= 7 { 12 } else { 0 }
                    });
                    play(&triad, 4);
                }
                play(&[12, 16, 19], 4);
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
                    play(&triad, 4);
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
                        play(&[bass, triad[0], triad[1], triad[2]], 8);
                    } else {
                        play(&triad, 8);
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
                let mut state = u64::from(self.seed);
                let mut draw = || {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                    (state >> 32) as usize
                };
                let mut degree = 0;
                for bar in 0..8 {
                    let pattern = if reading {
                        draw() % PATTERNS.len()
                    } else {
                        bar % PATTERNS.len()
                    };
                    for &length in PATTERNS[pattern] {
                        play(&[MAJOR[degree]], length);
                        if reading {
                            degree = (degree + draw() % 5).saturating_sub(2).min(7);
                        }
                    }
                }
                if reading {
                    format!("major · reading #{}", self.seed)
                } else {
                    "· rhythm".into()
                }
            }
        };
        let key = crate::key::KeySignature::major(self.tonic);
        let tonic = [
            "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
        ][usize::from(self.tonic.semitone())];
        Ok(Song::new(format!("{tonic} {title}"), tempo, notes)?.with_key(key))
    }
}
