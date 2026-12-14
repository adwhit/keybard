//! Song model and a tiny text notation used for the built-in songs.

pub use keybard_clock::Seconds;

use crate::dynamics::{Dynamic, Velocity};
use crate::error::Error;
use crate::fingering::{self, Finger};
use crate::key::KeySignature;
use crate::music::{Letter, MidiNote};

/// Musical time in beats (quarter notes for the built-in songs).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Beats(pub f32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hand {
    Left,
    Right,
}

/// Index of a note within [`Song::notes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    pub pitch: MidiNote,
    pub start: Seconds,
    pub duration: Seconds,
    pub hand: Hand,
    /// A finger written into the score, which the fingering respects.
    pub finger: Option<Finger>,
    /// How hard the note is played.
    pub velocity: Velocity,
}

impl Note {
    pub fn end(&self) -> Seconds {
        self.start + self.duration
    }

    pub fn is_sounding_at(&self, time: Seconds) -> bool {
        self.start <= time && time < self.end()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tempo {
    pub seconds_per_beat: Seconds,
    pub beats_per_bar: u8,
    /// How many beats short notes are beamed across (one beat for simple
    /// meters; a whole bar in e.g. 3/8).
    pub beam_group: Beats,
}

impl Tempo {
    pub fn from_bpm(bpm: f32, beats_per_bar: u8) -> Self {
        Self {
            seconds_per_beat: Seconds(60.0 / bpm),
            beats_per_bar,
            beam_group: Beats(1.0),
        }
    }

    pub fn with_beam_group(self, beam_group: Beats) -> Self {
        Self { beam_group, ..self }
    }

    pub fn to_seconds(self, beats: Beats) -> Seconds {
        Seconds(beats.0 * self.seconds_per_beat.0)
    }

    pub fn to_beats(self, seconds: Seconds) -> Beats {
        Beats(seconds.0 / self.seconds_per_beat.0)
    }

    pub fn bar_length(self) -> Seconds {
        self.to_seconds(Beats(f32::from(self.beats_per_bar)))
    }

    /// Beats of the music (from time zero) that fall in `(from, to]`.
    pub fn beats_between(self, from: Seconds, to: Seconds) -> impl Iterator<Item = Beat> {
        let beat = self.seconds_per_beat.0;
        let per_bar = u32::from(self.beats_per_bar.max(1));
        // First beat strictly after `from` (and not before zero).
        let first = if from.0 < 0.0 {
            0
        } else {
            (from.0 / beat).floor() as u32 + 1
        };
        (first..)
            .map(move |index| Beat {
                index,
                at: Seconds(index as f32 * beat),
                downbeat: index % per_bar == 0,
            })
            .take_while(move |b| b.at <= to)
    }

    /// Count-in beats (one bar before time zero) that fall in `(from, to]`.
    pub fn count_in(self, from: Seconds, to: Seconds) -> impl Iterator<Item = CountIn> {
        let beat = self.seconds_per_beat.0;
        (1..=self.beats_per_bar)
            .rev()
            .map(move |remaining| CountIn {
                remaining,
                at: Seconds(-f32::from(remaining) * beat),
            })
            .filter(move |c| from < c.at && c.at <= to)
    }
}

/// A beat of the music (time zero onwards).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beat {
    pub index: u32,
    pub at: Seconds,
    /// First beat of a bar.
    pub downbeat: bool,
}

/// One click of the count-in: `remaining` beats until the music starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CountIn {
    pub remaining: u8,
    pub at: Seconds,
}

/// Identity of the playable score, independent of its title or file location.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SongId([u8; 32]);

impl SongId {
    fn of(notes: &[Note], tempo: Tempo, grid: Option<&Grid>) -> Self {
        let mut hash = blake3::Hasher::new_derive_key("keybard score identity v1");
        hash.update(&tempo.seconds_per_beat.0.to_le_bytes());
        hash.update(&[tempo.beats_per_bar]);
        hash.update(&(notes.len() as u64).to_le_bytes());
        for note in notes {
            hash.update(&[
                note.pitch.value(),
                note.velocity.value(),
                u8::from(note.hand == Hand::Right),
            ]);
            hash.update(&note.start.0.to_le_bytes());
            hash.update(&note.duration.0.to_le_bytes());
        }
        if let Some(grid) = grid {
            for beat in &grid.beats {
                hash.update(&beat.at.0.to_le_bytes());
                hash.update(&[u8::from(beat.downbeat)]);
            }
        }
        Self(*hash.finalize().as_bytes())
    }
}

impl std::fmt::Display for SongId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        blake3::Hash::from(self.0).fmt(f)
    }
}

