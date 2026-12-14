//! Players and their saved settings.
//!
//! Each player has a folder under the data directory,
//! `profiles/<name>/`, holding their bests, achievements, practice log and
//! settings; `current.txt` remembers who played last. A memory-only
//! [`Saves`] (tests, headless and snapshot runs) keeps nothing on disk.

mod collection;
pub use collection::{Collection, Preferences};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

use bevy::prelude::Resource;
use tracing::{info, warn};

use crate::chord_keys::Inversion;
use crate::error::Error;
use crate::performance::{Hands, Speed, Wait};

const MAX_NAME: usize = 20;
const FIRST_PLAYER: &str = "Player 1";

/// A player's name, safe to use as a folder name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayerName(String);

impl PlayerName {
    /// Letters, digits, spaces, `-`, `_` and `'`; 1 to 20 characters.
    pub fn new(name: &str) -> Result<Self, Error> {
        let name = name.trim();
        let ok =
            !name.is_empty() && name.chars().count() <= MAX_NAME && name.chars().all(Self::allows);
        if ok {
            Ok(Self(name.to_owned()))
        } else {
            Err(Error::InvalidPlayerName(name.to_owned()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether `c` may be typed into a name.
    pub fn allows(c: char) -> bool {
        c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '\'')
    }

    pub const MAX_LEN: usize = MAX_NAME;
}

/// The files kept for each player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveFile {
    Bests,
    Achievements,
    Practice,
    Settings,
    Challenges,
    Collection,
    History,
}

impl SaveFile {
    fn name(self) -> &'static str {
        match self {
            Self::Bests => "bests.tsv",
            Self::Achievements => "achievements.txt",
            Self::Practice => "practice.tsv",
            Self::Settings => "settings.txt",
            Self::History => "practice.sqlite3",
            Self::Collection => "collection.tsv",
            Self::Challenges => "challenges.tsv",
        }
    }
}

/// Whether finger numbers show: on the falling bars, on the keys and
/// beside the notes on the staff.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fingering {
    #[default]
    Shown,
    Hidden,
}

/// Whether the falling bars carry note names (F1).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoteNames {
    #[default]
    Shown,
    Hidden,
}

impl Fingering {
    pub fn is_shown(self) -> bool {
        self == Self::Shown
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Shown => Self::Hidden,
            Self::Hidden => Self::Shown,
        }
    }

    fn of(shown: bool) -> Self {
        if shown { Self::Shown } else { Self::Hidden }
    }
}

impl NoteNames {
    pub fn is_shown(self) -> bool {
        self == Self::Shown
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Shown => Self::Hidden,
            Self::Hidden => Self::Shown,
        }
    }

    fn of(shown: bool) -> Self {
        if shown { Self::Shown } else { Self::Hidden }
    }
}

/// Everything a player can adjust that is kept between runs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Settings {
    /// Whether your runs wait at each note.
    pub wait: Wait,
    pub hands: Hands,
    pub speed: Speed,
    pub sight_reading: bool,
    pub metronome: bool,
    pub fingering: Fingering,
    pub note_names: NoteNames,
    pub midi_muted: bool,
    /// Identity of the song last chosen.
    pub song: Option<crate::song::SongId>,
    /// Chord-book challenges done: (page, inversion).
    pub chord_book: BTreeSet<(usize, Inversion)>,
}

fn inversion_key(inversion: Inversion) -> &'static str {
    match inversion {
        Inversion::Root => "root",
        Inversion::First => "first",
        Inversion::Second => "second",
    }
}

