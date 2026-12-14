//! Headless app tests: practice.

use super::*;

#[test]
fn practising_one_hand_ghosts_and_autoplays_the_other() {
    let mut h = Harness::with(song(), PlayMode::Play, Player::Autopilot, Saves::memory());
    h.tap(KeyCode::F2);
    assert_eq!(h.world().resource::<Judge>().0.hands(), Hands::Right);

    h.run_until(-1.0);
    let alpha = |h: &mut Harness, id: usize| {
        let mut q = h.world().query::<(&FallingBar, &Sprite)>();
        q.iter(h.app.world())
            .find(|(b, _)| b.0 == NoteId(id))
            .map(|(_, s)| s.color.alpha())
            .unwrap()
    };
    assert!(alpha(&mut h, C3) < 0.5, "left hand is a ghost");
    assert_eq!(alpha(&mut h, C4), 1.0, "right hand is yours");

    h.run_until(4.4);
    h.frames(30);
    let score = h.score();
    assert_eq!(score.hits(), 3, "the autopilot only plays the right hand");
    assert_eq!((score.missed, score.wrong), (0, 0));
    assert_eq!(h.status(C3), NoteStatus::AutoPlayed);
}

#[test]
fn looping_a_section_repeats_it_and_counts_passes() {
    use keybard::app::section::SectionLoop;
    let mut h = Harness::with(song(), PlayMode::Play, Player::Autopilot, Saves::memory());
    h.run_until(0.5);
    h.tap(KeyCode::F3);
    let region = {
        let section = h.world().resource::<SectionLoop>();
        section.looping().expect("looping").region
    };
    assert_eq!(region.start, Seconds(0.0));
    assert_eq!(region.end, Seconds(3.0), "clipped to the song");

    let passes = |h: &Harness| {
        h.app
            .world()
            .resource::<SectionLoop>()
            .looping()
            .map(|l| (l.passes, l.clean_passes))
    };
    let mut max_time = 0.0_f32;
    while passes(&h).is_some_and(|(p, _)| p < 2) {
        h.app.update();
        max_time = max_time.max(h.time().0);
        assert!(h.time().0 < 60.0, "loop never wrapped");
    }
    assert!(max_time < 3.05, "never ran past the loop: {max_time}");
    assert_eq!(
        passes(&h),
        Some((2, 2)),
        "the autopilot plays both passes cleanly"
    );
    assert_ne!(h.transport().state, PlayState::Finished);
    let last = h
        .world()
        .resource::<SectionLoop>()
        .looping()
        .unwrap()
        .last_pass
        .unwrap();
    assert_eq!(
        (last.hits, last.missed, last.wrong),
        (4, 0, 0),
        "every note re-armed and hit"
    );

    h.tap(KeyCode::F3);
    assert!(
        h.world().resource::<SectionLoop>().looping().is_none(),
        "F3 again clears"
    );
}

/// Ode to Joy in Play mode, drilling 4 bars from bar 5.
fn drilling_ode_to_joy() -> Harness {
    drilling_ode_to_joy_as(Player::Human)
}

fn drilling_ode_to_joy_as(player: Player) -> Harness {
    Harness::build(Options {
        song: keybard::builtin::BuiltinSong::OdeToJoy.load().unwrap(),
        run: Run::Play,
        settings: Settings {
            wait: Wait::Off,
            ..Settings::default()
        },
        midi_input: MidiInput::Disabled,
        backend: Backend::Headless,
        logging: Logging::Disabled,
        player,
        saves: Saves::memory(),
        loop_from: Some(5),
        playlist: Default::default(),
        screen: keybard::app::menu::Screen::Song,
    })
}

fn bar_colour(h: &mut Harness, id: NoteId) -> Color {
    let mut q = h.world().query::<(&FallingBar, &Sprite)>();
    q.iter(h.app.world())
        .find(|(b, _)| b.0 == id)
        .map(|(_, s)| s.color)
        .unwrap()
}

