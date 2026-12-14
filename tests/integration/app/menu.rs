//! The start screen and driving the app with the mouse.

use super::*;
use keybard::app::menu::{Screen, StartScreen};
use keybard::app::songs::{Playlist, SongSource};
use keybard::builtin::BuiltinSong;

const SONGS: [BuiltinSong; 3] = [
    BuiltinSong::Twinkle,
    BuiltinSong::Scale,
    BuiltinSong::FurElise,
];

pub(super) fn on_start_screen() -> Harness {
    Harness::build(Options {
        song: SONGS[0].load().unwrap(),
        run: Run::Listen,
        settings: Settings {
            wait: Wait::Off,
            ..Settings::default()
        },
        midi_input: MidiInput::Disabled,
        backend: Backend::Headless,
        logging: Logging::Disabled,
        player: Player::Human,
        saves: Saves::memory(),
        loop_from: None,
        playlist: Playlist::new(SONGS.iter().map(|b| SongSource::Builtin(*b)).collect(), 0),
        screen: Screen::Menu,
    })
}

fn screen(h: &mut Harness) -> Screen {
    *h.world().resource::<Screen>()
}

fn start_screen_shown(h: &mut Harness) -> bool {
    let mut q = h
        .world()
        .query_filtered::<&InheritedVisibility, With<StartScreen>>();
    q.single(h.app.world()).unwrap().get()
}

#[test]
fn opens_on_the_start_screen_with_the_song_waiting() {
    let mut h = on_start_screen();
    assert_eq!(screen(&mut h), Screen::Menu);
    assert!(start_screen_shown(&mut h));
    let before = h.time();
    h.frames(30);
    assert_eq!(h.time(), before, "nothing plays behind the start screen");
    assert_eq!(h.transport().state, PlayState::Paused);
    // Every song and hand choice is a button; so are Play, Listen and the
    // Wait toggle, with no separate mode setting.
    (0..SONGS.len()).for_each(|i| assert!(h.has_button(Control::SelectSong(i))));
    [Control::Play, Control::Listen, Control::ToggleWait]
        .into_iter()
        .for_each(|c| assert!(h.has_button(c), "{c:?}"));
    Hands::ALL
        .into_iter()
        .for_each(|hands| assert!(h.has_button(Control::SetHands(hands))));
    assert!(h.ui_texts().iter().any(|t| t.contains("Fur Elise")));
}

#[test]
fn clicking_picks_song_wait_and_hands_then_plays() {
    let mut h = on_start_screen();
    h.click(Control::SelectSong(2));
    assert!(
        h.world()
            .resource::<ActiveSong>()
            .0
            .title
            .starts_with("Fur Elise")
    );
    h.click(Control::ToggleWait);
    assert_eq!(h.transport().wait, Wait::On);
    h.click(Control::SetHands(Hands::Right));
    assert_eq!(h.world().resource::<Judge>().0.hands(), Hands::Right);
    h.frames(10);
    assert_eq!(h.transport().state, PlayState::Paused, "still choosing");

    h.click(Control::Play);
    assert_eq!(screen(&mut h), Screen::Song);
    assert!(!start_screen_shown(&mut h));
    assert_eq!(h.transport().state, PlayState::Playing);
    assert_eq!(h.transport().mode(), PlayMode::Wait, "Play honours Wait");
    let started = h.time();
    h.frames(10);
    assert!(h.time() > started);
}

#[test]
fn enter_starts_and_escape_comes_back_then_quits() {
    let mut h = on_start_screen();
    h.tap(KeyCode::Enter);
    assert_eq!(screen(&mut h), Screen::Song);
    h.frames(20);
    h.tap(KeyCode::Escape);
    assert_eq!(screen(&mut h), Screen::Menu);
    assert_eq!(h.transport().state, PlayState::Paused);
    assert_eq!(h.time(), h.transport().start, "rewound for next time");
    assert!(h.app.should_exit().is_none());
    h.tap(KeyCode::Escape);
    assert_eq!(h.app.should_exit(), Some(AppExit::Success));
}

#[test]
fn space_on_the_start_screen_does_not_sneak_the_song_on() {
    let mut h = on_start_screen();
    h.tap(KeyCode::Space);
    h.frames(5);
    assert_eq!(h.transport().state, PlayState::Paused);
    assert_eq!(h.time(), h.transport().start);
}

