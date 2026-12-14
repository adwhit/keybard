//! Every user command as one message, whatever it came from: a key
//! shortcut, an on-screen button or the menu bar.
//!
//! Systems react to [`Control`] rather than to raw keys, so a mouse click and
//! its shortcut always do the same thing.

use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use tracing::info;

use super::input::{HeldKeys, KeyEdge, NoteInput};
use crate::chord_keys::ChordKey;
use crate::music::{MidiNote, PitchClass};
use crate::performance::Hands;

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    TogglePlay,
    Restart,
    SeekBack,
    SeekForward,
    Slower,
    Faster,
    /// Play the song from the top (waiting at each note if Wait is on);
    /// from the start screen, the results card or a finished listen.
    Play,
    /// Listen to the song from the top: it plays itself.
    Listen,
    /// Whether your runs wait for each note.
    ToggleWait,
    CycleHands,
    SetHands(Hands),
    /// Drill the weakest bars (results card), or loop the 4 you're in (F3);
    /// again ends the drill.
    ToggleLoop,
    /// End a drill (pause panel): back to your own speed, where you are.
    ExitDrill,
    /// Put the pause panel aside to step through the paused song.
    Inspect,
    /// While inspecting: a beat back...
    InspectEarlier,
    /// ...or on.
    InspectLater,
    /// Done inspecting: the pause panel again.
    EndInspect,
    ToggleMetronome,
    /// Mute (or unmute) notes played on the MIDI keyboard.
    ToggleMidiEcho,
    ToggleAchievements,
    ToggleSightReading,
    /// Show or hide finger numbers (bars, keys and staff).
    ToggleFingering,
    /// Show or hide note names on the falling bars.
    ToggleNoteNames,
    /// Show or hide the settings on the results card.
    ToggleSettings,
    TogglePitches,
    /// Start a drill at a zero-based bar from the results.
    DrillBar(usize),
    PreviousSong,
    NextSong,
    SelectSong(usize),
    /// Take on the challenge offered on the start screen.
    StartChallenge,
    /// The start screen's song list, a page at a time: easier songs...
    PreviousSongPage,
    /// ...and harder ones.
    NextSongPage,
    /// Back to the start screen.
    OpenMenu,
    /// The chord book (from the start screen).
    OpenChordBook,
    /// Flash cards of the chords cleared in the chord book.
    StartDrill,
    /// The players screen (from the start screen).
    OpenPlayers,
    /// Just play: noodle and see the chords named (from the start screen).
    JustPlay,
    /// Back from Just play. No chord, so playing can't press it; the pause
    /// cluster does the same from the piano.
    LeaveJustPlay,
    /// Switch to the player at this index in the players list.
    SelectPlayer(usize),
    /// Start typing a new player's name.
    NewPlayer,
    /// Escape: from a song to the start screen, from there out of the app.
    Back,
    Quit,
}

impl Control {
    /// The keyboard shortcut for this command, if it has one.
    pub fn shortcut(self) -> Option<KeyCode> {
        Some(match self {
            Self::TogglePlay => KeyCode::Space,
            Self::Restart => KeyCode::Backspace,
            Self::SeekBack => KeyCode::ArrowLeft,
            Self::SeekForward => KeyCode::ArrowRight,
            Self::Slower => KeyCode::ArrowDown,
            Self::Faster => KeyCode::ArrowUp,
            Self::ToggleWait => KeyCode::Tab,
            Self::CycleHands => KeyCode::F2,
            Self::ToggleLoop => KeyCode::F3,
            Self::ToggleMetronome => KeyCode::F4,
            Self::ToggleAchievements => KeyCode::F5,
            Self::ToggleSightReading => KeyCode::F6,
            Self::ToggleMidiEcho => KeyCode::F7,
            Self::OpenChordBook => KeyCode::F8,
            Self::ToggleNoteNames => KeyCode::F1,
            Self::ToggleFingering => KeyCode::F9,
            Self::PreviousSong => KeyCode::PageUp,
            Self::NextSong => KeyCode::PageDown,
            // Enter is "go": each screen reads only its own.
            Self::Play | Self::StartDrill => KeyCode::Enter,
            Self::Back => KeyCode::Escape,
            Self::Listen
            | Self::PreviousSongPage
            | Self::NextSongPage
            | Self::StartChallenge
            | Self::SetHands(_)
            | Self::SelectSong(_)
            | Self::SelectPlayer(_)
            | Self::OpenPlayers
            | Self::JustPlay
            | Self::LeaveJustPlay
            | Self::ExitDrill
            | Self::Inspect
            | Self::InspectEarlier
            | Self::InspectLater
            | Self::EndInspect
            | Self::NewPlayer
            | Self::OpenMenu
            | Self::TogglePitches
            | Self::DrillBar(_)
            | Self::ToggleSettings
            | Self::Quit => return None,
        })
    }

