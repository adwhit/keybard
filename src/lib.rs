//! keybard: a falling-notes piano trainer.

pub mod achievements;
pub mod app;
pub mod builtin;
pub mod challenge;
pub mod chord_keys;
pub mod chords;
pub mod drill;
pub mod dynamics;
pub mod ear;
pub mod error;
pub mod exercise;
pub mod fingering;
pub mod glyph;
pub mod history;
pub mod icon;
pub mod key;
pub mod latency;
pub mod layout;
pub mod lesson;
pub mod midi_file;
pub mod midi_port;
pub mod music;
pub mod musicxml;
pub mod notation;
pub mod performance;
pub mod practice;
pub mod records;
pub mod render;
pub mod saves;
pub mod song;
pub mod streak;
pub mod synth;

pub use error::Error;
