//! Import partwise piano scores. Keep time in quarter notes through repeat
//! expansion and tie resolution, then convert every endpoint using one map.
mod measure;
mod repeats;

use crate::error::Error;
use crate::key::KeySignature;
use crate::song::{Beat, Grid, Note, Song, Tempo, TempoPoint, at_quarter};
use roxmltree::{Document, Node, ParsingOptions};
use std::{
    collections::HashMap,
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

const LIMIT: u64 = 32 * 1024 * 1024;
type Result<T> = std::result::Result<T, Error>;

fn invalid(reason: impl ToString) -> Error {
    Error::MusicXml(reason.to_string())
}

pub fn supports(path: &Path) -> bool {
    path.extension().is_some_and(|ext| {
        ["musicxml", "xml", "mxl"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
    })
}

fn document(xml: &str) -> Result<Document<'_>> {
    if xml.len() as u64 > LIMIT {
        return Err(invalid("score exceeds 32 MiB"));
    }
    // Common exports declare an external DTD. Never resolve external entities.
    Document::parse_with_options(
        xml,
        ParsingOptions {
            allow_dtd: true,
            nodes_limit: 1_500_000,
            entity_resolver: None,
        },
    )
    .map_err(invalid)
}

fn bounded(reader: impl Read) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(invalid)?;
    if bytes.len() as u64 > LIMIT {
        return Err(invalid("file exceeds 32 MiB"));
    }
    Ok(bytes)
}

fn unpack(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;
    let manifest = bounded(zip.by_name("META-INF/container.xml").map_err(invalid)?)?;
    let doc = document(std::str::from_utf8(&manifest).map_err(invalid)?)?;
    let path = doc
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or_else(|| invalid("missing MXL rootfile"))?;
    bounded(zip.by_name(path).map_err(invalid)?)
}

pub fn load(path: &Path) -> Result<Song> {
    let file = File::open(path).map_err(|source| Error::Io {
        path: path.into(),
        source,
    })?;
    let mut bytes = bounded(file)?;
    if bytes.starts_with(b"PK") {
        bytes = unpack(&bytes)?;
    }
    let fallback = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("Untitled");
    parse(fallback, std::str::from_utf8(&bytes).map_err(invalid)?)
}

fn child<'a, 'b>(node: Node<'a, 'b>, name: &str) -> Option<Node<'a, 'b>> {
    node.children().find(|n| n.has_tag_name(name))
}
fn text<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    child(node, name)?
        .text()
        .map(str::trim)
        .filter(|t| !t.is_empty())
}

#[derive(Default)]
struct Bar {
    length: f64,
    notes: Vec<measure::Attack>,
    changes: Vec<(f64, f64)>,
    meter: Option<(u8, f64)>,
}

pub fn parse(fallback: &str, xml: &str) -> Result<Song> {
    let doc = document(xml)?;
    let root = doc.root_element();
    if !root.has_tag_name("score-partwise") {
        return Err(invalid("expected a score-partwise document"));
    }
    let title = child(root, "work")
        .and_then(|w| text(w, "work-title"))
        .or_else(|| text(root, "movement-title"))
        .unwrap_or(fallback);
    let parts: Vec<_> = root.children().filter(|n| n.has_tag_name("part")).collect();
    if !(1..=2).contains(&parts.len()) {
        return Err(invalid("export the piano part alone or one part per hand"));
    }
    fn measures<'a, 'b>(part: Node<'a, 'b>) -> Vec<Node<'a, 'b>> {
        part.children()
            .filter(|n| n.has_tag_name("measure"))
            .collect()
    }
    let conductor = measures(parts[0]);
    let order = repeats::order(&conductor)?;
    let mut bars: Vec<_> = conductor.iter().map(|_| Bar::default()).collect();
    let mut key = None;
    for (part_index, part) in parts.iter().enumerate() {
        let mut state = measure::State::new(part_index, parts.len(), *part);
        let written = measures(*part);
        if written.len() != bars.len() {
            return Err(invalid("parts have different measure counts"));
        }
        for (i, (bar, node)) in bars.iter_mut().zip(written).enumerate() {
            if i == 0
                && let Some(value) = child(node, "attributes")
                    .and_then(|a| child(a, "key"))
                    .and_then(|k| text(k, "fifths"))
            {
                key = Some(KeySignature::new(value.parse().map_err(invalid)?));
            }
            state
                .read(node, bar)
                .map_err(|e| invalid(format!("measure {} — {e}", i + 1)))?;
        }
    }
    let mut song = assemble(title, &mut bars, order)?;
    if let Some(key) = key {
        song = song.with_key(key);
    }
    Ok(song)
}