impl Settings {
    /// `key=value` lines.
    pub fn to_text(&self) -> String {
        let chord_book = self
            .chord_book
            .iter()
            .map(|(page, inversion)| format!("{page}:{}", inversion_key(*inversion)))
            .collect::<Vec<_>>()
            .join(",");
        [
            format!("wait={}", self.wait == Wait::On),
            format!("hands={}", self.hands.label()),
            format!("speed={}", self.speed.get()),
            format!("sight_reading={}", self.sight_reading),
            format!("metronome={}", self.metronome),
            format!("fingering={}", self.fingering.is_shown()),
            format!("note_names={}", self.note_names.is_shown()),
            format!("midi_muted={}", self.midi_muted),
            format!(
                "song={}",
                self.song.map(|id| id.to_string()).unwrap_or_default()
            ),
            format!("chord_book={chord_book}"),
        ]
        .into_iter()
        .map(|line| line + "\n")
        .collect()
    }

    /// Read `key=value` lines; anything missing or unreadable keeps its
    /// default.
    pub fn parse(text: &str) -> Self {
        text.lines().filter_map(|line| line.split_once('=')).fold(
            Self::default(),
            |mut s, (key, value)| {
                let flag = value.parse::<bool>().ok();
                match key.trim() {
                    "wait" => {
                        if let Some(on) = flag {
                            s.wait = if on { Wait::On } else { Wait::Off };
                        }
                    }
                    "hands" => {
                        if let Some(h) = Hands::ALL.into_iter().find(|h| h.label() == value) {
                            s.hands = h;
                        }
                    }
                    "speed" => {
                        if let Ok(speed) = value.parse::<f32>()
                            && speed.is_finite()
                        {
                            s.speed = Speed::new(speed);
                        }
                    }
                    "fingering" => {
                        s.fingering = flag.map_or(s.fingering, Fingering::of);
                    }
                    "note_names" => {
                        s.note_names = flag.map_or(s.note_names, NoteNames::of);
                    }
                    "sight_reading" => s.sight_reading = flag.unwrap_or(s.sight_reading),
                    "metronome" => s.metronome = flag.unwrap_or(s.metronome),
                    "midi_muted" => s.midi_muted = flag.unwrap_or(s.midi_muted),
                    "song" => s.song = value.parse().ok(),
                    "chord_book" => {
                        s.chord_book = value
                            .split(',')
                            .filter_map(|entry| {
                                let (page, inversion) = entry.split_once(':')?;
                                let inversion = Inversion::ALL
                                    .into_iter()
                                    .find(|i| inversion_key(*i) == inversion)?;
                                Some((page.parse().ok()?, inversion))
                            })
                            .collect();
                    }
                    _ => {}
                }
                s
            },
        )
    }
}

/// Where players are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saves {
    root: Option<PathBuf>,
}

