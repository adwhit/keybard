//! Headless app tests: playback.

use super::*;

#[test]
fn startup_spawns_keyboard_bars_and_noteheads() {
    let mut h = Harness::new(song(), PlayMode::Listen);
    let range = h.world().resource::<Keys>().0;
    let keys = h.world().query::<&PianoKey>().iter(h.app.world()).count();
    assert_eq!(keys, range.notes().count());
    let bars = h.world().query::<&FallingBar>().iter(h.app.world()).count();
    let heads = h.world().query::<&NoteHead>().iter(h.app.world()).count();
    assert_eq!((bars, heads), (4, 4));
    assert!(h.time().0 < 0.0, "starts with a lead-in");
}

#[test]
fn bars_fall_onto_the_hit_line() {
    let mut h = Harness::new(song(), PlayMode::Listen);
    h.run_until(-1.0);
    let (early, vis) = h.bar(E4);
    assert_eq!(vis, Visibility::Inherited);
    h.run_until(0.0);
    let (later, _) = h.bar(E4);
    assert!(later.y < early.y, "bars move down");
    let expected = layout::fall_y(Seconds(1.0) - h.time());
    assert!((later.y - expected).abs() < 0.01);

    let range = h.world().resource::<Keys>().0;
    let x = range.geometry(n(64)).unwrap().center_x;
    assert!((later.x - x).abs() < 0.01, "bar lines up with its key");

    h.run_until(1.05);
    let (c3, vis) = h.bar(C3);
    assert!(
        c3.y < layout::HIT_LINE,
        "started bars sink into the keyboard"
    );
    assert_eq!(vis, Visibility::Inherited, "C3 is still sounding");
    assert_eq!(h.bar(C4).1, Visibility::Hidden, "finished notes are hidden");
}

#[test]
fn noteheads_scroll_to_the_playhead_on_the_right_staff() {
    let mut h = Harness::new(song(), PlayMode::Listen);
    h.run_until(0.5);
    let (e4, vis) = h.head(E4);
    assert_eq!(vis, Visibility::Inherited);
    let expected_x = layout::staff::x(Seconds(1.0) - h.time());
    assert!((e4.x - expected_x).abs() < 0.01);
    assert!(e4.x > layout::staff::PLAYHEAD_X);
    let (c3, _) = h.head(C3);
    assert!(c3.y < e4.y, "left hand sits on the lower (bass) staff");
    assert!(c3.y < layout::staff::TREBLE_BOTTOM_LINE);
}

#[test]
fn listen_mode_plays_tones_and_lights_keys() {
    let mut h = Harness::new(song(), PlayMode::Listen);
    let played: Vec<u8> = (0..400)
        .flat_map(|_| {
            h.app.update();
            h.tones()
        })
        .map(|t| t.note.value())
        .filter(|v| *v < 88) // skip the count-in clicks
        .collect();
    assert!(played.starts_with(&[48, 60]), "got {played:?}");
    assert!(played.contains(&64) && played.contains(&67));

    let mut h = Harness::new(song(), PlayMode::Listen);
    h.run_until(0.5);
    assert_eq!(h.key_color(60), palette::hand(Hand::Right));
    assert_eq!(h.key_color(48), palette::hand(Hand::Left));
    assert_eq!(h.key_color(62), palette::WHITE_KEY);
    assert_eq!(h.status(C4), NoteStatus::AutoPlayed);
}

#[test]
fn transport_controls() {
    let mut h = Harness::new(song(), PlayMode::Listen);
    h.tap(KeyCode::Space);
    assert_eq!(h.transport().state, PlayState::Paused);
    let t = h.time();
    h.frames(20);
    assert_eq!(h.time(), t, "paused clock doesn't move");
    h.tap(KeyCode::Space);
    assert_eq!(h.transport().state, PlayState::Playing);

    // Tab toggles Wait, for runs you play; this one is a listen.
    h.tap(KeyCode::Tab);
    assert_eq!(h.transport().wait, Wait::On);
    assert_eq!(h.transport().mode(), PlayMode::Listen);

    let before = h.transport().speed.get();
    h.tap(KeyCode::ArrowUp);
    assert!(h.transport().speed.get() > before);

    h.tap(KeyCode::ArrowRight);
    assert!(h.time().0 > 1.0, "seeked forward to {:?}", h.time());
    assert_eq!(h.status(C4), NoteStatus::Skipped);

    h.tap(KeyCode::Backspace);
    assert!(h.time().0 < 0.0, "restart rewinds to the lead-in");
    assert_eq!(h.status(C4), NoteStatus::Pending);
}

