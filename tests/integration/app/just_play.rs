//! Just play: noodle on the piano and see the chords named.

use super::*;
use keybard::app::menu::Screen;

fn screen(h: &mut Harness) -> Screen {
    *h.world().resource::<Screen>()
}

fn just_playing() -> Harness {
    let mut h = super::menu::on_start_screen();
    h.click(Control::JustPlay);
    assert_eq!(screen(&mut h), Screen::JustPlay);
    h
}

/// Hold `pitches` long enough for the chord to count.
fn hold(h: &mut Harness, pitches: &[u8]) {
    pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Down));
    h.frames(20);
}

fn release(h: &mut Harness, pitches: &[u8]) {
    pitches.iter().for_each(|p| h.midi(*p, KeyEdge::Up));
    h.frames(2);
}

#[test]
fn the_start_screen_has_a_just_play_button() {
    let mut h = super::menu::on_start_screen();
    assert!(h.has_button(Control::JustPlay));
}

#[test]
fn chords_played_are_named_with_their_bass_note() {
    let mut h = just_playing();
    hold(&mut h, &[60, 64, 67]);
    assert!(h.ui_texts().iter().any(|t| t == "C"), "{:?}", h.ui_texts());
    release(&mut h, &[60, 64, 67]);
    hold(&mut h, &[64, 67, 72]);
    assert!(
        h.ui_texts().iter().any(|t| t == "C/E"),
        "{:?}",
        h.ui_texts()
    );
    release(&mut h, &[64, 67, 72]);
    // Not a chord: the notes themselves.
    hold(&mut h, &[60, 62]);
    assert!(
        h.ui_texts().iter().any(|t| t.contains("C4 D4")),
        "{:?}",
        h.ui_texts()
    );
    release(&mut h, &[60, 62]);
    // The chords played so far stay listed, latest last.
    assert!(
        h.ui_texts().iter().any(|t| t.contains("C  ·  C/E")),
        "{:?}",
        h.ui_texts()
    );
}

#[test]
fn chords_never_press_buttons_while_just_playing() {
    let mut h = just_playing();
    // B diminished is Back's chord elsewhere, and C major is Play's.
    [[59, 62, 65], [60, 64, 67], [57, 61, 64]]
        .iter()
        .for_each(|chord| {
            hold(&mut h, chord);
            release(&mut h, chord);
        });
    assert_eq!(screen(&mut h), Screen::JustPlay);
    assert_eq!(h.transport().state, PlayState::Paused, "the song stays put");
}

#[test]
fn the_pause_cluster_is_the_magic_chord_back_to_the_start_screen() {
    let mut h = just_playing();
    hold(&mut h, &[60, 61, 62]);
    assert_eq!(screen(&mut h), Screen::Menu);
    release(&mut h, &[60, 61, 62]);
    assert_eq!(screen(&mut h), Screen::Menu, "nothing else pressed");
    assert_eq!(h.transport().state, PlayState::Paused);
}

#[test]
fn escape_and_the_back_button_leave_too() {
    let mut h = just_playing();
    h.tap(KeyCode::Escape);
    assert_eq!(screen(&mut h), Screen::Menu);
    assert!(h.app.should_exit().is_none(), "back, not quit");
    h.click(Control::JustPlay);
    h.click(Control::LeaveJustPlay);
    assert_eq!(screen(&mut h), Screen::Menu);
}

#[test]
fn each_visit_starts_with_a_clean_slate() {
    let mut h = just_playing();
    hold(&mut h, &[57, 60, 64]);
    release(&mut h, &[57, 60, 64]);
    h.tap(KeyCode::Escape);
    h.click(Control::JustPlay);
    assert!(
        !h.ui_texts().iter().any(|t| t.contains("Am")),
        "{:?}",
        h.ui_texts()
    );
}

#[test]
fn the_back_button_stays_put_whatever_is_played() {
    use bevy::ui::UiGlobalTransform;
    let mut h = just_playing();
    h.frames(2);
    let back_at = |h: &mut Harness| {
        let e = h.button(Control::LeaveJustPlay);
        h.world().get::<UiGlobalTransform>(e).unwrap().translation
    };
    let empty = back_at(&mut h);
    assert!(empty != Vec2::ZERO, "laid out: {empty:?}");
    hold(&mut h, &[60, 64, 67]);
    h.frames(2);
    assert_eq!(back_at(&mut h), empty, "a chord held");
    release(&mut h, &[60, 64, 67]);
    h.frames(2);
    assert_eq!(back_at(&mut h), empty, "a chord in the list");
}
