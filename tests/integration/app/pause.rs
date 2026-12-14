//! Pausing from the piano: three neighbouring keys stop the music and open
//! a panel of settings that chords can change, all without leaving the song.

use super::*;
use keybard::app::falling::View;
use keybard::app::transport::Metronome;

/// The pause cluster: C5, C#5 and D5 together.
const CLUSTER: [u8; 3] = [72, 73, 74];

fn hold(h: &mut Harness, pitches: &[u8]) {
    pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Down));
}

fn release(h: &mut Harness, pitches: &[u8]) {
    pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Up));
    h.frames(2);
}

/// A chord on `root` (a pitch class name's semitone) from middle C up.
fn play(h: &mut Harness, control: Control) {
    let pitches: Vec<u8> = control
        .chord()
        .unwrap_or_else(|| panic!("{control:?} has a chord"))
        .keys(keybard::chord_keys::Inversion::Root)
        .iter()
        .map(|n| n.value())
        .collect();
    hold(h, &pitches);
    h.frames(2);
    release(h, &pitches);
}

/// Playing along with a combo going, then the cluster.
pub(super) fn paused_mid_song() -> Harness {
    let mut h = Harness::new(song(), PlayMode::Play);
    h.run_until(0.0);
    hold(&mut h, &[48, 60]);
    release(&mut h, &[48, 60]);
    h.run_until(0.5);
    hold(&mut h, &CLUSTER);
    h.frames(2);
    h
}

#[test]
fn three_neighbouring_keys_pause_without_costing_a_thing() {
    let mut h = Harness::new(song(), PlayMode::Play);
    h.run_until(0.0);
    hold(&mut h, &[48, 60]);
    release(&mut h, &[48, 60]);
    h.run_until(0.5);
    let before = h.score();
    assert_eq!(before.combo, 2);
    hold(&mut h, &CLUSTER);
    h.frames(2);
    assert_eq!(h.transport().state, PlayState::Paused);
    assert_eq!(h.score(), before, "the cluster's notes aren't wrong notes");
    let time = h.time();
    h.frames(30);
    assert_eq!(h.time(), time, "the clock stops");
}

#[test]
fn the_cluster_again_carries_on() {
    let mut h = paused_mid_song();
    release(&mut h, &CLUSTER);
    assert_eq!(
        h.transport().state,
        PlayState::Paused,
        "letting go stays paused"
    );
    hold(&mut h, &CLUSTER);
    h.frames(2);
    assert_eq!(h.transport().state, PlayState::Playing);
}

#[test]
fn a_held_cluster_pauses_once() {
    let mut h = paused_mid_song();
    h.frames(30);
    assert_eq!(
        h.transport().state,
        PlayState::Paused,
        "holding doesn't flicker"
    );
}

#[test]
fn the_pause_panel_shows_only_while_paused() {
    let mut h = Harness::new(song(), PlayMode::Play);
    h.frames(5);
    assert!(!h.has_button(Control::Restart), "hidden while playing");
    h.tap(KeyCode::Space);
    assert!(h.has_button(Control::Restart), "Space pauses too");
    assert!(h.has_button(Control::TogglePlay), "a Resume button");
    assert!(
        h.ui_texts().iter().any(|t| t == "PAUSED"),
        "{:?}",
        h.ui_texts()
    );
    h.tap(KeyCode::Space);
    assert!(!h.has_button(Control::Restart));
}

#[test]
fn chords_change_settings_while_paused() {
    let mut h = paused_mid_song();
    release(&mut h, &CLUSTER);

    play(&mut h, Control::Slower);
    assert!((h.transport().speed.get() - 0.95).abs() < 1e-5);
    play(&mut h, Control::Slower);
    play(&mut h, Control::Faster);
    assert!((h.transport().speed.get() - 0.95).abs() < 1e-5);
    assert!(
        h.ui_texts().iter().any(|t| t == "95% · x0.95 pts"),
        "the panel shows the speed: {:?}",
        h.ui_texts()
    );

    play(&mut h, Control::ToggleWait);
    assert_eq!(h.transport().mode(), PlayMode::Wait);
    play(&mut h, Control::SetHands(Hands::Right));
    assert_eq!(h.world().resource::<Judge>().0.hands(), Hands::Right);
    play(&mut h, Control::ToggleMetronome);
    assert_eq!(*h.world().resource::<Metronome>(), Metronome::On);
    play(&mut h, Control::ToggleSightReading);
    assert_eq!(*h.world().resource::<View>(), View::SightReading);
    assert_eq!(h.transport().state, PlayState::Paused, "still paused");

    play(&mut h, Control::TogglePlay);
    assert_eq!(h.transport().state, PlayState::Playing, "C major resumes");
}

#[test]
fn every_pause_panel_button_has_its_own_chord() {
    let mut h = paused_mid_song();
    let mut q = h.world().query::<(&ControlButton, &InheritedVisibility)>();
    let controls: Vec<Control> = q
        .iter(h.app.world())
        .filter(|(_, v)| v.get())
        .map(|(b, _)| b.0)
        .collect();
    assert!(controls.len() >= 13, "{controls:?}");
    let mut chords: Vec<String> = controls
        .iter()
        .map(|c| {
            c.chord()
                .unwrap_or_else(|| panic!("{c:?} needs a chord"))
                .label()
        })
        .collect();
    let all = chords.len();
    chords.sort();
    chords.dedup();
    assert_eq!(chords.len(), all, "no two share a chord");
}