#[test]
fn faster_speed_advances_the_clock_faster() {
    let mut slow = Harness::new(song(), PlayMode::Listen);
    let mut fast = Harness::new(song(), PlayMode::Listen);
    (0..5).for_each(|_| fast.tap(KeyCode::ArrowUp));
    slow.frames(10);
    let (s0, f0) = (slow.time(), fast.time());
    slow.frames(60);
    fast.frames(60);
    assert!((fast.time().0 - f0.0) > (slow.time().0 - s0.0) * 1.2);
}

#[test]
fn headless_app_exits_when_the_song_finishes() {
    let mut h = Harness::new(song(), PlayMode::Listen);
    let end = h.world().resource::<ActiveSong>().0.duration().0;
    h.run_until(end + 1.4);
    h.frames(30);
    assert_eq!(h.transport().state, PlayState::Finished);
    assert!(h.app.should_exit().is_some());
}

#[test]
fn fingering_and_note_names_each_toggle_on_their_own() {
    use keybard::app::falling::BarFinger;
    use keybard::app::notation::HeadFinger;
    use keybard::app::piano::KeyFinger;
    use keybard::saves::{Fingering, NoteNames};
    fn shown<C: Component>(h: &mut Harness) -> usize {
        let mut q = h.world().query_filtered::<&Visibility, With<C>>();
        q.iter(h.app.world())
            .filter(|v| **v != Visibility::Hidden)
            .count()
    }
    let key_digits = |h: &mut Harness| {
        let mut q = h.world().query_filtered::<&Text2d, With<KeyFinger>>();
        q.iter(h.app.world()).filter(|t| !t.0.is_empty()).count()
    };
    let mut h = Harness::new(song(), PlayMode::Play);
    // Just before the first notes, so the keys show their fingers.
    h.run_until(-0.2);
    assert_eq!(*h.world().resource::<Fingering>(), Fingering::Shown);
    assert_eq!(*h.world().resource::<NoteNames>(), NoteNames::Shown);
    assert_eq!(
        (shown::<BarLabel>(&mut h), shown::<BarFinger>(&mut h)),
        (4, 4)
    );
    assert_eq!(shown::<HeadFinger>(&mut h), 4);
    assert!(key_digits(&mut h) > 0);

    // Fingering off (F9): gone from the bars, the staff and the keys...
    h.tap(KeyCode::F9);
    h.frames(2);
    assert_eq!(
        (shown::<BarLabel>(&mut h), shown::<BarFinger>(&mut h)),
        (4, 0)
    );
    assert_eq!(shown::<HeadFinger>(&mut h), 0);
    assert_eq!(key_digits(&mut h), 0);
    // ...and note names (F1) are their own toggle.
    h.tap(KeyCode::F1);
    assert_eq!(
        (shown::<BarLabel>(&mut h), shown::<BarFinger>(&mut h)),
        (0, 0)
    );
    h.tap(KeyCode::F9);
    h.frames(2);
    assert_eq!(
        (shown::<BarLabel>(&mut h), shown::<BarFinger>(&mut h)),
        (0, 4)
    );
    assert_eq!(shown::<HeadFinger>(&mut h), 4);
    assert!(key_digits(&mut h) > 0);
    h.tap(KeyCode::F1);
    assert_eq!(
        (shown::<BarLabel>(&mut h), shown::<BarFinger>(&mut h)),
        (4, 4)
    );
}

