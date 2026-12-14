//! Load a Standard MIDI File into a [`Song`].

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;

use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use tracing::{debug, info};

use crate::dynamics::Velocity;
use crate::error::Error;
use crate::music::{Clef, MidiNote};
use crate::song::{Beat, Grid, Hand, Note, Song, Tempo, TempoPoint, at_quarter};

/// Absolute position in MIDI ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Tick(u64);

/// MIDI tempo is always measured per quarter note, even in e.g. 6/8.
fn timeline(events: &[(Tick, Event)], division: u16, end: Tick) -> Result<(Tempo, Grid), Error> {
    if division == 0 {
        return Err(Error::InvalidTiming);
    }
    let quarter = |tick: Tick| tick.0 as f64 / f64::from(division);
    let mut tempos = vec![TempoPoint {
        quarter: 0.,
        seconds: 0.,
        period: 0.5,
    }];
    let mut meters = vec![(0., 4u8, 1.)];
    for &(tick, event) in events {
        let q = quarter(tick);
        match event {
            Event::Tempo(0) | Event::TimeSignature(0, _) => return Err(Error::InvalidTiming),
            Event::Tempo(us) => {
                let last = tempos.last_mut().expect("initial tempo");
                let period = f64::from(us) / 1e6;
                if last.quarter == q {
                    last.period = period;
                } else {
                    let seconds = last.seconds + (q - last.quarter) * last.period;
                    tempos.push(TempoPoint {
                        quarter: q,
                        seconds,
                        period,
                    });
                }
            }
            Event::TimeSignature(n, power) => {
                let denominator = 1u32
                    .checked_shl(u32::from(power))
                    .ok_or(Error::InvalidTiming)?;
                let meter = (q, n, 4. / f64::from(denominator));
                let last = meters.last_mut().expect("initial meter");
                if last.0 == q {
                    *last = meter;
                } else if last.1 != n || last.2 != meter.2 {
                    meters.push(meter);
                }
            }
            Event::Note { .. } => {}
        }
    }
    let (_, n, pulse) = meters[0];
    let initial = Tempo::from_bpm((60. / (tempos[0].period * pulse)) as f32, n);
    let mut beats = Vec::new();
    let mut bars = Vec::new();
    for (i, &(start, count, step)) in meters.iter().enumerate() {
        let next = meters.get(i + 1).map_or(f64::INFINITY, |m| m.0);
        for j in 0u32.. {
            let q = start + f64::from(j) * step;
            if q >= next {
                break;
            }
            // Bound work even for sparse files with enormous delta times.
            if beats.len() >= 1_000_000 {
                return Err(Error::InvalidTiming);
            }
            let at = at_quarter(&tempos, q);
            let downbeat = j % u32::from(count) == 0;
            if downbeat {
                bars.push(at);
            }
            beats.push(Beat {
                index: beats.len() as u32,
                at,
                downbeat,
            });
            if downbeat && q >= quarter(end) && q > 0. {
                return Ok((
                    initial,
                    Grid {
                        beats,
                        bars,
                        tempos,
                    },
                ));
            }
        }
    }
    Err(Error::InvalidTiming)
}

#[derive(Debug, Clone, Copy)]
struct RawNote {
    channel: u8,
    track: usize,
    pitch: MidiNote,
    start: Tick,
    end: Tick,
    velocity: Velocity,
}

#[derive(Debug, Clone, Copy)]
enum NoteEdge {
    On(Velocity),
    Off,
}

/// A single absolute-time event from any track that we care about.
#[derive(Debug, Clone, Copy)]
enum Event {
    Note {
        track: usize,
        channel: u8,
        pitch: MidiNote,
        edge: NoteEdge,
    },
    Tempo(u32),
    TimeSignature(u8, u8),
}

