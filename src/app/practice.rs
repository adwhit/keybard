//! Logs time spent playing per day and keeps the daily streak.

use bevy::prelude::*;
use tracing::warn;

use super::effects::{Emphasis, popup};
use super::results::RecordStore;
use super::transport::{PlayState, Transport, advance};
use super::{Phase, palette};
use crate::song::Seconds;
use crate::streak::{Day, PracticeLog};

/// Save at least this often while playing.
const SAVE_EVERY: Seconds = Seconds(30.0);

#[derive(Resource, Debug)]
pub struct Practice {
    store: RecordStore,
    pub log: PracticeLog,
    pub today: Day,
    unsaved: Seconds,
}

impl Practice {
    /// Load the practice log kept in `store`.
    pub fn open(store: RecordStore) -> Self {
        let log = match &store {
            RecordStore::File(path) => PracticeLog::load(path).unwrap_or_else(|err| {
                warn!(%err, "could not load practice log; starting fresh");
                PracticeLog::default()
            }),
            RecordStore::Memory => PracticeLog::default(),
        };
        Self {
            store,
            log,
            today: Day::today(),
            unsaved: Seconds(0.0),
        }
    }

    /// Save what's unsaved, then keep the log in `store` instead (another
    /// player's).
    pub fn switch(&mut self, store: RecordStore) {
        self.save();
        *self = Self::open(store);
    }

    pub fn streak(&self) -> u32 {
        self.log.streak(self.today)
    }

    /// "3-day streak", or "No streak yet".
    pub fn streak_label(&self) -> String {
        match self.streak() {
            0 => "No streak yet".to_owned(),
            n => format!("{n}-day streak"),
        }
    }

    pub fn minutes_today(&self) -> u32 {
        (self.log.on(self.today).0 / 60.0) as u32
    }

    /// Save now (e.g. after recording a challenge).
    pub fn persist(&mut self) {
        self.save();
    }

    fn save(&mut self) {
        if let RecordStore::File(path) = &self.store
            && let Err(err) = self.log.save(path)
        {
            warn!(%err, "could not save practice log");
        }
        self.unsaved = Seconds(0.0);
    }
}

pub fn plugin(store: RecordStore) -> impl Fn(&mut App) {
    move |app: &mut App| {
        app.insert_resource(Practice::open(store.clone()))
            .add_systems(First, refresh_day)
            .add_systems(Update, accumulate.in_set(Phase::Simulate).after(advance));
    }
}

fn refresh_day(mut practice: ResMut<Practice>) {
    let today = Day::today();
    if practice.today != today {
        practice.today = today;
    }
}

fn accumulate(
    mut commands: Commands,
    mut practice: ResMut<Practice>,
    transport: Res<Transport>,
    time: Res<Time>,
    mut was_playing: Local<bool>,
) {
    let playing = transport.state == PlayState::Playing && transport.mode().is_scored();
    if playing {
        // Wall-clock time: slowed-down practice counts in full.
        let today = practice.today;
        let dt = Seconds(time.delta_secs());
        let before = practice.streak();
        practice.log.add(today, dt);
        let after = practice.streak();
        // Today just started counting: celebrate the (extended) streak.
        if after > before {
            popup(
                &mut commands,
                &format!("{after}-DAY STREAK!"),
                palette::FIRE,
                Vec2::new(0.0, 150.0),
                30.0,
                Emphasis::Loud,
            );
        }
        practice.unsaved = practice.unsaved + dt;
    }
    let stopped = *was_playing && !playing;
    if practice.unsaved >= SAVE_EVERY || (stopped && practice.unsaved.0 > 0.0) {
        practice.save();
    }
    *was_playing = playing;
}
