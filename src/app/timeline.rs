//! Song-time navigation and passage selection while paused in Inspect.
mod sections;
mod ui;
use super::controls::Typing;
use super::inspect::{self, Inspect};
use super::players::Profile;
use super::section::{Looping, SectionLoop};
use super::transport::{PlayState, Transport};
use super::{ActiveSong, Judge, Phase};
use crate::practice::LoopRegion;
use crate::saves::PlayerName;
use crate::song::{Seconds, Song, SongId};
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use sections::Sections;

#[derive(Component, Message, Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Seek(f32),
    ZoomIn,
    ZoomOut,
    Snap,
    Start,
    End,
    Save,
    Recall,
    Drill,
    Transition,
    BuildUp,
    Hands,
    Lesson,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Snap {
    #[default]
    Beat,
    Bar,
    Free,
}

#[derive(Resource, Default)]
struct Timeline {
    owner: Option<(PlayerName, SongId)>,
    snap: Snap,
    zoom: u8,
    left: f32,
    first: usize,
    last: usize,
    sections: Sections,
    editing: bool,
    notice: Option<String>,
}

impl Timeline {
    fn width(&self, song: &Song) -> f32 {
        song.duration().0 / f32::from(1_u16 << self.zoom)
    }

    fn centre(&mut self, song: &Song, time: Seconds) {
        let width = self.width(song);
        self.left = (time.0 - width / 2.).clamp(0., song.duration().0 - width);
    }

    fn bar(song: &Song, time: Seconds) -> usize {
        song.bar_index(time).min(song.bar_count() - 1)
    }

    fn target(&self, song: &Song, fraction: f32) -> Seconds {
        let time = Seconds(self.left + fraction.clamp(0., 1.) * self.width(song));
        let snapped = match self.snap {
            Snap::Beat => song.pulse_at(song.pulse_position(time).round() as i32),
            Snap::Bar => song.bar_start(Self::bar(song, time)),
            Snap::Free => time,
        };
        Seconds(snapped.0.clamp(0., song.duration().0))
    }

    fn region(&self, song: &Song) -> LoopRegion {
        LoopRegion {
            start: song.bar_start(self.first),
            end: if self.last + 1 >= song.bar_count() {
                song.duration()
            } else {
                song.bar_start(self.last + 1)
            },
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Timeline>()
        .add_message::<Action>()
        .add_plugins(ui::plugin)
        .add_systems(
            Update,
            apply
                .in_set(Phase::Simulate)
                .after(inspect::steer)
                .before(super::section::steer),
        );
}

#[expect(
    clippy::too_many_arguments,
    reason = "Bevy resources and input readers"
)]
fn apply(
    mut actions: MessageReader<Action>,
    mut keys: MessageReader<KeyboardInput>,
    mut typing: ResMut<Typing>,
    mut inspect: ResMut<Inspect>,
    mut transport: ResMut<Transport>,
    mut judge: ResMut<Judge>,
    mut section: ResMut<SectionLoop>,
    song: Res<ActiveSong>,
    profile: Res<Profile>,
    mut timeline: ResMut<Timeline>,
    past: Res<ui::Past>,
) {
    if !inspect.is_on() {
        if timeline.editing {
            typing.0 = None;
            timeline.editing = false;
        }
        actions.clear();
        keys.clear();
        return;
    }
    let song = &song.0;
    let t = &mut *timeline;
    if t.owner
        .as_ref()
        .is_none_or(|(player, id)| *player != profile.player || *id != song.id())
    {
        let first = Timeline::bar(song, transport.time);
        *t = Timeline {
            owner: Some((profile.player.clone(), song.id())),
            first,
            last: (first + 3).min(song.bar_count() - 1),
            sections: Sections::load(&profile, song),
            ..default()
        };
    }
    if t.editing {
        actions.clear();
        t.edit(&mut keys, &mut typing);
        return;
    }
    keys.clear();
    for action in actions.read() {
        t.notice = None;
        let bar = Timeline::bar(song, transport.time);
        let target = match *action {
            Action::Seek(fraction) if fraction.is_finite() => t.target(song, fraction),
            Action::Seek(_) => continue,
            Action::ZoomIn | Action::ZoomOut => {
                t.zoom = if *action == Action::ZoomIn {
                    (t.zoom + 1).min(10)
                } else {
                    t.zoom.saturating_sub(1)
                };
                t.centre(song, transport.time);
                continue;
            }
            Action::Snap => {
                t.snap = match t.snap {
                    Snap::Beat => Snap::Bar,
                    Snap::Bar => Snap::Free,
                    Snap::Free => Snap::Beat,
                };
                continue;
            }
            Action::Start => {
                t.first = bar;
                t.last = t.last.max(bar);
                continue;
            }
            Action::End => {
                t.last = bar;
                t.first = t.first.min(bar);
                continue;
            }
            Action::Save => {
                t.editing = true;
                typing.0 = Some(String::new());
                break;
            }
            Action::Recall => {
                let Some((first, last)) = t.sections.next() else {
                    t.notice = Some("No saved sections".into());
                    continue;
                };
                t.first = first;
                t.last = last;
                song.bar_start(first)
            }
            Action::Drill
            | Action::Transition
            | Action::BuildUp
            | Action::Hands
            | Action::Lesson => {
                if *action == Action::Lesson {
                    if !transport.mode().is_scored() {
                        t.notice = Some("Choose Play or Wait for lessons".into());
                        continue;
                    }
                    let Some(next) = past.lesson.and_then(crate::lesson::Lesson::bar) else {
                        continue;
                    };
                    t.first = next;
                    t.last = next;
                    t.centre(song, song.bar_start(next));
                }
                let region = if *action == Action::Transition {
                    LoopRegion::around(song, song.bar_start(bar.saturating_sub(1)), 2)
                } else {
                    t.region(song)
                };
                if region.end <= region.start {
                    continue;
                }
                let speed = transport.speed;
                let looping = if *action == Action::Lesson {
                    Looping::lesson(region)
                } else if *action == Action::Hands {
                    if !transport.mode().is_scored() {
                        t.notice = Some("Choose Play or Wait for hand practice".into());
                        continue;
                    }
                    let Some(looping) = Looping::graduated(song, region) else {
                        t.notice = Some("Select bars with notes for both hands".into());
                        continue;
                    };
                    looping
                } else if *action == Action::BuildUp {
                    if !transport.mode().is_scored() {
                        t.notice = Some("Choose Play or Wait to build up".into());
                        continue;
                    }
                    let Some(looping) = Looping::build(song, region, judge.0.preferred_hands())
                    else {
                        t.notice = Some("No selected-hand notes in these bars".into());
                        continue;
                    };
                    looping
                } else {
                    Looping::new(region)
                };
                section.start(looping, &mut transport, speed);
                judge.0.reset(song);
                transport.time = region.start + transport.start;
                judge.0.seek(song, transport.time);
                transport.state = PlayState::Playing;
                *inspect = Inspect::Off;
                break;
            }
        };
        // Scrubbing exits any existing drill. Its old score baseline and
        // end boundary no longer describe a complete pass.
        section.stop(&mut transport);
        judge.0.set_focus(None);
        transport.time = target;
        judge.0.seek(song, target);
    }
    if transport.time.0 < t.left || transport.time.0 > t.left + t.width(song) {
        t.centre(song, transport.time);
    }
}
