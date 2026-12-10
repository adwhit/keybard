//! Moves the app's clock on by whole display refreshes (see
//! [`crate::pacing`]), so the falling notes glide instead of judder. Only
//! the window needs it: headless and offscreen runs step a fixed time.

use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::time::{TimeSystems, TimeUpdateStrategy};

use crate::pacing::FramePacer;

pub fn plugin(app: &mut App) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .add_systems(First, pace.before(TimeSystems));
}

/// Time how long since the last frame really was, and step the clock by the
/// paced amount instead.
fn pace(
    mut strategy: ResMut<TimeUpdateStrategy>,
    mut pacer: Local<FramePacer>,
    mut last: Local<Option<Instant>>,
) {
    let now = Instant::now();
    let step = last
        .replace(now)
        .map_or(Duration::ZERO, |then| pacer.step(now - then));
    *strategy = TimeUpdateStrategy::ManualDuration(step);
}