#[test]
fn a_drill_warms_up_and_ends_on_greyed_out_bars() {
    use keybard::app::section::SectionLoop;
    let mut h = drilling_ode_to_joy();
    let region = h
        .world()
        .resource::<SectionLoop>()
        .looping()
        .unwrap()
        .region;
    let song = h.world().resource::<ActiveSong>().0.clone();
    let before = |t: Seconds| {
        song.iter()
            .filter(|(_, n)| n.start < t)
            .map(|(id, _)| id)
            .last()
            .unwrap()
    };
    let first_in = song
        .iter()
        .find(|(_, n)| n.start >= region.start)
        .map(|(id, _)| id)
        .unwrap();
    let first_after = song
        .iter()
        .find(|(_, n)| n.start >= region.end)
        .map(|(id, _)| id)
        .unwrap();

    // Warm-up: the bar before the section falls greyed out...
    h.run_until(region.start.0 - 0.5);
    let warm_up = before(region.start);
    assert_eq!(bar_colour(&mut h, warm_up), palette::DRILL_CONTEXT);
    assert_ne!(bar_colour(&mut h, first_in), palette::DRILL_CONTEXT);
    // ...and is played for you, not missed.
    h.run_until(region.start.0 + 0.1);
    assert_eq!(h.status(warm_up.0), NoteStatus::AutoPlayed);
    assert_eq!(h.score().missed, 0);

    // The staff greys the same notes.
    let head_material = |h: &mut Harness, id: NoteId| {
        let mut q = h.world().query::<(
            &keybard::app::notation::NoteHead,
            &MeshMaterial2d<ColorMaterial>,
        )>();
        let handle = q
            .iter(h.app.world())
            .find(|(head, _)| head.0 == id)
            .map(|(_, m)| m.0.clone())
            .unwrap();
        h.world()
            .resource::<Assets<ColorMaterial>>()
            .get(&handle)
            .unwrap()
            .color
    };
    let next_in = song
        .iter()
        .find(|(_, n)| n.start > h.time() + Seconds(0.3) && region.contains(n.start))
        .map(|(id, _)| id)
        .unwrap();
    assert_eq!(head_material(&mut h, next_in), palette::INK);

    // The end: what follows the section shows greyed out before the loop
    // goes round again.
    h.run_until(region.end.0 - 0.3);
    assert_eq!(bar_colour(&mut h, first_after), palette::DRILL_CONTEXT);
    assert_eq!(head_material(&mut h, first_after), palette::DRILL_CONTEXT);
}

#[test]
fn starting_with_a_loop_begins_just_before_that_bar() {
    use keybard::app::section::SectionLoop;
    let song = keybard::builtin::BuiltinSong::OdeToJoy.load().unwrap();
    let bar = song.tempo.bar_length();
    let mut h = Harness::build(Options {
        song,
        run: Run::Play,
        settings: Settings {
            wait: Wait::On,
            ..Settings::default()
        },
        midi_input: MidiInput::Disabled,
        backend: Backend::Headless,
        logging: Logging::Disabled,
        player: Player::Human,
        saves: Saves::memory(),
        loop_from: Some(5),
        playlist: Default::default(),
        screen: keybard::app::menu::Screen::Song,
    });
    let region = h
        .world()
        .resource::<SectionLoop>()
        .looping()
        .unwrap()
        .region;
    assert!(
        (region.start.0 - 4.0 * bar.0).abs() < 1e-4,
        "bar 5 starts after 4 bars"
    );
    assert!(h.time() < region.start, "begins with a lead-in");
    assert!(region.start.0 - h.time().0 >= bar.0 - 0.05);
}

