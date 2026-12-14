use std::path::PathBuf;
use std::process::ExitCode;

use bevy::app::AppExit;
use clap::{Parser, ValueEnum};
use keybard::app::menu::Screen;
use keybard::app::songs::{Playlist, SongSource};
use keybard::app::{self, Backend, Logging, MidiInput, Options, Player, SnapshotPlan};
use keybard::builtin::BuiltinSong;
use keybard::exercise::{Exercise, Level, Study};
use keybard::midi_port::{self, PortChoice};
use keybard::music::PitchClass;
use keybard::performance::{Hands, PlayMode, Run};
use keybard::saves::{PlayerName, Saves, Settings};
use keybard::song::Seconds;
use keybard::{midi_file, render};

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum HandsArg {
    Both,
    Right,
    Left,
}

impl From<HandsArg> for Hands {
    fn from(hands: HandsArg) -> Self {
        match hands {
            HandsArg::Both => Self::Both,
            HandsArg::Right => Self::Right,
            HandsArg::Left => Self::Left,
        }
    }
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum Mode {
    Play,
    Listen,
    Wait,
}

impl From<Mode> for PlayMode {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Listen => Self::Listen,
            Mode::Wait => Self::Wait,
            Mode::Play => Self::Play,
        }
    }
}

/// A screen to open on instead of the start screen or a song.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum OpenArg {
    ChordBook,
    FlashCards,
    JustPlay,
}