impl std::str::FromStr for SongId {
    type Err = blake3::HexError;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self(*blake3::Hash::from_hex(text)?.as_bytes()))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    id: SongId,
    duration: Seconds,
    pub title: String,
    /// Initial pulse, used for the count-in.
    pub tempo: Tempo,
    grid: Option<Grid>,
    /// Sorted by start time, then pitch.
    notes: Vec<Note>,
    /// Longest release in each block, and across all blocks so far.
    releases: Vec<(f32, f32)>,
    /// Recommended finger for each note, parallel to `notes`.
    fingers: Vec<Finger>,
    /// Whether each note moves the hand to a new position.
    shifts: Vec<bool>,
    key: KeySignature,
}

impl Song {
    const BLOCK: usize = 128;
    pub fn new(title: impl Into<String>, tempo: Tempo, notes: Vec<Note>) -> Result<Self, Error> {
        Self::from_score(title, tempo, notes, None)
    }

    pub(crate) fn from_score(
        title: impl Into<String>,
        tempo: Tempo,
        mut notes: Vec<Note>,
        grid: Option<Grid>,
    ) -> Result<Self, Error> {
        if notes.is_empty() {
            return Err(Error::EmptySong);
        }
        notes.sort_by(|a, b| a.start.0.total_cmp(&b.start.0).then(a.pitch.cmp(&b.pitch)));
        let fingers = fingering::assign(&notes, |time| match &grid {
            Some(g) => time - g.bars[g.bar_index(time)],
            None => Seconds(time.0.rem_euclid(tempo.bar_length().0.max(1e-3))),
        });
        let shifts = fingering::position_shifts(&notes, &fingers);
        let key = KeySignature::infer(notes.iter().map(|n| (n.pitch, n.duration.0)));
        Ok(Self {
            duration: notes
                .iter()
                .map(Note::end)
                .fold(Seconds(0.), |a, b| if b > a { b } else { a }),
            id: SongId::of(&notes, tempo, grid.as_ref()),
            title: title.into(),
            tempo,
            grid,
            releases: notes
                .chunks(Self::BLOCK)
                .scan(f32::NEG_INFINITY, |prefix, chunk| {
                    let latest = chunk
                        .iter()
                        .map(|n| n.end().0)
                        .fold(f32::NEG_INFINITY, f32::max);
                    *prefix = prefix.max(latest);
                    Some((latest, *prefix))
                })
                .collect(),
            notes,
            fingers,
            shifts,
            key,
        })
    }

