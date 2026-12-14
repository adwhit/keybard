use keybard::chord_keys::Inversion;
use keybard::performance::{Hands, Speed, Wait};
use keybard::saves::{Fingering, NoteNames, PlayerName, SaveFile, Saves, Settings};

#[test]
fn settings_round_trip_through_their_file_format() {
    let settings = Settings {
        wait: Wait::On,
        hands: Hands::Left,
        speed: Speed::new(0.85),
        sight_reading: true,
        metronome: true,
        fingering: Fingering::Hidden,
        note_names: NoteNames::Shown,
        midi_muted: true,
        song: Some(keybard::builtin::BuiltinSong::FurElise.load().unwrap().id()),
        chord_book: [(0, Inversion::Root), (3, Inversion::Second)]
            .into_iter()
            .collect(),
    };
    assert_eq!(Settings::parse(&settings.to_text()), settings);
}

#[test]
fn missing_or_garbled_settings_fall_back_to_defaults() {
    let defaults = Settings::default();
    assert_eq!(defaults.wait, Wait::Off);
    assert_eq!(defaults.fingering, Fingering::Shown);
    assert_eq!(defaults.note_names, NoteNames::Shown);
    assert_eq!(Settings::parse(""), defaults);
    let partial = Settings::parse("wait=true\nhands=sideways\nnonsense\nmetronome=true\n");
    assert_eq!(partial.wait, Wait::On);
    assert_eq!(partial.hands, Hands::Both, "unknown value ignored");
    assert_eq!(
        Settings::parse("speed=fast").speed,
        Speed::FULL,
        "unreadable speed ignored"
    );
    assert_eq!(Settings::parse("speed=9").speed, Speed::MAX, "clamped");
    assert!(partial.metronome);
}

#[test]
fn player_names_are_checked() {
    assert_eq!(PlayerName::new("  Alex ").unwrap().as_str(), "Alex");
    assert!(PlayerName::new("Mary-Jane O'Neil 2").is_ok());
    ["", "   ", "../etc", "a/b", ".hidden", &"x".repeat(25)]
        .iter()
        .for_each(|bad| assert!(PlayerName::new(bad).is_err(), "{bad:?}"));
}

#[test]
fn the_first_run_makes_player_1_and_remembers_who_played() {
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let first = saves.current();
    assert_eq!(first.as_str(), "Player 1");
    assert_eq!(saves.players(), vec![first.clone()]);
    let alex = saves.create(&PlayerName::new("Alex").unwrap()).unwrap();
    assert_eq!(saves.current(), alex, "a new player becomes current");
    saves.choose(&first);
    assert_eq!(Saves::at(dir.path()).current(), first, "remembered on disk");
    assert_eq!(saves.players().len(), 2);
    // Each player keeps their own files.
    let bests = saves.file(&alex, SaveFile::Bests).unwrap();
    assert!(bests.starts_with(dir.path().join("profiles").join("Alex")));
}

#[test]
fn settings_are_saved_per_player() {
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let one = saves.current();
    let two = saves.create(&PlayerName::new("Two").unwrap()).unwrap();
    let wait = Settings {
        wait: Wait::On,
        ..Settings::default()
    };
    saves.save_settings(&one, &wait);
    assert_eq!(saves.load_settings(&one).wait, Wait::On);
    assert_eq!(saves.load_settings(&two), Settings::default());
}

#[test]
fn memory_saves_keep_nothing_on_disk() {
    let saves = Saves::memory();
    let player = saves.current();
    assert_eq!(saves.file(&player, SaveFile::Settings), None);
    saves.save_settings(&player, &Settings::default());
    assert_eq!(saves.load_settings(&player), Settings::default());
}

#[test]
fn command_line_autopilot_never_writes_to_player_profiles() {
    let dir = tempfile::tempdir().unwrap();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_keybard"))
        .args([
            "--headless",
            "--no-midi",
            "--autopilot",
            "--mode",
            "play",
            "--song",
            "scale",
            "--player",
            "Demo",
            "--data-dir",
        ])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn replacing_settings_preserves_the_previous_file_for_open_readers() {
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let player = saves.current();
    let path = saves.file(&player, SaveFile::Settings).unwrap();
    let previous = Settings::default();
    saves.save_settings(&player, &previous);
    let snapshot = dir.path().join("previous.txt");
    std::fs::hard_link(&path, &snapshot).unwrap();
    let updated = Settings {
        song: Some(keybard::builtin::BuiltinSong::Scale.load().unwrap().id()),
        ..previous.clone()
    };
    saves.save_settings(&player, &updated);
    assert_eq!(
        std::fs::read_to_string(snapshot).unwrap(),
        previous.to_text()
    );
    assert_eq!(saves.load_settings(&player), updated);
}

#[test]
fn failed_save_leaves_destination_and_cleans_up_temporary_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bests.tsv");
    std::fs::create_dir(&path).unwrap();
    std::fs::write(path.join("existing"), "keep").unwrap();
    assert!(keybard::records::Records::default().save(&path).is_err());
    assert_eq!(
        std::fs::read_to_string(path.join("existing")).unwrap(),
        "keep"
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn library_restores_mappings_and_recovers_temporarily_missing_files() {
    use keybard::app::songs::{Playlist, SongSource};
    use keybard::midi_file::{Import, Percussion};
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let file = dir.path().join("C%09\tmajor.mid");
    let bytes = crate::midi_file::single_key_file();
    std::fs::write(&file, &bytes).unwrap();
    let source = SongSource::File(
        file.clone(),
        Import {
            tracks: "1:left".parse().unwrap(),
            percussion: Percussion::Include,
        },
    );
    let id = source.load().unwrap().id();
    let playlist = Playlist::new(vec![source.clone()], 0);
    playlist.remember_files(&saves).unwrap();
    playlist.remember_files(&saves).unwrap();
    std::fs::remove_file(&file).unwrap();
    let mut restored = Playlist::default();
    restored.restore_files(&saves);
    assert!(restored.entries().is_empty());
    restored.remember_files(&saves).unwrap();
    std::fs::write(file, bytes).unwrap();
    restored.restore_files(&saves);
    restored.restore_files(&saves);
    assert_eq!(restored.entries(), &[source]);
    assert_eq!(restored.select_id(id).unwrap().id(), id);
    assert!(
        restored
            .select_id(keybard::builtin::BuiltinSong::Scale.load().unwrap().id())
            .is_none()
    );
}