#[test]
fn bars_and_noteheads_show_the_recommended_finger() {
    use keybard::app::falling::BarFinger;
    use keybard::app::notation::HeadFinger;
    let mut h = Harness::new(song(), PlayMode::Listen);
    let song = h.world().resource::<ActiveSong>().0.clone();
    let expected = |id: NoteId| song.finger(id).number().to_string();
    let mut bars = h.world().query::<(&FallingBar, &Children)>();
    let mut texts = h.world().query_filtered::<&Text2d, With<BarFinger>>();
    let bar_fingers: Vec<(NoteId, String)> = bars
        .iter(h.app.world())
        .map(|(bar, children)| {
            let text = children
                .iter()
                .find_map(|c| texts.get(h.app.world(), c).ok())
                .map(|t| t.0.clone())
                .expect("bar has a finger label");
            (bar.0, text)
        })
        .collect();
    assert_eq!(bar_fingers.len(), 4);
    bar_fingers
        .iter()
        .for_each(|(id, text)| assert_eq!(*text, expected(*id)));

    let mut heads = h.world().query::<(&NoteHead, &Children)>();
    let mut head_texts = h.world().query_filtered::<&Text2d, With<HeadFinger>>();
    let head_fingers: Vec<(NoteId, String)> = heads
        .iter(h.app.world())
        .filter_map(|(head, children)| {
            children
                .iter()
                .find_map(|c| head_texts.get(h.app.world(), c).ok())
                .map(|t| (head.0, t.0.clone()))
        })
        .collect();
    assert_eq!(head_fingers.len(), 4);
    head_fingers
        .iter()
        .for_each(|(id, text)| assert_eq!(*text, expected(*id)));
}

#[test]
fn keys_show_which_finger_to_use_as_notes_approach() {
    use keybard::app::piano::{APPROACH, KeyFinger};
    let mut h = Harness::new(song(), PlayMode::Wait);
    let finger_on = |h: &mut Harness, note: u8| {
        let mut keys = h.world().query::<(&PianoKey, &Children)>();
        let mut texts = h.world().query_filtered::<&Text2d, With<KeyFinger>>();
        keys.iter(h.app.world())
            .find(|(k, _)| k.note == n(note))
            .and_then(|(_, children)| {
                children
                    .iter()
                    .find_map(|c| texts.get(h.app.world(), c).ok())
            })
            .map(|t| t.0.clone())
            .unwrap_or_default()
    };
    let song = h.world().resource::<ActiveSong>().0.clone();
    let e4 = song.finger(NoteId(E4)).number().to_string();
    h.run_until(0.0);
    assert_eq!(
        finger_on(&mut h, 60),
        song.finger(NoteId(C4)).number().to_string()
    );
    h.midi(60, KeyEdge::Down);
    h.midi(48, KeyEdge::Down);
    h.midi(60, KeyEdge::Up);
    h.midi(48, KeyEdge::Up);
    h.run_until(0.3);
    assert_eq!(finger_on(&mut h, 64), "", "too early");
    h.run_until(1.0 - APPROACH.0 / 2.0);
    assert_eq!(finger_on(&mut h, 64), e4);
}

#[test]
fn keys_stay_plain_until_their_note_is_due() {
    use keybard::app::piano::APPROACH;
    let mut h = Harness::new(song(), PlayMode::Wait);
    h.run_until(0.0);
    [60, 48].iter().for_each(|p| h.midi(*p, KeyEdge::Down));
    [60, 48].iter().for_each(|p| h.midi(*p, KeyEdge::Up));
    // E4 is due at 1s: just before, its key is still an ordinary white key;
    // the falling bar and finger number say what's coming.
    h.run_until(1.0 - APPROACH.0 / 2.0);
    assert_eq!(h.key_color(64), palette::WHITE_KEY);
    // Wait mode holds the clock at E4 until it's played.
    h.run_until(1.0);
    assert_eq!(h.key_color(64), palette::hand(Hand::Right), "lit once due");
}