impl Saves {
    /// Players kept under `root`.
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self {
            root: Some(root.into()),
        }
    }

    /// Nothing kept on disk.
    pub fn memory() -> Self {
        Self { root: None }
    }

    /// The platform's user data directory, if there is one.
    pub fn default_dir() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "keybard").map(|dirs| dirs.data_dir().to_owned())
    }

    fn offsets_path(&self, name: &str, id: &str) -> Option<PathBuf> {
        let hash = blake3::hash(format!("{}:{name}{id}", name.len()).as_bytes());
        Some(
            self.root
                .as_ref()?
                .join("calibration")
                .join(hash.to_hex().as_str()),
        )
    }

    pub fn store_offsets(
        &self,
        name: &str,
        id: &str,
        midi: crate::app::calibration::MidiOffset,
        output: keybard_clock::OutputOffset,
    ) -> io::Result<bool> {
        let Some(path) = self.offsets_path(name, id) else {
            return Ok(false);
        };
        write_atomic(
            &path,
            &format!("{} {}", midi.milliseconds(), output.milliseconds()),
        )?;
        Ok(true)
    }

    pub(crate) fn offsets(
        &self,
        name: &str,
        id: &str,
    ) -> Option<(
        crate::app::calibration::MidiOffset,
        keybard_clock::OutputOffset,
    )> {
        let text = fs::read_to_string(self.offsets_path(name, id)?).ok()?;
        let (m, o) = text.trim().split_once(' ')?;
        Some((
            crate::app::calibration::MidiOffset::new(m.parse().ok()?)?,
            keybard_clock::OutputOffset::new(o.parse().ok()?)?,
        ))
    }

    pub(crate) fn library_path(&self) -> Option<PathBuf> {
        self.root.as_ref().map(|root| root.join("library.tsv"))
    }

    fn profiles(root: &Path) -> PathBuf {
        root.join("profiles")
    }

    fn player_dir(&self, player: &PlayerName) -> Option<PathBuf> {
        self.root
            .as_deref()
            .map(|root| Self::profiles(root).join(player.as_str()))
    }

    pub(crate) fn sections_path(
        &self,
        player: &PlayerName,
        song: crate::song::SongId,
    ) -> Option<PathBuf> {
        self.player_dir(player)
            .map(|dir| dir.join("sections").join(format!("{song}.tsv")))
    }

    /// Where one of a player's files lives (none in memory).
    pub fn file(&self, player: &PlayerName, file: SaveFile) -> Option<PathBuf> {
        self.player_dir(player).map(|dir| dir.join(file.name()))
    }

    /// Every player, by name.
    pub fn players(&self) -> Vec<PlayerName> {
        let Some(root) = &self.root else {
            return vec![Self::first()];
        };
        let mut players: Vec<PlayerName> = fs::read_dir(Self::profiles(root))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| PlayerName::new(&entry.file_name().to_string_lossy()).ok())
            .collect();
        players.sort();
        players
    }

    fn first() -> PlayerName {
        PlayerName(FIRST_PLAYER.to_owned())
    }

    /// Who played last; on a first run, a new "Player 1".
    pub fn current(&self) -> PlayerName {
        let Some(root) = &self.root else {
            return Self::first();
        };
        let players = self.players();
        let remembered = fs::read_to_string(root.join("current.txt"))
            .ok()
            .and_then(|name| PlayerName::new(&name).ok())
            .filter(|name| players.contains(name));
        match (remembered, players.first()) {
            (Some(name), _) => name,
            (None, Some(first)) => first.clone(),
            (None, None) => self.create(&Self::first()).unwrap_or_else(|err| {
                warn!(%err, "could not create the first player");
                Self::first()
            }),
        }
    }

    /// Add a player (or reuse one with that name) and make them current.
    pub fn create(&self, player: &PlayerName) -> Result<PlayerName, Error> {
        if let Some(dir) = self.player_dir(player) {
            fs::create_dir_all(&dir).map_err(|source| Error::Io { path: dir, source })?;
            info!(player = player.as_str(), "created player");
        }
        self.choose(player);
        Ok(player.clone())
    }

    /// Remember `player` as the one playing.
    pub fn choose(&self, player: &PlayerName) {
        if let Some(root) = &self.root
            && let Err(err) = write_atomic(&root.join("current.txt"), player.as_str())
        {
            warn!(%err, "could not remember the current player");
        }
    }

    pub fn load_settings(&self, player: &PlayerName) -> Settings {
        self.file(player, SaveFile::Settings)
            .and_then(|path| fs::read_to_string(path).ok())
            .map(|text| Settings::parse(&text))
            .unwrap_or_default()
    }

    pub fn save_settings(&self, player: &PlayerName, settings: &Settings) {
        let Some(path) = self.file(player, SaveFile::Settings) else {
            return;
        };
        let written = write_atomic(&path, &settings.to_text());
        if let Err(err) = written {
            warn!(%err, path = %path.display(), "could not save settings");
        }
    }
}

/// Stage beside the destination so the final rename stays on the same filesystem.
/// Dropping a failed write removes its temporary file.
pub(crate) fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut pending = NamedTempFile::new_in(dir)?;
    pending.write_all(text.as_bytes())?;
    pending.as_file().sync_all()?;
    pending.persist(path).map_err(|err| err.error)?;
    Ok(())
}