/// Falling-bars piano trainer.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// Analyse isolated trigger (left) and response (right) pairs in a stereo WAV.
    #[arg(long, exclusive = true, value_name = "WAV")]
    latency: Option<PathBuf>,
    /// A MIDI or MusicXML score (.mid, .midi, .musicxml, .xml, .mxl). Overrides --song.
    #[arg(value_name = "SCORE")]
    midi: Option<PathBuf>,
    /// Append MIDI and MusicXML scores from a folder and its subfolders.
    #[arg(long, visible_alias = "score-dir", value_name = "DIR")]
    midi_dir: Option<PathBuf>,
    /// Print track numbers, names, playable pitch ranges and note counts, then exit.
    #[arg(long, requires = "midi")]
    list_tracks: bool,
    /// Select tracks and assign hands, e.g. 2:right,3:left.
    #[arg(long, requires = "midi", value_name = "MAP")]
    tracks: Option<midi_file::TrackMap>,
    /// Include General MIDI drums on channel 10 as piano notes.
    #[arg(long, requires = "midi")]
    include_drums: bool,
    /// Built-in song to play when no score file is given. Skips the start
    /// screen, as do a score file, --mode, --loop and --autopilot.
    #[arg(long, value_enum)]
    song: Option<BuiltinSong>,
    /// Play a generated study. Page Up/Down also steps through the other studies.
    #[arg(long,value_enum, conflicts_with_all=["midi","song"])]
    exercise: Option<Exercise>,
    /// Fix the exercise level. By default use this player's recommended level.
    #[arg(long, value_enum, requires = "exercise")]
    level: Option<Level>,
    /// Transpose studies to this tonic (C, F#, Bb, etc.).
    #[arg(long,requires="exercise", value_parser=parse_tonic)]
    tonic: Option<PitchClass>,
    /// Hear intervals or echo four-note phrases in the terminal.
    #[arg(long,value_enum,conflicts_with_all=["midi","song","exercise","headless","render_wav","snapshot","calibrate","autopilot","history"])]
    ear: Option<keybard::ear::Ear>,
    /// Generate a reproducible exercise variation or ear quiz.
    #[arg(long)]
    seed: Option<u32>,
    /// Start straight into a run: play, listen, or play with Wait on (Tab
    /// toggles Wait in-app).
    #[arg(long, value_enum)]
    mode: Option<Mode>,
    /// Which hands you play; the computer plays the rest (F2 cycles in-app).
    /// Defaults to the player's saved choice.
    #[arg(long, value_enum)]
    hands: Option<HandsArg>,
    /// Start looping 4 bars from this bar number (F3 toggles in-app).
    #[arg(long = "loop", value_name = "BAR")]
    loop_from: Option<u32>,
    /// Connect to the MIDI input whose name contains this text.
    #[arg(long, value_name = "NAME", conflicts_with = "no_midi")]
    midi_port: Option<String>,
    /// Measure tap timing with four warm-up clicks and sixteen taps.
    #[arg(long,conflicts_with_all=["no_midi","headless","snapshot","autopilot","render_wav"])]
    calibrate: bool,
    /// Subtract this many milliseconds from MIDI press times (positive for late).
    #[arg(long,allow_hyphen_values=true,value_parser=clap::value_parser!(i16).range(-150..=150))]
    midi_offset_ms: Option<i16>,
    /// Advance accompaniment and clicks by this many ms (negative delays).
    #[arg(long,allow_hyphen_values=true,value_parser=clap::value_parser!(i16).range(-150..=150))]
    output_offset_ms: Option<i16>,
    /// Piano tone for live playing, accompaniment and WAV rendering.
    #[arg(long,value_enum,default_value_t=keybard::synth::Preset::Grand)]
    piano: keybard::synth::Preset,
    /// Folder of user-supplied piano WAV recordings named by MIDI number.
    #[arg(long, value_name = "DIR")]
    samples: Option<PathBuf>,
    /// List MIDI input ports and exit.
    #[arg(long)]
    list_midi_ports: bool,
    /// Start in sight-reading mode: no falling bars or keyboard cues (F6).
    #[arg(long)]
    sight_reading: bool,
    /// Open on the start screen even when a song or mode is given.
    #[arg(long)]
    start_screen: bool,
    /// Open on the chord book, or straight into its flash cards.
    #[arg(long, value_enum, value_name = "SCREEN")]
    open: Option<OpenArg>,
    /// Don't sound notes played on the MIDI keyboard (it has its own
    /// sound); everything the computer plays still sounds. F7 toggles.
    #[arg(long)]
    mute_midi: bool,
    /// Don't connect to MIDI input devices.
    #[arg(long)]
    no_midi: bool,
    /// Run without a window, GPU or sound; exits when the song finishes.
    #[arg(long, conflicts_with = "snapshot")]
    headless: bool,
    /// Render offscreen (no window) and save PNGs into this directory at each
    /// --at time, then exit.
    #[arg(long, value_name = "DIR")]
    snapshot: Option<PathBuf>,
    /// Song time in seconds to capture with --snapshot (repeatable).
    #[arg(long = "at", value_name = "SECONDS", default_values_t = [4.0])]
    snapshot_times: Vec<f32>,
    /// Play a demo with temporary settings and scores, even with --data-dir.
    #[arg(long)]
    autopilot: bool,
    /// Print the last 20 scored takes for this player and exit.
    #[arg(long,conflicts_with_all=["autopilot","headless","snapshot","render_wav","calibrate"])]
    history: bool,
    /// Where players and their saves live. Defaults to the user data
    /// directory in windowed mode; headless and snapshot runs keep nothing.
    #[arg(long, value_name = "DIR")]
    data_dir: Option<PathBuf>,
    /// Play as this player (created if new) instead of whoever played last.
    #[arg(long, value_name = "NAME")]
    player: Option<String>,
    /// Render the song through the synth into a WAV file and exit (no window).
    #[arg(long, value_name = "FILE", conflicts_with_all = ["snapshot", "headless"])]
    render_wav: Option<PathBuf>,
    /// Resolution multiplier for --snapshot images.
    #[arg(long, default_value_t = 1.0)]
    snapshot_scale: f32,
}