#[test]
fn option_buttons_show_which_settings_are_on() {
    use keybard::app::falling::View;
    let mut h = on_start_screen();
    h.click(Control::ToggleSightReading);
    assert_eq!(*h.world().resource::<View>(), View::SightReading);
    let colour = |h: &mut Harness, control: Control| {
        let e = h.button(control);
        h.world().get::<BackgroundColor>(e).unwrap().0
    };
    assert_ne!(
        colour(&mut h, Control::ToggleSightReading),
        colour(&mut h, Control::ToggleMetronome),
        "on and off look different"
    );
    h.click(Control::ToggleWait);
    assert_eq!(
        colour(&mut h, Control::ToggleWait),
        colour(&mut h, Control::ToggleSightReading),
        "both selected"
    );
}

#[test]
fn the_results_card_has_buttons_for_what_next() {
    let mut h = on_start_screen();
    h.click(Control::Play);
    // Play nothing: every note is missed, so there are weak bars to drill.
    while h.transport().state != PlayState::Finished {
        h.app.update();
    }
    h.frames(2);
    assert!(h.has_button(Control::Play));
    assert!(h.has_button(Control::Listen));
    assert!(h.has_button(Control::ToggleLoop));
    assert!(h.has_button(Control::OpenMenu));
    // Too easy to hit by mistake; PgDn and the pause panel still move on.
    assert!(!h.has_button(Control::NextSong));

    h.click(Control::Play);
    assert_eq!(h.transport().state, PlayState::Playing, "playing again");
    assert_eq!(h.transport().mode(), PlayMode::Play);
    assert!(h.time().0 - h.transport().start.0 < 0.05, "from the top");
    while h.transport().state != PlayState::Finished {
        h.app.update();
    }
    h.frames(2);
    h.click(Control::OpenMenu);
    assert_eq!(screen(&mut h), Screen::Menu);
    assert!(!h.has_button(Control::OpenMenu), "card gone");
}

#[test]
fn every_command_has_a_stable_id_for_the_menu_bar() {
    let all = [
        Control::TogglePlay,
        Control::Restart,
        Control::SeekBack,
        Control::SeekForward,
        Control::Slower,
        Control::Faster,
        Control::ToggleWait,
        Control::CycleHands,
        Control::ToggleLoop,
        Control::ToggleMetronome,
        Control::ToggleAchievements,
        Control::ToggleSightReading,
        Control::ToggleFingering,
        Control::ToggleNoteNames,
        Control::PreviousSong,
        Control::NextSong,
        Control::Play,
        Control::OpenMenu,
        Control::Back,
        Control::Quit,
        Control::SelectSong(3),
        Control::Listen,
        Control::SetHands(Hands::Left),
        Control::ToggleMidiEcho,
    ];
    all.into_iter()
        .for_each(|c| assert_eq!(Control::from_id(&c.id()), Some(c), "{}", c.id()));
    assert_eq!(Control::from_id("nonsense"), None);
}

/// Hold `pitches` down on the MIDI keyboard, then let go.
fn play_chord(h: &mut Harness, pitches: &[u8]) {
    pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Down));
    h.frames(2);
    pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Up));
    h.frames(2);
}

fn visible_chords(h: &mut Harness) -> Vec<String> {
    let mut q = h.world().query::<(&ControlButton, &InheritedVisibility)>();
    q.iter(h.app.world())
        .filter(|(_, v)| v.get())
        .filter_map(|(b, _)| b.0.chord().map(|c| c.label()))
        .collect()
}

#[test]
fn every_visible_button_has_its_own_chord_shown_on_it() {
    let mut h = on_start_screen();
    // Song rows (and so their badges) arrive once the titles are loaded.
    h.frames(2);
    let chords = visible_chords(&mut h);
    assert!(chords.len() > 10, "{chords:?}");
    let mut unique = chords.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), chords.len(), "no two buttons share a chord");
    // Each chord is drawn on its button.
    let texts = h.ui_texts();
    chords
        .iter()
        .for_each(|c| assert!(texts.contains(c), "{c} badge"));
    assert_eq!(Control::Play.chord().unwrap().label(), "C");
}

