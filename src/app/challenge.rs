//! Challenges in the app: the dare on the start screen, the run that
//! takes it on, and the card that celebrates beating it.
//!
//! Taking a challenge is a little mode of its own, like a drill: it sets
//! the song, speed, hands and view it asks for (with Wait off), and puts
//! your own settings aside. They come back however the attempt ends:
//! beating it, the start screen, or another song.

use std::fs;

use bevy::prelude::*;
use tracing::{info, warn};

use super::controls::{Control, ControlButton, ReadControls};
use super::falling::View;
use super::menu::{ChallengeSlot, Screen};
use super::practice::Practice;
use super::results::{Bests, ChallengeOutcome, LastResult, RecordStore, ResultsCard};
use super::songs::{self, Playlist, SongScoped, SongSource};
use super::transport::Transport;
use super::widgets::{button, label_text};
use super::{Judge, Phase, palette};
use crate::challenge::{Challenge, ChallengeLog, Guide, HISTORY, Status, Try, Verdict, skill};
use crate::performance::{Hands, PlayMode, Score, Speed, Wait};
use crate::records::RecordKey;

/// The challenge log and where it's kept.
#[derive(Resource, Debug)]
pub struct Challenges {
    store: RecordStore,
    pub log: ChallengeLog,
}

impl Challenges {
    pub fn open(store: RecordStore) -> Self {
        let log = match &store {
            RecordStore::File(path) => fs::read_to_string(path)
                .map(|text| ChallengeLog::from_text(&text))
                .unwrap_or_default(),
            RecordStore::Memory => ChallengeLog::default(),
        };
        Self { store, log }
    }

    fn save(&self) {
        if let RecordStore::File(path) = &self.store
            && let Err(err) = crate::saves::write_atomic(path, &self.log.to_text())
        {
            warn!(%err, "could not save challenges");
        }
    }
}

/// The settings a challenge puts aside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Yours {
    pub speed: Speed,
    pub hands: Hands,
    pub wait: Wait,
    pub view: View,
}

#[derive(Debug, Clone, PartialEq)]
struct Taking {
    challenge: Challenge,
    yours: Yours,
}

/// The challenge being played, if any.
#[derive(Resource, Debug, Default)]
pub struct Attempt(Option<Taking>);

impl Attempt {
    pub fn challenge(&self) -> Option<&Challenge> {
        self.0.as_ref().map(|t| &t.challenge)
    }

    /// Your own settings, put aside while a challenge is played.
    pub fn yours(&self) -> Option<Yours> {
        self.0.as_ref().map(|t| t.yours)
    }
}

fn guide(view: View) -> Guide {
    match view {
        View::Bars => Guide::Bars,
        View::SightReading => Guide::StaffOnly,
    }
}

/// Judge a finished run against the challenge being played, recording a
/// win (and the day's challenge streak).
pub(super) fn settle(
    attempt: &Attempt,
    challenges: &mut Challenges,
    practice: &mut Practice,
    run: (&Score, PlayMode, Speed, Hands, View),
) -> ChallengeOutcome {
    let Some(challenge) = attempt.challenge() else {
        return ChallengeOutcome::None;
    };
    let (score, mode, speed, hands, view) = run;
    let verdict = challenge.judge(&Try {
        score,
        mode,
        speed,
        hands,
        guide: guide(view),
    });
    info!(?verdict, challenge = %challenge.describe(), "challenge run");
    match verdict {
        Verdict::Met => {
            challenges.log.complete();
            challenges.save();
            let today = practice.today;
            practice.log.complete_challenge(today);
            practice.persist();
            ChallengeOutcome::Completed {
                challenge: challenge.clone(),
                streak: practice.log.challenge_streak(today),
            }
        }
        Verdict::NotMet => ChallengeOutcome::NotMet,
        Verdict::OffTerms => ChallengeOutcome::OffTerms,
    }
}

/// One square per remembered challenge, newest first.
#[derive(Component)]
struct HistoryDot(usize);

/// "3 of the last 10 beaten".
#[derive(Component)]
struct HistoryTally;

pub fn plugin(store: RecordStore) -> impl Fn(&mut App) {
    move |app: &mut App| {
        app.insert_resource(Challenges::open(store.clone()))
            .init_resource::<Attempt>()
            .add_systems(PostStartup, fill_slot)
            .add_systems(Update, begin.after(ReadControls).before(songs::switch))
            .add_systems(Update, offer.in_set(Phase::Simulate))
            .add_systems(Update, (end, show_offer).in_set(Phase::Present));
    }
}