#[test]
fn a_quiet_pause_hint_sits_in_the_corner_while_playing() {
    use keybard::app::hud::HelpText;
    let mut h = Harness::new(song(), PlayMode::Listen);
    let shown = |h: &mut Harness| {
        let mut q = h.world().query_filtered::<&Visibility, With<HelpText>>();
        *q.single(h.app.world()).unwrap() != Visibility::Hidden
    };
    assert!(shown(&mut h), "lead-in");
    assert!(
        h.ui_texts().iter().any(|t| t == "Hold C C# D to pause"),
        "one short line: {:?}",
        h.ui_texts()
    );
    h.run_until(0.5);
    assert!(shown(&mut h), "stays while playing");
    h.tap(KeyCode::Space);
    assert!(!shown(&mut h), "the pause panel says it all");
}

#[test]
fn snapshots_past_the_end_are_taken_when_the_song_finishes() {
    use keybard::app::SnapshotPlan;
    assert!(!SnapshotPlan::is_due(Seconds(40.0), Seconds(39.9), false));
    assert!(SnapshotPlan::is_due(Seconds(40.0), Seconds(39.9), true));
    assert!(SnapshotPlan::is_due(Seconds(5.0), Seconds(5.0), false));
}

#[test]
fn a_bar_of_count_in_clicks_and_numbers_before_the_music() {
    use keybard::app::transport::CountInTick;
    let mut h = Harness::new(song(), PlayMode::Listen);
    // 60bpm 4/4: a bar is 4s, longer than the fall, so it sets the lead-in.
    assert!(
        (h.time().0 + 4.0).abs() < 0.05,
        "starts a bar early: {:?}",
        h.time()
    );

    let mut beats = Vec::new();
    let mut clicks = Vec::new();
    while h.time().0 < 0.0 {
        h.app.update();
        let ticks = h.world().resource::<Messages<CountInTick>>();
        let new: Vec<u8> = ticks
            .iter_current_update_messages()
            .map(|t| t.0.remaining)
            .collect();
        clicks.extend(
            h.tones()
                .iter()
                .map(|t| t.note.value())
                .filter(|v| *v >= 88),
        );
        new.iter().for_each(|beat| {
            assert!(
                h.texts().contains(&beat.to_string()),
                "countdown {beat} shown"
            );
        });
        beats.extend(new);
    }
    assert_eq!(beats, vec![4, 3, 2, 1]);
    assert_eq!(clicks.len(), 4);
    assert_ne!(clicks[0], clicks[1], "opening accent");

    h.tap(KeyCode::Backspace);
    assert!(
        (h.time().0 + 4.0).abs() < 0.05,
        "restart goes back to the count-in"
    );
}

#[test]
fn bars_brighten_as_they_approach() {
    let mut h = Harness::new(song(), PlayMode::Listen);
    let lightness = |h: &mut Harness| {
        let mut q = h.world().query::<(&FallingBar, &Sprite)>();
        let color = q
            .iter(h.app.world())
            .find(|(b, _)| b.0 == NoteId(E4))
            .map(|(_, s)| s.color.to_srgba())
            .unwrap();
        color.red + color.green + color.blue
    };
    h.run_until(0.0);
    let far = lightness(&mut h);
    h.run_until(0.95);
    let near = lightness(&mut h);
    assert!(near > far + 0.05, "{far} -> {near}");
}

#[test]
fn bars_are_shaded_by_their_dynamics() {
    // Quiet, medium and loud notes, a quarter-second apart.
    let tempo = Tempo::from_bpm(240.0, 4);
    let notes = parse_voice("!pp C4 !mf D4 !ff E4", Hand::Right, tempo).unwrap();
    let mut h = Harness::new(
        Song::new("dynamics", tempo, notes).unwrap(),
        PlayMode::Listen,
    );
    // All three are on screen but not yet close enough to start glowing.
    h.run_until(-1.0);
    let mut q = h.world().query::<(&FallingBar, &Sprite)>();
    let mut shades: Vec<(usize, f32)> = q
        .iter(h.app.world())
        .map(|(b, s)| {
            let c = s.color.to_srgba();
            (b.0.0, c.red + c.green + c.blue)
        })
        .collect();
    shades.sort_by_key(|(id, _)| *id);
    let [pp, mf, ff] = [shades[0].1, shades[1].1, shades[2].1];
    assert!(pp + 0.1 < mf && mf + 0.05 < ff, "pp {pp}, mf {mf}, ff {ff}");
}