#[test]
fn playing_a_chord_presses_its_button() {
    let mut h = on_start_screen();
    let fur_elise = Control::SelectSong(2).chord().unwrap();
    let pitches: Vec<u8> = fur_elise
        .keys(keybard::chord_keys::Inversion::Root)
        .iter()
        .map(|n| n.value())
        .collect();
    play_chord(&mut h, &pitches);
    assert!(
        h.world()
            .resource::<ActiveSong>()
            .0
            .title
            .starts_with("Fur Elise")
    );
    // An inverted C major does nothing: C has to be at the bottom.
    play_chord(&mut h, &[55, 60, 64]);
    assert_eq!(screen(&mut h), Screen::Menu);
    // Nor does a spread one.
    play_chord(&mut h, &[48, 64, 79]);
    assert_eq!(screen(&mut h), Screen::Menu);
    play_chord(&mut h, &[48, 52, 55]);
    assert_eq!(screen(&mut h), Screen::Song);
    assert_eq!(h.transport().state, PlayState::Playing);
}

#[test]
fn chords_do_nothing_while_the_music_plays() {
    let mut h = on_start_screen();
    h.click(Control::Play);
    h.frames(10);
    // A C chord mid-song is just notes, not "Play again" or "Start".
    play_chord(&mut h, &[60, 64, 67]);
    assert_eq!(h.transport().state, PlayState::Playing);
    assert_eq!(screen(&mut h), Screen::Song);
}

#[test]
fn a_held_chord_presses_once() {
    use keybard::app::falling::View;
    let mut h = on_start_screen();
    let toggle = Control::ToggleSightReading.chord().unwrap();
    let pitches: Vec<u8> = toggle
        .keys(keybard::chord_keys::Inversion::Root)
        .iter()
        .map(|n| n.value())
        .collect();
    pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Down));
    h.frames(2);
    assert_eq!(*h.world().resource::<View>(), View::SightReading);
    // Re-strike one note while still holding the rest: no second toggle.
    h.midi(pitches[1], KeyEdge::Up);
    h.midi(pitches[1], KeyEdge::Down);
    h.frames(2);
    assert_eq!(*h.world().resource::<View>(), View::SightReading);
    // Let go completely, and the chord works again.
    pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Up));
    play_chord(&mut h, &pitches);
    assert_eq!(*h.world().resource::<View>(), View::Bars);
}

#[test]
fn the_start_screen_can_mute_the_midi_keyboard() {
    use keybard::app::input::MidiEcho;
    let mut h = on_start_screen();
    h.click(Control::ToggleMidiEcho);
    assert_eq!(*h.world().resource::<MidiEcho>(), MidiEcho::Mute);
}

#[test]
fn listening_to_the_end_offers_what_next() {
    use keybard::app::results::EndCard;
    let mut h = on_start_screen();
    h.click(Control::Listen);
    assert_eq!(h.transport().mode(), PlayMode::Listen);
    while h.transport().state != PlayState::Finished {
        h.app.update();
    }
    h.frames(2);
    assert_eq!(
        h.count::<EndCard>(),
        1,
        "the song ends on a card, not a stall"
    );
    [Control::Play, Control::Listen, Control::OpenMenu]
        .into_iter()
        .for_each(|c| assert!(h.has_button(c), "{c:?}"));
    assert!(!h.has_button(Control::NextSong));

    // "Play it" starts the same song over, now for you to play.
    h.click(Control::Play);
    assert_eq!(h.transport().mode(), PlayMode::Play);
    assert_eq!(h.transport().state, PlayState::Playing);
    assert!(h.time().0 - h.transport().start.0 < 0.05, "from the top");
    h.frames(2);
    assert_eq!(h.count::<EndCard>(), 0);
}

#[test]
fn listen_on_the_start_screen_starts_listening_at_once() {
    let mut h = on_start_screen();
    h.click(Control::ToggleWait);
    h.click(Control::Listen);
    assert_eq!(screen(&mut h), Screen::Song);
    assert_eq!(h.transport().state, PlayState::Playing);
    assert_eq!(h.transport().mode(), PlayMode::Listen, "Wait doesn't apply");
    let started = h.time();
    h.frames(10);
    assert!(h.time() > started, "the song plays itself");
}

