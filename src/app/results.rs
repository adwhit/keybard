//! End-of-song results card and personal-best bookkeeping.

pub mod pitches;
use std::path::PathBuf;

use bevy::prelude::*;
use tracing::{info, warn};

use super::controls::Control;
use super::settings_panel::spawn_settings_panel;
use super::transport::{PlayState, Transport};
use super::widgets::button;
use super::{ActiveSong, Judge, Phase, palette};
use crate::achievements::{Achievement, Achievements, RunSummary};
use crate::performance::{Insights, Score, Timing};
use crate::practice::weakest_section;
use crate::records::{RecordKey, Records, Submission};

use super::challenge::{Attempt, Challenges, settle, spawn_success};
use super::falling::View;
use super::practice::Practice;
use super::section::LOOP_BARS;
use super::songs::SongScoped;
use super::songs::{Playlist, SongSource};
use crate::challenge::{Challenge, HISTORY, Status};
use crate::exercise::Level;
use crate::performance::{PlayMode, Speed};

/// Where personal bests live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordStore {
    /// Load from and save to this file.
    File(PathBuf),
    /// Keep bests for this run only (tests, or no data directory).
    Memory,
}

#[derive(Resource, Debug)]
pub struct Bests {
    store: RecordStore,
    pub records: Records,
}

/// Unlocked achievements and where they're kept.
#[derive(Resource, Debug)]
pub struct Unlocked {
    store: RecordStore,
    pub achievements: Achievements,
}

/// The outcome of the last finished, scored run.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct LastResult {
    pub score: Score,
    pub submission: Submission,
    /// Accuracy of each bar (`None` where nothing was yours to play).
    pub bars: Vec<Option<f32>>,
    /// 1-based first bar of the weakest stretch worth drilling.
    pub weakest: Option<u32>,
    pub insights: Insights,
    pub pitches: Vec<crate::performance::PitchRow>,
    pub new_achievements: Vec<Achievement>,
    pub challenge: ChallengeOutcome,
    pub next_level: Option<Level>,
}

/// How a finished run went against the challenge being played.
#[derive(Debug, Clone, PartialEq)]
pub enum ChallengeOutcome {
    /// No challenge taken on.
    None,
    /// Beaten; the days-in-a-row streak so far.
    Completed {
        challenge: Challenge,
        streak: u32,
    },
    NotMet,
    /// Played on other settings than it asks for.
    OffTerms,
}

/// One cell of the per-bar accuracy strip on the results card.
#[derive(Component, Debug, Clone, Copy)]
pub struct BarCell(pub usize);

#[derive(Component)]
pub struct ResultsCard;

/// The card's settings panel, below the results, shown by its Settings
/// button.
#[derive(Component)]
pub struct SettingsColumn;

/// A line of detail on the results card (coaching, unlocks, the timing
/// breakdown), folded away while the settings are open so they fit below.
#[derive(Component)]
struct ResultDetail;

/// Whether the results card shows its settings.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ResultsSettings {
    #[default]
    Hidden,
    Shown,
    Pitches,
}

impl ResultsSettings {
    pub fn is_shown(self) -> bool {
        self == Self::Shown
    }

    /// The settings column: out of the layout and, so their chords can't
    /// press them, hidden.
    fn display(self) -> (Display, Visibility) {
        match self {
            Self::Hidden | Self::Pitches => (Display::None, Visibility::Hidden),
            Self::Shown => (Display::Flex, Visibility::Inherited),
        }
    }

    /// The detail lines make way for the settings.
    fn details(self) -> (Display, Visibility) {
        match self {
            Self::Hidden => Self::Shown.display(),
            Self::Shown | Self::Pitches => Self::Hidden.display(),
        }
    }
}

/// Shown when a song finishes in Listen mode (nothing to score), so it
/// doesn't just stop: what to do next.
#[derive(Component)]
pub struct EndCard;

/// The F5 overlay listing every achievement.
#[derive(Component)]
pub struct AchievementGallery;

