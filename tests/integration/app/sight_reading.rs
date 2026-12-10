//! Sight-reading (F6): with no bars to follow, the staff moves from the top
//! to the middle of the screen, and the HUD makes way for it.

use super::*;
use keybard::app::hud::ScoreCard;
use keybard::app::notation::{ClefGlyph, NoteHead};
use keybard::music::Clef;

fn clef_y(h: &mut Harness, clef: Clef) -> f32 {
    let mut q = h.world().query::<(&ClefGlyph, &GlobalTransform)>();
    q.iter(h.app.world())
        .find(|(c, _)| c.0 == clef)
        .map(|(_, t)| t.translation().y)
        .expect("a clef")
}

/// Midway between the bass staff's bottom line and the treble's top one.
fn staff_middle(h: &mut Harness) -> f32 {
    let treble_top = clef_y(h, Clef::Treble) + 8.0 * layout::staff::STEP;
    (clef_y(h, Clef::Bass) + treble_top) / 2.0
}

fn head_y(h: &mut Harness, id: usize) -> f32 {
    let mut q = h.world().query::<(&NoteHead, &GlobalTransform)>();
    q.iter(h.app.world())
        .find(|(n, _)| n.0 == NoteId(id))
        .map(|(_, t)| t.translation().y)
        .expect("a head")
}

/// How far down the score card sits, as a share of the window. (Headless
/// there's no window to resolve that against, so read the setting.)
fn score_card_top(h: &mut Harness) -> f32 {
    let mut q = h.world().query_filtered::<&Node, With<ScoreCard>>();
    match q.single(h.app.world()).unwrap().top {
        Val::Percent(p) => p,
        other => panic!("{other:?}"),
    }
}

#[test]
fn sight_reading_brings_the_staff_to_the_middle() {
    let mut h = Harness::new(song(), PlayMode::Play);
    h.run_until(0.5);
    let top = staff_middle(&mut h);
    assert!(top > 200.0, "the staff starts at the top: {top}");
    let head = head_y(&mut h, E4);
    let card = score_card_top(&mut h);

    h.tap(KeyCode::F6);
    h.frames(2);
    let middle = staff_middle(&mut h);
    assert!(
        middle.abs() < 60.0,
        "near the middle of the screen: {middle}"
    );
    let drop = middle - top;
    assert!(
        (head_y(&mut h, E4) - (head + drop)).abs() < 0.01,
        "the notes come too"
    );
    let moved = score_card_top(&mut h);
    assert!(
        moved < 5.0 && card > 25.0,
        "the score card makes way, to the top: {card}% -> {moved}%"
    );

    h.tap(KeyCode::F6);
    h.frames(2);
    assert!((staff_middle(&mut h) - top).abs() < 0.01, "and back again");
    assert!((head_y(&mut h, E4) - head).abs() < 0.01);
    assert_eq!(score_card_top(&mut h), card);
}
