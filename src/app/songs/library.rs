//! Generated studies and local references to score files shared by players on this installation.
//! Keep unavailable entries on disk so reconnecting a drive restores them.
use super::{Playlist, SongSource, SongSummary, Titles};
use crate::exercise::{Exercise, Level, Study};
use crate::midi_file::{Import, Percussion};
use crate::music::PitchClass;
use crate::saves::{Saves, write_atomic};
use crate::song::{Song, SongId};
use clap::ValueEnum;
use std::{fs, io, path::PathBuf};
use tracing::warn;

fn decode(line: &str) -> Option<SongSource> {
    let mut fields = line.split('\t');
    let percussion = match fields.next()? {
        "study" => {
            let kind = Exercise::from_str(fields.next()?, false).ok()?;
            let tonic = fields.next()?.parse::<u8>().ok()?;
            let seed = fields.next()?.parse().ok()?;
            let level = Level::from_str(fields.next()?, false).ok()?;
            return (tonic < 12 && fields.next().is_none()).then_some(SongSource::Study(Study {
                kind,
                tonic: PitchClass::from_semitone(tonic),
                seed,
                level,
            }));
        }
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
    if let SongSource::Study(study) = source {
        let kind = study.kind.to_possible_value()?;
        return Some(format!(
            "study\t{}\t{}\t{}\t{}",
            kind.get_name(),
            study.tonic.semitone(),
            study.seed,
            study.level.label()
        ));
    }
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
        // A CLI exercise launch also includes other studies for paging.
        // Only keep the requested study in the permanent library.
        let sources = self.entries.iter().enumerate().filter_map(|(i, s)| {
            (!matches!(s, SongSource::Study(_)) || i == self.current).then_some(s)
        });
        Self::remember(saves, sources)
    }

    pub(crate) fn add_study(
        &mut self,
        study: Study,
        titles: &mut Titles,
        saves: &Saves,
    ) -> Result<usize, crate::Error> {
        let source = SongSource::Study(study);
        let index = if let Some(i) = self.entries.iter().position(|s| *s == source) {
            i
        } else {
            let song = study.load()?;
            titles.0.push(SongSummary {
                estimate: None,
                id: Some(song.id()),
                title: song.title,
            });
            self.entries.push(source.clone());
            self.entries.len() - 1
        };
        if let Err(error) = Self::remember(saves, [&source]) {
            warn!(%error,"could not save generated exercise");
        }
        Ok(index)
    }

    fn remember<'a>(
        saves: &Saves,
        sources: impl IntoIterator<Item = &'a SongSource>,
    ) -> io::Result<()> {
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
        for line in sources.into_iter().filter_map(encode) {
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
            if matches!(source, SongSource::Study(_)) {
                self.entries.push(source);
            } else if let SongSource::File(path, _) = &source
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