#[test]
fn restart_from_the_panel_starts_over() {
    let mut h = paused_mid_song();
    release(&mut h, &CLUSTER);
    play(&mut h, Control::Restart);
    assert_eq!(h.transport().state, PlayState::Playing);
    assert!(h.time().0 < 0.0, "back to the count-in");
    assert_eq!(h.score().combo, 0);
}

#[test]
fn the_pause_panel_has_no_next_song_button() {
    use clap::ValueEnum;
    use keybard::app::menu::Screen;
    use keybard::app::songs::{Playlist, SongSource};
    use keybard::builtin::BuiltinSong;
    // Several songs loaded: it was too easy to skip one by mistake.
    let book: Vec<SongSource> = BuiltinSong::value_variants()
        .iter()
        .map(|b| SongSource::Builtin(*b))
        .collect();
    let mut h = Harness::build(Options {
        song: BuiltinSong::Mary.load().unwrap(),
        run: Run::Play,
        settings: Settings::default(),
        midi_input: MidiInput::Disabled,
        backend: Backend::Headless,
        logging: Logging::Disabled,
        player: Player::Human,
        saves: Saves::memory(),
        loop_from: None,
        playlist: Playlist::new(book, 0),
        screen: Screen::Song,
    });
    h.frames(5);
    h.tap(KeyCode::Space);
    assert!(h.has_button(Control::Restart), "paused");
    assert!(!h.has_button(Control::NextSong));
}

/// Paused mid-song (at 0.5 s; a beat is a second), then Inspect.
fn inspecting() -> Harness {
    let mut h = paused_mid_song();
    release(&mut h, &CLUSTER);
    assert!(h.has_button(Control::Inspect), "on the pause panel");
    play(&mut h, Control::Inspect);
    h
}

#[test]
fn inspect_hides_the_panel_and_steps_through_the_song_a_beat_at_a_time() {
    let mut h = inspecting();
    assert!(
        !h.has_button(Control::Restart),
        "the pause panel is out of the way"
    );
    assert!(h.has_button(Control::InspectEarlier));
    assert!(h.has_button(Control::InspectLater));
    assert!(h.has_button(Control::EndInspect));
    assert!(
        h.ui_texts().iter().any(|t| t.starts_with("INSPECTING")),
        "{:?}",
        h.ui_texts()
    );
    let at = |h: &mut Harness| (h.time().0 * 1000.0).round() / 1000.0;
    // Onto the next beat, and the next...
    play(&mut h, Control::InspectLater);
    assert_eq!(at(&mut h), 1.0);
    play(&mut h, Control::InspectLater);
    assert_eq!(at(&mut h), 2.0);
    // ...and back, beat by beat, into the count-in and no further.
    play(&mut h, Control::InspectEarlier);
    assert_eq!(at(&mut h), 1.0);
    (0..10).for_each(|_| play(&mut h, Control::InspectEarlier));
    let start = h.transport().start.0;
    assert_eq!(at(&mut h), start);
    // Still paused all along; time doesn't run while you look.
    assert_eq!(h.transport().state, PlayState::Paused);
    h.frames(30);
    assert_eq!(at(&mut h), start);
    // Arrow keys still jump further.
    h.tap(KeyCode::ArrowRight);
    assert!(at(&mut h) > start + 4.0);
}

#[test]
fn done_inspecting_brings_back_the_pause_panel_where_you_looked() {
    let mut h = inspecting();
    play(&mut h, Control::InspectLater);
    play(&mut h, Control::EndInspect);
    assert!(h.has_button(Control::Restart), "the pause panel again");
    assert!(!h.has_button(Control::InspectLater));
    assert!(
        (h.time().0 - 1.0).abs() < 1e-3,
        "Resume carries on from here"
    );
    assert_eq!(h.transport().state, PlayState::Paused);
}

#[test]
fn you_can_play_while_inspecting_without_it_counting() {
    let mut h = inspecting();
    let before = h.world().resource::<Judge>().0.score().clone();
    h.midi(64, KeyEdge::Down);
    assert!(h.tones().iter().any(|t| t.note.value() == 64), "it sounds");
    h.midi(64, KeyEdge::Up);
    // Even the chords of buttons that aren't showing do nothing.
    play(&mut h, Control::Restart);
    play(&mut h, Control::TogglePlay);
    assert_eq!(h.transport().state, PlayState::Paused);
    assert!(h.has_button(Control::InspectLater), "still inspecting");
    assert_eq!(h.world().resource::<Judge>().0.score(), &before);
}

#[test]
fn carrying_on_ends_the_inspection() {
    let mut h = inspecting();
    hold(&mut h, &CLUSTER);
    h.frames(2);
    release(&mut h, &CLUSTER);
    assert_eq!(h.transport().state, PlayState::Playing);
    assert!(!h.has_button(Control::InspectLater));
    // The next pause is a plain pause.
    h.tap(KeyCode::Space);
    assert!(h.has_button(Control::Restart));
    assert!(!h.has_button(Control::InspectLater));
}

