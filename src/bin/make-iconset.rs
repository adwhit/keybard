//! Write `assets/icon.svg` out as a macOS `.iconset` directory, for
//! `iconutil -c icns`. Usage: `make-iconset <dir>` (run by `just bundle`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use keybard::Error;
use keybard::icon::{self, IconsetImage};

fn write_iconset(dir: &Path) -> Result<(), Error> {
    let io = |source| Error::Io {
        path: dir.to_owned(),
        source,
    };
    std::fs::create_dir_all(dir).map_err(io)?;
    IconsetImage::ALL.into_iter().try_for_each(|image| {
        let path = dir.join(image.file_name());
        std::fs::write(&path, icon::png(image.pixels())?)
            .map_err(|source| Error::Io { path, source })
    })
}

fn main() -> ExitCode {
    let Some(dir) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: make-iconset <dir>");
        return ExitCode::FAILURE;
    };
    match write_iconset(&dir) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("make-iconset: {err}");
            ExitCode::FAILURE
        }
    }
}