#[test]
fn the_wait_toggle_switches_a_run_you_are_playing_but_not_a_listen() {
    let mut h = on_start_screen();
    h.click(Control::Listen);
    h.frames(10);
    h.tap(KeyCode::Tab);
    assert_eq!(h.transport().wait, Wait::On);
    assert_eq!(h.transport().mode(), PlayMode::Listen, "still listening");

    // Listening, Play switches over to playing it yourself.
    h.tap(KeyCode::Enter);
    assert_eq!(h.transport().mode(), PlayMode::Wait);
    assert!(h.time().0 - h.transport().start.0 < 0.05, "from the top");
    h.frames(10);

    // Mid-run, Wait switches where you are.
    let at = h.time();
    h.tap(KeyCode::Tab);
    assert_eq!(h.transport().mode(), PlayMode::Play);
    assert!(h.time() >= at, "not restarted");
}

#[test]
fn enter_mid_song_does_not_restart_the_run() {
    let mut h = on_start_screen();
    h.click(Control::Play);
    h.frames(60);
    let at = h.time();
    h.tap(KeyCode::Enter);
    assert!(h.time() >= at, "kept going");
    assert_eq!(h.transport().state, PlayState::Playing);
}

#[test]
fn the_start_screen_leaves_the_piano_in_view() {
    let mut h = on_start_screen();
    let mut q = h.world().query_filtered::<&Node, With<StartScreen>>();
    let node = q.single(h.app.world()).unwrap();
    let covered = 1.0 - layout::WHITE_KEY_HEIGHT / layout::CANVAS_HEIGHT;
    assert_eq!(
        node.height,
        Val::Percent(covered * 100.0),
        "stops above the keys"
    );
}

#[test]
fn the_start_screen_names_what_you_play() {
    let mut h = on_start_screen();
    h.frames(2);
    let readout = |h: &mut Harness| {
        h.ui_texts()
            .into_iter()
            .find(|t| t.starts_with("You're playing"))
    };
    assert_eq!(readout(&mut h), None, "nothing held, nothing shown");
    // Two notes: named one by one.
    h.midi(60, KeyEdge::Down);
    h.midi(64, KeyEdge::Down);
    h.frames(1);
    assert_eq!(readout(&mut h).as_deref(), Some("You're playing  C4 E4"));
    // A chord no button uses: named, and said so.
    [60, 64].iter().for_each(|p| h.midi(*p, KeyEdge::Up));
    // (Csus4: no button's triad hides inside it, so building it note by
    // note presses nothing on the way.)
    [60, 65, 67].iter().for_each(|p| h.midi(*p, KeyEdge::Down));
    h.frames(1);
    assert_eq!(
        readout(&mut h).as_deref(),
        Some("You're playing  Csus4  (no button)")
    );
    [60, 65, 67].iter().for_each(|p| h.midi(*p, KeyEdge::Up));
    h.frames(1);
    assert_eq!(readout(&mut h), None);
}

/// Whether `control`'s chord badge is lit as a hint.
fn badge_lit(h: &mut Harness, control: Control) -> bool {
    use keybard::app::palette;
    use keybard::app::widgets::ChordBadge;
    let world = h.app.world_mut();
    let buttons: Vec<Entity> = world
        .query::<(Entity, &ControlButton)>()
        .iter(world)
        .filter(|(_, b)| b.0 == control)
        .map(|(e, _)| e)
        .collect();
    let mut badges = world.query_filtered::<(&ChildOf, &BackgroundColor), With<ChordBadge>>();
    let lit: Vec<bool> = badges
        .iter(world)
        .filter(|(parent, _)| buttons.contains(&parent.parent()))
        .map(|(_, fill)| fill.0 == palette::CHORD_HINT)
        .collect();
    assert_eq!(lit.len(), 1, "{control:?} has one badge");
    lit[0]
}

