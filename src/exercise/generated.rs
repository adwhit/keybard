//! Exercise notation. Each hand has independent onsets on the same eighth-note grid.
use super::{Level, MAJOR, PATTERNS};
use crate::dynamics::Velocity;
use crate::music::MidiNote;
use crate::song::{Hand, Note, Seconds, Tempo};

pub(super) struct Draw(u64);

impl Draw {
    pub fn new(seed: u32) -> Self {
        Self(u64::from(seed))
    }

    pub fn index(&mut self, len: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 32) as usize % len
    }
}

pub(super) struct Score {
    tonic: MidiNote,
    level: Level,
    eighth: f32,
    draw: Draw,
    cursor: u8,
    pub notes: Vec<Note>,
}

#[derive(Clone, Copy)]
pub(super) enum Bass {
    Sustained,
    Alberti,
}

impl Score {
    pub fn new(tonic: MidiNote, tempo: Tempo, seed: u32, level: Level) -> Self {
        Self {
            tonic,
            level,
            eighth: tempo.seconds_per_beat.0 / 2.,
            draw: Draw::new(seed),
            cursor: 0,
            notes: Vec::new(),
        }
    }

    /// Signed scale degrees relative to the right-hand tonic.
    fn play(&mut self, tick: u8, length: u8, degree: i16, hand: Hand) {
        let semitones = 12 * degree.div_euclid(7) + MAJOR[degree.rem_euclid(7) as usize];
        self.note(tick, length, semitones, hand);
    }

    pub fn chord(&mut self, pitches: &[i16], length: u8) {
        for &delta in pitches {
            let hand = if delta < 0 { Hand::Left } else { Hand::Right };
            self.note(self.cursor, length, delta, hand);
        }
        self.cursor += length;
    }

    fn note(&mut self, tick: u8, length: u8, semitones: i16, hand: Hand) {
        self.notes.push(Note {
            pitch: self
                .tonic
                .offset(semitones)
                .expect("two octaves around the middle register"),
            start: Seconds(f32::from(tick) * self.eighth),
            duration: Seconds(f32::from(length) * self.eighth),
            hand,
            finger: None,
            velocity: Velocity::DEFAULT,
        });
    }

    /// Start with seconds through fifths, then cover the octave.
    pub fn intervals(&mut self) {
        let mut spans = if self.level == Level::Easy {
            [1, 2, 3, 4, 1, 2, 3]
        } else {
            [1, 2, 3, 4, 5, 6, 7]
        };
        for i in (1..spans.len()).rev() {
            spans.swap(i, self.draw.index(i + 1));
        }
        for (bar, span) in spans.into_iter().enumerate() {
            let low = self.draw.index(8 - span) as i16;
            let high = low + span as i16;
            let pair = if self.draw.index(2) == 0 {
                [low, high]
            } else {
                [high, low]
            };
            let length = if self.level == Level::Hard { 1 } else { 2 };
            for (beat, d) in pair.into_iter().cycle().take(8 / length).enumerate() {
                self.play(
                    (bar * 8 + beat * length) as u8,
                    length as u8,
                    d,
                    Hand::Right,
                );
            }
        }
        self.play(56, 2, 2, Hand::Right);
        self.play(58, 2, 1, Hand::Right);
        self.play(60, 4, 0, Hand::Right);
    }