#[test]
fn clean_loop_passes_speed_up_towards_full_tempo() {
    use keybard::app::section::SectionLoop;
    let mut h = Harness::with(song(), PlayMode::Play, Player::Autopilot, Saves::memory());
    (0..6).for_each(|_| h.tap(KeyCode::ArrowDown));
    assert!((h.transport().speed.get() - 0.7).abs() < 1e-5);
    h.run_until(0.5);
    h.tap(KeyCode::F3);
    let passes = |h: &Harness| {
        h.app
            .world()
            .resource::<SectionLoop>()
            .looping()
            .unwrap()
            .passes
    };
    let mut announced = false;
    while passes(&h) < 2 {
        h.app.update();
        announced |= h.texts().contains(&"LEVEL UP  ·  75%".to_owned());
    }
    assert!(announced, "step-ups are announced");
    assert!(
        (h.transport().speed.get() - 0.8).abs() < 1e-5,
        "two clean passes: +10%"
    );
}

#[test]
fn playing_time_is_logged_and_the_streak_shown() {
    use keybard::app::practice::Practice;
    use keybard::streak::MIN_DAILY_PRACTICE;
    let mut h = Harness::new(song(), PlayMode::Play);
    let today = h.world().resource::<Practice>().today;
    let yesterday = keybard::streak::Day(today.0 - 1);
    h.world()
        .resource_mut::<Practice>()
        .log
        .add(yesterday, MIN_DAILY_PRACTICE);
    h.run_until(1.0);
    let logged = h.world().resource::<Practice>().log.on(today).0;
    assert!(logged > 4.5 && logged < 5.5, "lead-in + a second: {logged}");
    // Paused time doesn't count.
    h.tap(KeyCode::Space);
    h.frames(120);
    let paused = h.world().resource::<Practice>().log.on(today).0;
    assert!((paused - logged).abs() < 0.1);
    let info: Vec<String> = {
        let mut q = h.world().query::<&Text>();
        q.iter(h.app.world()).map(|t| t.0.clone()).collect()
    };
    assert!(
        info.iter()
            .any(|t| t.contains("1-day streak") && t.contains("0 min today")),
        "{info:?}"
    );
}

#[test]
fn crossing_the_daily_minimum_celebrates_the_streak() {
    use keybard::app::practice::Practice;
    use keybard::song::Seconds;
    use keybard::streak::{Day, MIN_DAILY_PRACTICE};
    let mut h = Harness::new(song(), PlayMode::Play);
    let today = h.world().resource::<Practice>().today;
    {
        let mut practice = h.world().resource_mut::<Practice>();
        practice.log.add(Day(today.0 - 2), MIN_DAILY_PRACTICE);
        practice.log.add(Day(today.0 - 1), MIN_DAILY_PRACTICE);
        practice.log.add(today, Seconds(MIN_DAILY_PRACTICE.0 - 0.5));
    }
    let mut celebrated = false;
    (0..60).for_each(|_| {
        h.app.update();
        celebrated |= h.texts().contains(&"3-DAY STREAK!".to_owned());
    });
    assert!(celebrated);
    assert_eq!(h.world().resource::<Practice>().streak(), 3);
}

#[test]
fn each_pass_of_a_loop_starts_a_fresh_streak() {
    use keybard::app::section::SectionLoop;
    let mut h = Harness::with(song(), PlayMode::Play, Player::Autopilot, Saves::memory());
    h.run_until(0.5);
    h.tap(KeyCode::F3);
    let passes = |h: &Harness| {
        h.app
            .world()
            .resource::<SectionLoop>()
            .looping()
            .unwrap()
            .passes
    };
    let mut highest = 0;
    let mut streak_lost = false;
    while passes(&h) < 3 {
        let before = passes(&h);
        h.app.update();
        let combo = h.score().combo;
        highest = highest.max(combo);
        streak_lost |= h.texts().contains(&"STREAK LOST".to_owned());
        if passes(&h) > before {
            assert_eq!(combo, 0, "the streak restarts with the pass");
        }
    }
    assert_eq!(highest, 4, "no streak outlives its pass");
    assert_eq!(h.score().max_combo, 4);
    assert!(!streak_lost, "a restart isn't a lost streak");
}

