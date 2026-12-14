use super::{Bar, Node, Result, child, invalid, text};
use crate::{
    dynamics::{Dynamic, Velocity},
    fingering::Finger,
    music::MidiNote,
    song::Hand,
};

#[derive(Clone)]
pub(super) struct Attack {
    pub start: f64,
    pub end: f64,
    pub pitch: MidiNote,
    pub hand: Hand,
    pub finger: Option<Finger>,
    pub velocity: Velocity,
    pub part: usize,
    pub voice: String,
    pub tie: bool,
    pub stop: bool,
}

pub(super) struct State {
    part: usize,
    fallback: Hand,
    split_parts: bool,
    divisions: f64,
    velocity: [Velocity; 2],
}

fn number(value: &str) -> Result<f64> {
    let n = value.parse::<f64>().map_err(invalid)?;
    if !n.is_finite() || n.abs() > 10_000_000. {
        return Err(invalid("invalid numeric value"));
    }
    Ok(n)
}

fn positive(node: Node<'_, '_>, name: &str) -> Result<f64> {
    let value = text(node, name).ok_or_else(|| invalid(format!("missing {name}")))?;
    let n = number(value)?;
    if n < 0.000001 {
        return Err(invalid(format!("invalid {name}")));
    }
    Ok(n)
}

fn pitch(node: Node<'_, '_>) -> Result<MidiNote> {
    let p = child(node, "pitch").ok_or_else(|| invalid("expected pitched piano note"))?;
    let step = match text(p, "step") {
        Some("C") => 0,
        Some("D") => 2,
        Some("E") => 4,
        Some("F") => 5,
        Some("G") => 7,
        Some("A") => 9,
        Some("B") => 11,
        _ => return Err(invalid("invalid pitch step")),
    };
    let alter = number(text(p, "alter").unwrap_or("0"))?;
    if alter.fract() != 0. || alter.abs() > 3. {
        return Err(invalid("unsupported pitch alteration"));
    }
    let octave = text(p, "octave")
        .ok_or_else(|| invalid("missing octave"))?
        .parse::<i8>()
        .map_err(invalid)?;
    let value = 12 * (i16::from(octave) + 1) + step + alter as i16;
    MidiNote::new(value.try_into().map_err(invalid)?)
}

fn staff(node: Node<'_, '_>) -> Result<Option<Hand>> {
    match text(node, "staff") {
        Some("1") => Ok(Some(Hand::Right)),
        Some("2") => Ok(Some(Hand::Left)),
        None => Ok(None),
        _ => Err(invalid("only two piano staves are supported")),
    }
}

fn metronome(m: Node<'_, '_>) -> Result<Option<f64>> {
    if text(m, "per-minute").is_none() {
        return Ok(None);
    }
    let mut unit = match text(m, "beat-unit") {
        Some("whole") => 4.,
        Some("half") => 2.,
        Some("quarter") => 1.,
        Some("eighth") => 0.5,
        Some("16th") => 0.25,
        _ => return Err(invalid("unsupported metronome unit")),
    };
    if child(m, "beat-unit-dot").is_some() {
        unit *= 1.5;
    }
    Ok(Some(positive(m, "per-minute")? * unit))
}

impl State {
    pub fn new(part: usize, count: usize, node: Node<'_, '_>) -> Self {
        let bass = count == 1
            && node
                .descendants()
                .find(|n| n.has_tag_name("clef"))
                .and_then(|n| text(n, "sign"))
                == Some("F");
        Self {
            part,
            split_parts: count == 2,
            fallback: if part == 1 || bass {
                Hand::Left
            } else {
                Hand::Right
            },
            divisions: 1.,
            velocity: [Velocity::DEFAULT; 2],
        }
    }

    fn hand(&self, node: Node<'_, '_>) -> Result<Option<Hand>> {
        if self.split_parts {
            Ok(Some(self.fallback))
        } else {
            staff(node)
        }
    }