    pub fn id(&self) -> SongId {
        self.id
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// Includes held notes that started before the requested interval.
    pub fn overlapping(&self, from: Seconds, to: Seconds) -> impl Iterator<Item = (NoteId, &Note)> {
        let first = self
            .releases
            .partition_point(|&(_, prefix)| prefix < from.0);
        let stop = self.notes.partition_point(|n| n.start <= to);
        let start = (first * Self::BLOCK).min(stop);
        self.notes[start..stop]
            .chunks(Self::BLOCK)
            .enumerate()
            .filter(move |(i, _)| self.releases[first + i].0 >= from.0)
            .flat_map(move |(i, chunk)| {
                chunk
                    .iter()
                    .enumerate()
                    .map(move |(j, n)| (NoteId(start + i * Self::BLOCK + j), n))
            })
            .filter(move |(_, n)| n.end() >= from)
    }

    pub fn note(&self, id: NoteId) -> &Note {
        &self.notes[id.0]
    }

    /// Preserve explicitly written trailing rests in imported scores.
    pub(crate) fn with_written_end(mut self, end: Seconds) -> Self {
        if end > self.duration {
            self.duration = end;
        }
        self
    }

    /// Use a known key when the score provides one.
    pub(crate) fn with_key(mut self, key: KeySignature) -> Self {
        self.key = key;
        self
    }

    pub fn key(&self) -> KeySignature {
        self.key
    }

    /// Whether the hand has to move to a new position for this note.
    pub fn starts_new_position(&self, id: NoteId) -> bool {
        self.shifts[id.0]
    }

    /// The recommended finger for a note.
    pub fn finger(&self, id: NoteId) -> Finger {
        self.fingers[id.0]
    }

    pub fn iter(&self) -> impl Iterator<Item = (NoteId, &Note)> {
        self.notes.iter().enumerate().map(|(i, n)| (NoteId(i), n))
    }

    /// Last key release, cached because note lengths can overlap.
    pub fn duration(&self) -> Seconds {
        self.duration
    }

    /// Lowest and highest pitch in the song. Songs are never empty.
    pub fn pitch_range(&self) -> (MidiNote, MidiNote) {
        let low = self.notes.iter().map(|n| n.pitch).min();
        let high = self.notes.iter().map(|n| n.pitch).max();
        low.zip(high)
            .unwrap_or((MidiNote::MIDDLE_C, MidiNote::MIDDLE_C))
    }
}

/// Parse a pitch such as `C4`, `F#3` or `A-1`.
pub fn parse_pitch(token: &str) -> Result<MidiNote, Error> {
    let bad = || Error::InvalidNoteToken(token.to_owned());
    let mut chars = token.chars();
    let letter = match chars.next().ok_or_else(bad)?.to_ascii_uppercase() {
        'C' => Letter::C,
        'D' => Letter::D,
        'E' => Letter::E,
        'F' => Letter::F,
        'G' => Letter::G,
        'A' => Letter::A,
        'B' => Letter::B,
        _ => return Err(bad()),
    };
    let rest = chars.as_str();
    let (sharp, octave) = rest.strip_prefix('#').map_or((false, rest), |r| (true, r));
    let octave: i8 = octave.parse().map_err(|_| bad())?;
    let natural = MidiNote::from_parts(letter.natural(), octave)?;
    if sharp {
        natural.offset(1).ok_or_else(bad)
    } else {
        Ok(natural)
    }
}

/// One event of a voice: a chord (possibly a single note) or a rest.
enum VoiceEvent {
    Chord(Vec<(MidiNote, Option<Finger>)>, Beats),
    Rest(Beats),
    /// `!p`, `!f`...: the level for the notes that follow.
    Dynamic(Dynamic),
}

/// `E4` or `E4@3` (finger 1-5).
fn parse_fingered_pitch(token: &str) -> Result<(MidiNote, Option<Finger>), Error> {
    match token.split_once('@') {
        None => parse_pitch(token).map(|p| (p, None)),
        Some((pitch, finger)) => {
            let finger = finger
                .parse::<u8>()
                .ok()
                .and_then(Finger::from_number)
                .ok_or_else(|| Error::InvalidNoteToken(token.to_owned()))?;
            parse_pitch(pitch).map(|p| (p, Some(finger)))
        }
    }
}

fn parse_event(token: &str) -> Result<VoiceEvent, Error> {
    if let Some(level) = token.strip_prefix('!') {
        return Dynamic::from_label(level)
            .map(VoiceEvent::Dynamic)
            .ok_or_else(|| Error::InvalidNoteToken(token.to_owned()));
    }
    let (pitches, beats) = match token.split_once('/') {
        Some((p, b)) => (
            p,
            Beats(
                b.parse()
                    .map_err(|_| Error::InvalidNoteToken(token.to_owned()))?,
            ),
        ),
        None => (token, Beats(1.0)),
    };
    if pitches.eq_ignore_ascii_case("r") {
        return Ok(VoiceEvent::Rest(beats));
    }
    pitches
        .split('+')
        .map(parse_fingered_pitch)
        .collect::<Result<Vec<_>, _>>()
        .map(|chord| VoiceEvent::Chord(chord, beats))
}

/// How many beats each bar of a voice holds, bar lines (`|`) apart.
/// Dynamics take no time; a bar with no notes or rests isn't counted.
pub fn bar_beats(text: &str) -> Result<Vec<Beats>, Error> {
    text.split('|')
        .map(|bar| {
            bar.split_whitespace()
                .map(parse_event)
                .try_fold(None, |total: Option<f32>, event| {
                    Ok(match event? {
                        VoiceEvent::Dynamic(_) => total,
                        VoiceEvent::Rest(beats) | VoiceEvent::Chord(_, beats) => {
                            Some(total.unwrap_or(0.0) + beats.0)
                        }
                    })
                })
        })
        .filter_map(Result::transpose)
        .map(|bar| bar.map(Beats))
        .collect()
}

/// Parse a whitespace-separated voice like `C4 E4/0.5 C4+E4+G4/2 R/1 |`.
///
/// Each token is `pitch[+pitch...][/beats]` or `R[/beats]`; beats default to 1.
/// A pitch may carry a fingering as `E4@3`, and `!pp` .. `!ff` set the
/// dynamic for the notes that follow.
/// `|` bar lines are ignored and are only there for readability.
pub fn parse_voice(text: &str, hand: Hand, tempo: Tempo) -> Result<Vec<Note>, Error> {
    let events = text
        .split_whitespace()
        .filter(|t| *t != "|")
        .map(parse_event)
        .collect::<Result<Vec<_>, _>>()?;
    let (notes, _, _) = events.into_iter().fold(
        (Vec::new(), Beats(0.0), Velocity::DEFAULT),
        |(mut notes, cursor, velocity), event| match event {
            VoiceEvent::Rest(beats) => (notes, Beats(cursor.0 + beats.0), velocity),
            VoiceEvent::Dynamic(level) => (notes, cursor, level.velocity()),
            VoiceEvent::Chord(chord, beats) => {
                notes.extend(chord.into_iter().map(|(pitch, finger)| Note {
                    pitch,
                    start: tempo.to_seconds(cursor),
                    duration: tempo.to_seconds(beats),
                    hand,
                    finger,
                    velocity,
                }));
                (notes, Beats(cursor.0 + beats.0), velocity)
            }
        },
    );
    Ok(notes)
}

/// Imported music keeps the conductor's pulse and measure boundaries.
/// Built-in scores use the analytic constant-tempo grid.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Grid {
    pub beats: Vec<Beat>,
    pub bars: Vec<Seconds>,
    pub tempos: Vec<TempoPoint>,
}