#[test]
fn a_hot_streak_ends_quietly_when_the_drill_loops() {
    use keybard::app::section::SectionLoop;
    let mut h = drilling_ode_to_joy_as(Player::Autopilot);
    let passes = |h: &Harness| {
        h.app
            .world()
            .resource::<SectionLoop>()
            .looping()
            .unwrap()
            .passes
    };
    use keybard::performance::Heat;
    let mut hottest = Heat::Cold;
    let mut streak_lost = false;
    while passes(&h) < 2 {
        h.app.update();
        hottest = hottest.max(h.score().heat());
        streak_lost |= h.texts().contains(&"STREAK LOST".to_owned());
        assert!(h.time().0 < 120.0, "loop never wrapped");
    }
    assert!(
        hottest >= Heat::Hot,
        "the drill got the streak hot: {hottest:?}"
    );
    assert!(!streak_lost, "a restart isn't a lost streak");
}

#[test]
fn a_drill_keeps_no_score() {
    use keybard::app::heat::{Ember, HeatGlow};
    use keybard::app::hud::{ComboText, ScoreCard};
    use keybard::app::section::SectionLoop;
    let mut h = drilling_ode_to_joy_as(Player::Autopilot);
    let passes = |h: &Harness| {
        h.app
            .world()
            .resource::<SectionLoop>()
            .looping()
            .unwrap()
            .passes
    };
    let score_card_shown = |h: &mut Harness| {
        let mut q = h.world().query_filtered::<&Visibility, With<ScoreCard>>();
        q.iter(h.app.world()).any(|v| *v != Visibility::Hidden)
    };
    let mut hits = 0;
    while passes(&h) < 2 {
        h.app.update();
        hits = hits.max(h.score().hits());
        assert!(
            !score_card_shown(&mut h),
            "no points, multiplier or accuracy"
        );
        let mut combo = h.world().query_filtered::<&TextColor, With<ComboText>>();
        assert!(
            combo.iter(h.app.world()).all(|c| c.0.alpha() == 0.0),
            "no combo count"
        );
        assert!(h.world().resource::<HeatGlow>().0 < 0.01, "no streak glow");
        assert_eq!(h.count::<Ember>(), 0);
        let texts = h.texts();
        assert!(
            !texts
                .iter()
                .any(|t| t.contains("COMBO") || t.contains("BEST")),
            "no score popups: {texts:?}"
        );
    }
    assert!(hits > 20, "the drill was played: {hits} hits");

    h.tap(KeyCode::F3);
    h.frames(2);
    assert!(
        score_card_shown(&mut h),
        "the score is back once the loop stops"
    );
}

/// Speed set to 70%, then 4 bars drilled from where the song is (F3).
fn drilling_at_70(saves: Saves) -> Harness {
    let mut h = Harness::with(song(), PlayMode::Play, Player::Autopilot, saves);
    (0..6).for_each(|_| h.tap(KeyCode::ArrowDown));
    h.run_until(0.5);
    h.tap(KeyCode::F3);
    h
}

fn drill_passes(h: &Harness) -> u32 {
    use keybard::app::section::SectionLoop;
    h.app
        .world()
        .resource::<SectionLoop>()
        .looping()
        .map_or(0, |l| l.passes)
}

fn drilling(h: &Harness) -> bool {
    use keybard::app::section::SectionLoop;
    h.app.world().resource::<SectionLoop>().is_drilling()
}

fn speed(h: &Harness) -> f32 {
    h.transport().speed.get()
}

