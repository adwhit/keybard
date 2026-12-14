//! All integration tests live in one binary: each Bevy-linked test binary is
//! ~100MB, so separate binaries cost seconds of linking and loading apiece.

mod achievements;
mod app;
mod audio_clock;
mod challenge;
mod chord_keys;
mod chords;
mod drill;
mod dynamics;
mod exercise;
mod fingering;
mod glyph;
mod history;
mod icon;
mod instrument;
mod key;
mod large_song;
mod latency;
mod layout;
mod midi_file;
mod midi_port;
mod music;
mod musicxml;
mod notation;
mod performance;
mod practice;
mod records;
mod render;
mod saves;
mod song;
mod streak;
mod synth;
mod timing;
mod visual;
