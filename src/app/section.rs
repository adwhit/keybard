//! Looping a few bars for focused practice (F3).

use bevy::prelude::*;
use bevy::sprite::Anchor;
use tracing::info;

use super::controls::Control;
use super::effects::{Emphasis, popup};
use super::menu::Screen;
use super::notation::PanelRoot;
use super::results::LastResult;
use super::transport::{PlayState, Transport, advance, controls};
use super::{ActiveSong, Judge, Phase, palette};
use crate::layout;
use crate::performance::{Hands, PlayMode, Score, Speed, Timing};
use crate::practice::{DRILL_START_SPEED, LoopRegion, trainer_speed};
use crate::song::{Seconds, Song};

/// How many bars F3 loops.
pub const LOOP_BARS: u8 = 4;

/// How one pass through the loop went (scored modes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassResult {
    pub hits: usize,
    pub missed: usize,
    pub wrong: usize,
}

impl PassResult {
    fn between(before: &Score, after: &Score) -> Self {
        Self {
            hits: after.hits() - before.hits(),
            missed: after.missed - before.missed,
            wrong: after.wrong - before.wrong,
        }
    }

    pub fn is_clean(self) -> bool {
        self.missed == 0 && self.wrong == 0 && self.hits > 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Looping {
    pub region: LoopRegion,
    /// Completed passes.
    pub passes: u32,
    /// Passes with no misses or wrong notes.
    pub clean_passes: u32,
    pub last_pass: Option<PassResult>,
    /// Score when the current pass started, to measure it.
    baseline: Score,
    /// Finish playing the remainder, then start the first eligible pass.
    pub(super) partial: bool,
    training: Training,
}

#[derive(Debug, Clone, PartialEq)]
enum Training {
    Lesson,
    Speed,
    Build { goal: Seconds, qualified: bool },
    Hands { stage: Hands, qualified: bool },
}

/// Extend through the next bar containing a playable onset. Include any
/// trailing rests in the last step so silent bars never stall progression.
fn next_end(song: &Song, from: Seconds, goal: Seconds, hands: Hands) -> Option<Seconds> {
    let notes = song.notes();
    let first = notes.partition_point(|n| n.start < from);
    let mut playable = notes[first..]
        .iter()
        .take_while(|n| n.start < goal)
        .filter(|n| hands.includes(n.hand));
    let next = playable.next()?;
    let boundary = song.bar_start(song.bar_index(next.start) + 1);
    Some(if playable.any(|n| n.start >= boundary) {
        boundary
    } else {
        goal
    })
}

impl Looping {
    pub fn lesson(region: LoopRegion) -> Self {
        Self {
            training: Training::Lesson,
            ..Self::new(region)
        }
    }

    pub fn is_lesson(&self) -> bool {
        self.training == Training::Lesson
    }

    pub fn build(song: &Song, selection: LoopRegion, hands: Hands) -> Option<Self> {
        let end = next_end(song, selection.start, selection.end, hands)?;
        let mut looping = Self::new(LoopRegion {
            start: selection.start,
            end,
        });
        if end < selection.end {
            looping.training = Training::Build {
                goal: selection.end,
                qualified: false,
            };
        }
        Some(looping)
    }

    pub fn graduated(song: &Song, region: LoopRegion) -> Option<Self> {
        for hands in [Hands::Right, Hands::Left] {
            next_end(song, region.start, region.end, hands)?;
        }
        Some(Self {
            training: Training::Hands {
                stage: Hands::Right,
                qualified: false,
            },
            ..Self::new(region)
        })
    }

    pub fn training_hands(&self) -> Option<Hands> {
        match self.training {
            Training::Hands { stage, .. } => Some(stage),
            _ => None,
        }
    }

    pub fn build_progress(&self) -> Option<bool> {
        match self.training {
            Training::Lesson
            | Training::Speed
            | Training::Hands {
                stage: Hands::Both, ..
            } => None,
            Training::Hands { qualified, .. } => Some(qualified),
            Training::Build { qualified, .. } => Some(qualified),
        }
    }

    fn train(&mut self, song: &Song, hands: Hands, clean: bool, speed: Speed) -> Speed {
        match &mut self.training {
            Training::Lesson => speed,
            Training::Speed
            | Training::Hands {
                stage: Hands::Both, ..
            } => Speed::new(trainer_speed(speed.get(), clean)),
            Training::Hands { stage, qualified } => {
                if clean && *qualified {
                    *stage = stage.next();
                    *qualified = false;
                } else {
                    *qualified = clean;
                }
                speed
            }
            Training::Build { goal, qualified } => {
                if clean && *qualified {
                    self.region.end =
                        next_end(song, self.region.end, *goal, hands).unwrap_or(*goal);
                    *qualified = false;
                    if self.region.end >= *goal {
                        self.training = Training::Speed;
                    }
                } else {
                    *qualified = clean;
                }
                speed
            }
        }
    }

    pub fn new(region: LoopRegion) -> Self {
        Self {
            region,
            passes: 0,
            clean_passes: 0,
            last_pass: None,
            baseline: Score::default(),
            partial: false,
            training: Training::Speed,
        }
    }

    /// Loop `LOOP_BARS` bars starting at 1-based `bar`.
    pub fn from_bar(song: &Song, bar: u32) -> Self {
        let time = song.bar_start(bar.saturating_sub(1) as usize);
        Self::new(LoopRegion::around(song, time, LOOP_BARS))
    }
}

/// A drill: a few bars looped, as a little mode of its own. Its speed is
/// its own too (the trainer steps it up), and ending the drill, however it
/// ends, hands back the speed you had before it.
#[derive(Debug, Clone, PartialEq)]
struct Drilling {
    looping: Looping,
    /// Your speed setting from before the drill, to go back to.
    your_speed: Speed,
}

#[derive(Resource, Debug, Default)]
pub struct SectionLoop(Option<Drilling>);

impl SectionLoop {
    pub fn looping(&self) -> Option<&Looping> {
        self.0.as_ref().map(|d| &d.looping)
    }

    pub fn is_drilling(&self) -> bool {
        self.0.is_some()
    }

    /// Whether a run shows a score: drilled bars don't. A drill is for
    /// getting the notes right, and points, combos and streak glow only
    /// distract; each pass's hits, misses and wrong notes are its tally.
    pub fn keeps_score(&self, mode: PlayMode) -> bool {
        mode.is_scored() && !self.is_drilling()
    }

    /// Start drilling `looping` at `speed`, putting your own speed aside.
    pub fn start(&mut self, looping: Looping, transport: &mut Transport, speed: Speed) {
        let your_speed = self.your_speed(transport);
        transport.speed = speed;
        self.0 = Some(Drilling {
            looping,
            your_speed,
        });
    }

    /// End the drill, if there is one, and give back your speed.
    pub fn stop(&mut self, transport: &mut Transport) {
        if let Some(drilling) = self.0.take() {
            transport.speed = drilling.your_speed;
            info!(speed = transport.speed.get(), "drill over");
        }
    }

    /// Your speed setting: during a drill, the one it will give back.
    pub fn your_speed(&self, transport: &Transport) -> Speed {
        self.0.as_ref().map_or(transport.speed, |d| d.your_speed)
    }
}

/// Highlight of the looped section on the progress strip.
#[derive(Component)]
struct LoopHighlight;

pub fn plugin(app: &mut App) {
    app.init_resource::<SectionLoop>()
        .add_systems(Startup, spawn_highlight)
        .add_systems(
            Update,
            (
                (steer, sync_focus)
                    .chain()
                    .in_set(Phase::Simulate)
                    .after(controls)
                    .before(advance),
                wrap.in_set(Phase::Simulate).after(advance),
                show_highlight.in_set(Phase::Present),
            ),
        );
}

/// Start, restart and end drills. A drill ends however you leave it: F3,
/// Exit drill on the pause panel, or the start screen.
pub(super) fn steer(
    mut controls: MessageReader<Control>,
    mut section: ResMut<SectionLoop>,
    mut transport: ResMut<Transport>,
    song: Res<ActiveSong>,
    mut judge: ResMut<Judge>,
    screen: Res<Screen>,
    result: Option<Res<LastResult>>,
) {
    if *screen != Screen::Song {
        section.stop(&mut transport);
    }
    controls.read().for_each(|control| {
        if matches!(
            control,
            Control::Restart
                | Control::ToggleWait
                | Control::Slower
                | Control::Faster
                | Control::SetHands(_)
                | Control::CycleHands
        ) && let Some(drill) = section.0.as_mut()
        {
            let looping = &mut drill.looping;
            if let Training::Build { qualified, .. } | Training::Hands { qualified, .. } =
                &mut looping.training
            {
                *qualified = false;
            }
            if transport.time > looping.region.start
                || judge.0.score().judged() > looping.baseline.judged()
            {
                looping.partial = true;
            }
        }
        match *control {
            Control::SetHands(_) | Control::CycleHands
                if section
                    .looping()
                    .is_some_and(|l| !matches!(l.training, Training::Speed)) =>
            {
                section.stop(&mut transport);
            }
            Control::DrillBar(index)
                if *screen == Screen::Song
                    && transport.state == PlayState::Finished
                    && result
                        .as_ref()
                        .is_some_and(|r| r.bars.get(index).is_some_and(Option::is_some)) =>
            {
                drill(
                    &mut section,
                    &mut transport,
                    &song,
                    &mut judge,
                    index as u32 + 1,
                );
            }
            Control::ToggleLoop => toggle(
                &mut section,
                &mut transport,
                &song,
                &mut judge,
                result.as_deref(),
            ),
            // Navigation abandons a partial pass. Never count a jumped-over
            // passage as clean or reuse its score for the next pass.
            Control::ExitDrill
            | Control::SeekBack
            | Control::SeekForward
            | Control::InspectEarlier
            | Control::InspectLater => section.stop(&mut transport),
            // The transport has gone back to the top; a drill goes back to its
            // lead-in instead, and the pass starts over.
            Control::Restart => {
                if let Some(drilling) = section.0.as_mut() {
                    judge.0.reset(&song.0);
                    transport.time = drilling.looping.region.start + transport.start;
                    judge.0.seek(&song.0, transport.time);
                    drilling.looping.baseline = judge.0.score().clone();
                    drilling.looping.partial = false;
                    info!("restarted the drill");
                }
            }
            _ => {}
        }
    });
}

fn drill(
    section: &mut SectionLoop,
    transport: &mut Transport,
    song: &ActiveSong,
    judge: &mut Judge,
    bar: u32,
) {
    let looping = Looping::from_bar(&song.0, bar);
    judge.0.reset(&song.0);
    transport.time = looping.region.start + transport.start;
    judge.0.seek(&song.0, transport.time);
    transport.state = PlayState::Playing;
    info!(bar, "drilling from results");
    section.start(looping, transport, Speed::new(DRILL_START_SPEED));
}

fn toggle(
    section: &mut SectionLoop,
    transport: &mut Transport,
    song: &ActiveSong,
    judge: &mut Judge,
    result: Option<&LastResult>,
) {
    // From the results card, F3 drills the weakest stretch.
    let weakest = result
        .filter(|_| transport.state == PlayState::Finished)
        .and_then(|r| r.weakest);
    if let Some(bar) = weakest {
        drill(section, transport, song, judge, bar);
        return;
    }
    if section.is_drilling() {
        section.stop(transport);
        return;
    }
    let region = LoopRegion::around(&song.0, transport.time, LOOP_BARS);
    info!(?region, "looping section");
    let looping = Looping {
        partial: transport.time > region.start || judge.0.started_in(&song.0, region),
        baseline: judge.0.score().clone(),
        ..Looping::new(region)
    };
    let speed = transport.speed;
    section.start(looping, transport, speed);
}

/// While a section loops, only its notes are the player's; the computer
/// plays the warm-up before it and anything after it.
fn sync_focus(section: Res<SectionLoop>, mut judge: ResMut<Judge>) {
    judge
        .0
        .set_training_hands(section.looping().and_then(Looping::training_hands));
    let wanted = section.looping().map(|looping| looping.region);
    if judge.0.focus() != wanted {
        judge.0.set_focus(wanted);
    }
}

fn wrap(
    history: super::history::Recorder,
    mut commands: Commands,
    mut section: ResMut<SectionLoop>,
    mut transport: ResMut<Transport>,
    song: Res<ActiveSong>,
    mut judge: ResMut<Judge>,
) {
    let Some(looping) = section.0.as_mut().map(|d| &mut d.looping) else {
        return;
    };
    if transport.state != PlayState::Playing {
        return;
    }
    // Rewind as far as a normal start, so the notes fall into view again.
    let lead = Seconds(-transport.start.0);
    let Some(rewind) = looping.region.wrap(transport.time, lead) else {
        return;
    };
    // A short final note can still be inside its real-time late window.
    // Let the judge resolve it before taking a snapshot and rearming notes.
    if transport.mode() == PlayMode::Play && judge.0.has_pending_in(&song.0, looping.region) {
        return;
    }
    let score = judge.0.score().clone();
    let pass = PassResult::between(&looping.baseline, &score);
    looping.baseline = score;
    let complete = !std::mem::take(&mut looping.partial);
    if complete {
        let _ = history.finish(&song, &judge, &transport, pass.wrong, &[]);
        looping.passes += 1;
        looping.clean_passes += u32::from(pass.is_clean());
        looping.last_pass = Some(pass);
    }
    if complete && transport.mode().is_scored() {
        if looping.is_lesson()
            && pass.is_clean()
            && judge
                .0
                .bar_is_perfect(&song.0, song.0.bar_index(looping.region.start))
        {
            transport.state = PlayState::Paused;
            popup(
                &mut commands,
                "LESSON COMPLETE",
                palette::FIRE,
                Vec2::new(0., 150.),
                30.,
                Emphasis::Loud,
            );
        }
        let speed = looping
            .train(&song.0, judge.0.hands(), pass.is_clean(), transport.speed)
            .get();
        judge.0.set_training_hands(looping.training_hands());
        if judge.0.focus() != Some(looping.region) {
            judge.0.set_focus(Some(looping.region));
        }
        if speed != transport.speed.get() {
            info!(speed, "speed trainer stepped up");
            popup(
                &mut commands,
                &format!("LEVEL UP  ·  {:.0}%", speed * 100.0),
                palette::timing(Timing::Great),
                Vec2::new(0.0, 60.0),
                30.0,
                Emphasis::Loud,
            );
        }
        transport.speed = Speed::new(speed);
    }
    transport.time = rewind;
    judge.0.seek(&song.0, rewind);
    // Each pass is a fresh attempt: a streak doesn't carry over the restart.
    judge.0.restart_streak();
    info!(passes = looping.passes, complete, ?pass, "loop rewound");
}

const STRIP_Z: f32 = 6.15;

/// On the progress strip, so it moves with the notation panel.
fn spawn_highlight(mut commands: Commands, root: Res<PanelRoot>) {
    commands.spawn((
        LoopHighlight,
        root.holds(),
        Sprite::from_color(palette::LOOP_REGION, Vec2::new(1.0, 5.0)),
        Anchor::TOP_LEFT,
        Transform::from_xyz(layout::LEFT, layout::NOTATION_BOTTOM, STRIP_Z),
        Visibility::Hidden,
    ));
}

fn show_highlight(
    section: Res<SectionLoop>,
    song: Res<ActiveSong>,
    mut highlight: Single<(&mut Transform, &mut Sprite, &mut Visibility), With<LoopHighlight>>,
) {
    let (transform, sprite, visibility) = &mut *highlight;
    match section.looping() {
        Some(looping) => {
            let duration = song.0.duration().0;
            let x = |t: Seconds| layout::LEFT + t.0 / duration * layout::CANVAS_WIDTH;
            transform.translation.x = x(looping.region.start);
            sprite.custom_size = Some(Vec2::new(
                x(looping.region.end) - x(looping.region.start),
                5.0,
            ));
            **visibility = Visibility::Inherited;
        }
        None => **visibility = Visibility::Hidden,
    }
}