#[test]
fn page_down_switches_to_the_next_song_and_rebuilds_everything() {
    use keybard::builtin::BuiltinSong;
    let mut h = playlist_harness(PlayMode::Play);
    h.run_until(1.0);
    h.midi(61, KeyEdge::Down); // leave some score behind
    assert!(h.score().wrong > 0);

    h.tap(KeyCode::PageDown);
    let fur_elise = BuiltinSong::FurElise.load().unwrap();
    assert_eq!(h.world().resource::<ActiveSong>().0.title, fur_elise.title);
    assert_eq!(
        h.count::<FallingBar>(),
        fur_elise.notes().len(),
        "old bars gone, new ones spawned"
    );
    assert_eq!(h.count::<NoteHead>(), fur_elise.notes().len());
    let range = h.world().resource::<Keys>().0;
    assert!(
        range.contains(n(40)) && range.contains(n(76)),
        "keyboard covers E2..E5"
    );
    assert_eq!(h.count::<PianoKey>(), range.notes().count());
    assert_eq!(h.score(), Score::default(), "fresh score");
    assert!(h.time().0 < 0.0, "starts with a lead-in");
    assert_eq!(h.transport().mode(), PlayMode::Play, "mode is kept");

    // Wraps around both ways.
    h.tap(KeyCode::PageDown);
    assert!(
        h.world()
            .resource::<ActiveSong>()
            .0
            .title
            .starts_with("Twinkle")
    );
    h.tap(KeyCode::PageUp);
    assert_eq!(h.world().resource::<ActiveSong>().0.title, fur_elise.title);
}

#[test]
fn the_window_title_follows_the_song() {
    use bevy::window::PrimaryWindow;
    use keybard::builtin::BuiltinSong;
    let mut h = playlist_harness(PlayMode::Play);
    // Headless runs have no window; stand one in for the real title bar.
    h.world().spawn((Window::default(), PrimaryWindow));
    h.frames(1);
    let title = |h: &mut Harness| {
        let mut q = h.world().query_filtered::<&Window, With<PrimaryWindow>>();
        q.single(h.app.world()).unwrap().title.clone()
    };
    let first = h.world().resource::<ActiveSong>().0.title.clone();
    assert_eq!(title(&mut h), format!("keybard — {first}"));

    h.tap(KeyCode::PageDown);
    let fur_elise = BuiltinSong::FurElise.load().unwrap().title;
    assert_eq!(title(&mut h), format!("keybard — {fur_elise}"));
}

#[test]
fn switching_songs_mid_performance_is_safe() {
    let mut h = playlist_harness(PlayMode::Play);
    // Build up effects, ticks and held keys from the first song...
    h.run_until(0.0);
    h.midi(60, KeyEdge::Down);
    h.run_until(2.0);
    assert!(h.count::<ProgressTick>() > 0);
    // ...then switch and keep going for a while.
    h.tap(KeyCode::PageDown);
    assert_eq!(h.count::<ProgressTick>(), 0, "old ticks cleared");
    assert_eq!(h.count::<ResultsCard>(), 0);
    h.run_until(3.0);
    h.tap(KeyCode::PageDown);
    h.run_until(1.0);
}

/// WCAG relative luminance of an opaque colour.
fn luminance(color: Color) -> f32 {
    let c = color.to_linear();
    0.2126 * c.red + 0.7152 * c.green + 0.0722 * c.blue
}