impl Bests {
    /// Load the bests kept in `store`.
    pub fn open(store: RecordStore) -> Self {
        let records = match &store {
            RecordStore::File(path) => Records::load(path).unwrap_or_else(|err| {
                warn!(%err, "could not load personal bests; starting fresh");
                Records::default()
            }),
            RecordStore::Memory => Records::default(),
        };
        Self { store, records }
    }
}

impl Unlocked {
    /// Load the achievements kept in `store`.
    pub fn open(store: RecordStore) -> Self {
        let achievements = match &store {
            RecordStore::File(path) => Achievements::load(path).unwrap_or_else(|err| {
                warn!(%err, "could not load achievements; starting fresh");
                Achievements::default()
            }),
            RecordStore::Memory => Achievements::default(),
        };
        Self {
            store,
            achievements,
        }
    }
}

pub fn plugin(bests: RecordStore, achievements: RecordStore) -> impl Fn(&mut App) {
    move |app: &mut App| {
        app.insert_resource(Unlocked::open(achievements.clone()))
            .insert_resource(Bests::open(bests.clone()))
            .init_resource::<ResultsSettings>()
            .add_plugins(pitches::plugin)
            .add_systems(Startup, spawn_gallery)
            .add_systems(
                Update,
                (toggle_gallery, toggle_settings).in_set(Phase::Input),
            )
            .add_systems(
                Update,
                (
                    record_finish,
                    show_card,
                    compare,
                    lay_out_settings,
                    pitches::layout,
                    show_end_card,
                    refresh_gallery,
                )
                    .chain()
                    .in_set(Phase::Present),
            );
    }
}

#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
fn record_finish(
    mut commands: Commands,
    transport: Res<Transport>,
    judge: Res<Judge>,
    song: Res<ActiveSong>,
    mut bests: ResMut<Bests>,
    mut unlocked: ResMut<Unlocked>,
    mut practice: ResMut<Practice>,
    view: Res<View>,
    attempt: Res<Attempt>,
    mut challenges: ResMut<Challenges>,
    history: super::history::Recorder,
    (player, playlist, profile, mut collection): (
        Res<super::Player>,
        Res<Playlist>,
        Res<super::players::Profile>,
        ResMut<crate::saves::Collection>,
    ),
    mut was_finished: Local<bool>,
) {
    let finished = transport.state == PlayState::Finished;
    if finished && !*was_finished && transport.mode().is_scored() {
        let score = judge.0.score().clone();
        let key = RecordKey {
            song: song.0.id(),
            mode: transport.mode(),
            hands: judge.0.hands(),
        };
        let eligible = judge.0.complete_run(&song.0);
        let submission = if eligible {
            bests.records.submit(key, &score)
        } else {
            Submission::Practice
        };
        info!(?submission, points = score.points, "song result");
        if let (Submission::NewBest { .. }, RecordStore::File(path)) = (submission, &bests.store)
            && let Err(err) = bests.records.save(path)
        {
            warn!(%err, "could not save personal bests");
        }
        let run = RunSummary {
            score: score.clone(),
            mode: transport.mode(),
            hands: judge.0.hands(),
            speed: transport.speed.get(),
            streak: practice.streak(),
            minutes_today: practice.minutes_today(),
            songs_with_bests: bests.records.song_count(),
            sight_reading: *view == View::SightReading,
        };
        let new_achievements = if eligible {
            unlocked.achievements.unlock(&run)
        } else {
            Vec::new()
        };
        if !new_achievements.is_empty() {
            info!(?new_achievements, "achievements unlocked");
            if let RecordStore::File(path) = &unlocked.store
                && let Err(err) = unlocked.achievements.save(path)
            {
                warn!(%err, "could not save achievements");
            }
        }
        let challenge = if eligible {
            settle(
                &attempt,
                &mut challenges,
                &mut practice,
                (
                    &run.score,
                    transport.mode(),
                    transport.speed,
                    judge.0.hands(),
                    *view,
                ),
            )
        } else if attempt.challenge().is_some() {
            ChallengeOutcome::OffTerms
        } else {
            ChallengeOutcome::None
        };
        if let Some(reply) =
            history.finish(&song, &judge, &transport, score.wrong, &new_achievements)
        {
            commands.insert_resource(reply);
        }
        let bars = judge.0.bar_accuracy(&song.0);
        let weakest = weakest_section(&bars, usize::from(LOOP_BARS)).map(|i| i as u32 + 1);
        let next_level = if eligible
            && (score.hits() > 0 || score.wrong > 0)
            && *player == super::Player::Human
            && transport.mode() == PlayMode::Play
            && transport.speed == Speed::FULL
            && let Some(SongSource::Study(study)) = playlist.entries().get(playlist.current())
            && song
                .0
                .notes()
                .iter()
                .all(|n| judge.0.hands().includes(n.hand))
        {
            let level = collection.record_study(*study, &score, Level::starting(&bests.records));
            collection.save(&profile.saves, &profile.player);
            Some(level)
        } else {
            None
        };
        commands.insert_resource(LastResult {
            next_level,
            score,
            submission,
            bars,
            weakest,
            insights: judge.0.insights(&song.0),
            pitches: judge.0.pitches(&song.0),
            new_achievements,
            challenge,
        });
    }
    if !finished {
        commands.remove_resource::<LastResult>();
        commands.remove_resource::<super::history::Comparison>();
    }
    *was_finished = finished;
}