/// Keep a challenge on offer, matched to how you play now.
fn offer(
    titles: Res<songs::Titles>,
    playlist: Res<Playlist>,
    screen: Res<Screen>,
    bests: Res<Bests>,
    practice: Res<Practice>,
    mut challenges: ResMut<Challenges>,
) {
    if *screen != Screen::Menu {
        return;
    }
    let level = skill(
        |song, hands| {
            let index = playlist
                .entries()
                .iter()
                .position(|s| *s == SongSource::Builtin(song))?;

            bests
                .records
                .best(&RecordKey {
                    song: titles.0.get(index)?.id?,
                    mode: PlayMode::Play,
                    hands,
                })
                .map(|b| b.accuracy)
        },
        &challenges.log.statuses(),
    );
    let before = challenges.log.current().cloned();
    let now = challenges.log.refresh(practice.today, level).clone();
    if before.as_ref() != Some(&now) {
        info!(skill = level, challenge = %now.describe(), "new challenge");
        challenges.save();
    }
}

/// The challenge button: straight into the song, set up as it asks.
#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
fn begin(
    mut controls: MessageReader<Control>,
    mut commands: Commands,
    screen: Res<Screen>,
    challenges: Res<Challenges>,
    playlist: Res<Playlist>,
    mut attempt: ResMut<Attempt>,
    mut transport: ResMut<Transport>,
    mut judge: ResMut<Judge>,
    mut view: ResMut<View>,
) {
    let asked = controls.read().any(|c| *c == Control::StartChallenge);
    if !asked || *screen != Screen::Menu {
        return;
    }
    let Some(challenge) = challenges.log.current().cloned() else {
        return;
    };
    let Some(index) = playlist
        .entries()
        .iter()
        .position(|s| *s == SongSource::Builtin(challenge.song))
    else {
        warn!(song = ?challenge.song, "challenge song isn't in the playlist");
        return;
    };
    let yours = attempt.yours().unwrap_or(Yours {
        speed: transport.speed,
        hands: judge.0.hands(),
        wait: transport.wait,
        view: *view,
    });
    transport.speed = challenge.speed;
    transport.wait = Wait::Off;
    judge.0.set_hands(challenge.hands);
    *view = match challenge.guide {
        Guide::Bars => View::Bars,
        Guide::StaffOnly => View::SightReading,
    };
    info!(challenge = %challenge.describe(), "taking on the challenge");
    attempt.0 = Some(Taking { challenge, yours });
    // Next in line: the song (switching first), then Play.
    commands.write_message(Control::SelectSong(index));
    commands.write_message(Control::Play);
}

/// Give back your settings once the attempt is over: beaten, or left for
/// the start screen or another song.
fn end(
    screen: Res<Screen>,
    playlist: Res<Playlist>,
    result: Option<Res<LastResult>>,
    mut attempt: ResMut<Attempt>,
    mut transport: ResMut<Transport>,
    mut judge: ResMut<Judge>,
    mut view: ResMut<View>,
) {
    let Some(taking) = attempt.0.as_ref() else {
        return;
    };
    let beaten = result
        .as_deref()
        .is_some_and(|r| matches!(r.challenge, ChallengeOutcome::Completed { .. }));
    let left = *screen != Screen::Song
        || playlist.entries().get(playlist.current())
            != Some(&SongSource::Builtin(taking.challenge.song));
    if !(beaten || left) {
        return;
    }
    let yours = taking.yours;
    transport.speed = yours.speed;
    transport.wait = yours.wait;
    judge.0.set_hands(yours.hands);
    *view = yours.view;
    attempt.0 = None;
    info!(beaten, "challenge attempt over; your settings are back");
}

/// The challenge on the start screen: the button, and under it a square
/// for each of the last challenges and how many were beaten.
fn fill_slot(mut commands: Commands, slot: Single<Entity, With<ChallengeSlot>>) {
    commands.entity(*slot).with_children(|slot| {
        slot.spawn(button(Control::StartChallenge, "", 15.0));
        slot.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(3.0),
            ..default()
        })
        .with_children(|record| {
            (0..HISTORY).for_each(|i| {
                record.spawn((
                    HistoryDot(i),
                    Node {
                        width: Val::Px(9.0),
                        height: Val::Px(9.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(palette::BUTTON_BORDER),
                    BackgroundColor(Color::NONE),
                ));
            });
            record.spawn((
                HistoryTally,
                label_text("", 12.0),
                Node {
                    margin: UiRect::left(Val::Px(8.0)),
                    ..default()
                },
            ));
        });
    });
}