fn assemble(title: &str, bars: &mut [Bar], order: Vec<usize>) -> Result<Song> {
    let mut meter = (4, 1.);
    let mut period = 0.5;
    let mut initial = Vec::new();
    for bar in bars.iter_mut() {
        meter = bar.meter.unwrap_or(meter);
        if bar.length == 0. {
            bar.length = f64::from(meter.0) * meter.1;
        }
        initial.push((meter, period));
        bar.changes.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, p)) = bar.changes.last() {
            period = *p;
        }
    }
    let mut tempos = Vec::new();
    let mut pulses = Vec::new();
    let mut notes: Vec<measure::Attack> = Vec::new();
    let mut ties: HashMap<_, usize> = HashMap::new();
    let mut base = 0.;
    let mut previous = None;
    let mut attacks = 0;
    for i in order {
        let bar = &bars[i];
        let ((_, pulse), opening) = initial[i];
        if previous.is_none_or(|last| i <= last) {
            add_tempo(&mut tempos, base, opening);
        }
        previous = Some(i);
        for &(at, period) in &bar.changes {
            if at < 0. || at > bar.length + 1e-7 {
                return Err(invalid("tempo outside measure"));
            }
            add_tempo(&mut tempos, base + at.min(bar.length), period);
        }
        let count = ((bar.length / pulse) - 1e-8).ceil().max(1.) as usize;
        attacks += bar.notes.len();
        if count > 1_000_000 - pulses.len() || attacks > 1_000_000 {
            return Err(invalid("excessive score length"));
        }
        pulses.extend((0..count).map(|j| (base + j as f64 * pulse, j == 0)));
        for attack in &bar.notes {
            let mut a = attack.clone();
            a.start += base;
            a.end += base;
            let key = (a.part, a.voice.clone(), a.pitch);
            let index = if a.stop
                && let Some(index) = ties.remove(&key)
                && (notes[index].end - a.start).abs() < 1e-6
            {
                notes[index].end = a.end;
                index
            } else {
                notes.push(a);
                notes.len() - 1
            };
            if attack.tie {
                ties.insert(key, index);
            }
        }
        base += bar.length;
    }
    if notes.is_empty() {
        return Err(Error::EmptySong);
    }
    pulses.push((base, true));
    let (count, pulse) = initial[0].0;
    let tempo = Tempo::from_bpm((60. / (tempos[0].period * pulse)) as f32, count);
    let seconds = |q| at_quarter(&tempos, q);
    let beats: Vec<_> = pulses
        .into_iter()
        .enumerate()
        .map(|(index, (q, downbeat))| Beat {
            index: index as u32,
            at: seconds(q),
            downbeat,
        })
        .collect();
    if beats.windows(2).any(|b| b[1].at <= b[0].at) {
        return Err(invalid("unrepresentable beat spacing"));
    }
    let bars = beats.iter().filter(|b| b.downbeat).map(|b| b.at).collect();
    let end = seconds(base);
    let notes = notes
        .into_iter()
        .map(|a| {
            let start = seconds(a.start);
            let duration = seconds(a.end) - start;
            if duration.0 <= 0. {
                return Err(invalid("unrepresentable note duration"));
            }
            Ok(Note {
                pitch: a.pitch,
                hand: a.hand,
                finger: a.finger,
                velocity: a.velocity,
                start,
                duration,
            })
        })
        .collect::<Result<_>>()?;
    Ok(Song::from_score(
        title,
        tempo,
        notes,
        Some(Grid {
            beats,
            bars,
            tempos,
        }),
    )?
    .with_written_end(end))
}

fn add_tempo(points: &mut Vec<TempoPoint>, quarter: f64, period: f64) {
    let mut seconds = 0.;
    if let Some(prev) = points.last_mut() {
        if prev.quarter == quarter {
            prev.period = period;
            return;
        }
        if prev.period == period {
            return;
        }
        seconds = prev.seconds + (quarter - prev.quarter) * prev.period;
    }
    points.push(TempoPoint {
        quarter,
        seconds,
        period,
    });
}
