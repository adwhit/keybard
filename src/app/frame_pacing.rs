//! Moves the visual clock on by whole display refreshes (see
//! [`keybard_clock::pacing`]), so the falling notes glide instead of judder. Only
//! the window needs it: headless and offscreen runs step a fixed time.
//!
//! The refresh rate is read from the screen the window is on, checked again
//! every second in case it's moved to another.
//!
//! Every frame's timing is logged at debug level (`RUST_LOG=
//! keybard::app::frame_pacing=debug`): how long since the last, the step
//! the clock took, and how long the app's own systems took.

use std::time::{Duration, Instant};

use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::time::{TimeSystems, TimeUpdateStrategy};
use bevy::window::PrimaryWindow;
use bevy::winit::WINIT_WINDOWS;
use tracing::{debug, info};

use keybard_clock::pacing::FramePacer;

pub fn plugin(app: &mut App) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .init_resource::<FrameStart>()
        .init_resource::<Refresh>()
        .add_systems(First, (read_refresh, pace).chain().before(TimeSystems))
        .add_systems(Last, measure);
}

/// When this frame's systems began, and how far apart it came from the last.
#[derive(Resource, Debug, Default)]
pub(super) struct FrameStart {
    pub at: Option<Instant>,
    raw: Duration,
    step: Duration,
    interval: Duration,
}

/// How often the window's screen is asked its refresh rate.
const RECHECK: Duration = Duration::from_secs(1);

/// The refresh interval of the window's screen, if it says.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
struct Refresh {
    interval: Option<Duration>,
    checked: Option<Instant>,
}

/// Ask the window's screen how often it refreshes. winit's windows live on
/// the main thread, hence the marker.
fn read_refresh(
    window: Option<Single<Entity, With<PrimaryWindow>>>,
    mut refresh: ResMut<Refresh>,
    _main_thread: NonSendMarker,
) {
    let now = Instant::now();
    if refresh.checked.is_some_and(|at| now - at < RECHECK) {
        return;
    }
    refresh.checked = Some(now);
    let Some(window) = window else {
        return;
    };
    let millihertz = WINIT_WINDOWS.with_borrow(|windows| {
        windows
            .get_window(*window)
            .and_then(|w| w.current_monitor())
            .and_then(|m| m.refresh_rate_millihertz())
    });
    let interval = millihertz
        .filter(|mhz| *mhz > 0)
        .map(|mhz| Duration::from_secs_f64(1000.0 / f64::from(mhz)));
    if interval.is_some() && interval != refresh.interval {
        info!(
            hz = millihertz.map(|m| m as f32 / 1000.0),
            "display refresh rate"
        );
        refresh.interval = interval;
    }
}

/// Time how long since the last frame really was, and reserve the paced step for drawing.
fn pace(
    mut strategy: ResMut<TimeUpdateStrategy>,
    mut pacer: Local<FramePacer>,
    mut start: ResMut<FrameStart>,
    refresh: Res<Refresh>,
) {
    if refresh.is_changed()
        && let Some(interval) = refresh.interval
    {
        pacer.know_refresh(interval);
    }
    let now = Instant::now();
    let raw = start.at.replace(now).map(|then| now - then);
    let step = raw.map_or(Duration::ZERO, |raw| pacer.step(raw));
    start.raw = raw.unwrap_or_default();
    start.step = step;
    start.interval = pacer.interval();
    *strategy = TimeUpdateStrategy::ManualDuration(start.raw);
}

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0
}

fn measure(start: Res<FrameStart>) {
    if let Some(at) = start.at {
        debug!(
            raw_ms = ms(start.raw),
            step_ms = ms(start.step),
            work_ms = ms(at.elapsed()),
            "frame"
        );
    }
}

#[derive(Resource, Default)]
pub(super) struct VisualClock {
    pub time: crate::song::Seconds,
    projection: keybard_clock::pacing::Projection,
}

pub(super) fn project(
    transport: Res<super::Transport>,
    frame: Option<Res<FrameStart>>,
    mut display: ResMut<VisualClock>,
) {
    display.time = if let Some(frame) = frame {
        display.projection.project(
            transport.frame_start,
            transport.time,
            transport.speed,
            frame.raw,
            frame.step,
            frame.interval,
        )
    } else {
        transport.time
    };
}