fn spawn_gallery(mut commands: Commands) {
    commands.spawn((
        AchievementGallery,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(14.0),
            ..default()
        },
        TextColor(palette::HUD_TEXT),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(18.0),
            top: Val::Percent(30.0),
            padding: UiRect::all(Val::Px(14.0)),
            border: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BackgroundColor(palette::BACKGROUND.with_alpha(0.97)),
        BorderColor::all(palette::ACCENT),
        GlobalZIndex(20),
        Visibility::Hidden,
    ));
}

fn toggle_gallery(
    mut controls: MessageReader<Control>,
    mut gallery: Single<&mut Visibility, With<AchievementGallery>>,
) {
    controls
        .read()
        .filter(|c| **c == Control::ToggleAchievements)
        .for_each(|_| {
            **gallery = match **gallery {
                Visibility::Hidden => Visibility::Inherited,
                _ => Visibility::Hidden,
            };
        });
}

fn toggle_settings(mut controls: MessageReader<Control>, mut settings: ResMut<ResultsSettings>) {
    for control in controls.read() {
        let wanted = match control {
            Control::ToggleSettings => ResultsSettings::Shown,
            Control::TogglePitches => ResultsSettings::Pitches,
            _ => continue,
        };
        *settings = if *settings == wanted {
            ResultsSettings::Hidden
        } else {
            wanted
        };
    }
}

/// The settings column, not the detail lines.
type SettingsOnly = (With<SettingsColumn>, Without<ResultDetail>);
/// The detail lines, not the settings.
type DetailsOnly = (With<ResultDetail>, Without<SettingsColumn>);

fn show<F: bevy::ecs::query::QueryFilter>(
    nodes: &mut Query<(&mut Node, &mut Visibility), F>,
    (display, visibility): (Display, Visibility),
) {
    nodes.iter_mut().for_each(|(mut node, mut shown)| {
        if node.display != display {
            node.display = display;
        }
        shown.set_if_neq(visibility);
    });
}

/// Show the settings below the results, folding away the details to make
/// room, or put them away.
fn lay_out_settings(
    settings: Res<ResultsSettings>,
    mut columns: Query<(&mut Node, &mut Visibility), SettingsOnly>,
    mut details: Query<(&mut Node, &mut Visibility), DetailsOnly>,
) {
    show(&mut columns, settings.display());
    show(&mut details, settings.details());
}

