//! Local references to score files shared by players on this installation.
//! Keep unavailable entries on disk so reconnecting a drive restores them.
use super::{Playlist, SongSource};
use crate::midi_file::{Import, Percussion};
use crate::saves::{Saves, write_atomic};
use crate::song::{Song, SongId};
use std::{fs, io, path::PathBuf};
use tracing::warn;

fn decode(line: &str) -> Option<SongSource> {
    let mut fields = line.split('\t');
    let percussion = match fields.next()? {
        "include" => Percussion::Include,
        "exclude" => Percussion::Exclude,
        _ => return None,
    };
    let tracks = match fields.next()? {
        "" => Default::default(),
        text => text.parse().ok()?,
    };
    let path = PathBuf::from(
        fields
            .next()?
            .replace("%09", "\t")
            .replace("%0A", "\n")
            .replace("%0D", "\r")
            .replace("%25", "%"),
    );
    (path.is_absolute() && fields.next().is_none())
        .then_some(SongSource::File(path, Import { tracks, percussion }))
}

fn encode(source: &SongSource) -> Option<String> {
    let SongSource::File(path, options) = source else {
        return None;
    };
    let path = path
        .to_str()?
        .replace('%', "%25")
        .replace('\t', "%09")
        .replace('\n', "%0A")
        .replace('\r', "%0D");
    let drums = match options.percussion {
        Percussion::Include => "include",
        Percussion::Exclude => "exclude",
    };
    Some(format!("{drums}\t{}\t{path}", options.tracks))
}

impl Playlist {
    pub fn remember_files(&self, saves: &Saves) -> io::Result<()> {
        let Some(path) = saves.library_path() else {
            return Ok(());
        };
        let mut text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => String::new(),
            Err(err) => return Err(err),
        };
        let mut known = text
            .lines()
            .map(str::to_owned)
            .collect::<std::collections::HashSet<_>>();
        let before = text.len();
        for line in self.entries.iter().filter_map(encode) {
            if known.insert(line.clone()) {
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(&line);
                text.push('\n');
            }
        }
        if before != text.len() {
            write_atomic(&path, &text)?;
        }
        Ok(())
    }

    pub fn restore_files(&mut self, saves: &Saves) {
        let Some(path) = saves.library_path() else {
            return;
        };
        let Ok(text) = fs::read_to_string(path) else {
            return;
        };
        for source in text.lines().filter_map(decode) {
            if self.entries.contains(&source) {
                continue;
            }
            if let SongSource::File(path, _) = &source
                && path.is_file()
            {
                match source.load() {
                    Ok(_) => self.entries.push(source),
                    Err(error) => warn!(%error, ?path, "skipping unreadable library song"),
                }
            }
        }
    }

    pub fn select_id(&mut self, id: SongId) -> Option<Song> {
        let (index, song) = self.entries.iter().enumerate().find_map(|(i, source)| {
            source
                .load()
                .ok()
                .filter(|song| song.id() == id)
                .map(|song| (i, song))
        })?;
        self.current = index;
        Some(song)
    }
}