fn absolute_events(smf: &Smf<'_>) -> Vec<(Tick, Event)> {
    smf.tracks
        .iter()
        .enumerate()
        .flat_map(|(track, events)| {
            events
                .iter()
                .scan(0u64, |tick, ev| {
                    *tick += u64::from(ev.delta.as_int());
                    Some((Tick(*tick), ev.kind))
                })
                .filter_map(move |(tick, kind)| {
                    let event = match kind {
                        TrackEventKind::Midi { channel, message } => {
                            let (key, edge) = match message {
                                MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                                    (key, NoteEdge::On(Velocity::new(vel.as_int())))
                                }
                                MidiMessage::NoteOn { key, .. }
                                | MidiMessage::NoteOff { key, .. } => (key, NoteEdge::Off),
                                _ => return None,
                            };
                            Event::Note {
                                track,
                                channel: channel.as_int(),
                                pitch: MidiNote::new(key.as_int()).ok()?,
                                edge,
                            }
                        }
                        TrackEventKind::Meta(MetaMessage::Tempo(t)) => Event::Tempo(t.as_int()),
                        TrackEventKind::Meta(MetaMessage::TimeSignature(num, power, ..)) => {
                            Event::TimeSignature(num, power)
                        }
                        _ => return None,
                    };
                    Some((tick, event))
                })
        })
        .collect()
}

/// Pair repeated pitches in press order within each track and channel.
/// Ignore unmatched edges and zero-length notes.
fn pair_notes(events: &[(Tick, Event)]) -> Vec<RawNote> {
    type Attacks = VecDeque<(Tick, Velocity)>;
    let mut open: HashMap<(usize, u8, MidiNote), Attacks> = HashMap::new();
    events
        .iter()
        .filter_map(|&(tick, event)| match event {
            Event::Note {
                track,
                channel,
                pitch,
                edge: NoteEdge::On(velocity),
            } => {
                open.entry((track, channel, pitch))
                    .or_default()
                    .push_back((tick, velocity));
                None
            }
            Event::Note {
                track,
                channel,
                pitch,
                edge: NoteEdge::Off,
            } => open
                .get_mut(&(track, channel, pitch))
                .and_then(Attacks::pop_front)
                .filter(|(start, _)| *start < tick)
                .map(|(start, velocity)| RawNote {
                    channel,
                    track,
                    pitch,
                    start,
                    end: tick,
                    velocity,
                }),
            Event::Tempo(_) | Event::TimeSignature(..) => None,
        })
        .collect()
}

/// Decide which hand plays each note. Files with two or more note-bearing
/// tracks are assumed to be "right hand first"; otherwise split at middle C.
fn hand_assigner(notes: &[RawNote]) -> impl Fn(&RawNote) -> Hand {
    let mut tracks: Vec<usize> = notes.iter().map(|n| n.track).collect();
    tracks.sort_unstable();
    tracks.dedup();
    let right_track = (tracks.len() >= 2).then(|| tracks[0]);
    move |note| match right_track {
        Some(t) if note.track == t => Hand::Right,
        Some(_) => Hand::Left,
        None => match Clef::for_note(note.pitch) {
            Clef::Treble => Hand::Right,
            Clef::Bass => Hand::Left,
        },
    }
}

/// An empty selection keeps all parts and infers the hands.
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct TrackMap(BTreeMap<usize, Hand>);

impl std::fmt::Display for TrackMap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, (track, hand)) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            let side = match hand {
                Hand::Left => "left",
                Hand::Right => "right",
            };
            write!(f, "{}:{side}", track + 1)?;
        }
        Ok(())
    }
}

