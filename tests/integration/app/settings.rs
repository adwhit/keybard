//! One settings panel, the same on the start screen, the pause panel and
//! the results card.

use super::*;
use keybard::app::controls::ControlButton;
use keybard::app::settings_panel::SettingsPanel;

/// Every button in the settings panel.
pub(super) const SETTINGS: [Control; 12] = [
    Control::Slower,
    Control::Faster,
    Control::SetMode(PlayMode::Play),
    Control::SetMode(PlayMode::Listen),
    Control::SetMode(PlayMode::Wait),
    Control::SetHands(Hands::Both),
    Control::SetHands(Hands::Right),
    Control::SetHands(Hands::Left),
    Control::ToggleSightReading,
    Control::CycleLabels,
    Control::ToggleMetronome,
    Control::ToggleMidiEcho,
];

/// The buttons inside visible settings panels, by id, sorted, and how many
/// panels are showing.
fn panel_buttons(h: &mut Harness) -> (usize, Vec<String>) {
    let world = h.app.world_mut();
    let panels: Vec<Entity> = world
        .query_filtered::<(Entity, &InheritedVisibility), With<SettingsPanel>>()
        .iter(world)
        .filter(|(_, v)| v.get())
        .map(|(e, _)| e)
        .collect();
    let in_panel = |world: &World, mut entity: Entity| {
        while let Some(parent) = world.get::<ChildOf>(entity).map(ChildOf::parent) {
            if panels.contains(&parent) {
                return true;
            }
            entity = parent;
        }
        false
    };
    let buttons: Vec<(Entity, Control)> = world
        .query::<(Entity, &ControlButton, &InheritedVisibility)>()
        .iter(world)
        .filter(|(_, _, v)| v.get())
        .map(|(e, b, _)| (e, b.0))
        .collect();
    let mut ids: Vec<String> = buttons
        .into_iter()
        .filter(|(e, _)| in_panel(world, *e))
        .map(|(_, c)| c.id())
        .collect();
    ids.sort();
    (panels.len(), ids)
}

fn expected() -> Vec<String> {
    let mut ids: Vec<String> = SETTINGS.iter().map(|c| c.id()).collect();
    ids.sort();
    ids
}

#[test]
fn the_start_screen_shows_the_settings_panel() {
    let mut h = super::menu::on_start_screen();
    h.frames(2);
    assert_eq!(panel_buttons(&mut h), (1, expected()));
}

#[test]
fn the_pause_panel_shows_the_same_settings_panel() {
    let mut h = super::pause::paused_mid_song();
    assert_eq!(panel_buttons(&mut h), (1, expected()));
    assert!(
        h.has_button(Control::ToggleLoop),
        "looping is a pause action"
    );
}

#[test]
fn the_results_card_shows_the_same_settings_panel() {
    let mut h = super::results::finished();
    assert_eq!(panel_buttons(&mut h).0, 0, "put away at first");
    h.click(Control::ToggleSettings);
    h.frames(2);
    assert_eq!(panel_buttons(&mut h), (1, expected()));
}

#[test]
fn the_panel_explains_the_chosen_mode() {
    let mut h = super::menu::on_start_screen();
    h.click(Control::SetMode(PlayMode::Wait));
    h.frames(2);
    assert!(
        h.ui_texts()
            .iter()
            .any(|t| t.starts_with("Wait: the music waits")),
        "{:?}",
        h.ui_texts()
    );
    h.click(Control::SetMode(PlayMode::Listen));
    h.frames(2);
    assert!(h.ui_texts().iter().any(|t| t.starts_with("Listen:")));
}
