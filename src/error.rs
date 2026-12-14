use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid MusicXML score: {0}")]
    MusicXml(String),
    #[error("MIDI note {0} is out of range (0..=127)")]
    InvalidMidiNote(u8),
    #[error("octave {0} is out of the MIDI range")]
    InvalidOctave(i8),
    #[error("could not parse note token `{0}`")]
    InvalidNoteToken(String),
    #[error("could not read {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("invalid MIDI file: {0}")]
    Midi(#[from] midly::Error),
    #[error("SMPTE-timecode MIDI files are not supported")]
    UnsupportedTiming,
    #[error("invalid or excessive MIDI timing data")]
    InvalidTiming,
    #[error("invalid track mapping. Use unique one-based tracks like 2:right,3:left")]
    InvalidTrackMap,
    #[error("track {0} has no playable notes. Check --list-tracks and --include-drums")]
    MissingTrack(usize),
    #[error("{song}: bar {bar} of the {hand:?} hand has {beats} beats, not {wanted}")]
    BarLength {
        song: String,
        hand: crate::song::Hand,
        /// Counted from 1.
        bar: usize,
        beats: f32,
        wanted: u8,
    },
    #[error("song contains no notes")]
    EmptySong,
    #[error("`{0}` can't be a player name (1-20 letters, digits, spaces, - _ ')")]
    InvalidPlayerName(String),
    #[error("could not draw the app icon: {0}")]
    Icon(String),
}