fn dot_color(status: Option<Status>) -> Color {
    match status {
        Some(Status::Done) => palette::FIRE,
        Some(Status::Lapsed) => palette::HUD_DIM.with_alpha(0.5),
        Some(Status::Open) | None => Color::NONE,
    }
}

fn show_offer(
    screen: Res<Screen>,
    challenges: Res<Challenges>,
    practice: Res<Practice>,
    buttons: Query<(&ControlButton, &Children)>,
    mut texts: Query<&mut Text, Without<HistoryTally>>,
    mut tally: Single<&mut Text, With<HistoryTally>>,
    mut dots: Query<(&HistoryDot, &mut BackgroundColor)>,
) {
    if *screen != Screen::Menu {
        return;
    }
    let Some(challenge) = challenges.log.current() else {
        return;
    };
    buttons
        .iter()
        .filter(|(b, _)| b.0 == Control::StartChallenge)
        .flat_map(|(_, children)| children.iter())
        .for_each(|child| {
            if let Ok(mut text) = texts.get_mut(child) {
                let wanted = format!("CHALLENGE: {}", challenge.describe());
                if text.0 != wanted {
                    text.0 = wanted;
                }
            }
        });
    let recent: Vec<Status> = challenges.log.recent().map(|e| e.status).collect();
    dots.iter_mut().for_each(|(dot, mut color)| {
        let wanted = dot_color(recent.get(dot.0).copied());
        if color.0 != wanted {
            color.0 = wanted;
        }
    });
    let beaten = recent.iter().filter(|s| **s == Status::Done).count();
    let streak = practice.log.challenge_streak(practice.today);
    let level = challenge.song.difficulty();
    let record = match (recent.len(), streak) {
        (0, _) => "beat it to start your record".to_owned(),
        (n, 0 | 1) => format!("{beaten} of the last {n} beaten"),
        (n, days) => format!("{beaten} of the last {n} beaten  ·  {days}-day streak"),
    };
    let wanted = format!("song difficulty {level}  ·  {record}");
    if tally.0 != wanted {
        tally.0 = wanted;
    }
}

/// The card for a beaten challenge, in place of the results card: what
/// you did, and two ways on.
pub(super) fn spawn_success(
    commands: &mut Commands,
    challenge: &Challenge,
    streak: u32,
    score: &Score,
) {
    let accuracy = score
        .accuracy()
        .map_or_else(String::new, |a| format!("{:.1}% accuracy", a * 100.0));
    let streak_line = match streak {
        0 | 1 => String::new(),
        days => format!("{days}-day challenge streak"),
    };
    commands
        .spawn((
            SongScoped,
            ResultsCard,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(20.0),
                right: Val::Percent(20.0),
                top: Val::Percent(12.0),
                padding: UiRect::all(Val::Px(24.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(14.0),
                border: UiRect::all(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(palette::BACKGROUND),
            BorderColor::all(palette::FIRE),
            GlobalZIndex(10),
        ))
        .with_children(|card| {
            card.spawn((
                Text::new("CHALLENGE COMPLETE!"),
                super::fonts::bold(40.0),
                TextColor(palette::FIRE),
            ));
            card.spawn((
                Text::new(challenge.describe()),
                super::fonts::bold(18.0),
                TextColor(palette::HUD_TEXT),
                TextLayout::justify(Justify::Center),
            ));
            card.spawn(label_text(
                format!("{accuracy}  ·  {} points", score.points),
                15.0,
            ));
            card.spawn((
                Text::new(streak_line),
                super::fonts::regular(15.0),
                TextColor(palette::FIRE),
            ));
            card.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(16.0),
                margin: UiRect::top(Val::Px(8.0)),
                ..default()
            })
            .with_children(|row| {
                row.spawn(button(Control::Play, "Keep playing", 20.0));
                row.spawn(button(Control::OpenMenu, "Start screen", 20.0));
            });
        });
}