fn contrast(a: Color, b: Color) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[test]
fn finger_digits_stand_out_from_their_bars() {
    use keybard::app::falling::{BarFinger, ShiftBadge};
    use keybard::builtin::BuiltinSong;
    // Soft (darker bars), both hands, with hand shifts.
    let mut h = Harness::new(BuiltinSong::FurElise.load().unwrap(), PlayMode::Listen);
    h.run_until(1.0);
    let mut bars = h
        .world()
        .query::<(&FallingBar, &Sprite, &Visibility, &Children)>();
    let mut digits = h
        .world()
        .query_filtered::<(&TextColor, Option<&Children>), With<BarFinger>>();
    let mut badges = h.world().query_filtered::<&Sprite, With<ShiftBadge>>();
    let world = h.app.world();
    let mut badged = 0;
    let checked: Vec<f32> = bars
        .iter(world)
        .filter(|(_, _, v, _)| **v != Visibility::Hidden)
        .filter_map(|(_, bar, _, children)| {
            let (ink, under) = children.iter().find_map(|c| digits.get(world, c).ok())?;
            // A hand-shift digit sits on its own badge.
            let badge = under
                .into_iter()
                .flat_map(|u| u.iter())
                .find_map(|c| badges.get(world, c).ok());
            badged += usize::from(badge.is_some());
            let behind = badge.map_or(bar.color, |badge| badge.color);
            // Translucent ink is seen mixed with what's behind it.
            let seen = behind.mix(&ink.0.with_alpha(1.0), ink.0.alpha());
            Some(contrast(seen, behind))
        })
        .collect();
    assert!(checked.len() > 5, "{checked:?}");
    assert!(badged > 0, "Fur Elise shifts hand position early on");
    let worst = checked.iter().copied().fold(f32::INFINITY, f32::min);
    assert!(worst >= 4.5, "worst digit contrast {worst:.2}: {checked:?}");
}

#[test]
fn bars_mark_where_the_hand_shifts_position() {
    use keybard::app::falling::ShiftMarker;
    let tempo = Tempo::from_bpm(120.0, 4);
    let notes = parse_voice("C4 D4 E4 F4 G4 A4 B4 C5", Hand::Right, tempo).unwrap();
    let song = Song::new("scale", tempo, notes).unwrap();
    let shifted = song
        .iter()
        .filter(|(id, _)| song.starts_new_position(*id))
        .count();
    assert_eq!(shifted, 1);
    let mut h = Harness::new(song, PlayMode::Listen);
    assert_eq!(h.count::<ShiftMarker>(), 1);
    let mut q = h.world().query::<(&FallingBar, &Children)>();
    let mut markers = h.world().query::<&ShiftMarker>();
    let marked: Vec<NoteId> = q
        .iter(h.app.world())
        .filter(|(_, children)| {
            children
                .iter()
                .any(|c| markers.get(h.app.world(), c).is_ok())
        })
        .map(|(bar, _)| bar.0)
        .collect();
    assert_eq!(
        marked,
        vec![NoteId(3)],
        "the F, where the thumb passes under"
    );
}

#[test]
fn rests_are_found_for_the_loaded_song_and_rebuilt_on_switch() {
    use keybard::app::notation::SongRests;
    use keybard::notation::rests;
    let mut h = playlist_harness(PlayMode::Listen);
    let expected = |song: &Song| rests(song, Hand::Right).len() + rests(song, Hand::Left).len();
    let twinkle = h.world().resource::<ActiveSong>().0.clone();
    assert_eq!(
        h.world().resource::<SongRests>().0.len(),
        expected(&twinkle)
    );
    h.tap(KeyCode::PageDown);
    let fur_elise = h.world().resource::<ActiveSong>().0.clone();
    assert!(expected(&fur_elise) > 0);
    assert_eq!(
        h.world().resource::<SongRests>().0.len(),
        expected(&fur_elise)
    );
}

#[test]
fn notes_sit_where_the_key_spells_them() {
    use keybard::music::{Clef, StaffPosition};
    let tempo = Tempo::from_bpm(60.0, 4);
    let notes = parse_voice("F4 G4 A4 A#4 C5 D5 E5 F5", Hand::Right, tempo).unwrap();
    let song = Song::new("f major", tempo, notes).unwrap();
    assert_eq!(song.key().accidentals(), -1);
    let mut h = Harness::new(song, PlayMode::Listen);
    h.run_until(2.5);
    let (bb, _) = h.head(3);
    let middle = layout::staff::y(Clef::Treble, StaffPosition::MIDDLE_LINE);
    assert!(
        (bb.y - middle).abs() < 0.01,
        "Bb on the B line: {} vs {middle}",
        bb.y
    );
}