impl std::str::FromStr for TrackMap {
    type Err = Error;
    fn from_str(text: &str) -> Result<Self, Error> {
        let mut tracks = BTreeMap::new();
        for entry in text.split(',') {
            let (number, side) = entry.trim().split_once(':').ok_or(Error::InvalidTrackMap)?;
            let index = number
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .ok_or(Error::InvalidTrackMap)?;
            let hand = match side {
                "left" => Hand::Left,
                "right" => Hand::Right,
                _ => return Err(Error::InvalidTrackMap),
            };
            if tracks.insert(index, hand).is_some() {
                return Err(Error::InvalidTrackMap);
            }
        }
        Ok(Self(tracks))
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Percussion {
    #[default]
    Exclude,
    Include,
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub tracks: TrackMap,
    pub percussion: Percussion,
}

/// Track numbers include conductor tracks and start at one.
#[derive(Debug, Default)]
pub struct TrackInfo {
    pub number: usize,
    pub name: Option<String>,
    pub notes: usize,
    pub percussion: usize,
    pub range: Option<(MidiNote, MidiNote)>,
}

const DRUM_CHANNEL: u8 = 9;

pub fn inspect(bytes: &[u8]) -> Result<Vec<TrackInfo>, Error> {
    let smf = Smf::parse(bytes)?;
    let mut tracks: Vec<_> = smf
        .tracks
        .iter()
        .enumerate()
        .map(|(index, track)| {
            let name = track.iter().find_map(|event| match event.kind {
                TrackEventKind::Meta(MetaMessage::TrackName(bytes)) => Some(
                    String::from_utf8_lossy(bytes)
                        .chars()
                        .filter(|c| !c.is_control())
                        .collect(),
                ),
                _ => None,
            });
            TrackInfo {
                number: index + 1,
                name,
                ..Default::default()
            }
        })
        .collect();
    // Pairing is local to a track, whose events already occur in tick order.
    for note in pair_notes(&absolute_events(&smf)) {
        let track = &mut tracks[note.track];
        if note.channel == DRUM_CHANNEL {
            track.percussion += 1;
            continue;
        }
        track.notes += 1;
        let (lo, hi) = track.range.unwrap_or((note.pitch, note.pitch));
        track.range = Some((lo.min(note.pitch), hi.max(note.pitch)));
    }
    Ok(tracks)
}

pub fn inspect_path(path: &Path) -> Result<Vec<TrackInfo>, Error> {
    inspect(&read(path)?)
}

pub fn parse(title: &str, bytes: &[u8]) -> Result<Song, Error> {
    Import::default().parse(title, bytes)
}

pub fn load(path: &Path) -> Result<Song, Error> {
    Import::default().load(path)
}

fn read(path: &Path) -> Result<Vec<u8>, Error> {
    std::fs::read(path).map_err(|source| Error::Io {
        path: path.to_owned(),
        source,
    })
}

impl Import {
    pub fn parse(&self, title: &str, bytes: &[u8]) -> Result<Song, Error> {
        let smf = Smf::parse(bytes)?;
        let ticks_per_beat = match smf.header.timing {
            Timing::Metrical(t) => t.as_int(),
            Timing::Timecode(..) => return Err(Error::UnsupportedTiming),
        };
        let mut events = absolute_events(&smf);
        events.sort_by_key(|(tick, _)| *tick);

        let mut raw = pair_notes(&events);
        let mapping = &self.tracks.0;
        raw.retain(|note| {
            (note.channel != DRUM_CHANNEL || self.percussion == Percussion::Include)
                && (mapping.is_empty() || mapping.contains_key(&note.track))
        });
        let available: std::collections::BTreeSet<_> = raw.iter().map(|note| note.track).collect();
        if let Some(index) = mapping.keys().find(|i| !available.contains(i)) {
            return Err(Error::MissingTrack(index + 1));
        }
        let end = raw.iter().map(|n| n.end).max().ok_or(Error::EmptySong)?;
        let (tempo, grid) = timeline(&events, ticks_per_beat, end)?;
        let seconds =
            |tick: Tick| at_quarter(&grid.tempos, tick.0 as f64 / f64::from(ticks_per_beat));
        debug!(count = raw.len(), "paired MIDI notes");
        let hand_of = hand_assigner(&raw);
        let notes = raw
            .iter()
            .map(|n| {
                let start = seconds(n.start);
                Note {
                    pitch: n.pitch,
                    start,
                    duration: seconds(n.end) - start,
                    hand: mapping.get(&n.track).copied().unwrap_or_else(|| hand_of(n)),
                    finger: None,
                    velocity: n.velocity,
                }
            })
            .collect();
        let song = Song::from_score(title, tempo, notes, Some(grid))?;
        info!(title, notes = song.notes().len(), "loaded MIDI file");
        Ok(song)
    }

    pub fn load(&self, path: &Path) -> Result<Song, Error> {
        let bytes = read(path)?;
        let title = path.file_stem().map_or_else(
            || "Untitled".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        );
        self.parse(&title, &bytes)
    }
}