#[test]
fn a_drill_has_its_own_speed_and_never_saves_it() {
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let mut h = drilling_at_70(saves.clone());
    while drill_passes(&h) < 2 {
        h.app.update();
    }
    assert!((speed(&h) - 0.8).abs() < 1e-5, "the drill sped up");
    h.frames(2);
    let saved = saves.load_settings(&saves.current()).speed.get();
    assert!(
        (saved - 0.7).abs() < 1e-5,
        "your speed is saved, not the drill's: {saved}"
    );

    h.tap(KeyCode::F3);
    assert!(!drilling(&h));
    assert!((speed(&h) - 0.7).abs() < 1e-5, "back to your speed");
}

#[test]
fn leaving_a_drill_for_the_start_screen_ends_it() {
    let mut h = drilling_at_70(Saves::memory());
    while drill_passes(&h) < 1 {
        h.app.update();
    }
    assert!(speed(&h) > 0.7);
    h.tap(KeyCode::Escape);
    assert!(!drilling(&h), "the drill is over");
    assert!((speed(&h) - 0.7).abs() < 1e-5, "and your speed is back");

    h.tap(KeyCode::Enter);
    h.frames(2);
    assert!(!drilling(&h), "playing again plays the song");
    assert!((speed(&h) - 0.7).abs() < 1e-5);
}

#[test]
fn pausing_a_drill_offers_to_exit_it() {
    let mut h = drilling_at_70(Saves::memory());
    while drill_passes(&h) < 1 {
        h.app.update();
    }
    h.tap(KeyCode::Space);
    assert!(h.has_button(Control::ExitDrill));
    assert!(!h.has_button(Control::ToggleLoop), "no Loop 4 bars");
    let at = h.time();
    h.click(Control::ExitDrill);
    assert!(!drilling(&h));
    assert!((speed(&h) - 0.7).abs() < 1e-5, "back to your speed");
    assert_eq!(h.transport().state, PlayState::Paused, "still paused");
    assert_eq!(h.time(), at, "where you were");
    assert!(!h.has_button(Control::ExitDrill), "nothing left to exit");
}

#[test]
fn restarting_a_drill_restarts_the_drill() {
    let mut h = drilling_at_70(Saves::memory());
    while drill_passes(&h) < 1 {
        h.app.update();
    }
    h.run_until(2.0);
    h.tap(KeyCode::Backspace);
    assert!(drilling(&h), "still drilling");
    let region = {
        use keybard::app::section::SectionLoop;
        h.world()
            .resource::<SectionLoop>()
            .looping()
            .unwrap()
            .region
    };
    assert!(h.time() < region.start, "back to the lead-in");
    while drill_passes(&h) < 2 {
        h.app.update();
    }
    use keybard::app::section::SectionLoop;
    let last = h
        .world()
        .resource::<SectionLoop>()
        .looping()
        .unwrap()
        .last_pass
        .unwrap();
    assert_eq!(
        (last.hits, last.missed, last.wrong),
        (4, 0, 0),
        "a whole pass, counted afresh"
    );
}

#[test]
fn loop_history_is_captured_before_rewind() {
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let path = saves.file(&saves.current(), SaveFile::History).unwrap();
    let mut h = Harness::with(song(), PlayMode::Play, Player::Human, saves);
    h.run_until(0.01);
    h.tap(KeyCode::F3);
    for _ in 0..1200 {
        if drill_passes(&h) == 2 {
            break;
        }
        h.frames(1);
    }
    assert_eq!(drill_passes(&h), 2);
    drop(h);
    let mut db = keybard::history::History::open(&path).unwrap();
    let rows = db.recent(10).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.kind == "loop" && r.missed == 4));
}

fn short_final_note() -> Harness {
    let tempo = Tempo::from_bpm(60., 4);
    let mut notes = parse_voice("C4 E4", Hand::Right, tempo).unwrap();
    notes[1].duration = Seconds(0.04);
    let song = Song::new("short ending", tempo, notes).unwrap();
    let mut h = Harness::new(song, PlayMode::Play);
    h.tap(KeyCode::F3);
    h.run_until(-0.01);
    h.midi(60, KeyEdge::Down);
    h.midi(60, KeyEdge::Up);
    while h.time().0 < 1.0 && drill_passes(&h) == 0 {
        h.frames(1);
    }
    h.frames(5);
    h
}