#[test]
fn beam_groups_are_built_for_the_song() {
    use keybard::app::notation::SongBeams;
    use keybard::music::StemDirection;
    let tempo = Tempo::from_bpm(60.0, 4);
    let notes = parse_voice("C4/0.5 D4/0.5 E5/0.5 F5/0.5 G4/2", Hand::Right, tempo).unwrap();
    let song = Song::new("beams", tempo, notes).unwrap();
    let h = Harness::new(song, PlayMode::Listen);
    let beams = h.app.world().resource::<SongBeams>();
    assert_eq!(beams.groups.len(), 2);
    assert_eq!(
        beams.groups[0].direction,
        StemDirection::Up,
        "low notes: stems up"
    );
    assert_eq!(
        beams.groups[1].direction,
        StemDirection::Down,
        "high notes: stems down"
    );
}

#[test]
fn f4_toggles_a_metronome_that_clicks_every_beat() {
    use keybard::app::transport::Metronome;
    let clicks_between = |h: &mut Harness, until: f32| {
        let mut clicks = 0;
        while h.time().0 < until {
            h.app.update();
            clicks += h.tones().iter().filter(|t| t.note.value() >= 88).count();
        }
        clicks
    };
    let mut h = Harness::new(song(), PlayMode::Listen);
    h.run_until(0.1);
    assert_eq!(clicks_between(&mut h, 2.05), 0, "off by default");
    h.tap(KeyCode::F4);
    assert_eq!(*h.world().resource::<Metronome>(), Metronome::On);
    // 60bpm: beats at 3.0 and 4.0... from 2.05 to 4.05 crosses two.
    assert_eq!(clicks_between(&mut h, 4.05), 2);
    h.tap(KeyCode::F4);
    assert_eq!(*h.world().resource::<Metronome>(), Metronome::Off);
}

#[test]
fn chord_symbols_scroll_above_the_staff() {
    use keybard::app::notation::ChordSymbol;
    use keybard::chords::progression;
    let song = keybard::builtin::BuiltinSong::JingleBells.load().unwrap();
    let expected = progression(&song);
    let mut h = Harness::new(song, PlayMode::Listen);
    assert_eq!(h.count::<ChordSymbol>(), expected.len());
    h.run_until(0.0);
    let mut q = h
        .world()
        .query::<(&ChordSymbol, &Text2d, &Transform, &Visibility)>();
    let first = q
        .iter(h.app.world())
        .find(|(c, ..)| c.at == expected[0].0)
        .map(|(_, t, tr, v)| (t.0.clone(), tr.translation, *v))
        .unwrap();
    assert_eq!(first.0, "C");
    assert_eq!(first.2, Visibility::Inherited);
    assert!(
        first.1.y
            > layout::staff::y(
                keybard::music::Clef::Treble,
                keybard::music::StaffPosition::TOP_LINE
            )
    );
}

#[test]
fn sight_reading_hides_the_bars_and_the_keyboard_cues() {
    use keybard::app::falling::View;
    let mut h = Harness::new(song(), PlayMode::Wait);
    h.run_until(0.0);
    assert_eq!(h.bar(C4).1, Visibility::Inherited);
    assert_eq!(h.key_color(60), palette::hand(Hand::Right), "cue before");

    h.tap(KeyCode::F6);
    assert_eq!(*h.world().resource::<View>(), View::SightReading);
    h.frames(2);
    assert_eq!(h.bar(C4).1, Visibility::Hidden, "no bars to follow");
    assert_eq!(h.key_color(60), palette::WHITE_KEY, "no cue on the key");

    // Your own presses still show.
    h.midi(60, KeyEdge::Down);
    assert_eq!(h.key_color(60), palette::hand_lit(Hand::Right));

    h.tap(KeyCode::F6);
    assert_eq!(*h.world().resource::<View>(), View::Bars);
}

