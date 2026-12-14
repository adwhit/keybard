//! Bounded, opt-in presentation of host and mixer timing.
use super::{audio_clock::OutputTiming, calibration::MidiOffset, fonts, palette};
use bevy::prelude::*;
use std::{collections::VecDeque, time::Duration};

#[derive(Resource, Default)]
pub(super) struct MidiAge(pub Option<Duration>);

#[derive(Resource, Default)]
pub(super) struct AudioStats {
    pub config: Option<(rodio::cpal::BufferSize, u32)>,
    pub attacks: Option<(u64, u64, u64)>,
    pub drift_ms: Option<f64>,
}

#[derive(Component)]
struct Overlay;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<AudioStats>()
        .add_systems(Startup, setup)
        .add_systems(Last, show);
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Overlay,
        Text::new(""),
        fonts::bold(14.),
        TextColor(palette::PAPER),
        BackgroundColor(palette::BACKGROUND),
        GlobalZIndex(100),
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            top: px(42),
            left: px(10),
            padding: UiRect::all(px(8)),
            ..default()
        },
        Visibility::Hidden,
    ));
}

#[derive(Default)]
struct History {
    intervals: VecDeque<f64>,
    elapsed: Duration,
}

fn show(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    mut history: Local<History>,
    mut overlay: Single<(&mut Text, &mut Visibility), With<Overlay>>,
    age: Res<MidiAge>,
    stats: Res<AudioStats>,
    (midi, output): (Res<MidiOffset>, Res<OutputTiming>),
) {
    let (text, visible) = &mut *overlay;
    let toggle = keys.just_pressed(KeyCode::Backquote);
    if toggle {
        **visible = if **visible == Visibility::Hidden {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if **visible == Visibility::Hidden {
        return;
    }
    if history.intervals.len() == 240 {
        history.intervals.pop_front();
    }
    history.intervals.push_back(time.delta_secs_f64() * 1000.);
    history.elapsed += time.delta();
    if !toggle && history.elapsed < Duration::from_millis(250) {
        return;
    }
    history.elapsed = Duration::ZERO;
    let data = history.intervals.make_contiguous();
    let mut sorted = data.to_vec();
    sorted.sort_unstable_by(f64::total_cmp);
    let percentile = |p: usize| sorted[(sorted.len() * p).div_ceil(100) - 1];
    let mean = data.iter().sum::<f64>() / data.len() as f64;
    let jitter = (data.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / data.len() as f64).sqrt();
    let age = age.0.map_or_else(
        || "—".into(),
        |d| format!("{:.2} ms", d.as_secs_f64() * 1000.),
    );
    let device = stats.config.as_ref().map_or_else(
        || "offline".into(),
        |(buffer, hz)| format!("{buffer:?} at {hz} Hz"),
    );
    let drift = stats
        .drift_ms
        .map_or_else(|| "—".into(), |v| format!("{v:+.2} ms"));
    let attacks = stats.attacks.filter(|(n, _, _)| *n > 0).map_or_else(
        || "—".into(),
        |(n, last, max)| {
            let ms = 1000. / f64::from(keybard_clock::SAMPLE_RATE);
            format!(
                "{n} · last {:.2} · max {:.2} ms late",
                last as f64 * ms,
                max as f64 * ms
            )
        },
    );
    text.0 = format!(
        "Frame p95 {:.2} · p99 {:.2} · jitter {jitter:.2} ms\nLast MIDI age {age} · offsets MIDI {:+} / out {:+} ms\nBuffer {device} · mixer drift {drift}\nMixer attacks {attacks}",
        percentile(95),
        percentile(99),
        midi.milliseconds(),
        output.0.milliseconds()
    );
}