#[test]
fn loop_leaves_the_full_late_window_for_a_short_final_note() {
    let mut h = short_final_note();
    assert_eq!(drill_passes(&h), 0);
    h.midi(64, KeyEdge::Down);
    h.frames(1);
    let looping = h
        .app
        .world()
        .resource::<keybard::app::section::SectionLoop>()
        .looping()
        .unwrap();
    assert_eq!(looping.passes, 1);
    assert_eq!(looping.last_pass.unwrap().hits, 2);
}

#[test]
fn a_short_final_note_cannot_disappear_from_the_loop_score() {
    let mut h = short_final_note();
    h.frames(15);
    let looping = h
        .app
        .world()
        .resource::<keybard::app::section::SectionLoop>()
        .looping()
        .unwrap();
    assert_eq!(looping.passes, 1);
    assert_eq!(looping.last_pass.unwrap().missed, 1);
    assert_eq!(looping.clean_passes, 0);
    assert_eq!(h.transport().speed, Speed::FULL);
}

#[test]
fn paused_seeks_do_not_complete_loop_passes() {
    let mut h = Harness::new(song(), PlayMode::Play);
    h.tap(KeyCode::F3);
    h.tap(KeyCode::Space);
    h.tap(KeyCode::ArrowRight);
    h.tap(KeyCode::ArrowRight);
    h.frames(5);
    assert_eq!(drill_passes(&h), 0);
    assert!(!drilling(&h));
    assert_eq!(h.transport().state, PlayState::Paused);
}

#[test]
fn switching_to_listen_discards_the_previous_drill_baseline() {
    let mut h = drilling_at_70(Saves::memory());
    while drill_passes(&h) < 1 {
        h.frames(1);
    }
    h.world().write_message(Control::Listen);
    h.frames(1);
    assert!(!drilling(&h));
    assert!((speed(&h) - 0.7).abs() < 1e-5);
    assert_eq!(h.world().resource::<Judge>().0.focus(), None);
    h.run_until(4.4);
    h.frames(30);
    assert_eq!(h.transport().state, PlayState::Finished);
}

fn four_bars_in_inspect() -> Harness {
    let tempo = Tempo::from_bpm(240., 4);
    let piece = Song::new(
        "passages",
        tempo,
        parse_voice("C4/4 D4/4 E4/4 F4/4", Hand::Right, tempo).unwrap(),
    )
    .unwrap();
    let mut h = Harness::new(piece, PlayMode::Play);
    h.tap(KeyCode::Space);
    h.click(Control::Inspect);
    h
}

#[test]
fn build_up_expands_only_after_two_consecutive_clean_passes() {
    use keybard::app::section::SectionLoop;
    use keybard::app::timeline::Action;
    let mut h = four_bars_in_inspect();
    h.world().write_message(Action::BuildUp);
    h.frames(1);
    let region = |h: &Harness| {
        h.app
            .world()
            .resource::<SectionLoop>()
            .looping()
            .unwrap()
            .region
    };
    assert_eq!(region(&h).end, Seconds(1.));
    for (i, play) in [true, false, true, true].into_iter().enumerate() {
        h.run_until(0.);
        if play {
            h.midi(60, KeyEdge::Down);
            h.midi(60, KeyEdge::Up);
        }
        for _ in 0..100 {
            if drill_passes(&h) > i as u32 {
                break;
            }
            h.frames(1);
        }
        assert_eq!(drill_passes(&h), i as u32 + 1);
        assert_eq!(region(&h).end, Seconds(if i == 3 { 2. } else { 1. }));
        assert_eq!(h.transport().speed, Speed::FULL);
    }
    assert_eq!(
        h.app.world().resource::<Judge>().0.focus(),
        Some(region(&h))
    );
    h.run_until(1.);
    assert_eq!(h.status(1), NoteStatus::Pending);
}

