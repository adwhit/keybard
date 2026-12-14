//! Only played notes and misses count. Sparse bars keep long pieces compact.
use super::{NoteStatus, Performance};
use crate::music::MidiNote;
use crate::song::{Seconds, Song};
use std::collections::BTreeMap;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchCount {
    pub hits: usize,
    pub missed: usize,
}

impl PitchCount {
    pub fn judged(self) -> usize {
        self.hits + self.missed
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PitchRow {
    pub pitch: MidiNote,
    pub total: PitchCount,
    pub bars: BTreeMap<usize, PitchCount>,
    offset_sum: f64,
}

impl PitchRow {
    pub fn bias(&self) -> Option<Seconds> {
        (self.total.hits > 0).then(|| Seconds((self.offset_sum / self.total.hits as f64) as f32))
    }
}

impl Performance {
    pub fn pitches(&self, song: &Song) -> Vec<PitchRow> {
        let mut rows = BTreeMap::new();
        for (id, note) in song.iter().filter(|(_, n)| self.owns(n)) {
            let hit = match self.status(id) {
                NoteStatus::Hit(_) => true,
                NoteStatus::Missed => false,
                _ => continue,
            };
            let row = rows.entry(note.pitch).or_insert_with(|| PitchRow {
                pitch: note.pitch,
                total: PitchCount::default(),
                bars: BTreeMap::new(),
                offset_sum: 0.,
            });
            let bar = row.bars.entry(song.bar_index(note.start)).or_default();
            if hit {
                row.total.hits += 1;
                bar.hits += 1;
                row.offset_sum += f64::from(self.offsets[id.0].0);
            } else {
                row.total.missed += 1;
                bar.missed += 1;
            }
        }
        let mut rows: Vec<_> = rows.into_values().collect();
        rows.sort_by_key(|row| (std::cmp::Reverse(row.total.missed), row.pitch));
        rows
    }
}
