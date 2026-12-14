//! Discover and validate local files away from the frame and audio clocks.
use std::collections::BTreeSet;
use std::path::PathBuf;

use bevy::prelude::*;
use bevy::tasks::{IoTaskPool, Task, block_on, poll_once};
use bevy::window::FileDragAndDrop;
use tracing::warn;

use super::{Control, Playlist, SongSource, SongSummary, Titles};
use crate::app::menu::Screen;

type Batch = Vec<(SongSource, SongSummary)>;

fn scan(mut pending: Vec<PathBuf>) -> Batch {
    let mut files = BTreeSet::new();
    while let Some(path) = pending.pop() {
        let Ok(kind) = path.symlink_metadata().map(|m| m.file_type()) else {
            warn!(?path, "cannot inspect score path");
            continue;
        };
        if kind.is_dir() {
            match path.read_dir() {
                Ok(entries) => {
                    pending.extend(entries.filter_map(|entry| entry.ok().map(|e| e.path())))
                }
                Err(error) => warn!(?path, %error, "cannot read score folder"),
            }
        } else if kind.is_file()
            && (crate::musicxml::supports(&path)
                || path.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("mid") || ext.eq_ignore_ascii_case("midi")
                }))
        {
            files.insert(path.canonicalize().unwrap_or(path));
        }
    }
    files
        .into_iter()
        .filter_map(|path| {
            let source = SongSource::File(path, Default::default());
            match source.load() {
                Ok(song) => Some((
                    source,
                    SongSummary {
                        estimate: Some(crate::builtin::Difficulty::estimate(&song)),
                        id: Some(song.id()),
                        title: song.title,
                    },
                )),
                Err(error) => {
                    warn!(?source, %error, "skipping unplayable score file");
                    None
                }
            }
        })
        .collect()
}

impl Playlist {
    /// Startup scan. Runtime drops use the same parser on the I/O pool.
    pub fn add_folder(&mut self, path: PathBuf) {
        for (source, _) in scan(vec![path]) {
            if !self.entries.contains(&source) {
                self.entries.push(source);
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Imports {
    pending: Vec<PathBuf>,
    running: Option<Task<Batch>>,
}

pub(super) fn receive(
    mut events: MessageReader<FileDragAndDrop>,
    mut imports: Local<Imports>,
    mut playlist: ResMut<Playlist>,
    mut titles: ResMut<Titles>,
    screen: Res<Screen>,
    profile: Res<crate::app::players::Profile>,
    mut controls: MessageWriter<Control>,
) {
    for event in events.read() {
        if let FileDragAndDrop::DroppedFile { path_buf, .. } = event {
            imports.pending.push(path_buf.clone());
        }
    }
    if imports.running.is_none() && !imports.pending.is_empty() {
        let paths = std::mem::take(&mut imports.pending);
        let saves = profile.saves.clone();
        imports.running = Some(IoTaskPool::get().spawn(async move {
            let batch = scan(paths);
            let files = Playlist::new(batch.iter().map(|(source, _)| source.clone()).collect(), 0);
            if let Err(error) = files.remember_files(&saves) {
                warn!(%error,"could not save imported score paths");
            }
            batch
        }));
    }
    let Some(batch) = imports
        .running
        .as_mut()
        .and_then(|task| block_on(poll_once(task)))
    else {
        return;
    };
    imports.running = None;
    let mut first = None;
    for (source, summary) in batch {
        let index = playlist
            .entries
            .iter()
            .position(|item| *item == source)
            .unwrap_or_else(|| {
                titles.0.push(summary);
                playlist.entries.push(source);
                playlist.entries.len() - 1
            });
        first.get_or_insert(index);
    }
    // Never interrupt an active take just because a background scan completed.
    if *screen == Screen::Menu
        && let Some(index) = first
    {
        controls.write(Control::SelectSong(index));
    }
}