fn refresh_gallery(
    unlocked: Res<Unlocked>,
    challenges: Res<Challenges>,
    mut gallery: Single<(&mut Text, &Visibility), With<AchievementGallery>>,
) {
    let (text, visibility) = &mut *gallery;
    if **visibility != Visibility::Hidden {
        let recent: Vec<String> = challenges
            .log
            .recent()
            .map(|e| {
                let mark = match e.status {
                    Status::Done => "[x]",
                    Status::Lapsed | Status::Open => "[ ]",
                };
                format!("{mark} {}", e.challenge.describe())
            })
            .collect();
        let history = if recent.is_empty() {
            "No challenges finished yet.".to_owned()
        } else {
            recent.join("\n")
        };
        let wanted = format!(
            "{}\n\nLast {HISTORY} challenges (newest first):\n{history}",
            unlocked.achievements.gallery()
        );
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}

fn show_card(
    mut commands: Commands,
    result: Option<Res<LastResult>>,
    cards: Query<Entity, With<ResultsCard>>,
    transport: Res<Transport>,
    practice: Res<Practice>,
    unlocked: Res<Unlocked>,
    mut settings: ResMut<ResultsSettings>,
) {
    let Some(result) = result else {
        cards.iter().for_each(|e| commands.entity(e).despawn());
        return;
    };
    if result.is_added() && transport.state == PlayState::Finished {
        cards.iter().for_each(|e| commands.entity(e).despawn());
        // Each new card starts with its settings put away.
        settings.set_if_neq(ResultsSettings::Hidden);
        match &result.challenge {
            // A beaten challenge gets its own card.
            ChallengeOutcome::Completed { challenge, streak } => {
                spawn_success(&mut commands, challenge, *streak, &result.score);
            }
            _ => spawn_card(&mut commands, &result, &practice, &unlocked),
        }
    }
}

fn show_end_card(
    mut commands: Commands,
    cards: Query<Entity, With<EndCard>>,
    transport: Res<Transport>,
    song: Res<ActiveSong>,
    result: Option<Res<LastResult>>,
) {
    // A scored finish has the results card instead, even if the mode has
    // since been changed from its settings.
    let wanted = transport.state == PlayState::Finished && result.is_none();
    match (wanted, cards.is_empty()) {
        (true, true) => {
            commands
                .spawn((
                    SongScoped,
                    EndCard,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(25.0),
                        right: Val::Percent(25.0),
                        top: Val::Percent(30.0),
                        padding: UiRect::all(Val::Px(20.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(8.0),
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(palette::BACKGROUND),
                    BorderColor::all(palette::ACCENT),
                    GlobalZIndex(10),
                ))
                .with_children(|card| {
                    card.spawn(text("THE END", 40.0, palette::timing(Timing::Great)));
                    card.spawn(text(song.0.title.clone(), 18.0, palette::HUD_TEXT));
                    card.spawn(text(
                        "Your turn? Play it and see how you score.",
                        14.0,
                        palette::HUD_DIM,
                    ));
                    card.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        margin: UiRect::top(Val::Px(8.0)),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn(button(Control::Play, "Play it", 16.0));
                        row.spawn(button(Control::Listen, "Listen again", 16.0));
                        row.spawn(button(Control::OpenMenu, "Start screen", 16.0));
                    });
                });
        }
        (false, false) => cards.iter().for_each(|e| commands.entity(e).despawn()),
        _ => {}
    }
}

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        // Headings and big numbers in bold, the rest regular.
        if size >= 20.0 {
            super::fonts::bold(size)
        } else {
            super::fonts::regular(size)
        },
        TextColor(color),
    )
}

