//! The start screen: pick a song, set it up in the settings panel, then
//! start. Escape
//! during a song comes back here; Escape here quits.

use bevy::prelude::*;
use tracing::info;

use super::controls::{Control, ControlButton, SONGS_PER_PAGE};
use super::input::HeldKeys;
use super::players::Profile;
use super::practice::Practice;
use super::results::{Bests, LastResult};
use super::settings_panel::spawn_settings_panel;
use super::songs::{Playlist, Titles};
use super::transport::{self, PlayState, Transport};
use super::widgets::{button, label_text};
use super::{ActiveSong, Judge, Phase, palette};
use crate::challenge::for_day;
use crate::chords;
use crate::key::KeySignature;
use crate::layout;
use crate::music::MidiNote;
use crate::performance::Grade;
use crate::records::RecordKey;

/// Which screen is showing.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The start screen; the song waits behind it, paused.
    Menu,
    /// The chord book, opened from the start screen.
    ChordBook,
    /// Flash cards of the chords cleared in the book (from the book).
    Drill,
    /// Choosing or adding a player, from the start screen.
    Players,
    /// Playing freely with the chords named, from the start screen.
    JustPlay,
    Song,
}

/// The start screen's root node.
#[derive(Component, Debug)]
pub struct StartScreen;

/// Where the song buttons go.
#[derive(Component, Debug)]
struct SongRows;

/// Which page of the song list is showing, from 0. Songs run easiest
/// first, so later pages are harder.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SongPage(pub usize);

/// "Page 1 of 3", between the page buttons.
#[derive(Component, Debug)]
struct PageLabel;

/// The page buttons and their label, hidden when every song fits.
#[derive(Component, Debug)]
struct Pager;

/// The best-score label on a song's button.
#[derive(Component, Debug)]
struct SongBest(usize);

#[derive(Component, Debug)]
struct ChallengeLine;

/// "Playing as ..." on the start screen.
#[derive(Component, Debug)]
struct PlayingAs;

/// Where the settings panel goes.
#[derive(Component, Debug)]
struct SettingsSlot;

/// Names the notes or chord being held.
#[derive(Component, Debug)]
struct ChordReadout;

pub fn plugin(screen: Screen) -> impl Fn(&mut App) {
    move |app: &mut App| {
        app.insert_resource(screen)
            .init_resource::<SongPage>()
            .add_systems(Startup, (spawn_screen, fill_settings_slot).chain())
            .add_systems(Update, (navigate, turn_page).in_set(Phase::Input))
            .add_systems(
                Update,
                hold_on_menu
                    .in_set(Phase::Simulate)
                    .after(transport::controls)
                    .before(transport::advance),
            )
            .add_systems(
                Update,
                (
                    fill_song_rows
                        .run_if(resource_changed::<Titles>.or_eager(resource_changed::<SongPage>)),
                    show_pager,
                    refresh,
                    show_held,
                )
                    .chain()
                    .in_set(Phase::Present),
            );
    }
}

pub(super) fn navigate(
    mut controls: MessageReader<Control>,
    mut screen: ResMut<Screen>,
    mut transport: ResMut<Transport>,
    song: Res<ActiveSong>,
    mut judge: ResMut<Judge>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    controls
        .read()
        .for_each(|control| match (*control, *screen) {
            // The transport starts the run itself.
            (Control::Play | Control::Listen, Screen::Menu) => {
                *screen = Screen::Song;
                info!(title = %song.0.title, ?control, "started from the start screen");
            }
            (Control::OpenMenu | Control::Back, Screen::Song) => {
                *screen = Screen::Menu;
                judge.0.reset(&song.0);
                transport.time = transport.start;
                transport.state = PlayState::Paused;
                commands.remove_resource::<LastResult>();
                info!("back to the start screen");
            }
            (Control::OpenChordBook, Screen::Menu) => {
                *screen = Screen::ChordBook;
                info!("opened the chord book");
            }
            (Control::OpenPlayers, Screen::Menu) => {
                *screen = Screen::Players;
            }
            (Control::JustPlay, Screen::Menu) => {
                *screen = Screen::JustPlay;
                info!("just playing");
            }
            (Control::Back | Control::LeaveJustPlay, Screen::JustPlay) => {
                *screen = Screen::Menu;
            }
            (Control::Back | Control::OpenMenu, Screen::ChordBook | Screen::Players) => {
                *screen = Screen::Menu;
            }
            (Control::Back, Screen::Menu) | (Control::Quit, _) => {
                exit.write(AppExit::Success);
            }
            _ => {}
        });
}

/// Nothing plays behind the start screen, whatever else asks it to.
fn hold_on_menu(screen: Res<Screen>, mut transport: ResMut<Transport>) {
    if *screen != Screen::Song && transport.state == PlayState::Playing {
        transport.state = PlayState::Paused;
    }
}

fn heading(value: &str) -> impl Bundle {
    (
        Text::new(value.to_uppercase()),
        super::fonts::bold(12.0),
        TextColor(palette::HUD_DIM),
        Node {
            margin: UiRect::top(Val::Px(10.0)),
            ..default()
        },
    )
}

