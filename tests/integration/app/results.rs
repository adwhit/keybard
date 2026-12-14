//! The results card's Settings button: the settings panel below the
//! results, ready for the next run.

use super::*;
use keybard::app::results::{ResultsSettings, SettingsColumn};
use keybard::app::transport::Metronome;

use super::settings::SETTINGS;

/// A run of `song()` played to the end by the autopilot, results showing.
pub(super) fn finished() -> Harness {
    let mut h = Harness::with(song(), PlayMode::Play, Player::Autopilot, Saves::memory());
    h.run_until(4.4);
    h.frames(30);
    assert_eq!(h.transport().state, PlayState::Finished);
    assert_eq!(h.count::<ResultsCard>(), 1);
    h
}

/// Play `control`'s chord from middle C up, then let go.
fn play(h: &mut Harness, control: Control) {
    let pitches: Vec<u8> = control
        .chord()
        .unwrap_or_else(|| panic!("{control:?} has a chord"))
        .keys(keybard::chord_keys::Inversion::Root)
        .iter()
        .map(|n| n.value())
        .collect();
    pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Down));
    h.frames(2);
    pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Up));
    h.frames(2);
}

#[test]
fn settings_open_and_close_below_the_results() {
    let mut h = finished();
    assert!(h.has_button(Control::ToggleSettings));
    SETTINGS
        .into_iter()
        .for_each(|c| assert!(!h.has_button(c), "{c:?} hidden at first"));

    h.click(Control::ToggleSettings);
    h.frames(2);
    assert_eq!(
        *h.world().resource::<ResultsSettings>(),
        ResultsSettings::Shown
    );
    SETTINGS
        .into_iter()
        .for_each(|c| assert!(h.has_button(c), "{c:?} shown"));
    let mut q = h.world().query_filtered::<&Node, With<SettingsColumn>>();
    assert_eq!(q.single(h.app.world()).unwrap().display, Display::Flex);

    h.click(Control::ToggleSettings);
    h.frames(2);
    SETTINGS
        .into_iter()
        .for_each(|c| assert!(!h.has_button(c), "{c:?} hidden again"));
}

#[test]
fn open_settings_fold_away_the_details_to_fit_below() {
    let mut h = finished();
    let shows = |h: &mut Harness, prefix: &str| h.ui_texts().iter().any(|t| t.starts_with(prefix));
    assert!(shows(&mut h, "Achievements "));
    assert!(shows(&mut h, "PERFECT "));

    h.click(Control::ToggleSettings);
    h.frames(2);
    assert!(!shows(&mut h, "Achievements "), "details folded away");
    assert!(!shows(&mut h, "PERFECT "));
    assert!(shows(&mut h, "Play a button's chord"), "the hint stays");
    assert!(
        shows(&mut h, "100.0% accuracy") || h.ui_texts().iter().any(|t| t.contains("% accuracy")),
        "the headline numbers stay"
    );

    h.click(Control::ToggleSettings);
    h.frames(2);
    assert!(shows(&mut h, "Achievements "), "details back");
}

#[test]
fn hidden_settings_ignore_their_chords() {
    let mut h = finished();
    play(&mut h, Control::ToggleMetronome);
    assert_eq!(*h.world().resource::<Metronome>(), Metronome::Off);
}

#[test]
fn the_settings_open_from_the_piano_and_every_button_has_its_own_chord() {
    let mut h = finished();
    play(&mut h, Control::ToggleSettings);
    assert!(
        h.has_button(Control::ToggleMetronome),
        "B major opened them"
    );
    play(&mut h, Control::ToggleMetronome);
    assert_eq!(*h.world().resource::<Metronome>(), Metronome::On);

    let mut q = h.world().query::<(&ControlButton, &InheritedVisibility)>();
    let mut chords: Vec<String> = q
        .iter(h.app.world())
        .filter(|(_, v)| v.get())
        .map(|(b, _)| {
            b.0.chord()
                .unwrap_or_else(|| panic!("{:?} needs a chord", b.0))
                .label()
        })
        .collect();
    let all = chords.len();
    assert!(all >= 15, "{chords:?}");
    chords.sort();
    chords.dedup();
    assert_eq!(chords.len(), all, "no two share a chord");
}

#[test]
fn changes_wait_for_play_again() {
    let mut h = finished();
    h.click(Control::ToggleSettings);
    h.click(Control::ToggleWait);
    h.click(Control::SetHands(Hands::Left));
    h.click(Control::Slower);
    h.frames(2);
    assert_eq!(h.transport().state, PlayState::Finished, "no restart yet");
    assert_eq!(h.count::<ResultsCard>(), 1, "results stay up");
    assert!(
        h.ui_texts().iter().any(|t| t == "95% · x0.95 pts"),
        "the speed readout updates: {:?}",
        h.ui_texts()
    );

    h.click(Control::Play);
    assert_eq!(h.transport().state, PlayState::Playing);
    assert_eq!(h.transport().mode(), PlayMode::Wait);
    assert_eq!(h.world().resource::<Judge>().0.hands(), Hands::Left);
    assert_eq!(h.transport().speed, Speed::new(0.95));
}