    pub fn syncopation(&mut self) {
        // Gaps are rests. Each pattern has an offbeat held through a strong beat.
        const PATTERNS: [&[(u8, u8)]; 4] = [
            &[(0, 1), (1, 2), (3, 1), (4, 2), (6, 2)],
            &[(1, 2), (3, 2), (5, 1), (6, 2)],
            &[(0, 2), (3, 3), (6, 1), (7, 1)],
            &[(0, 1), (1, 3), (5, 2), (7, 1)],
        ];
        for bar in 0..7 {
            let pattern = match self.level {
                Level::Easy => &[(0, 2), (3, 3), (6, 2)][..],
                Level::Standard => PATTERNS[self.draw.index(PATTERNS.len())],
                Level::Hard => PATTERNS[1 + self.draw.index(3)],
            };
            for &(at, len) in pattern {
                let range = match self.level {
                    Level::Easy => 3,
                    Level::Standard => 5,
                    Level::Hard => 8,
                };
                let degree = self.draw.index(range) as i16;
                self.play(bar * 8 + at, len, degree, Hand::Right);
            }
        }
        self.play(56, 1, 2, Hand::Right);
        self.play(57, 3, 1, Hand::Right);
        self.play(60, 4, 0, Hand::Right);
    }

    pub fn contrary(&mut self) {
        let mut degree = 0;
        let mut tick = 0;
        let mut lengths = Vec::new();
        for _ in 0..7 {
            let pattern = match self.level {
                Level::Easy => PATTERNS[0],
                Level::Standard => PATTERNS[self.draw.index(PATTERNS.len())],
                Level::Hard => PATTERNS[1 + self.draw.index(3)],
            };
            lengths.extend_from_slice(pattern);
        }
        // An odd number of attacks lets the stepwise walk return home.
        lengths.extend_from_slice(if lengths.len() % 2 == 0 {
            PATTERNS[1]
        } else {
            PATTERNS[0]
        });
        for (i, &len) in lengths.iter().enumerate() {
            self.play(tick, len, degree, Hand::Right);
            self.play(tick, len, -7 - degree, Hand::Left);
            tick += len;
            let remaining = lengths.len() - i - 1;
            degree = if degree == 0 {
                1
            } else if degree >= 5 || degree as usize >= remaining || self.draw.index(2) == 0 {
                degree - 1
            } else {
                degree + 1
            };
        }
    }

    pub fn accompany(&mut self, bass: Bass) {
        // I–vi–IV–V, then I–ii–V–I. Use close inversions below middle C.
        let chords = [
            [-7, -5, -3],
            [-7, -5, -2],
            [-7, -4, -2],
            [-6, -3, -1],
            [-7, -5, -3],
            [-6, -4, -2],
            [-6, -3, -1],
            [-7, -5, -3],
        ];
        for (bar, chord) in chords.into_iter().enumerate() {
            let start = bar as u8 * 8;
            match bass {
                Bass::Sustained if self.level == Level::Easy => {
                    self.play(start, 8, chord[0], Hand::Left)
                }
                Bass::Sustained if self.level == Level::Hard => {
                    for i in 0..4 {
                        self.play(start + 2 * i, 2, chord[usize::from(i % 2) * 2], Hand::Left);
                    }
                }
                Bass::Sustained => {
                    self.play(start, 4, chord[0], Hand::Left);
                    self.play(start + 4, 4, chord[2], Hand::Left);
                }
                Bass::Alberti => {
                    let length = if self.level == Level::Easy { 2 } else { 1 };
                    for i in 0..8 / length {
                        self.play(
                            start + i * length,
                            length,
                            chord[[0, 2, 1, 2][usize::from(i % 4)]],
                            Hand::Left,
                        );
                    }
                }
            }
            if bar == 7 {
                self.play(start, 8, 0, Hand::Right);
                continue;
            }
            let pattern = match bass {
                _ if self.level == Level::Easy => &[4, 4][..],
                Bass::Alberti if self.level == Level::Hard => PATTERNS[1 + self.draw.index(3)],
                Bass::Sustained => PATTERNS[1 + self.draw.index(3)],
                Bass::Alberti => [&[4, 2, 2][..], &[2, 2, 4], &[4, 4]][self.draw.index(3)],
            };
            let mut tick = start;
            let mut degree = self.draw.index(3);
            for &len in pattern {
                self.play(tick, len, chord[degree] + 7, Hand::Right);
                tick += len;
                degree = (degree + 1 + self.draw.index(2)) % 3;
            }
        }
    }
}