fn spawn_screen(mut commands: Commands) {
    commands.spawn((
        StartScreen,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            // Stop above the piano, so you can see the keys you play.
            height: Val::Percent((1.0 - layout::WHITE_KEY_HEIGHT / layout::CANVAS_HEIGHT) * 100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::top(Val::Percent(4.0)),
            row_gap: Val::Px(6.0),
            ..default()
        },
        BackgroundColor(palette::BACKGROUND),
        GlobalZIndex(30),
        children![
            (
                Text::new("Keybard"),
                super::fonts::title(60.0),
                TextColor(palette::ACCENT),
            ),
            label_text("Pick a song, then play it or listen to it.", 16.0),
            (
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(12.0),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (PlayingAs, label_text("", 15.0)),
                    button(Control::OpenPlayers, "Switch player", 13.0),
                    button(Control::ToggleAchievements, "Achievements", 13.0),
                    button(Control::OpenChordBook, "Chord book", 13.0),
                ],
            ),
            (
                ChallengeLine,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(palette::FIRE),
            ),
            (
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(48.0),
                    margin: UiRect::top(Val::Px(12.0)),
                    ..default()
                },
                children![
                    (
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(4.0),
                            ..default()
                        },
                        children![
                            (
                                Node {
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::End,
                                    column_gap: Val::Px(8.0),
                                    ..default()
                                },
                                children![
                                    heading("Songs, easiest first · difficulty · your best"),
                                    (Node {
                                        flex_grow: 1.0,
                                        ..default()
                                    }),
                                    (
                                        Pager,
                                        Node {
                                            flex_direction: FlexDirection::Row,
                                            align_items: AlignItems::Center,
                                            column_gap: Val::Px(8.0),
                                            ..default()
                                        },
                                        children![
                                            button(Control::PreviousSongPage, "Easier", 13.0),
                                            (PageLabel, label_text("", 13.0)),
                                            button(Control::NextSongPage, "Harder", 13.0),
                                        ],
                                    ),
                                ],
                            ),
                            (
                                SongRows,
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(4.0),
                                    ..default()
                                },
                            ),
                        ],
                    ),
                    (SettingsSlot, Node::default()),
                ],
            ),
            (
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(16.0),
                    margin: UiRect::top(Val::Px(24.0)),
                    ..default()
                },
                children![
                    button(Control::Play, "Play", 26.0),
                    button(Control::Listen, "Listen", 26.0),
                    button(Control::JustPlay, "Just play", 26.0),
                    button(Control::Quit, "Quit", 18.0),
                ],
            ),
            label_text(
                "Play a button's chord to press it  ·  in a song, hold C C# D to pause  ·  Enter plays  ·  Esc quits",
                12.0,
            ),
            (
                ChordReadout,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(palette::CHORD_BADGE),
                Node {
                    margin: UiRect::top(Val::Px(14.0)),
                    ..default()
                },
            ),
        ],
    ));
}

/// The settings panel, beside the songs.
fn fill_settings_slot(mut commands: Commands, slot: Single<Entity, With<SettingsSlot>>) {
    commands.entity(*slot).with_children(|slot| {
        spawn_settings_panel(slot, Display::Flex);
    });
}

fn page_count(songs: usize) -> usize {
    songs.div_ceil(SONGS_PER_PAGE).max(1)
}

/// The page buttons turn the page; stepping to a song (PgUp/PgDn, the menu
/// bar) turns to its page.
fn turn_page(
    mut controls: MessageReader<Control>,
    playlist: Res<Playlist>,
    mut page: ResMut<SongPage>,
) {
    let last = page_count(playlist.entries().len()) - 1;
    let turned = controls.read().fold(page.0, |at, control| match control {
        Control::PreviousSongPage => at.saturating_sub(1),
        Control::NextSongPage => (at + 1).min(last),
        _ => at,
    });
    let wanted = if playlist.is_changed() {
        playlist.current() / SONGS_PER_PAGE
    } else {
        turned
    };
    page.set_if_neq(SongPage(wanted.min(last)));
}