    /// The chord that presses this command's button, if it has one. Buttons
    /// shown together never share a chord. Quit has none, so it can't be
    /// played by accident.
    pub fn chord(self) -> Option<ChordKey> {
        use PitchClass as P;
        Some(match self {
            // Navigation: the C major family.
            Self::Play | Self::TogglePlay => ChordKey::major(P::C),
            Self::Listen => ChordKey::major(P::D),
            Self::NextSong => ChordKey::major(P::G),
            // The results card drills; the pause panel, never shown with
            // it, ends a drill.
            Self::ToggleLoop | Self::ExitDrill => ChordKey::major(P::F),
            Self::OpenMenu => ChordKey::minor(P::A),
            // The pause panel: minors, as the song list (never shown with it)
            // uses.
            Self::Restart => ChordKey::minor(P::C),
            // Free on the pause panel since Next song left it.
            Self::Inspect => ChordKey::major(P::G),
            // Inspecting, only these show: sus4s, which tunes hardly play,
            // so trying out the passage doesn't press them. Back and on as
            // Slower and Faster (never shown with them).
            Self::InspectEarlier => ChordKey::sus4(P::F),
            Self::InspectLater => ChordKey::sus4(P::G),
            Self::EndInspect => ChordKey::sus4(P::C),
            // The settings panel, shown with the song list on the start
            // screen, so not minors. Slower sits below faster, as F sits
            // below G.
            Self::Slower => ChordKey::sus4(P::F),
            Self::Faster => ChordKey::sus4(P::G),
            Self::ToggleWait => ChordKey::major(P::E),
            Self::SetHands(Hands::Both) => ChordKey::minor(P::D),
            Self::SetHands(Hands::Right) => ChordKey::minor(P::E),
            Self::SetHands(Hands::Left) => ChordKey::minor(P::B),
            Self::ToggleSightReading => ChordKey::major(P::ASharp),
            Self::ToggleMetronome => ChordKey::major(P::DSharp),
            Self::ToggleNoteNames => ChordKey::major(P::GSharp),
            // Every major and minor is taken where the settings show (the
            // start screen's song list); no sus4 but Slower and Faster is.
            Self::ToggleFingering => ChordKey::sus4(P::A),
            Self::ToggleAchievements => ChordKey::major(P::CSharp),
            Self::ToggleMidiEcho => ChordKey::major(P::FSharp),
            Self::OpenChordBook => ChordKey::major(P::G),
            Self::OpenPlayers => ChordKey::major(P::B),
            Self::JustPlay => ChordKey::major(P::A),
            // On the results card, never shown with the start screen.
            Self::TogglePitches => ChordKey::minor(P::G),
            Self::ToggleSettings => ChordKey::major(P::B),
            // The chord book: chords no page (and no flash card) is. Gsus4
            // is also Faster, which the chord book never shows.
            Self::SeekBack => ChordKey::sus4(P::G),
            Self::SeekForward => ChordKey::sus4(P::C),
            Self::StartDrill => ChordKey::sus4(P::D),
            Self::Back => ChordKey::diminished(P::B),
            Self::SelectPlayer(i) => return PLAYER_CHORDS.get(i).copied(),
            // Not otherwise on the start screen (the results card's drill).
            Self::StartChallenge => ChordKey::major(P::F),
            // Song pages: sus4s, as Slower and Faster step the speed.
            Self::PreviousSongPage => ChordKey::sus4(P::C),
            Self::NextSongPage => ChordKey::sus4(P::D),
            // Every page of songs takes the same chords, in order.
            Self::SelectSong(i) => SONG_CHORDS[i % SONGS_PER_PAGE],
            _ => return None,
        })
    }

