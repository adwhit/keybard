//! Ear training independent of the audio output and input devices.
use crate::dynamics::Velocity;
use crate::music::MidiNote;
use crate::song::{Hand, Note, Seconds, Song, Tempo, parse_pitch};

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Ear {
    Intervals,
    Echo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Question(Prompt);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Prompt {
    Interval([MidiNote; 2]),
    Echo([MidiNote; 4]),
}

const LABELS: [&str; 12] = [
    "minor second",
    "major second",
    "minor third",
    "major third",
    "perfect fourth",
    "tritone",
    "perfect fifth",
    "minor sixth",
    "major sixth",
    "minor seventh",
    "major seventh",
    "octave",
];

impl Ear {
    /// Shuffle one octave of ascending intervals without replacement.
    /// Echo phrases always give middle C as the reference tone.
    pub fn questions(self, seed: u32) -> Vec<Question> {
        let mut state = u64::from(seed);
        let mut draw = |limit: usize| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            (state >> 32) as usize % limit
        };
        let mut steps = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        for i in (1..steps.len()).rev() {
            steps.swap(i, draw(i + 1));
        }
        steps
            .into_iter()
            .map(|step| {
                Question(match self {
                    Self::Intervals => {
                        let first = MidiNote::new(55 + draw(12) as u8).expect("in range");
                        Prompt::Interval([first, first.offset(step).expect("one octave")])
                    }
                    Self::Echo => {
                        let mut notes = [MidiNote::MIDDLE_C; 4];
                        for pitch in &mut notes[1..] {
                            *pitch = MidiNote::MIDDLE_C
                                .offset([0, 2, 4, 5, 7, 9, 11, 12][draw(8)])
                                .expect("one octave");
                        }
                        Prompt::Echo(notes)
                    }
                })
            })
            .collect()
    }
}

impl Question {
    pub fn pitches(&self) -> &[MidiNote] {
        match &self.0 {
            Prompt::Interval(pair) => pair,
            Prompt::Echo(phrase) => phrase,
        }
    }

    pub fn song(&self) -> Result<Song, crate::Error> {
        let tempo = Tempo::from_bpm(120., 4);
        let notes = self
            .pitches()
            .iter()
            .enumerate()
            .map(|(i, &pitch)| Note {
                start: Seconds(i as f32 * tempo.seconds_per_beat.0),
                duration: Seconds(0.36),
                pitch,
                hand: Hand::Right,
                finger: None,
                velocity: Velocity::DEFAULT,
            })
            .collect();
        Song::new("Ear training", tempo, notes)
    }

    pub fn solution(&self) -> String {
        match &self.0 {
            Prompt::Interval([low, high]) => {
                let distance = high.value().abs_diff(low.value());
                format!(
                    "{} ({distance} semitones) · {low} to {high}",
                    LABELS[usize::from(distance) - 1]
                )
            }
            Prompt::Echo(notes) => notes.map(|n| n.to_string()).join(" "),
        }
    }

    /// Invalid input can be corrected without spending an attempt.
    pub fn grade(&self, text: &str) -> Option<bool> {
        match &self.0 {
            Prompt::Interval([low, high]) => {
                let distance = text.trim().parse::<u8>().ok()?;
                (1..=12)
                    .contains(&distance)
                    .then_some(distance == high.value().abs_diff(low.value()))
            }
            Prompt::Echo(notes) => {
                let played = text
                    .split_whitespace()
                    .map(parse_pitch)
                    .collect::<Result<Vec<_>, _>>()
                    .ok()?;
                (played.len() == notes.len()).then_some(played.as_slice() == notes)
            }
        }
    }
}