#[test]
fn transition_rehearses_the_bar_before_the_playhead_and_the_current_bar() {
    use keybard::app::timeline::Action;
    let mut h = four_bars_in_inspect();
    h.world().write_message(Action::Seek(0.5));
    h.world().write_message(Action::Transition);
    h.frames(1);
    let focus = h.world().resource::<Judge>().0.focus().unwrap();
    assert_eq!((focus.start, focus.end), (Seconds(1.), Seconds(3.)));
    assert!(h.time() < focus.start);
}

#[test]
fn graduated_hands_practises_each_part_and_restores_the_players_setting() {
    use keybard::app::timeline::Action;
    let tempo = Tempo::from_bpm(240., 4);
    let notes = parse_voice("C4/4", Hand::Right, tempo)
        .unwrap()
        .into_iter()
        .chain(parse_voice("C3/4", Hand::Left, tempo).unwrap())
        .collect();
    let piece = Song::new("both", tempo, notes).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let mut h = Harness::with(piece, PlayMode::Play, Player::Human, saves.clone());
    h.tap(KeyCode::F2);
    h.tap(KeyCode::F2);
    h.tap(KeyCode::Space);
    h.click(Control::Inspect);
    h.world().write_message(Action::Hands);
    h.frames(1);
    for (pass, pitch) in [60, 60, 48, 48].into_iter().enumerate() {
        let hands = if pitch == 60 {
            Hands::Right
        } else {
            Hands::Left
        };
        assert_eq!(h.app.world().resource::<Judge>().0.hands(), hands);
        h.run_until(0.);
        h.midi(pitch, KeyEdge::Down);
        h.midi(pitch, KeyEdge::Up);
        for _ in 0..100 {
            if drill_passes(&h) > pass as u32 {
                break;
            }
            h.frames(1);
        }
        assert_eq!(drill_passes(&h), pass as u32 + 1);
        assert_eq!(h.transport().speed, Speed::FULL);
    }
    assert_eq!(h.app.world().resource::<Judge>().0.hands(), Hands::Both);
    assert_eq!(saves.load_settings(&saves.current()).hands, Hands::Left);
    h.tap(KeyCode::F3);
    assert_eq!(h.app.world().resource::<Judge>().0.hands(), Hands::Left);
}

#[test]
fn practice_rolls_over_without_restarting_the_app() {
    use keybard::app::practice::Practice;
    use keybard::streak::Day;
    let mut h = Harness::with(song(), PlayMode::Play, Player::Autopilot, Saves::memory());
    let today = Day::today();
    let yesterday = Day(today.0 - 1);
    {
        let mut p = h.world().resource_mut::<Practice>();
        p.today = yesterday;
        p.log.add(yesterday, Seconds(65.));
    }
    h.frames(4);
    let p = h.world().resource::<Practice>();
    assert_eq!(p.today, today);
    assert_eq!(p.log.on(yesterday), Seconds(65.));
    assert!(p.log.on(today).0 > 0.);
}

#[test]
fn daily_lesson_retries_at_the_same_speed_and_pauses_after_perfect_timing() {
    use keybard::app::section::SectionLoop;
    use keybard::app::timeline::Action;
    let mut h = four_bars_in_inspect();
    h.world().write_message(Action::Lesson);
    h.frames(1);
    let speed = h.world().resource::<Transport>().speed;
    for (i, offset) in [0.15, 0.].into_iter().enumerate() {
        h.run_until(offset);
        h.midi(60, KeyEdge::Down);
        h.midi(60, KeyEdge::Up);
        for _ in 0..100 {
            h.frames(1);
            if h.world()
                .resource::<SectionLoop>()
                .looping()
                .unwrap()
                .passes
                > i as u32
            {
                break;
            }
        }
        let drill = h.world().resource::<SectionLoop>().looping().unwrap();
        assert_eq!(drill.region.end, Seconds(1.));
        assert_eq!(drill.passes, i as u32 + 1);
        let transport = h.world().resource::<Transport>();
        assert_eq!(transport.speed, speed);
        assert_eq!(transport.state == PlayState::Paused, i == 1);
    }
}