fn show_pager(
    playlist: Res<Playlist>,
    page: Res<SongPage>,
    mut pager: Single<&mut Visibility, With<Pager>>,
    mut label: Single<&mut Text, With<PageLabel>>,
    mut buttons: Query<(&ControlButton, &mut Visibility), Without<Pager>>,
) {
    let pages = page_count(playlist.entries().len());
    pager.set_if_neq(if pages > 1 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    let wanted = format!("{} of {pages}", page.0 + 1);
    if label.0 != wanted {
        label.0 = wanted;
    }
    buttons.iter_mut().for_each(|(button, mut visibility)| {
        let shown = match button.0 {
            Control::PreviousSongPage => page.0 > 0,
            Control::NextSongPage => page.0 + 1 < pages,
            _ => return,
        };
        visibility.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    });
}

/// One button per song on the page, rebuilt when the titles are
/// (re)loaded or the page turns.
fn fill_song_rows(
    mut commands: Commands,
    rows: Single<Entity, With<SongRows>>,
    titles: Res<Titles>,
    playlist: Res<Playlist>,
    page: Res<SongPage>,
) {
    let rows = *rows;
    commands.entity(rows).despawn_children();
    let first = page.0 * SONGS_PER_PAGE;
    let on_page = titles.0.iter().enumerate().skip(first).take(SONGS_PER_PAGE);
    on_page.for_each(|(i, title)| {
        let difficulty = playlist
            .entries()
            .get(i)
            .and_then(|source| source.difficulty())
            .map(|d| d.to_string())
            .unwrap_or_default();
        let row = commands
            .spawn(button(Control::SelectSong(i), title.clone(), 15.0))
            // Wider than a plain button, title left and best right.
            .insert(Node {
                width: Val::Px(600.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                justify_content: JustifyContent::SpaceBetween,
                border_radius: super::widgets::button_radius(),
                ..default()
            })
            .with_child((
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(14.0),
                    ..default()
                },
                children![
                    (
                        Text::new(difficulty),
                        super::fonts::numbers(13.0),
                        TextColor(palette::HUD_DIM),
                    ),
                    (SongBest(i), label_text("", 14.0)),
                ],
            ))
            .id();
        commands.entity(rows).add_child(row);
    });
}

/// What the held notes are: a chord name if they spell one (and whether a
/// button on screen uses it), else the notes themselves.
pub(super) fn describe_held(held: &[MidiNote], button_chord: bool) -> Option<String> {
    let mut notes = held.to_vec();
    notes.sort();
    let named = (notes.len() >= 3)
        .then(|| chords::name(&notes, KeySignature::new(0)))
        .flatten();
    let what = match named {
        Some(chord) if button_chord => format!("{chord}  (presses its button)"),
        Some(chord) => format!("{chord}  (no button)"),
        None => notes
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" "),
    };
    (!notes.is_empty()).then(|| format!("You're playing  {what}"))
}

fn show_held(
    screen: Res<Screen>,
    held: Res<HeldKeys>,
    buttons: Query<(&ControlButton, &InheritedVisibility)>,
    mut readout: Single<&mut Text, With<ChordReadout>>,
) {
    if *screen != Screen::Menu {
        return;
    }
    let notes: Vec<MidiNote> = held.0.iter().copied().collect();
    let button_chord = buttons
        .iter()
        .filter(|(_, visible)| visible.get())
        .any(|(b, _)| b.0.chord().is_some_and(|c| c.presses(&notes)));
    let wanted = describe_held(&notes, button_chord).unwrap_or_default();
    if readout.0 != wanted {
        readout.0 = wanted;
    }
}

fn grade_label(grade: Option<Grade>) -> &'static str {
    grade.map_or("-", Grade::label)
}

/// Keeps the song-best query apart from the other start-screen texts.
type NotOtherLines = (Without<ChallengeLine>, Without<PlayingAs>);

#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
fn refresh(
    screen: Res<Screen>,
    mut root: Single<&mut Visibility, With<StartScreen>>,
    mut bests_text: Query<(&SongBest, &mut Text), NotOtherLines>,
    mut challenge_line: Single<&mut Text, With<ChallengeLine>>,
    mut playing_as: Single<&mut Text, (With<PlayingAs>, Without<ChallengeLine>)>,
    profile: Res<Profile>,
    titles: Res<Titles>,
    playlist: Res<Playlist>,
    transport: Res<Transport>,
    judge: Res<Judge>,
    bests: Res<Bests>,
    practice: Res<Practice>,
) {
    let wanted = match *screen {
        Screen::Menu => Visibility::Inherited,
        Screen::Song | Screen::ChordBook | Screen::Drill | Screen::Players | Screen::JustPlay => {
            Visibility::Hidden
        }
    };
    root.set_if_neq(wanted);
    if *screen != Screen::Menu {
        return;
    }
    let challenge = for_day(practice.today, playlist.entries().len());
    bests_text.iter_mut().for_each(|(best, mut text)| {
        let title = titles.0.get(best.0).cloned().unwrap_or_default();
        let record = bests.records.best(&RecordKey {
            title,
            // Bests for what Play would start.
            mode: transport.play_mode(),
            hands: judge.0.hands(),
        });
        let score = record.map_or_else(
            || "not played".to_owned(),
            |b| {
                format!(
                    "{}  {}",
                    grade_label(Some(Grade::from_accuracy(b.accuracy))),
                    b.points
                )
            },
        );
        let today = if best.0 == challenge.song {
            "today  ·  "
        } else {
            ""
        };
        text.0 = format!("{today}{score}");
    });
    challenge_line.0 = titles
        .0
        .get(challenge.song)
        .map(|title| {
            let done = if practice.log.challenge_done(practice.today) {
                "  (done!)"
            } else {
                ""
            };
            format!("{}{done}", challenge.describe(title))
        })
        .unwrap_or_default();
    let who = format!("Playing as {}", profile.player.as_str());
    if playing_as.0 != who {
        playing_as.0 = who;
    }
}
