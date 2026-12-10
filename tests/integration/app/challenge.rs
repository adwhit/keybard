//! Challenges on the start screen: one click into the song, set up as the
//! challenge asks; beat it for the success card.

use super::*;
use keybard::app::challenge::{Attempt, Challenges};
use keybard::app::falling::View;
use keybard::app::menu::Screen;
use keybard::app::practice::Practice;
use keybard::app::songs::{Playlist, SongSource};
use keybard::builtin::BuiltinSong;
use keybard::challenge::{ChallengeLog, Status};
use keybard::performance::{Hands, Speed};

/// The start screen with the whole song book, `player` at the keys, and
/// the challenge on offer set to `offer` (a line of the log's text, less
/// its day).
fn offered(player: Player, offer: &str) -> Harness {
    use clap::ValueEnum;
    let book: Vec<SongSource> = BuiltinSong::value_variants()
        .iter()
        .map(|b| SongSource::Builtin(*b))
        .collect();
    let mut h = Harness::build(Options {
        song: BuiltinSong::Twinkle.load().unwrap(),
        run: Run::Play,
        settings: Settings {
            wait: Wait::On,
            speed: Speed::new(0.9),
            ..Settings::default()
        },
        midi_input: MidiInput::Disabled,
        backend: Backend::Headless,
        logging: Logging::Disabled,
        player,
        saves: Saves::memory(),
        loop_from: None,
        playlist: Playlist::new(book, 1),
        screen: Screen::Menu,
    });
    let today = h.world().resource::<Practice>().today;
    h.world().resource_mut::<Challenges>().log =
        ChallengeLog::from_text(&format!("{}\topen\t{offer}\n", today.0));
    h.frames(2);
    h
}

const MARY_FASTER: &str = "mary\t125\tleft\tstaff\tno-misses";

fn shows(h: &mut Harness, text: &str) -> bool {
    h.ui_texts().iter().any(|t| t.contains(text))
}

#[test]
fn the_start_screen_offers_a_challenge() {
    let mut h = offered(Player::Human, MARY_FASTER);
    assert!(h.has_button(Control::StartChallenge));
    assert!(
        shows(
            &mut h,
            "CHALLENGE: Mary Had a Little Lamb, left hand only at 125% speed, from the staff alone: no misses"
        ),
        "{:?}",
        h.ui_texts()
    );
    assert!(shows(&mut h, "song difficulty 1/10"));
}

#[test]
fn a_fresh_player_is_offered_one_anyway() {
    let mut h = offered(Player::Human, "nonsense");
    assert!(h.world().resource::<Challenges>().log.current().is_some());
    assert!(shows(&mut h, "CHALLENGE: "));
}

#[test]
fn the_challenge_goes_straight_into_its_song_set_up() {
    let mut h = offered(Player::Human, MARY_FASTER);
    h.click(Control::StartChallenge);
    h.frames(3);
    assert_eq!(*h.world().resource::<Screen>(), Screen::Song);
    assert_eq!(
        h.world().resource::<ActiveSong>().0.title,
        "Mary Had a Little Lamb"
    );
    assert_eq!(h.transport().state, PlayState::Playing);
    assert_eq!(h.transport().mode(), PlayMode::Play, "Wait off");
    assert!((h.transport().speed.get() - 1.25).abs() < 1e-4);
    assert_eq!(h.world().resource::<Judge>().0.hands(), Hands::Left);
    assert_eq!(*h.world().resource::<View>(), View::SightReading);

    // Leaving for the start screen gives back your own settings.
    h.tap(KeyCode::Escape);
    h.frames(2);
    assert_eq!(*h.world().resource::<Screen>(), Screen::Menu);
    assert!(h.world().resource::<Attempt>().challenge().is_none());
    assert!((h.transport().speed.get() - 0.9).abs() < 1e-4);
    assert_eq!(h.transport().wait, Wait::On);
    assert_eq!(h.world().resource::<Judge>().0.hands(), Hands::Both);
    assert_eq!(*h.world().resource::<View>(), View::Bars);
}

fn play_it_through(h: &mut Harness) {
    h.click(Control::StartChallenge);
    h.frames(2);
    let finished = (0..60 * 60).any(|_| {
        h.app.update();
        h.transport().state == PlayState::Finished
    });
    assert!(finished, "still going at {:?}", h.time());
    h.frames(3);
}

#[test]
fn beating_it_brings_the_success_card() {
    let mut h = offered(Player::Autopilot, "mary\t125\tboth\tbars\tno-misses");
    play_it_through(&mut h);
    assert!(shows(&mut h, "CHALLENGE COMPLETE!"), "{:?}", h.ui_texts());
    assert!(shows(
        &mut h,
        "Mary Had a Little Lamb at 125% speed: no misses"
    ));
    assert!(h.has_button(Control::Play), "keep playing");
    assert!(h.has_button(Control::OpenMenu), "start screen");
    assert!(!h.has_button(Control::ToggleLoop), "not the results card");
    // Recorded, with your settings back and a new challenge waiting.
    let log = &h.world().resource::<Challenges>().log;
    assert_eq!(log.recent().next().map(|e| e.status), Some(Status::Done));
    assert!((h.transport().speed.get() - 0.9).abs() < 1e-4);

    // Keep playing: the song again, on your own settings.
    h.click(Control::Play);
    h.frames(2);
    assert_eq!(h.transport().state, PlayState::Playing);
    assert_eq!(h.transport().mode(), PlayMode::Wait);
    assert_eq!(h.count::<ResultsCard>(), 0);
}

#[test]
fn back_to_the_start_screen_shows_the_record_and_the_next_one() {
    let mut h = offered(Player::Autopilot, "mary\t125\tboth\tbars\tno-misses");
    play_it_through(&mut h);
    h.click(Control::OpenMenu);
    h.frames(3);
    assert_eq!(*h.world().resource::<Screen>(), Screen::Menu);
    assert!(
        shows(&mut h, "1 of the last 1 beaten"),
        "{:?}",
        h.ui_texts()
    );
    let next = h.world().resource::<Challenges>().log.current().cloned();
    assert!(next.is_some_and(|c| c.song != BuiltinSong::Mary));
}

#[test]
fn falling_short_says_so_and_lets_you_retry() {
    // Nobody plays: every note missed.
    let mut h = offered(Player::Human, "mary\t100\tboth\tbars\tno-misses");
    play_it_through(&mut h);
    assert!(
        shows(&mut h, "Challenge not beaten yet"),
        "{:?}",
        h.ui_texts()
    );
    assert!(
        h.world().resource::<Attempt>().challenge().is_some(),
        "still on"
    );
    assert_eq!(
        h.world()
            .resource::<Challenges>()
            .log
            .current()
            .map(|c| c.song),
        Some(BuiltinSong::Mary)
    );
    // Play again: the same challenge, same settings.
    h.click(Control::Play);
    h.frames(2);
    assert_eq!(h.transport().mode(), PlayMode::Play);
}

#[test]
fn the_achievements_panel_lists_recent_challenges() {
    let mut h = offered(Player::Autopilot, "mary\t125\tboth\tbars\tno-misses");
    play_it_through(&mut h);
    h.click(Control::OpenMenu);
    h.frames(2);
    h.tap(KeyCode::F5);
    h.frames(2);
    assert!(
        shows(
            &mut h,
            "[x] Mary Had a Little Lamb at 125% speed: no misses"
        ),
        "{:?}",
        h.ui_texts()
    );
}