fn spawn_card(
    commands: &mut Commands,
    result: &LastResult,
    practice: &Practice,
    unlocked: &Unlocked,
) {
    let grade_color = result
        .score
        .grade()
        .map_or(palette::HUD_DIM, palette::grade);
    commands
        .spawn((
            SongScoped,
            ResultsCard,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(25.0),
                right: Val::Percent(25.0),
                // Near the top: the notation above is empty once the song ends.
                top: Val::Percent(3.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(14.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(palette::BACKGROUND),
            BorderColor::all(grade_color),
            GlobalZIndex(10),
        ))
        .with_children(|card| {
            card.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|column| spawn_results(column, result, practice, unlocked));
            spawn_settings_panel(card, Display::None).insert((SettingsColumn, Visibility::Hidden));
        });
}

/// A line of detail: folded away while the settings are open.
fn detail(card: &mut ChildSpawnerCommands, bundle: impl Bundle) {
    card.spawn((ResultDetail, bundle));
}

/// The grade, score and advice: the card's main column.
fn spawn_results(
    card: &mut ChildSpawnerCommands,
    result: &LastResult,
    practice: &Practice,
    unlocked: &Unlocked,
) {
    let score = &result.score;
    let grade = score.grade();
    let (grade_label, grade_color) =
        grade.map_or(("-", palette::HUD_DIM), |g| (g.label(), palette::grade(g)));
    let accuracy = score
        .accuracy()
        .map_or_else(|| "-".to_owned(), |a| format!("{:.1}% accuracy", a * 100.0));
    let banner = match (result.submission, score.is_full_combo()) {
        (Submission::Practice, _) => "PRACTICE · score not saved".to_owned(),
        _ if score.hits() == 0 => "Keep practising!".to_owned(),
        (Submission::NewBest { previous: Some(p) }, _) => {
            format!("NEW BEST!  +{}", score.points.saturating_sub(p.points))
        }
        (Submission::NewBest { previous: None }, _) => "FIRST CLEAR!".to_owned(),
        (Submission::NotBest { best }, _) => format!("best {}", best.points),
        (Submission::Unscored, _) => String::new(),
    };
    let full_combo = if result.submission != Submission::Practice && score.is_full_combo() {
        "FULL COMBO"
    } else {
        ""
    };
    let tiers = Timing::ALL
        .iter()
        .map(|t| format!("{} {}", t.label(), score.count(*t)))
        .chain([
            format!("MISS {}", score.missed),
            format!("WRONG {}", score.wrong),
        ])
        .collect::<Vec<_>>()
        .join("   ");
    card.spawn(text(grade_label, 64.0, grade_color));
    pitches::spawn(card);
    detail(
        card,
        text(full_combo, 18.0, palette::timing(Timing::Perfect)),
    );
    if let Some(level) = result.next_level {
        detail(
            card,
            text(
                format!("Next exercise · {} · {} bpm", level.label(), level.bpm()),
                14.,
                palette::ACCENT,
            ),
        );
    }
    match result.challenge {
        ChallengeOutcome::NotMet => detail(
            card,
            text(
                "Challenge not beaten yet  ·  Play again to retry",
                14.0,
                palette::FIRE,
            ),
        ),
        ChallengeOutcome::OffTerms => detail(
            card,
            text(
                "Challenge not counted: played on other settings",
                13.0,
                palette::HUD_DIM,
            ),
        ),
        ChallengeOutcome::None | ChallengeOutcome::Completed { .. } => {}
    }
    card.spawn(text(format!("{}", score.points), 36.0, palette::HUD_TEXT));
    card.spawn(text(banner, 18.0, palette::timing(Timing::Great)));
    card.spawn(text(
        format!("{accuracy}  ·  max combo {}", score.max_combo),
        15.0,
        palette::HUD_TEXT,
    ));
    detail(card, text(tiers, 13.0, palette::HUD_DIM));
    detail(card, (ChangeLine, text("", 13.0, palette::ACCENT)));
    card.spawn((
        ResultDetail,
        Node {
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(2.0),
            margin: UiRect::vertical(Val::Px(4.0)),
            ..default()
        },
    ))
    .with_children(|strip| {
        // Keep the overview bounded. Each group links to its weakest bar.
        let group = result.bars.len().div_ceil(36).max(1);
        result
            .bars
            .chunks(group)
            .enumerate()
            .for_each(|(chunk, values)| {
                let (offset, accuracy) = values
                    .iter()
                    .copied()
                    .enumerate()
                    .filter_map(|(i, a)| Some((i, a?)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or((0, None), |(i, a)| (i, Some(a)));
                let i = chunk * group + offset;
                strip.spawn((
                    BarCell(i),
                    Node {
                        width: Val::Px(10.0),
                        height: Val::Px(14.0),
                        ..default()
                    },
                    BackgroundColor(palette::bar_accuracy(accuracy)),
                ));
            });
    });
    let advice = match result.weakest {
        Some(first) => format!(
            "Weakest: bars {first}-{}  ·  F3 to drill them",
            (first + u32::from(LOOP_BARS) - 1).min(result.bars.len() as u32)
        ),
        None if result.bars.iter().all(Option::is_none) => "No bars judged".to_owned(),
        None => "All judged bars perfect!".to_owned(),
    };
    detail(card, text(advice, 14.0, palette::HUD_TEXT));
    result.insights.summary().into_iter().for_each(|line| {
        detail(card, text(line, 13.0, palette::timing(Timing::Great)));
    });
    detail(
        card,
        text(
            format!(
                "{} · {} min practised today",
                practice.streak_label(),
                practice.minutes_today()
            ),
            13.0,
            palette::FIRE,
        ),
    );
    result.new_achievements.iter().for_each(|a| {
        detail(
            card,
            text(
                format!("UNLOCKED  {}  -  {}", a.title(), a.description()),
                14.0,
                palette::ACCENT,
            ),
        );
    });
    detail(
        card,
        text(
            format!(
                "Achievements {}/{}",
                unlocked.achievements.count(),
                Achievement::ALL.len()
            ),
            12.0,
            palette::HUD_DIM,
        ),
    );
    card.spawn(Node {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        justify_content: JustifyContent::Center,
        column_gap: Val::Px(10.0),
        row_gap: Val::Px(12.0),
        margin: UiRect::top(Val::Px(8.0)),
        ..default()
    })
    .with_children(|row| {
        row.spawn(button(Control::Play, "Play again", 16.0));
        row.spawn(button(Control::Listen, "Listen", 16.0));
        if result.weakest.is_some() {
            row.spawn(button(Control::ToggleLoop, "Drill weakest bars", 16.0));
        }
        // No "Next song": it was too easy to hit by mistake. PgDn and the
        // pause panel still move on.
        row.spawn(button(Control::OpenMenu, "Start screen", 16.0));
        row.spawn(button(Control::TogglePitches, "Pitches", 15.0));
        row.spawn(button(Control::ToggleSettings, "Settings", 15.0));
    });
    card.spawn(text(
        "Play a button's chord to press it | Space plays again | Esc start screen",
        12.0,
        palette::HUD_DIM,
    ));
}

#[derive(Component)]
struct ChangeLine;

fn compare(
    mut commands: Commands,
    reply: Option<Res<super::history::Comparison>>,
    mut line: Query<&mut Text, With<ChangeLine>>,
) {
    let Some(reply) = reply else { return };
    let row = match reply.0.try_recv() {
        Ok(row) => Some(row),
        Err(crossbeam_channel::TryRecvError::Empty) => return,
        Err(crossbeam_channel::TryRecvError::Disconnected) => None,
    };
    commands.remove_resource::<super::history::Comparison>();
    if let Some(row) = row
        && let (Some(accuracy), Some(missed)) = (row.previous_accuracy, row.previous_missed)
        && let Ok(mut text) = line.single_mut()
    {
        let timing = row
            .error_ms
            .zip(row.previous_error_ms)
            .map_or_else(String::new, |(now, previous)| {
                format!(" · {:+.1} ms mean absolute error", now - previous)
            });
        text.0 = format!(
            "Previous take  ·  {:+.1} pp accuracy  ·  {:+} misses{timing}",
            100. * (row.accuracy - accuracy),
            row.missed - missed
        );
    }
}
