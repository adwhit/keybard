//! Mouse equivalents of the exercise shortcuts. The toolbar takes the place
//! of the start-screen hint while choosing a study.
use super::Browser;
use crate::app::{fonts, palette, widgets};
use bevy::picking::{events::PointerClick, hover::PickingInteraction};
use bevy::prelude::*;

#[derive(Component, Message, Clone, Copy)]
pub(super) struct Shortcut(pub KeyCode);

#[derive(Component)]
struct Hint;

pub(super) fn plugin(app: &mut App) {
    app.add_message::<Shortcut>()
        .add_observer(clicked)
        .add_systems(Update, style.in_set(crate::app::Phase::Present));
}

fn clicked(
    mut event: On<PointerClick>,
    buttons: Query<&Shortcut>,
    mut output: MessageWriter<Shortcut>,
) {
    if event.button == PointerButton::Primary
        && let Ok(shortcut) = buttons.get(event.entity)
    {
        event.propagate(false);
        output.write(*shortcut);
    }
}

fn action(key: KeyCode, label: &str) -> impl Bundle {
    (
        Shortcut(key),
        PickingInteraction::default(),
        Node {
            padding: UiRect::axes(px(10), px(2)),
            border: UiRect::all(px(1)),
            border_radius: widgets::button_radius(),
            ..default()
        },
        BackgroundColor(palette::BUTTON),
        BorderColor::all(palette::BUTTON_BORDER),
        children![(
            Text::new(label),
            fonts::bold(13.),
            TextColor(palette::HUD_TEXT)
        )],
    )
}

pub(in crate::app::menu) fn toolbar() -> impl Bundle {
    (
        Node {
            align_items: AlignItems::Center,
            column_gap: px(6),
            ..default()
        },
        children![
            (
                Hint,
                widgets::label_text("Pick a song, then play it or listen to it.", 16.)
            ),
            action(KeyCode::Backslash, "Exercises"),
            action(KeyCode::ArrowLeft, "Previous"),
            action(KeyCode::ArrowRight, "Next exercise"),
            action(KeyCode::ArrowDown, "Key −"),
            action(KeyCode::ArrowUp, "Key +"),
            action(KeyCode::Space, "New variation"),
            action(KeyCode::BracketLeft, "Easier"),
            action(KeyCode::Home, "Auto"),
            action(KeyCode::BracketRight, "Harder"),
            action(KeyCode::Enter, "Add to library"),
            action(KeyCode::Escape, "Cancel")
        ],
    )
}

fn style(
    browser: Res<Browser>,
    mut hint: Single<&mut Node, With<Hint>>,
    mut buttons: Query<
        (
            &Shortcut,
            &PickingInteraction,
            &mut Node,
            &mut BackgroundColor,
        ),
        Without<Hint>,
    >,
) {
    let active = matches!(*browser, Browser::Generate(_));
    let display = |show| if show { Display::Flex } else { Display::None };
    let wanted = display(!active);
    if hint.display != wanted {
        hint.display = wanted;
    }
    for (key, interaction, mut node, mut bg) in &mut buttons {
        let visible = match key.0 {
            KeyCode::Backslash => matches!(*browser, Browser::Idle),
            KeyCode::Space => matches!(*browser,Browser::Generate(s) if s.kind.varies()),
            _ => active,
        };
        if node.display != display(visible) {
            node.display = display(visible);
        }
        bg.set_if_neq(BackgroundColor(match interaction {
            PickingInteraction::Pressed => palette::BUTTON_PRESSED,
            PickingInteraction::Hovered => palette::BUTTON_HOVER,
            PickingInteraction::None => palette::BUTTON,
        }));
    }
}