    fn direction(&mut self, node: Node<'_, '_>, cursor: f64, bar: &mut Bar) -> Result<()> {
        let sound = node.descendants().find(|n| n.has_tag_name("sound"));
        let tempo = if let Some(value) = sound.and_then(|s| s.attribute("tempo")) {
            Some(number(value)?)
        } else if let Some(m) = node.descendants().find(|n| n.has_tag_name("metronome")) {
            metronome(m)?
        } else {
            None
        };
        if let Some(bpm) = tempo {
            if !(1.0..=1000.).contains(&bpm) {
                return Err(invalid("invalid tempo"));
            }
            let offset = number(text(node, "offset").unwrap_or("0"))? / self.divisions;
            bar.changes.push((cursor + offset, 60. / bpm));
        }
        let dynamic = node
            .descendants()
            .find(|n| n.has_tag_name("dynamics"))
            .and_then(|n| n.first_element_child())
            .and_then(|n| Dynamic::from_label(n.tag_name().name()))
            .map(Dynamic::velocity);
        let velocity = if let Some(value) = sound.and_then(|s| s.attribute("dynamics")) {
            Some(Velocity::new((number(value)? * 0.9).round() as u8))
        } else {
            dynamic
        };
        if let Some(v) = velocity {
            if let Some(hand) = self.hand(node)? {
                self.velocity[usize::from(hand == Hand::Left)] = v;
            } else {
                self.velocity.fill(v);
            }
        }
        Ok(())
    }

    pub fn read(&mut self, node: Node<'_, '_>, bar: &mut Bar) -> Result<()> {
        let mut cursor = 0f64;
        let mut previous = None;
        for item in node.children().filter(Node::is_element) {
            match item.tag_name().name() {
                "attributes" => {
                    if child(item, "divisions").is_some() {
                        self.divisions = positive(item, "divisions")?;
                    }
                    if let Some(time) = child(item, "time")
                        && child(time, "senza-misura").is_none()
                    {
                        let count = positive(time, "beats")?;
                        let denominator = positive(time, "beat-type")?;
                        if count.fract() != 0.
                            || count > 255.
                            || !(1.0..=128.).contains(&denominator)
                        {
                            return Err(invalid("invalid meter"));
                        }
                        bar.meter = Some((count as u8, 4. / denominator));
                    }
                }
                "direction" | "sound" => self.direction(item, cursor, bar)?,
                "backup" | "forward" => {
                    previous = None;
                    let delta = positive(item, "duration")? / self.divisions;
                    cursor += if item.has_tag_name("backup") {
                        -delta
                    } else {
                        delta
                    };
                    if cursor < -1e-7 {
                        return Err(invalid("backup before measure start"));
                    }
                    cursor = cursor.max(0.);
                    bar.length = bar.length.max(cursor);
                }
                "note" => {
                    if child(item, "grace").is_some() {
                        continue;
                    }
                    let length = positive(item, "duration")? / self.divisions;
                    let start = if child(item, "chord").is_some() {
                        previous.ok_or_else(|| invalid("chord without preceding note"))?
                    } else {
                        let start = cursor;
                        previous = Some(start);
                        cursor += length;
                        start
                    };
                    let end = start + length;
                    bar.length = bar.length.max(end);
                    if child(item, "rest").is_some() {
                        previous = None;
                        continue;
                    }
                    let hand = self.hand(item)?.unwrap_or(self.fallback);
                    let finger = item
                        .descendants()
                        .find(|n| n.has_tag_name("fingering"))
                        .and_then(|n| n.text()?.trim().parse().ok())
                        .and_then(Finger::from_number);
                    let tied = |kind| {
                        item.descendants().any(|n| {
                            (n.has_tag_name("tie") || n.has_tag_name("tied"))
                                && n.attribute("type") == Some(kind)
                        })
                    };
                    let velocity = if let Some(v) = item.attribute("dynamics") {
                        Velocity::new((number(v)? * 0.9).round() as u8)
                    } else {
                        self.velocity[usize::from(hand == Hand::Left)]
                    };
                    let voice = text(item, "voice").unwrap_or("1");
                    if voice.len() > 128 {
                        return Err(invalid("voice identifier too long"));
                    }
                    bar.notes.push(Attack {
                        part: self.part,
                        voice: voice.to_owned(),
                        pitch: pitch(item)?,
                        start,
                        end,
                        hand,
                        finger,
                        velocity,
                        tie: tied("start") || tied("continue"),
                        stop: tied("stop") || tied("continue"),
                    });
                }
                _ => {}
            }
        }
        Ok(())
    }
}