#[test]
fn the_next_results_start_with_settings_put_away() {
    let mut h = finished();
    h.click(Control::ToggleSettings);
    h.click(Control::Play);
    h.run_until(4.4);
    h.frames(30);
    assert_eq!(h.count::<ResultsCard>(), 1);
    assert_eq!(
        *h.world().resource::<ResultsSettings>(),
        ResultsSettings::Hidden
    );
    assert!(!h.has_button(Control::ToggleMetronome));
}

#[test]
fn a_fumbled_play_again_doesnt_go_to_the_start_screen() {
    use keybard::app::menu::Screen;
    let mut h = finished();
    assert!(h.has_button(Control::Play) && h.has_button(Control::OpenMenu));
    let strike = |h: &mut Harness, pitches: &[u8]| {
        pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Down));
        h.frames(2);
        pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Up));
        h.frames(2);
    };
    // C E A: C major with A for G, which is Am (Start screen) inverted.
    strike(&mut h, &[60, 64, 69]);
    assert_eq!(*h.world().resource::<Screen>(), Screen::Song, "still here");
    assert_eq!(h.transport().state, PlayState::Finished);
    // The C major meant all along plays again.
    strike(&mut h, &[60, 64, 67]);
    assert_eq!(h.transport().state, PlayState::Playing);
}

#[test]
fn results_compare_only_the_previous_matching_take() {
    use keybard::history::{History, Take};
    use keybard::performance::Performance;
    let dir = tempfile::tempdir().unwrap();
    let saves = Saves::at(dir.path());
    let path = saves.file(&saves.current(), SaveFile::History).unwrap();
    let piece = song();
    let mut p = Performance::new(&piece);
    for note in piece.notes() {
        p.press(&piece, note.pitch, note.start, Speed::FULL);
    }
    let mut db = History::open(&path).unwrap();
    db.record(&Take::capture(&piece, &p, PlayMode::Play, Speed::FULL, 0).unwrap())
        .unwrap();
    p.reset(&piece);
    p.advance(
        &piece,
        Speed::FULL,
        PlayMode::Play,
        Seconds(0.),
        Seconds(5.),
    );
    db.record(&Take::capture(&piece, &p, PlayMode::Play, Speed::new(0.8), 0).unwrap())
        .unwrap();
    drop(db);
    let mut h = Harness::with(piece, PlayMode::Play, Player::Human, saves);
    h.run_until(4.4);
    h.frames(30);
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !h.ui_texts().iter().any(|t| t.contains("Previous take"))
        && std::time::Instant::now() < deadline
    {
        h.frames(1);
    }
    let lines = h.ui_texts();
    assert!(
        lines
            .iter()
            .any(|t| t.contains("-100.0 pp") && t.contains("+4 misses")),
        "{lines:?}"
    );
    h.tap(KeyCode::Space);
    assert!(!h.ui_texts().iter().any(|t| t.contains("Previous take")));
}

#[test]
fn pitch_map_counts_misses_and_drills_the_clicked_bar() {
    use keybard::app::results::pitches::PitchCell;
    use keybard::app::section::SectionLoop;
    let tempo = Tempo::from_bpm(240., 4);
    let piece = Song::new(
        "pitch map",
        tempo,
        parse_voice(&"C4 E4 G4 E4 ".repeat(6), Hand::Right, tempo).unwrap(),
    )
    .unwrap();
    let mut h = Harness::new(piece, PlayMode::Play);
    h.run_until(7.4);
    h.frames(30);
    h.click(Control::TogglePitches);
    h.frames(2);
    let lines = h.ui_texts();
    assert!(lines.iter().any(|text| text.contains("12/12")), "{lines:?}");
    let mut query = h
        .world()
        .query::<(Entity, &PitchCell, &InheritedVisibility)>();
    let target = query
        .iter(h.app.world())
        .find(|(_, c, v)| v.get() && c.pitch == n(64) && c.bar == 4 && c.missed == 2)
        .unwrap()
        .0;
    let (pointer, hit) = Harness::pointer();
    h.world().trigger(PointerClick {
        entity: target,
        pointer,
        button: PointerButton::Primary,
        hit,
        duration: Duration::from_millis(60),
        count: 1,
    });
    h.frames(2);
    let region = h
        .world()
        .resource::<SectionLoop>()
        .looping()
        .unwrap()
        .region;
    assert_eq!((region.start, region.end), (Seconds(4.), Seconds(6.)));
    assert_eq!(h.transport().state, PlayState::Playing);
    assert_eq!(h.transport().speed, Speed::new(0.7));
    assert!(h.world().resource::<Judge>().0.practice_only());
    assert_eq!(h.count::<ResultsCard>(), 0);
}
