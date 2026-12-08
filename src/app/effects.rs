//! Short-lived eye candy driven by [`Feedback`]: particle bursts, floating
//! judgement text, key flashes and combo milestones.

use bevy::prelude::*;
use bevy::sprite::Text2dShadow;

use super::section::SectionLoop;
use super::textures::Textures;
use super::transport::{CountInTick, Transport};
use super::{ActiveSong, Feedback, Judge, Keys, Phase, palette};
use crate::dynamics::Touch;
use crate::layout;
use crate::performance::{HIT_WINDOW, Timing};
use crate::song::{Hand, Seconds};

/// Something that fades out and despawns after `lifetime` seconds.
#[derive(Component, Debug, Clone, Copy)]
pub struct Ephemeral {
    age: f32,
    lifetime: f32,
}

impl Ephemeral {
    pub(super) fn new(lifetime: f32) -> Self {
        Self { age: 0.0, lifetime }
    }

    /// 0 when spawned, 1 when about to vanish.
    fn progress(self) -> f32 {
        (self.age / self.lifetime).clamp(0.0, 1.0)
    }
}

#[derive(Component, Debug, Clone, Copy)]
pub struct Particle {
    velocity: Vec2,
    base_alpha: f32,
}

impl Particle {
    pub(super) fn new(velocity: Vec2, base_alpha: f32) -> Self {
        Self {
            velocity,
            base_alpha,
        }
    }
}

/// Floating text such as "PERFECT".
#[derive(Component, Debug, Clone, Copy)]
pub struct Popup {
    rise: f32,
    origin_y: f32,
    pop: f32,
    /// How much bigger than `pop` it starts before settling.
    overshoot: f32,
    /// Opacity at the start of its fade.
    alpha: f32,
}

/// How much a popup asks to be noticed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emphasis {
    /// Rises well clear and bursts in big: banners and coaching.
    Loud,
    /// A short drift with barely any burst: running commentary such as
    /// timing judgements, so a long run of hits doesn't get busy.
    Quiet,
}

impl Emphasis {
    fn rise(self) -> f32 {
        match self {
            Emphasis::Loud => 46.0,
            Emphasis::Quiet => 22.0,
        }
    }

    fn overshoot(self) -> f32 {
        match self {
            Emphasis::Loud => 0.5,
            Emphasis::Quiet => 0.12,
        }
    }
}

/// A glow over a key that was just hit.
#[derive(Component, Debug, Clone, Copy)]
pub struct KeyFlash;

/// Tiny deterministic PRNG (xorshift32) so effects are reproducible in tests.
#[derive(Resource, Debug)]
struct Rng(u32);

impl Rng {
    fn next_f32(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next_f32()
    }
}

const GRAVITY: f32 = -700.0;
pub(super) const PARTICLE_Z: f32 = 4.0;
const FLASH_Z: f32 = 12.0;
const POPUP_Z: f32 = 13.0;
const MILESTONES: [u32; 6] = [25, 50, 100, 200, 300, 500];

pub fn plugin(app: &mut App) {
    app.insert_resource(Rng(0x9E37_79B9)).add_systems(
        Update,
        (
            (
                spawn_from_feedback,
                combo_milestones,
                count_in,
                perfect_bars,
                touch_cues,
            ),
            (age_ephemerals, move_particles, animate_popups, fade_flashes),
        )
            .chain()
            .in_set(Phase::Present),
    );
}

fn particle_count(timing: Option<Timing>) -> usize {
    match timing {
        Some(Timing::Perfect) => 22,
        Some(Timing::Great) => 14,
        Some(Timing::Good) => 8,
        // Auto-played notes in Listen mode get a gentle sprinkle.
        None => 6,
    }
}