/// A linear segment of the MIDI quarter-note clock.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TempoPoint {
    pub quarter: f64,
    pub seconds: f64,
    pub period: f64,
}

impl Grid {
    fn bar_index(&self, time: Seconds) -> usize {
        self.bars.partition_point(|t| *t <= time).saturating_sub(1)
    }
}

impl Song {
    pub fn beats_between(&self, from: Seconds, to: Seconds) -> impl Iterator<Item = Beat> + '_ {
        let fixed = self
            .grid
            .is_none()
            .then(|| self.tempo.beats_between(from, to));
        let imported = self.grid.iter().flat_map(move |grid| {
            let first = grid.beats.partition_point(|b| b.at <= from);
            grid.beats[first..]
                .iter()
                .take_while(move |b| b.at <= to)
                .copied()
        });
        fixed.into_iter().flatten().chain(imported)
    }

    /// Zero-based measure containing this point.
    pub fn bar_index(&self, time: Seconds) -> usize {
        match &self.grid {
            Some(g) => g.bar_index(time),
            None => {
                // Division can round either side of a boundary. Compare with
                // the exact f32 times returned by bar_start, without a tolerance
                // that would pull an early onset into the following bar.
                let length = self.tempo.bar_length().0;
                let index = (time.0 / length) as usize;
                if time.0 < index as f32 * length {
                    index.saturating_sub(1)
                } else if time.0 >= index.saturating_add(1) as f32 * length {
                    index.saturating_add(1)
                } else {
                    index
                }
            }
        }
    }

    pub fn bar_start(&self, index: usize) -> Seconds {
        match &self.grid {
            Some(g) => g.bars[index.min(g.bars.len() - 1)],
            None => Seconds(index as f32 * self.tempo.bar_length().0),
        }
    }

    pub fn bar_count(&self) -> usize {
        let end = self.duration();
        let last = self.bar_index(end);
        (last + usize::from(self.bar_start(last) < end)).max(1)
    }

    /// Fractional metronome pulse, including the count-in.
    pub fn pulse_position(&self, time: Seconds) -> f32 {
        if let Some(g) = &self.grid
            && time.0 >= 0.
        {
            let i = g.beats.partition_point(|b| b.at <= time).saturating_sub(1);
            let start = g.beats[i].at.0;
            if let Some(next) = g.beats.get(i + 1) {
                return i as f32 + (time.0 - start) / (next.at.0 - start);
            }
            return i as f32;
        }
        self.tempo.to_beats(time).0
    }

    pub fn pulse_at(&self, index: i32) -> Seconds {
        if let Some(g) = &self.grid
            && index >= 0
        {
            return g.beats[(index as usize).min(g.beats.len() - 1)].at;
        }
        self.tempo.to_seconds(Beats(index as f32))
    }

    pub fn quarters(&self, time: Seconds) -> Beats {
        let Some(g) = &self.grid else {
            return self.tempo.to_beats(time);
        };
        let t = f64::from(time.0);
        let point = &g.tempos[g
            .tempos
            .partition_point(|p| p.seconds <= t)
            .saturating_sub(1)];
        Beats((point.quarter + (t - point.seconds) / point.period) as f32)
    }

    pub fn at_quarter(&self, beat: Beats) -> Seconds {
        let Some(g) = &self.grid else {
            return self.tempo.to_seconds(beat);
        };
        at_quarter(&g.tempos, f64::from(beat.0))
    }
}

pub(crate) fn at_quarter(points: &[TempoPoint], quarter: f64) -> Seconds {
    let point = &points[points
        .partition_point(|p| p.quarter <= quarter)
        .saturating_sub(1)];
    Seconds((point.seconds + (quarter - point.quarter) * point.period) as f32)
}