#[test]
fn holding_a_root_lights_the_badges_of_chords_on_it() {
    let mut h = on_start_screen();
    h.frames(2);
    let start = Control::Play; // C
    let first_song = Control::SelectSong(0); // Cm
    let chord_book = Control::OpenChordBook; // G
    [start, first_song, chord_book]
        .into_iter()
        .for_each(|c| assert!(!badge_lit(&mut h, c), "{c:?} dark at first"));

    h.midi(60, KeyEdge::Down);
    h.frames(2);
    assert!(badge_lit(&mut h, start), "C");
    assert!(badge_lit(&mut h, first_song), "Cm");
    assert!(!badge_lit(&mut h, chord_book), "G isn't on C");

    h.midi(64, KeyEdge::Down);
    h.frames(2);
    assert!(badge_lit(&mut h, start), "C has C and E");
    assert!(!badge_lit(&mut h, first_song), "Cm has no E");

    [60, 64].into_iter().for_each(|p| h.midi(p, KeyEdge::Up));
    h.frames(2);
    assert!(!badge_lit(&mut h, start), "dark again once let go");
}

#[test]
fn the_title_is_set_in_the_classical_face() {
    use bevy::text::FontSource;
    use keybard::app::fonts::TITLE;
    let mut h = on_start_screen();
    let mut q = h.world().query::<(&Text, &TextFont)>();
    let title = q
        .iter(h.app.world())
        .find(|(t, _)| t.0 == "Keybard")
        .map(|(_, f)| f.font.clone())
        .expect("a title");
    assert_eq!(title, FontSource::Handle(TITLE));
    assert!(
        h.world().resource::<Assets<Font>>().contains(TITLE.id()),
        "the face is installed"
    );
}

fn whole_book(current: usize) -> Harness {
    use clap::ValueEnum;
    let book: Vec<SongSource> = BuiltinSong::value_variants()
        .iter()
        .map(|b| SongSource::Builtin(*b))
        .collect();
    Harness::build(Options {
        song: BuiltinSong::value_variants()[current].load().unwrap(),
        run: Run::Listen,
        settings: Settings::default(),
        midi_input: MidiInput::Disabled,
        backend: Backend::Headless,
        logging: Logging::Disabled,
        player: Player::Human,
        saves: Saves::memory(),
        loop_from: None,
        playlist: Playlist::new(book, current),
        screen: Screen::Menu,
    })
}

#[test]
fn the_song_book_is_shown_a_page_at_a_time() {
    let mut h = whole_book(0);
    h.frames(2);
    // The first page: eight songs, easiest first, each with its difficulty.
    (0..8).for_each(|i| assert!(h.has_button(Control::SelectSong(i)), "{i}"));
    assert!(!h.has_button(Control::SelectSong(8)));
    assert!(
        h.ui_texts().iter().any(|t| t == "1/10"),
        "Mary's difficulty"
    );
    assert!(!h.has_button(Control::PreviousSongPage), "nothing easier");
    assert!(h.ui_texts().iter().any(|t| t.contains("1 of 3")));

    h.click(Control::NextSongPage);
    h.frames(2);
    assert!(!h.has_button(Control::SelectSong(0)));
    (8..16).for_each(|i| assert!(h.has_button(Control::SelectSong(i)), "{i}"));
    // A page's songs take the same chords as every other page's.
    assert_eq!(
        Control::SelectSong(8).chord(),
        Control::SelectSong(0).chord()
    );
    h.click(Control::NextSongPage);
    h.frames(2);
    assert!(h.has_button(Control::SelectSong(16)));
    assert!(!h.has_button(Control::NextSongPage), "nothing harder");

    // Picking a song from the last page plays it.
    h.click(Control::SelectSong(16));
    assert!(
        h.world()
            .resource::<ActiveSong>()
            .0
            .title
            .starts_with("Fur Elise")
    );
}

#[test]
fn the_page_follows_the_song() {
    let mut h = whole_book(12);
    h.frames(2);
    assert!(h.has_button(Control::SelectSong(12)), "opens on its page");
    assert!(!h.has_button(Control::SelectSong(0)));
    // Stepping songs (PgUp) onto another page turns to it.
    h.tap(KeyCode::PageUp);
    h.tap(KeyCode::PageUp);
    h.tap(KeyCode::PageUp);
    h.tap(KeyCode::PageUp);
    h.tap(KeyCode::PageUp);
    h.frames(2);
    assert!(h.has_button(Control::SelectSong(7)));
}