fn parse_tonic(name: &str) -> Result<PitchClass, String> {
    let (letter, delta) = match name.as_bytes() {
        [c] => (c, 0),
        [c, b'#'] => (c, 1),
        [c, b'b'] => (c, -1),
        _ => return Err("use a letter A–G and optionally # or b".into()),
    };
    keybard::song::parse_pitch(&format!("{}4", char::from(*letter)))
        .ok()
        .and_then(|pitch| pitch.offset(delta))
        .map(|pitch| pitch.pitch_class())
        .ok_or_else(|| format!("invalid tonic {name}"))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Some(path) = cli.latency {
        return match keybard::latency::analyse(&path) {
            Ok(r) => {
                println!(
                    "{} pairs · {} rejected · median {:.2} ms · p95 {:.2} ms · p99 {:.2} ms",
                    r.pairs, r.rejected, r.median_ms, r.p95_ms, r.p99_ms
                );
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        };
    }
    if cli.list_midi_ports {
        let ports = midi_port::list_ports();
        if ports.is_empty() {
            println!("No MIDI input ports found.");
        }
        ports.iter().for_each(|name| println!("{name}"));
        return ExitCode::SUCCESS;
    }
    if cli.midi.as_deref().is_some_and(keybard::musicxml::supports)
        && (cli.list_tracks || cli.tracks.is_some() || cli.include_drums)
    {
        eprintln!("keybard: --list-tracks, --tracks and --include-drums require a MIDI file");
        return ExitCode::FAILURE;
    }
    if cli.list_tracks
        && let Some(path) = &cli.midi
    {
        return match midi_file::inspect_path(path) {
            Ok(tracks) => {
                for track in tracks {
                    let range = track
                        .range
                        .map_or_else(|| "-".to_owned(), |(lo, hi)| format!("{lo}–{hi}"));
                    println!(
                        "{}  {}  {} notes  {} drums  {}",
                        track.number,
                        track.name.as_deref().unwrap_or("(unnamed)"),
                        track.notes,
                        track.percussion,
                        range
                    );
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("keybard: {err}");
                ExitCode::FAILURE
            }
        };
    }
    let import = midi_file::Import {
        tracks: cli.tracks.unwrap_or_default(),
        percussion: if cli.include_drums {
            midi_file::Percussion::Include
        } else {
            midi_file::Percussion::Exclude
        },
    };
    let output_offset = keybard_clock::OutputOffset::new(cli.output_offset_ms.unwrap_or_default())
        .expect("validated output offset");
    if cli.calibrate {
        let choice = cli.midi_port.map_or(PortChoice::First, PortChoice::Named);
        return match app::calibration::run(
            &cli.data_dir
                .clone()
                .or_else(Saves::default_dir)
                .map_or_else(Saves::memory, Saves::at),
            &choice,
            output_offset,
        ) {
            Ok(offset) => {
                println!(
                    "Try --output-offset-ms {} --midi-offset-ms {}",
                    output_offset.milliseconds(),
                    offset.milliseconds()
                );
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("keybard: {err}");
                ExitCode::FAILURE
            }
        };
    }
    let instrument = match &cli.samples {
        None => keybard::synth::Instrument::new(cli.piano),
        Some(folder) => match keybard::synth::Instrument::load(cli.piano, folder) {
            Ok(bank) => bank,
            Err(err) => {
                eprintln!("keybard: {err}");
                return ExitCode::FAILURE;
            }
        },
    };
    if let Some(kind) = cli.ear {
        let seed = cli.seed.unwrap_or_else(|| keybard::streak::Day::today().0);
        return match app::ear::run(kind, seed, &instrument, cli.midi_port.as_deref()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("keybard: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if cli.seed.is_some() && !cli.exercise.is_some_and(Exercise::varies) {
        eprintln!(
            "keybard: use --seed with reading, intervals, syncopation, contrary-motion, independence, alberti or --ear"
        );
        return ExitCode::FAILURE;
    }
    let transient = cli.headless || cli.snapshot.is_some();
    let saves = match (&cli.data_dir, transient) {
        _ if cli.autopilot || cli.render_wav.is_some() => Saves::memory(),
        (Some(dir), _) => Saves::at(dir),
        (None, true) => Saves::memory(),
        (None, false) => Saves::default_dir().map_or_else(Saves::memory, Saves::at),
    };
    if cli.history {
        let player = match cli.player.as_deref().map(PlayerName::new).transpose() {
            Ok(player) => player.unwrap_or_else(|| saves.current()),
            Err(error) => {
                eprintln!("keybard: {error}");
                return ExitCode::FAILURE;
            }
        };
        return show_history(&saves, &player);
    }
    if let Some(name) = &cli.player {
        match PlayerName::new(name) {
            Ok(name) => {
                if let Err(err) = saves.create(&name) {
                    eprintln!("keybard: {err}");
                    return ExitCode::FAILURE;
                }
            }
            Err(err) => {
                eprintln!("keybard: {err}");
                return ExitCode::FAILURE;
            }
        }
    }
    // The player's saved settings, with anything given here taking over.
    let mut saved = saves.load_settings(&saves.current());
    let builtin = cli.song.unwrap_or(BuiltinSong::OdeToJoy);
    let collection = keybard::saves::Collection::load(&saves, &saves.current());
    let starting = if cli.exercise.is_some() && cli.level.is_none() {
        let records = saves
            .file(&saves.current(), keybard::saves::SaveFile::Bests)
            .and_then(|p| keybard::records::Records::load(&p).ok())
            .unwrap_or_default();
        Level::starting(&records)
    } else {
        Level::Easy
    };
    let study = |kind| {
        SongSource::Study(Study {
            kind,
            level: cli
                .level
                .unwrap_or_else(|| collection.study_level(kind, starting)),
            tonic: cli.tonic.unwrap_or(PitchClass::C),
            seed: if kind.varies() {
                cli.seed.unwrap_or(1)
            } else {
                1
            },
        })
    };
    let mut entries = Vec::new();
    let selected = if let Some(path) = &cli.midi {
        entries.push(SongSource::File(
            path.canonicalize().unwrap_or_else(|_| path.clone()),
            import,
        ));
        0
    } else if let Some(kind) = cli.exercise {
        entries.extend(Exercise::value_variants().iter().copied().map(study));
        entries
            .iter()
            .position(|entry| *entry == study(kind))
            .expect("requested exercise")
    } else {
        BuiltinSong::value_variants()
            .iter()
            .position(|b| *b == builtin)
            .unwrap_or(0)
    };
    entries.extend(
        BuiltinSong::value_variants()
            .iter()
            .copied()
            .map(SongSource::Builtin),
    );
    let song = entries[selected].load();
    let mut playlist = Playlist::new(entries, selected);
    if let Some(dir) = cli.midi_dir {
        if !dir.is_dir() {
            eprintln!("keybard: invalid score directory {}", dir.display());
            return ExitCode::FAILURE;
        }
        playlist.add_folder(dir.canonicalize().unwrap_or(dir));
    }
    if song.is_ok()
        && let Err(error) = playlist.remember_files(&saves)
    {
        eprintln!("keybard: could not save library — {error}");
    }
    playlist.restore_files(&saves);
    let song = if cli.midi.is_none()
        && cli.song.is_none()
        && cli.exercise.is_none()
        && let Some(id) = saved.song
        && let Some(restored) = playlist.select_id(id)
    {
        Ok(restored)
    } else {
        song
    };
    let song = match song {
        Ok(song) => song,
        Err(err) => {
            eprintln!("keybard: {err}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(path) = &cli.render_wav {
        return match render::write_wav(path, &render::render_with(&song, &instrument)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("keybard: {err}");
                ExitCode::FAILURE
            }
        };
    }
    collection.apply(song.id(), &mut saved);
    // --mode picks the first run; play or wait also sets the Wait toggle.
    let (run, wait) = match cli.mode.map(PlayMode::from) {
        Some(PlayMode::Listen) => (Run::Listen, saved.wait),
        Some(mode) => mode.split(),
        None => (Run::Play, saved.wait),
    };
    let settings = Settings {
        wait,
        hands: cli.hands.map_or(
            if cli.exercise.is_some() {
                Hands::Both
            } else {
                saved.hands
            },
            Into::into,
        ),
        sight_reading: cli.sight_reading
            || cli.exercise == Some(Exercise::Reading)
            || saved.sight_reading,
        midi_muted: cli.mute_midi || saved.midi_muted,
        ..saved
    };
    // Asking for something specific goes straight to it; otherwise start on
    // the start screen.
    let direct = transient
        || cli.autopilot
        || cli.midi.is_some()
        || cli.song.is_some()
        || cli.exercise.is_some()
        || cli.mode.is_some()
        || cli.loop_from.is_some();
    let exit = app::build(Options {
        song,
        run,
        midi_input: match (cli.no_midi, &cli.midi_port) {
            (true, _) => MidiInput::Disabled,
            (false, Some(name)) => MidiInput::Enabled(PortChoice::Named(name.clone())),
            (false, None) => MidiInput::Enabled(PortChoice::First),
        },
        backend: match (&cli.snapshot, cli.headless) {
            (Some(dir), _) => Backend::Offscreen(SnapshotPlan {
                dir: dir.clone(),
                times: cli.snapshot_times.iter().copied().map(Seconds).collect(),
                scale: cli.snapshot_scale,
            }),
            (None, true) => Backend::Headless,
            (None, false) => Backend::Windowed,
        },
        logging: Logging::Enabled,
        player: if cli.autopilot {
            Player::Autopilot
        } else {
            Player::Human
        },
        loop_from: cli.loop_from,
        playlist,
        settings,
        saves: saves.clone(),
        screen: match (cli.open, direct && !cli.start_screen) {
            (Some(OpenArg::ChordBook), _) => Screen::ChordBook,
            (Some(OpenArg::FlashCards), _) => Screen::Drill,
            (Some(OpenArg::JustPlay), _) => Screen::JustPlay,
            (None, true) => Screen::Song,
            (None, false) => Screen::Menu,
        },
    })
    .insert_resource(app::calibration::Routes {
        saves,
        midi: cli
            .midi_offset_ms
            .and_then(app::calibration::MidiOffset::new),
        output: cli.output_offset_ms.map(|_| output_offset),
    })
    .insert_resource(
        cli.midi_offset_ms
            .and_then(app::calibration::MidiOffset::new)
            .unwrap_or_default(),
    )
    .insert_resource(instrument)
    .insert_resource(app::audio_clock::OutputTiming(output_offset))
    .run();
    match exit {
        AppExit::Success => ExitCode::SUCCESS,
        AppExit::Error(_) => ExitCode::FAILURE,
    }
}

fn show_history(saves: &Saves, player: &PlayerName) -> ExitCode {
    use keybard::{history::History, saves::SaveFile};
    let Some(path) = saves
        .file(player, SaveFile::History)
        .filter(|p| p.is_file())
    else {
        println!("No practice history for {}", player.as_str());
        return ExitCode::SUCCESS;
    };
    match History::open(&path).and_then(|mut db| db.recent(20)) {
        Ok(rows) => {
            for row in rows {
                let bias = row.bias_ms.zip(row.error_ms).map_or_else(
                    || "no hits".into(),
                    |(ms, error)| format!("{ms:+.1} ms bias · {error:.1} ms mean absolute error"),
                );
                let change = row.previous_accuracy.map_or_else(String::new, |previous| {
                    format!(
                        " · {:+.1} percentage points vs previous",
                        (row.accuracy - previous) * 100.
                    )
                });
                let awards = row.awards.map_or_else(String::new, |a| format!(" · {a}"));
                println!(
                    "{}  {}  {} · {} · {} · {:.0}% speed · {:.1}% accuracy · {} missed · {} wrong · {}{change}{awards}",
                    row.finished_at,
                    row.title,
                    row.kind,
                    row.mode,
                    row.hands,
                    row.speed * 100.,
                    row.accuracy * 100.,
                    row.missed,
                    row.wrong,
                    bias
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("keybard: {error}");
            ExitCode::FAILURE
        }
    }
}
