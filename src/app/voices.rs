//! Live key and damper ownership. The audio thread polls one flag per
//! active voice and needs no locks or event allocation on release.
use std::collections::HashMap;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use super::input::InputSource;
use crate::dynamics::Velocity;
use crate::music::MidiNote;
use crate::song::Seconds;
use crate::synth::{Instrument, Voice};
use bevy::prelude::Message;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pedal {
    Down,
    #[default]
    Up,
}

impl Pedal {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [status, 64, value, ..] if status & 0xf0 == 0xb0 => {
                Some(if *value >= 64 { Self::Down } else { Self::Up })
            }
            _ => None,
        }
    }
}

#[derive(Message)]
pub(super) struct PedalChange {
    pub after_notes: usize,
    pub pedal: Pedal,
}

struct Damper(Arc<AtomicBool>);
impl Drop for Damper {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

pub struct LiveVoice {
    voice: Voice,
    released: Option<Arc<AtomicBool>>,
}
impl Iterator for LiveVoice {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self
            .released
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
        {
            self.voice.release_now();
            self.released = None;
        }
        self.voice.next()
    }
}

#[derive(Default)]
pub struct LiveKeys {
    pressed: HashMap<(InputSource, MidiNote), Damper>,
    sustained: HashMap<MidiNote, Damper>,
    pedal: Pedal,
}

impl LiveKeys {
    pub fn pedal(&mut self, value: Pedal) {
        self.pedal = value;
        if value == Pedal::Up {
            self.sustained.clear();
        }
    }
    pub fn press(&mut self, source: InputSource, note: MidiNote, velocity: Velocity) -> LiveVoice {
        self.press_with(&Instrument::default(), source, note, velocity)
    }
    pub fn press_with(
        &mut self,
        instrument: &Instrument,
        source: InputSource,
        note: MidiNote,
        velocity: Velocity,
    ) -> LiveVoice {
        if source == InputSource::Midi {
            self.sustained.remove(&note);
        }
        let released = Arc::new(AtomicBool::new(false));
        self.pressed
            .insert((source, note), Damper(released.clone()));
        // Bound the lifetime even if a driver loses its key-up event.
        LiveVoice {
            voice: instrument.voice(note, Seconds(60.), velocity),
            released: Some(released),
        }
    }
    pub fn release(&mut self, source: InputSource, note: MidiNote) {
        if let Some(damper) = self.pressed.remove(&(source, note))
            && source == InputSource::Midi
            && self.pedal == Pedal::Down
        {
            self.sustained.insert(note, damper);
        }
    }
    pub(super) fn update_dampers(&self, open: &crate::synth::OpenStrings, muted: bool) {
        open.set(
            self.pressed.keys().map(|(_, note)| *note),
            !muted && self.pedal == Pedal::Down,
        );
    }

    pub(super) fn silence(&mut self, source: InputSource) {
        self.pressed.retain(|(s, _), _| *s != source);
        if source == InputSource::Midi {
            self.sustained.clear();
        }
    }
}