fn spawn_from_feedback(
    mut commands: Commands,
    mut feedback: MessageReader<Feedback>,
    mut rng: ResMut<Rng>,
    song: Res<ActiveSong>,
    keys: Res<Keys>,
    textures: Res<Textures>,
) {
    let range = keys.0;
    feedback.read().for_each(|event| {
        let (pitch, hand, timing) = match *event {
            Feedback::Hit(j) => {
                let note = song.0.note(j.note);
                (note.pitch, Some(note.hand), Some(j.timing))
            }
            Feedback::AutoPlayed(id) => {
                let note = song.0.note(id);
                (note.pitch, Some(note.hand), None)
            }
            Feedback::Missed(id) => (song.0.note(id).pitch, None, None),
            Feedback::Wrong { pressed, .. } => (pressed, None, None),
            // Shown by `touch_cues`.
            Feedback::Touch { .. } => return,
        };
        let Some(geometry) = range.geometry(pitch) else {
            return;
        };
        let x = geometry.center_x;
        match (*event, hand) {
            (Feedback::Hit(_) | Feedback::AutoPlayed(_), Some(hand)) => {
                burst(&mut commands, &mut rng, &textures, x, hand, timing);
                flash(
                    &mut commands,
                    &textures,
                    x,
                    geometry.width,
                    palette::hand_lit(hand),
                );
            }
            _ => flash(&mut commands, &textures, x, geometry.width, palette::MISSED),
        }
        let text = match *event {
            Feedback::Hit(j) => Some((j.timing.label(), palette::timing(j.timing))),
            Feedback::Missed(_) => Some(("MISS", palette::MISSED)),
            Feedback::Wrong { .. } | Feedback::AutoPlayed(_) | Feedback::Touch { .. } => None,
        };
        // Point a wrong press at the note that was wanted.
        if let Feedback::Wrong {
            expected: Some(wanted),
            ..
        } = *event
        {
            popup(
                &mut commands,
                &format!("try {wanted}"),
                palette::PRESSED,
                Vec2::new(x, layout::HIT_LINE + 34.0),
                15.0,
                Emphasis::Loud,
            );
            if let Some(target) = range.geometry(wanted) {
                flash(
                    &mut commands,
                    &textures,
                    target.center_x,
                    target.width,
                    palette::PRESSED,
                );
            }
        }
        if let Some((label, color)) = text {
            popup(
                &mut commands,
                label,
                color.with_alpha(0.8),
                Vec2::new(x, layout::HIT_LINE + 30.0),
                12.0,
                Emphasis::Quiet,
            );
        }
    });
}

fn burst(
    commands: &mut Commands,
    rng: &mut Rng,
    textures: &Textures,
    x: f32,
    hand: Hand,
    timing: Option<Timing>,
) {
    let color = match timing {
        Some(t @ Timing::Perfect) => palette::timing(t),
        _ => palette::hand_lit(hand),
    };
    let base_alpha = if timing.is_some() { 0.95 } else { 0.5 };
    let particles = (0..particle_count(timing))
        .map(|_| {
            let size = rng.range(5.0, 12.0);
            let velocity = Vec2::new(rng.range(-140.0, 140.0), rng.range(160.0, 420.0));
            (
                Particle {
                    velocity,
                    base_alpha,
                },
                Ephemeral::new(rng.range(0.35, 0.8)),
                Sprite {
                    image: textures.glow.clone(),
                    color: color.with_alpha(base_alpha),
                    custom_size: Some(Vec2::splat(size)),
                    ..default()
                },
                Transform::from_xyz(x + rng.range(-6.0, 6.0), layout::HIT_LINE + 2.0, PARTICLE_Z),
            )
        })
        .collect::<Vec<_>>();
    commands.spawn_batch(particles);
}

fn flash(commands: &mut Commands, textures: &Textures, x: f32, width: f32, color: Color) {
    commands.spawn((
        KeyFlash,
        Ephemeral::new(0.35),
        Sprite {
            image: textures.glow.clone(),
            color: color.with_alpha(0.8),
            custom_size: Some(Vec2::new(width * 3.5, 90.0)),
            ..default()
        },
        Transform::from_xyz(x, layout::HIT_LINE, FLASH_Z),
    ));
}

pub(super) fn popup(
    commands: &mut Commands,
    label: &str,
    color: Color,
    at: Vec2,
    size: f32,
    emphasis: Emphasis,
) {
    commands.spawn((
        Popup {
            rise: emphasis.rise(),
            origin_y: at.y,
            pop: 1.0,
            overshoot: emphasis.overshoot(),
            alpha: color.alpha(),
        },
        Ephemeral::new(0.75),
        Text2d::new(label),
        super::fonts::bold(size),
        TextColor(color),
        // Keeps the text readable over bars of a similar colour.
        Text2dShadow {
            offset: Vec2::new(1.5, -1.5),
            color: Color::BLACK.with_alpha(0.85),
        },
        Transform::from_xyz(at.x, at.y, POPUP_Z)
            .with_scale(Vec3::splat(1.0 + emphasis.overshoot())),
    ));
}

/// Song time between "softer"/"louder" cues, so they coach rather than nag.
const TOUCH_CUE_GAP: Seconds = Seconds(2.0);

/// A small "softer" or "louder" under the timing popup when a MIDI hit is
/// well away from its marked dynamic.
fn touch_cues(
    mut commands: Commands,
    mut feedback: MessageReader<Feedback>,
    song: Res<ActiveSong>,
    keys: Res<Keys>,
    transport: Res<Transport>,
    mut last: Local<Option<Seconds>>,
) {
    feedback.read().for_each(|event| {
        let Feedback::Touch { note, touch } = *event else {
            return;
        };
        let now = transport.time;
        if last.is_some_and(|t| (now - t).0.abs() < TOUCH_CUE_GAP.0) {
            return;
        }
        let label = match touch {
            Touch::TooLoud => "softer",
            Touch::TooSoft => "louder",
            Touch::AsMarked => return,
        };
        let Some(geometry) = keys.0.geometry(song.0.note(note).pitch) else {
            return;
        };
        *last = Some(now);
        popup(
            &mut commands,
            label,
            palette::TOUCH_CUE,
            Vec2::new(geometry.center_x, layout::HIT_LINE + 14.0),
            13.0,
            Emphasis::Quiet,
        );
    });
}