#[test]
fn daily_lesson_moves_on_after_saving_the_previous_bar() {
    use keybard::app::timeline::Action;
    let dir = tempfile::tempdir().unwrap();
    let tempo = Tempo::from_bpm(240., 4);
    let song = Song::new(
        "daily",
        tempo,
        parse_voice("C4/4 D4/4", Hand::Right, tempo).unwrap(),
    )
    .unwrap();
    let mut h = Harness::with(song, PlayMode::Play, Player::Human, Saves::at(dir.path()));
    h.tap(KeyCode::Space);
    let inspect = |h: &mut Harness, label: &str| {
        h.click(Control::Inspect);
        assert!(
            (0..240).any(|_| {
                h.frames(1);
                let mut captions = h.world().query::<&bevy::prelude::Text>();
                captions
                    .iter(h.app.world())
                    .any(|text| text.0.contains(label))
            }),
            "expected {label}"
        );
    };
    inspect(&mut h, "New bar 1");
    h.world().write_message(Action::Lesson);
    h.frames(1);
    assert_eq!(h.transport().state, PlayState::Playing);
    h.run_until(0.);
    h.midi(60, KeyEdge::Down);
    h.midi(60, KeyEdge::Up);
    assert!((0..120).any(|_| {
        h.frames(1);
        h.transport().state == PlayState::Paused
    }));
    inspect(&mut h, "New bar 2");
}

#[test]
fn regression_listening_cannot_earn_a_practice_day() {
    use keybard::app::practice::Practice;
    let mut h = Harness::new(song(), PlayMode::Listen);
    let today = h.world().resource::<Practice>().today;
    h.world()
        .resource_mut::<Practice>()
        .log
        .add(today, Seconds(59.));
    h.frames(120);
    let practice = h.world().resource::<Practice>();
    assert_eq!(practice.log.on(today), Seconds(59.));
    assert_eq!(practice.streak(), 0);
    h.world().write_message(Control::Play);
    h.frames(70);
    assert_eq!(h.world().resource::<Practice>().streak(), 1);
}

#[test]
fn regression_mid_pass_loop_entry_only_counts_the_next_whole_pass() {
    let mut h = Harness::with(song(), PlayMode::Play, Player::Autopilot, Saves::memory());
    h.run_until(0.5);
    h.tap(KeyCode::F3);
    assert!((0..240).any(|_| {
        h.frames(1);
        h.time().0 < 0.
    }));
    assert_eq!(speed(&h), 1.);
    assert_eq!(drill_passes(&h), 0);
    assert!((0..500).any(|_| {
        h.frames(1);
        drill_passes(&h) == 1
    }));
    assert_eq!(speed(&h), 1.05);
}

#[test]
fn regression_mixed_speed_pass_is_excluded_from_history() {
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let path = saves.file(&saves.current(), SaveFile::History).unwrap();
    let mut h = Harness::with(song(), PlayMode::Play, Player::Human, saves);
    h.tap(KeyCode::F3);
    h.run_until(0.5);
    h.tap(KeyCode::ArrowDown);
    assert!((0..240).any(|_| {
        h.frames(1);
        h.time().0 < 0.
    }));
    assert_eq!(drill_passes(&h), 0);
    assert!((0..600).any(|_| {
        h.frames(1);
        drill_passes(&h) == 1
    }));
    drop(h);
    let mut db = keybard::history::History::open(&path).unwrap();
    let rows = db.recent(10).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].speed, f64::from(0.95_f32));
}