#[test]
fn dynamics_are_marked_and_heard() {
    use keybard::app::notation::DynamicMark;
    use keybard::dynamics::{Velocity, markings};
    use keybard::song::Note;
    let tempo = Tempo::from_bpm(60.0, 4);
    let note = |pitch: u8, start: f32, velocity: u8| Note {
        pitch: n(pitch),
        start: Seconds(start),
        duration: Seconds(4.0),
        hand: Hand::Right,
        finger: None,
        velocity: Velocity::new(velocity),
    };
    let song = Song::new("dyn", tempo, vec![note(60, 0.0, 40), note(64, 4.0, 110)]).unwrap();
    let expected = markings(&song).len();
    let mut h = Harness::new(song, PlayMode::Listen);
    assert_eq!(expected, 2);
    assert_eq!(h.count::<DynamicMark>(), 2);
    let texts = h.texts();
    assert!(
        texts.contains(&"p".to_owned()) && texts.contains(&"f".to_owned()),
        "{texts:?}"
    );

    // The computer plays each note at its own velocity.
    let mut heard = Vec::new();
    while h.time().0 < 4.5 {
        h.app.update();
        heard.extend(
            h.tones()
                .iter()
                .filter(|t| t.note.value() < 88)
                .map(|t| t.velocity.value()),
        );
    }
    assert_eq!(heard, vec![40, 110]);
}

#[test]
fn audio_plan_queues_each_note_once_and_stops_at_wait_gates() {
    use keybard::app::audio_clock::Planner;
    use keybard::app::transport::Metronome;
    use keybard_clock::OutputOffset;
    use std::sync::atomic::Ordering;
    let tempo = Tempo::from_bpm(60., 4);
    let notes = parse_voice("C4/0.1 E4/0.1 G4/0.1", Hand::Right, tempo)
        .unwrap()
        .into_iter()
        .chain(parse_voice("C3/0.1 D3/0.1 E3/0.1", Hand::Left, tempo).unwrap())
        .collect();
    let score = Song::new("timed", tempo, notes).unwrap();
    for mode in [PlayMode::Wait, PlayMode::Listen] {
        let mut h = Harness::new(score.clone(), mode);
        h.world().resource_mut::<Judge>().0.set_hands(Hands::Right);
        h.world().resource_mut::<Transport>().time = Seconds(-0.02);
        let mut planner = Planner::default();
        let mut scheduled = Vec::new();
        for frame in 0..3 {
            h.frames(1);
            planner.update(
                &score,
                h.transport(),
                &h.app.world().resource::<Judge>().0,
                Metronome::Off,
                OutputOffset::default(),
                frame * 800,
                |tone, at, token| scheduled.push((tone.note.value(), at, token)),
            );
        }
        if mode == PlayMode::Wait {
            assert_eq!(scheduled.len(), 1);
            assert_eq!(scheduled[0].0, 48);
        } else {
            assert_eq!(scheduled.len(), 6);
            assert_eq!(scheduled[4].1 - scheduled[0].1, 9600);
        }
        h.tap(KeyCode::Space);
        planner.update(
            &score,
            h.transport(),
            &h.app.world().resource::<Judge>().0,
            Metronome::Off,
            OutputOffset::default(),
            4000,
            |_, _, _| panic!("queued during pause"),
        );
        assert!(
            scheduled
                .iter()
                .all(|(_, _, token)| !token.load(Ordering::Relaxed))
        );
    }
}

#[test]
fn late_in_a_long_song_frame_rounding_does_not_accumulate() {
    let tempo = Tempo::from_bpm(120., 4);
    let mut notes = parse_voice("C4", Hand::Right, tempo).unwrap();
    notes[0].start = Seconds(3700.);
    let mut h = Harness::new(Song::new("long", tempo, notes).unwrap(), PlayMode::Listen);
    h.world().resource_mut::<Transport>().time = Seconds(3600.);
    h.frames(120);
    assert_eq!(
        h.time(),
        Seconds((3600. + FRAME.as_secs_f64() * 120.) as f32)
    );
}