fn timeline_action(h: &mut Harness, action: keybard::app::timeline::Action) {
    h.world().write_message(action);
    h.frames(1);
}

#[test]
fn inspecting_a_timeline_seeks_and_snaps_without_starting_playback() {
    use keybard::app::timeline::Action;
    let mut h = inspecting();
    timeline_action(&mut h, Action::Seek(0.6));
    assert_eq!(h.time(), Seconds(2.));
    timeline_action(&mut h, Action::Snap);
    timeline_action(&mut h, Action::Seek(0.6));
    assert_eq!(h.time(), Seconds(0.));
    timeline_action(&mut h, Action::Snap);
    timeline_action(&mut h, Action::Seek(0.6));
    assert!((h.time().0 - 1.8).abs() < 1e-4);
    timeline_action(&mut h, Action::ZoomIn);
    timeline_action(&mut h, Action::Seek(0.5));
    assert!((h.time().0 - 1.8).abs() < 1e-4);
    assert_eq!(h.transport().state, PlayState::Paused);
    assert!(h.world().resource::<Judge>().0.practice_only());
    h.click(Control::EndInspect);
    timeline_action(&mut h, Action::Seek(0.));
    assert!((h.time().0 - 1.8).abs() < 1e-4);
}

#[test]
fn named_timeline_loop_survives_reopening_and_starts_with_a_lead_in() {
    use keybard::app::timeline::Action;
    let dir = tempfile::tempdir().unwrap();
    let open = || {
        let tempo = Tempo::from_bpm(60., 4);
        let song = Song::new(
            "bars",
            tempo,
            parse_voice("C4/4 D4/4 E4/4 F4/4", Hand::Right, tempo).unwrap(),
        )
        .unwrap();
        let mut h = Harness::with(song, PlayMode::Play, Player::Human, Saves::at(dir.path()));
        h.tap(KeyCode::Space);
        h.click(Control::Inspect);
        h
    };
    let mut h = open();
    for action in [
        Action::Seek(0.25),
        Action::Start,
        Action::Seek(0.5),
        Action::End,
        Action::Save,
    ] {
        timeline_action(&mut h, action);
    }
    h.type_text("middle");
    h.tap(KeyCode::Enter);
    assert_eq!(h.transport().state, PlayState::Paused);
    drop(h);
    let mut h = open();
    timeline_action(&mut h, Action::Recall);
    assert!(h.ui_texts().iter().any(|s| s.contains("middle")));
    assert_eq!(h.time(), Seconds(4.));
    timeline_action(&mut h, Action::Drill);
    let region = h
        .world()
        .resource::<keybard::app::section::SectionLoop>()
        .looping()
        .unwrap()
        .region;
    assert_eq!((region.start, region.end), (Seconds(4.), Seconds(12.)));
    assert_eq!(h.transport().state, PlayState::Playing);
    assert!(h.time() < region.start);
    assert_eq!(h.world().resource::<Judge>().0.focus(), Some(region));
}

#[test]
fn timeline_displays_only_matching_history_when_speed_changes() {
    use keybard::history::{History, Take};
    use keybard::performance::Performance;
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let path = saves.file(&saves.current(), SaveFile::History).unwrap();
    let piece = song();
    let mut p = Performance::new(&piece);
    p.advance(
        &piece,
        Speed::FULL,
        PlayMode::Play,
        Seconds(0.),
        Seconds(5.),
    );
    let mut db = History::open(&path).unwrap();
    db.record(&Take::capture(&piece, &p, PlayMode::Play, Speed::FULL, 0).unwrap())
        .unwrap();
    drop(db);
    let mut h = Harness::with(piece, PlayMode::Play, Player::Human, saves);
    h.tap(KeyCode::Space);
    h.click(Control::Inspect);
    let limit = std::time::Instant::now() + Duration::from_secs(4);
    while !h.ui_texts().iter().any(|s| s.contains("History 0%")) {
        assert!(std::time::Instant::now() < limit, "history did not load");
        h.frames(1);
    }
    h.tap(KeyCode::ArrowDown);
    assert!(h.ui_texts().iter().any(|s| s.contains("No history")));
    h.tap(KeyCode::ArrowUp);
    assert!(h.ui_texts().iter().any(|s| s.contains("History 0%")));
}

#[test]
fn timeline_button_labels_dispatch_their_action() {
    use keybard::app::timeline::Action;
    let mut h = inspecting();
    let mut query = h.world().query::<(&Action, &Children)>();
    let target = query
        .iter(h.app.world())
        .find(|(a, _)| **a == Action::ZoomIn)
        .unwrap()
        .1[0];
    let (pointer, hit) = Harness::pointer();
    h.world().trigger(PointerClick {
        entity: target,
        pointer,
        button: PointerButton::Primary,
        hit,
        duration: Duration::from_millis(50),
        count: 1,
    });
    h.frames(1);
    assert!(h.ui_texts().iter().any(|s| s.contains("2×")));
}