fn combo_milestones(
    mut commands: Commands,
    judge: Res<Judge>,
    transport: Res<Transport>,
    section: Res<SectionLoop>,
    mut last_combo: Local<u32>,
) {
    let combo = judge.0.score().combo;
    if combo > *last_combo
        && section.keeps_score(transport.mode())
        && let Some(milestone) = MILESTONES
            .iter()
            .find(|m| (*last_combo + 1..=combo).contains(*m))
    {
        popup(
            &mut commands,
            &format!("{milestone} COMBO!"),
            palette::timing(Timing::Perfect),
            Vec2::new(0.0, 20.0),
            22.0,
            Emphasis::Quiet,
        );
    }
    *last_combo = combo;
}

/// Once each bar's hit window has closed, note it off to the right if every
/// one of the player's notes in it was Perfect.
fn perfect_bars(
    mut commands: Commands,
    transport: Res<Transport>,
    song: Res<ActiveSong>,
    judge: Res<Judge>,
    mut next_bar: Local<usize>,
) {
    let length = song.0.tempo.bar_length().0;
    // Bars that ended at least a hit window ago.
    let settled = ((transport.time.0 - HIT_WINDOW.0) / length).floor();
    let done = if settled < 1.0 { 0 } else { settled as usize };
    if done < *next_bar {
        // The clock went back (restart, seek, loop): check those bars again.
        *next_bar = done;
    }
    if !transport.mode().is_scored() {
        *next_bar = done;
        return;
    }
    let perfect = (*next_bar..done).any(|bar| judge.0.bar_is_perfect(&song.0, bar));
    *next_bar = done;
    if perfect {
        popup(
            &mut commands,
            "Perfect bar",
            palette::timing(Timing::Perfect).with_alpha(0.75),
            Vec2::new(layout::RIGHT - 60.0, layout::HIT_LINE + 90.0),
            13.0,
            Emphasis::Quiet,
        );
    }
}

/// The current count-in number; each new beat replaces the last.
#[derive(Component, Debug, Clone, Copy)]
pub struct CountdownNumber;

/// Big countdown numbers in the middle of the falling area.
fn count_in(
    mut commands: Commands,
    mut ticks: MessageReader<CountInTick>,
    shown: Query<Entity, With<CountdownNumber>>,
) {
    let Some(tick) = ticks.read().last() else {
        return;
    };
    shown.iter().for_each(|e| commands.entity(e).despawn());
    commands.spawn((
        CountdownNumber,
        Popup {
            rise: 0.0,
            origin_y: -40.0,
            pop: 1.0,
            overshoot: Emphasis::Loud.overshoot(),
            alpha: 1.0,
        },
        Ephemeral::new(0.5),
        Text2d::new(tick.0.remaining.to_string()),
        super::fonts::numbers(80.0),
        TextColor(palette::HUD_TEXT),
        Transform::from_xyz(0.0, -40.0, POPUP_Z),
    ));
}

fn age_ephemerals(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut Ephemeral)>,
) {
    let dt = time.delta_secs();
    query.iter_mut().for_each(|(entity, mut e)| {
        e.age += dt;
        if e.age >= e.lifetime {
            commands.entity(entity).despawn();
        }
    });
}

fn move_particles(
    time: Res<Time>,
    mut query: Query<(&mut Particle, &Ephemeral, &mut Transform, &mut Sprite)>,
) {
    let dt = time.delta_secs();
    query
        .iter_mut()
        .for_each(|(mut p, e, mut transform, mut sprite)| {
            p.velocity.y += GRAVITY * dt;
            transform.translation += (p.velocity * dt).extend(0.0);
            let fade = 1.0 - e.progress();
            sprite.color = sprite.color.with_alpha(p.base_alpha * fade);
            transform.scale = Vec3::splat(0.4 + 0.6 * fade);
        });
}

fn animate_popups(mut query: Query<(&Popup, &Ephemeral, &mut Transform, &mut TextColor)>) {
    query
        .iter_mut()
        .for_each(|(p, e, mut transform, mut color)| {
            let t = e.progress();
            // Ease out: fast rise that settles.
            let eased = 1.0 - (1.0 - t).powi(3);
            transform.translation.y = p.origin_y + p.rise * eased;
            // Pop in larger, settle to the base scale.
            let pop = 1.0 + p.overshoot * (1.0 - (t * 6.0).min(1.0));
            transform.scale = Vec3::splat(p.pop * pop);
            color.0 = color.0.with_alpha(p.alpha * (1.0 - t).powf(0.6));
        });
}

fn fade_flashes(mut query: Query<(&Ephemeral, &mut Sprite), With<KeyFlash>>) {
    query.iter_mut().for_each(|(e, mut sprite)| {
        sprite.color = sprite.color.with_alpha(0.8 * (1.0 - e.progress()).powi(2));
    });
}
