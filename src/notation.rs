//! Notation helpers that don't depend on rendering: where rests go.

use crate::song::{Beats, Hand, Seconds, Song};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestShape {
    /// A whole bar's silence, whatever the time signature.
    WholeBar,
    Half,
    Quarter,
    Eighth,
}

impl RestShape {
    fn beats(self) -> f32 {
        match self {
            // Not used for splitting; a whole-bar rest fills its bar.
            Self::WholeBar => f32::INFINITY,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rest {
    pub start: Seconds,
    pub duration: Seconds,
    pub shape: RestShape,
}

const EPSILON: f32 = 1e-3;
/// Subdivisions per beat that rest positions snap to.
const GRID: f32 = 48.0;
const SPLIT_ORDER: [RestShape; 3] = [RestShape::Half, RestShape::Quarter, RestShape::Eighth];

/// Silent stretches of one hand's part, as rests that never cross a bar line.
pub fn rests(song: &Song, hand: Hand) -> Vec<Rest> {
    // Snap to a fine rhythmic grid so float noise doesn't leak into rests.
    let beats = |s: Seconds| (song.quarters(s).0 * GRID).round() / GRID;

    let end = beats(song.duration());

    let mut spans: Vec<(f32, f32)> = song
        .notes()
        .iter()
        .filter(|n| n.hand == hand)
        .map(|n| (beats(n.start), beats(n.end())))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Walk the sounding spans, collecting the gaps between them.
    let (mut gaps, covered_to) = spans.iter().fold(
        (Vec::new(), 0.0_f32),
        |(mut gaps, cursor), &(start, stop)| {
            if start > cursor + EPSILON {
                gaps.push((cursor, start));
            }
            (gaps, cursor.max(stop))
        },
    );
    if end > covered_to + EPSILON {
        gaps.push((covered_to, end));
    }

    let bars = song.bar_count();
    gaps.into_iter()
        .flat_map(|(from, to)| {
            let first = song.bar_index(song.at_quarter(Beats(from)));
            (first..bars)
                .map(|i| (beats(song.bar_start(i)), beats(song.bar_start(i + 1))))
                .take_while(move |(start, _)| *start < to - EPSILON)
                .flat_map(move |(start, end)| shapes_for(from.max(start), to.min(end), start, end))
        })
        .map(|(start, length, shape)| Rest {
            start: song.at_quarter(Beats(start)),
            duration: song.at_quarter(Beats(start + length)) - song.at_quarter(Beats(start)),
            shape,
        })
        .collect()
}

/// Rest symbols filling one measure or part of it, largest first.
fn shapes_for(from: f32, to: f32, start: f32, end: f32) -> Vec<(f32, f32, RestShape)> {
    if from >= to {
        return Vec::new();
    }
    if (from - start).abs() < EPSILON && (to - end).abs() < EPSILON {
        return vec![(from, end - start, RestShape::WholeBar)];
    }
    let mut out = Vec::new();
    let mut cursor = from;
    while let Some(shape) = SPLIT_ORDER
        .iter()
        .find(|s| to - cursor >= s.beats() - EPSILON)
    {
        out.push((cursor, shape.beats(), *shape));
        cursor += shape.beats();
    }
    out
}

/// Notes shorter than this many beats are flagged/beamed.
const BEAMABLE: f32 = 0.75;

/// Groups of notes (in one hand) joined by a beam: consecutive eighths or
/// shorter within the same beat, with no gap between them. Chords count as
/// one event; a group needs at least two events. Ids are in song order.
pub fn beams(song: &Song, hand: Hand) -> Vec<Vec<crate::song::NoteId>> {
    let beats = |s: Seconds| (song.quarters(s).0 * GRID).round() / GRID;
    // Events: (start, end, ids) for each distinct start time in this hand.
    let mut events: Vec<(f32, f32, Vec<crate::song::NoteId>)> = Vec::new();
    song.iter()
        .filter(|(_, n)| n.hand == hand)
        .for_each(|(id, n)| {
            let (start, end) = (beats(n.start), beats(n.end()));
            match events.last_mut() {
                Some(event) if (event.0 - start).abs() < EPSILON => {
                    event.1 = event.1.max(end);
                    event.2.push(id);
                }
                _ => events.push((start, end, vec![id])),
            }
        });
    let short = |e: &(f32, f32, Vec<crate::song::NoteId>)| e.1 - e.0 < BEAMABLE;
    let group = song.tempo.beam_group.0.max(EPSILON);

    let mut groups: Vec<Vec<&(f32, f32, Vec<crate::song::NoteId>)>> = Vec::new();
    events.iter().for_each(|event| {
        let joins = groups.last().and_then(|g| g.last()).is_some_and(|prev| {
            short(prev)
                && short(event)
                && (prev.1 - event.0).abs() < EPSILON
                && ((prev.0 + EPSILON) / group).floor() == ((event.0 + EPSILON) / group).floor()
        });
        if joins {
            if let Some(group) = groups.last_mut() {
                group.push(event);
            }
        } else {
            groups.push(vec![event]);
        }
    });
    groups
        .into_iter()
        .filter(|g| g.len() >= 2)
        .map(|g| g.iter().flat_map(|e| e.2.iter().copied()).collect())
        .collect()
}