#[test]
fn dropping_a_folder_skips_bad_files_and_selects_the_first_sorted_song() {
    use bevy::window::FileDragAndDrop;
    use keybard::app::songs::Titles;
    let mut h = on_start_screen();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path();
    std::fs::create_dir(path.join("sub")).unwrap();
    for file in ["sub/B.MIDI", "A.mid", "ignore.txt"] {
        std::fs::write(path.join(file), crate::midi_file::single_key_file()).unwrap();
    }
    std::fs::write(path.join("bad.mid"), b"bad").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(path, path.join("sub/link")).unwrap();
    for file in [path.to_owned(), path.join("A.mid")] {
        h.world().write_message(FileDragAndDrop::DroppedFile {
            window: Entity::PLACEHOLDER,
            path_buf: file,
        });
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while h.world().resource::<Playlist>().entries().len() == SONGS.len()
        && std::time::Instant::now() < deadline
    {
        h.frames(1);
    }
    let titles = &h.world().resource::<Titles>().0[SONGS.len()..];
    assert_eq!(
        titles.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(),
        ["A", "B"]
    );
    assert_eq!(h.world().resource::<Playlist>().current(), SONGS.len());
    assert_eq!(*h.world().resource::<Screen>(), Screen::Menu);
}

#[test]
fn title_search_selects_a_song_without_starting_playback() {
    let mut h = on_start_screen();
    h.tap(KeyCode::Slash);
    h.type_text("eLIse");
    h.tap(KeyCode::Enter);
    assert_eq!(h.world().resource::<Playlist>().current(), 2);
    assert_eq!(*h.world().resource::<Screen>(), Screen::Menu);
    h.tap(KeyCode::Slash);
    h.type_text("scale");
    h.tap(KeyCode::Escape);
    assert_eq!(h.world().resource::<Playlist>().current(), 2);
    assert_eq!(*h.world().resource::<Screen>(), Screen::Menu);
}

#[test]
fn recent_shortcut_cycles_played_songs_without_counting_menu_browsing() {
    let mut h = on_start_screen();
    for index in [0, 2] {
        h.click(Control::SelectSong(index));
        h.tap(KeyCode::Enter);
        h.tap(KeyCode::Escape);
    }
    h.click(Control::SelectSong(1));
    for index in [2, 0, 2] {
        h.tap(KeyCode::F12);
        assert_eq!(h.world().resource::<Playlist>().current(), index);
    }
}

#[test]
fn estimated_difficulty_distinguishes_a_single_note_from_a_two_hand_piece() {
    use keybard::builtin::Difficulty;
    let one = keybard::midi_file::parse("single", &crate::midi_file::single_key_file()).unwrap();
    assert_eq!(Difficulty::estimate(&one).get(), 1);
    assert!(Difficulty::estimate(&BuiltinSong::FurElise.load().unwrap()).get() >= 4);
}

#[test]
fn exercise_picker_previews_cancels_and_adds_the_selected_variation() {
    use keybard::exercise::{Exercise, Study};
    use keybard::music::PitchClass;
    let mut h = on_start_screen();
    h.tap(KeyCode::Backslash);
    h.tap(KeyCode::ArrowRight);
    h.tap(KeyCode::Escape);
    assert_eq!(screen(&mut h), Screen::Menu);
    assert_eq!(
        h.world().resource::<Playlist>().entries().len(),
        SONGS.len()
    );
    h.tap(KeyCode::Backslash);
    h.tap(KeyCode::ArrowUp);
    h.tap(KeyCode::Space);
    h.tap(KeyCode::Enter);
    let target = Study {
        kind: Exercise::Independence,
        tonic: PitchClass::CSharp,
        level: keybard::exercise::Level::Easy,
        seed: 2,
    };
    assert_eq!(h.world().resource::<ActiveSong>().0, target.load().unwrap());
    assert_eq!(screen(&mut h), Screen::Menu);
    assert_eq!(h.world().resource::<Playlist>().current(), SONGS.len());
    h.tap(KeyCode::Backslash);
    h.tap(KeyCode::Enter);
    assert_eq!(
        h.world().resource::<Playlist>().entries().len(),
        SONGS.len() + 1
    );
    h.tap(KeyCode::Enter);
    assert_eq!(screen(&mut h), Screen::Song);
}

#[test]
fn switching_to_a_right_hand_exercise_does_not_leave_the_player_with_no_notes() {
    use keybard::exercise::Exercise;
    use keybard::performance::Hands;
    let mut h = on_start_screen();
    h.world().resource_mut::<Judge>().0.set_hands(Hands::Left);
    h.tap(KeyCode::IntlBackslash);
    for _ in 0..3 {
        h.tap(KeyCode::ArrowLeft);
    }
    h.tap(KeyCode::ArrowDown);
    h.tap(KeyCode::Enter);
    let playlist = h.world().resource::<Playlist>();
    let SongSource::Study(study) = playlist.entries()[playlist.current()] else {
        panic!("expected generated study")
    };
    assert_eq!(study.kind, Exercise::Intervals);
    assert_eq!(study.tonic, keybard::music::PitchClass::B);
    assert!(
        h.world()
            .resource::<Judge>()
            .0
            .hands()
            .includes(Hand::Right)
    );
}

#[test]
fn clicking_exercise_controls_builds_a_new_alberti_study() {
    let mut h = on_start_screen();
    let mut press = |label: &str| {
        let target = h
            .world()
            .query::<(Entity, &Text)>()
            .iter(h.app.world())
            .find(|(_, text)| text.0 == label)
            .unwrap()
            .0;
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
    };
    for label in [
        "Exercises",
        "Next exercise",
        "Key −",
        "New variation",
        "Add to library",
    ] {
        press(label);
    }
    assert_eq!(
        h.world().resource::<ActiveSong>().0.title,
        "B major · Alberti bass #2 · easy"
    );
    assert_eq!(screen(&mut h), Screen::Menu);
}

#[test]
fn playing_two_clean_studies_suggests_the_next_level_without_editing_the_original() {
    use keybard::exercise::Level;
    let mut h = on_start_screen();
    h.app
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            250,
        )));
    for key in [
        KeyCode::Backslash,
        KeyCode::ArrowRight,
        KeyCode::ArrowRight,
        KeyCode::Enter,
    ] {
        h.tap(key);
    }
    let easy = h.world().resource::<ActiveSong>().0.clone();
    assert_eq!(easy.tempo.seconds_per_beat, Seconds(1.));
    h.tap(KeyCode::Enter);
    for next in [Level::Easy, Level::Standard] {
        for note in easy.notes() {
            h.run_until(note.start.0 - 0.001);
            h.midi(note.pitch.value(), KeyEdge::Down);
            h.midi(note.pitch.value(), KeyEdge::Up);
        }
        h.run_until(easy.duration().0 + 1.1);
        h.frames(4);
        let result = h.world().resource::<LastResult>();
        assert_eq!(result.score.accuracy(), Some(1.));
        assert_eq!(result.next_level, Some(next));
        if next == Level::Easy {
            h.tap(KeyCode::Space);
        }
    }
    assert_eq!(h.world().resource::<ActiveSong>().0.id(), easy.id());
    h.tap(KeyCode::Escape);
    h.tap(KeyCode::Backslash);
    assert!(h.ui_texts().iter().any(|t| t.contains("Auto standard")));
    h.tap(KeyCode::Enter);
    assert_eq!(
        h.world().resource::<ActiveSong>().0.tempo.seconds_per_beat,
        Seconds(0.75)
    );
    h.tap(KeyCode::Backslash);
    h.tap(KeyCode::BracketRight);
    assert!(h.ui_texts().iter().any(|t| t.contains("Manual hard")));
    h.tap(KeyCode::Home);
    assert!(h.ui_texts().iter().any(|t| t.contains("Auto standard")));
}

#[test]
fn practice_and_autopilot_do_not_train_the_exercise_recommendation() {
    for (player, speed, hands) in [
        (Player::Autopilot, Speed::FULL, Hands::Both),
        (Player::Human, Speed::MIN, Hands::Both),
        (Player::Human, Speed::FULL, Hands::Right),
    ] {
        let mut h = on_start_screen();
        h.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                250,
            )));
        h.tap(KeyCode::Backslash);
        h.tap(KeyCode::Enter);
        h.app.insert_resource(player);
        h.world().resource_mut::<Judge>().0.set_hands(hands);
        h.world().resource_mut::<Transport>().speed = speed;
        h.tap(KeyCode::Enter);
        h.run_until(0.);
        h.midi(60, KeyEdge::Down);
        h.midi(60, KeyEdge::Up);
        h.run_until(33.5);
        h.frames(4);
        assert_eq!(h.world().resource::<LastResult>().next_level, None);
    }
}