    /// A stable text id, e.g. for menu-bar items.
    pub fn id(self) -> String {
        match self {
            Self::SetHands(hands) => format!("hands:{}", hands.label()),
            Self::SelectSong(i) => format!("song:{i}"),
            Self::DrillBar(i) => format!("drill:{i}"),
            Self::SelectPlayer(i) => format!("player:{i}"),
            other => format!("{other:?}"),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        if let Some(label) = id.strip_prefix("hands:") {
            return Hands::ALL
                .into_iter()
                .find(|h| h.label() == label)
                .map(Self::SetHands);
        }
        if let Some(index) = id.strip_prefix("song:") {
            return index.parse().ok().map(Self::SelectSong);
        }
        if let Some(index) = id.strip_prefix("drill:") {
            return index.parse().ok().map(Self::DrillBar);
        }
        if let Some(index) = id.strip_prefix("player:") {
            return index.parse().ok().map(Self::SelectPlayer);
        }
        Self::PLAIN.into_iter().find(|c| c.id() == id)
    }

    /// Every command without a parameter.
    const PLAIN: [Self; 38] = [
        Self::TogglePlay,
        Self::Restart,
        Self::SeekBack,
        Self::SeekForward,
        Self::Slower,
        Self::Faster,
        Self::Play,
        Self::ToggleWait,
        Self::CycleHands,
        Self::ToggleLoop,
        Self::ExitDrill,
        Self::Inspect,
        Self::InspectEarlier,
        Self::InspectLater,
        Self::EndInspect,
        Self::ToggleMetronome,
        Self::ToggleAchievements,
        Self::ToggleSightReading,
        Self::ToggleMidiEcho,
        Self::OpenChordBook,
        Self::StartDrill,
        Self::ToggleNoteNames,
        Self::ToggleFingering,
        Self::ToggleSettings,
        Self::TogglePitches,
        Self::PreviousSong,
        Self::NextSong,
        Self::PreviousSongPage,
        Self::NextSongPage,
        Self::StartChallenge,
        Self::Listen,
        Self::OpenMenu,
        Self::OpenPlayers,
        Self::JustPlay,
        Self::LeaveJustPlay,
        Self::NewPlayer,
        Self::Back,
        Self::Quit,
    ];

    /// Commands bound to a key, for mapping key presses.
    const SHORTCUTS: [Self; 21] = [
        Self::TogglePlay,
        Self::Restart,
        Self::SeekBack,
        Self::SeekForward,
        Self::Slower,
        Self::Faster,
        Self::Play,
        Self::ToggleWait,
        Self::CycleHands,
        Self::ToggleLoop,
        Self::ToggleMetronome,
        Self::ToggleAchievements,
        Self::ToggleSightReading,
        Self::ToggleMidiEcho,
        Self::OpenChordBook,
        Self::ToggleNoteNames,
        Self::ToggleFingering,
        Self::PreviousSong,
        Self::NextSong,
        Self::StartDrill,
        Self::Back,
    ];
}

/// How many songs the start screen lists at once: one per song chord.
pub const SONGS_PER_PAGE: usize = SONG_CHORDS.len();

/// Song buttons, in order on each page: minor chords. Only the pause panel
/// (never on screen with the song list) uses minors too.
const SONG_CHORDS: [ChordKey; 8] = [
    ChordKey::minor(PitchClass::C),
    ChordKey::minor(PitchClass::G),
    ChordKey::minor(PitchClass::F),
    ChordKey::minor(PitchClass::FSharp),
    ChordKey::minor(PitchClass::CSharp),
    ChordKey::minor(PitchClass::GSharp),
    ChordKey::minor(PitchClass::DSharp),
    ChordKey::minor(PitchClass::ASharp),
];

/// Players on the players screen, in list order.
const PLAYER_CHORDS: [ChordKey; 8] = [
    ChordKey::major(PitchClass::C),
    ChordKey::major(PitchClass::G),
    ChordKey::major(PitchClass::F),
    ChordKey::major(PitchClass::D),
    ChordKey::major(PitchClass::A),
    ChordKey::major(PitchClass::E),
    ChordKey::major(PitchClass::ASharp),
    ChordKey::major(PitchClass::DSharp),
];

/// A name being typed: the computer keyboard types letters instead of
/// playing notes or triggering shortcuts.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Typing(pub Option<String>);

/// Run condition: the computer keyboard is a piano and shortcuts, not a
/// typewriter.
pub fn not_typing(typing: Res<Typing>) -> bool {
    typing.0.is_none()
}

/// Extra keys that also trigger a command.
const ALIASES: [(KeyCode, Control); 2] = [
    (KeyCode::BracketLeft, Control::Slower),
    (KeyCode::BracketRight, Control::Faster),
];

/// A clickable UI node that sends a command.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlButton(pub Control);

/// Turning input into [`Control`]s, ahead of everything that reacts to them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadControls;

pub fn plugin(app: &mut App) {
    app.add_message::<Control>()
        .init_resource::<ChordHand>()
        .init_resource::<Typing>()
        .add_systems(
            Update,
            (keyboard.run_if(not_typing), chords).in_set(ReadControls),
        )
        .add_observer(clicked);
}

/// Notes held for chord shortcuts, and whether the current chord has
/// already pressed something.
#[derive(Resource, Debug, Default)]
struct ChordHand {
    held: HeldKeys,
    fired: bool,
}

/// Playing a visible button's chord presses it, once per chord: let go of
/// every key before it can fire again. Hidden buttons (e.g. everything
/// while a song plays) never match, so chords mid-song are just notes.
fn chords(
    mut inputs: MessageReader<NoteInput>,
    buttons: Query<(&ControlButton, &InheritedVisibility)>,
    mut hand: ResMut<ChordHand>,
    mut out: MessageWriter<Control>,
) {
    let mut struck = false;
    inputs.read().for_each(|input| match input.edge {
        KeyEdge::Down => {
            hand.held.update(input);
            struck = true;
        }
        KeyEdge::Up => {
            hand.held.update(input);
        }
    });
    if hand.held.0.is_empty() {
        hand.fired = false;
    }
    if !struck || hand.fired {
        return;
    }
    let held: Vec<MidiNote> = hand.held.0.iter().copied().collect();
    let pressed = buttons
        .iter()
        .filter(|(_, visible)| visible.get())
        .map(|(button, _)| button.0)
        .find(|control| control.chord().is_some_and(|c| c.presses(&held)));
    if let Some(control) = pressed {
        info!(?control, "chord pressed a button");
        out.write(control);
        hand.fired = true;
    }
}

fn keyboard(keys: Res<ButtonInput<KeyCode>>, mut out: MessageWriter<Control>) {
    let shortcuts = Control::SHORTCUTS
        .into_iter()
        .filter_map(|c| c.shortcut().map(|k| (k, c)));
    out.write_batch(
        shortcuts
            .chain(ALIASES)
            .filter(|(key, _)| keys.just_pressed(*key))
            .map(|(_, control)| control),
    );
}

/// Clicks on a button (or anything inside it) send its command once.
fn clicked(
    mut click: On<PointerClick>,
    buttons: Query<&ControlButton>,
    mut out: MessageWriter<Control>,
) {
    if let Ok(button) = buttons.get(click.entity) {
        out.write(button.0);
        click.propagate(false);
    }
}
