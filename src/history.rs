//! Snapshots of scored takes. SQL work happens on the history writer thread.
use crate::achievements::Achievement;
use crate::performance::{NoteStatus, Performance, PlayMode, Speed};
use crate::practice::LoopRegion;
use crate::song::{Hand, Song, SongId};
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel::sql_query;
use diesel::sql_types::{BigInt, Double, Nullable, Text};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    #[error("database path must be UTF-8")]
    Path,
    #[error("cannot open practice history: {0}")]
    Connect(#[from] diesel::ConnectionError),
    #[error("practice history query failed: {0}")]
    Query(#[from] diesel::result::Error),
}

struct PlayedNote {
    index: i64,
    bar: i64,
    pitch: u8,
    hand: Hand,
    onset: f32,
    written: f32,
    held: Option<f32>,
    target: u8,
    velocity: Option<u8>,
    grade: &'static str,
    weight: f32,
    offset: Option<f32>,
}

enum Kind {
    Full,
    Practice,
    Loop(LoopRegion),
}

pub struct Take {
    finished: String,
    song: SongId,
    title: String,
    kind: Kind,
    mode: PlayMode,
    hands: crate::performance::Hands,
    speed: Speed,
    wrong: usize,
    notes: Vec<PlayedNote>,
    pub awards: Vec<Achievement>,
    pub preferences: String,
}

impl Take {
    pub fn capture(
        song: &Song,
        player: &Performance,
        mode: PlayMode,
        speed: Speed,
        wrong: usize,
    ) -> Option<Self> {
        if !mode.is_scored() {
            return None;
        }
        // Limit loop snapshots to the sorted range about to rewind.
        let all = song.notes();
        let range = player.focus().map_or(0..all.len(), |r| {
            all.partition_point(|n| n.start < r.start)..all.partition_point(|n| n.start < r.end)
        });
        let notes: Vec<_> = range
            .map(|i| (crate::song::NoteId(i), &all[i]))
            .filter(|(id, _)| player.is_players(song, *id))
            .filter_map(|(id, n)| {
                let (grade, weight, offset) = match player.status(id) {
                    NoteStatus::Hit(t) => {
                        (t.label(), t.weight(), Some(player.offsets[id.0].0 * 1000.))
                    }
                    NoteStatus::Missed => ("MISS", 0., None),
                    _ => return None,
                };
                Some(PlayedNote {
                    index: id.0 as i64,
                    bar: song.bar_index(n.start) as i64 + 1,
                    pitch: n.pitch.value(),
                    hand: n.hand,
                    onset: n.start.0,
                    written: n.duration.0,
                    held: player.lengths[id.0].map(|v| v.0),
                    target: n.velocity.value(),
                    velocity: player.touches[id.0].map(|v| v.value()),
                    grade,
                    weight,
                    offset,
                })
            })
            .collect();
        if notes.is_empty() {
            return None;
        }
        let kind = match player.focus() {
            Some(region) => Kind::Loop(region),
            None if player.complete_run(song) => Kind::Full,
            None => Kind::Practice,
        };
        Some(Self {
            finished: chrono::Utc::now().to_rfc3339(),
            song: song.id(),
            title: song.title.clone(),
            kind,
            mode,
            hands: player.hands(),
            speed,
            wrong,
            notes,
            awards: Vec::new(),
            preferences: String::new(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TakeId(i64);

pub struct History(SqliteConnection);
impl History {
    pub fn open(path: &Path) -> Result<Self, HistoryError> {
        let mut db = SqliteConnection::establish(path.to_str().ok_or(HistoryError::Path)?)?;
        db.batch_execute(include_str!("history/schema.sql"))?;
        Ok(Self(db))
    }

    pub fn record(&mut self, take: &Take) -> Result<TakeId, HistoryError> {
        self.0.transaction(|db| Self::write_take(db, take))
    }

    fn write_take(db: &mut SqliteConnection, take: &Take) -> Result<TakeId, HistoryError> {
        const INSERT_TAKE: &str = "INSERT INTO takes(
                finished_at,song_id,title,kind,mode,hands,speed,wrong,
                loop_start,loop_end,preferences
            ) VALUES(?,?,?,?,?,?,?,?,?,?,?)";
        const INSERT_NOTE: &str = "INSERT INTO judgements(
                take_id,note_index,bar,pitch,hand,onset,written,held,target_velocity,
                velocity,grade,weight,offset_ms
            ) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)";
        let (kind, start, end) = match take.kind {
            Kind::Full => ("full", None, None),
            Kind::Practice => ("practice", None, None),
            Kind::Loop(region) => (
                "loop",
                Some(region.start.0 as f64),
                Some(region.end.0 as f64),
            ),
        };
        sql_query(INSERT_TAKE)
            .bind::<Text, _>(&take.finished)
            .bind::<Text, _>(take.song.to_string())
            .bind::<Text, _>(&take.title)
            .bind::<Text, _>(kind)
            .bind::<Text, _>(take.mode.label())
            .bind::<Text, _>(take.hands.label())
            .bind::<Double, _>(take.speed.get() as f64)
            .bind::<BigInt, _>(take.wrong as i64)
            .bind::<Nullable<Double>, _>(start)
            .bind::<Nullable<Double>, _>(end)
            .bind::<Text, _>(&take.preferences)
            .execute(db)?;
        let id = diesel::select(diesel::dsl::sql::<BigInt>("last_insert_rowid()"))
            .get_result::<i64>(db)?;
        for n in &take.notes {
            sql_query(INSERT_NOTE)
                .bind::<BigInt, _>(id)
                .bind::<BigInt, _>(n.index)
                .bind::<BigInt, _>(n.bar)
                .bind::<BigInt, _>(i64::from(n.pitch))
                .bind::<Text, _>(match n.hand {
                    Hand::Right => "right",
                    Hand::Left => "left",
                })
                .bind::<Double, _>(f64::from(n.onset))
                .bind::<Double, _>(f64::from(n.written))
                .bind::<Nullable<Double>, _>(n.held.map(f64::from))
                .bind::<BigInt, _>(i64::from(n.target))
                .bind::<Nullable<BigInt>, _>(n.velocity.map(i64::from))
                .bind::<Text, _>(n.grade)
                .bind::<Double, _>(f64::from(n.weight))
                .bind::<Nullable<Double>, _>(n.offset.map(f64::from))
                .execute(db)?;
        }
        for award in &take.awards {
            sql_query("INSERT INTO awards(take_id,title) VALUES(?,?)")
                .bind::<BigInt, _>(id)
                .bind::<Text, _>(award.title())
                .execute(db)?;
        }
        Ok(TakeId(id))
    }

    pub fn recent(&mut self, limit: u32) -> Result<Vec<Summary>, HistoryError> {
        self.through(TakeId(i64::MAX), limit)
    }

    pub(crate) fn through(&mut self, id: TakeId, limit: u32) -> Result<Vec<Summary>, HistoryError> {
        Ok(sql_query(include_str!("history/recent.sql"))
            .bind::<BigInt, _>(id.0)
            .bind::<BigInt, _>(i64::from(limit))
            .load(&mut self.0)?)
    }

    pub fn mastery(&mut self, song: SongId) -> Result<Vec<Passage>, HistoryError> {
        Ok(
            sql_query(
                "SELECT * FROM passage_mastery WHERE song_id=? ORDER BY bar,mode,hands,speed",
            )
            .bind::<Text, _>(song.to_string())
            .load(&mut self.0)?,
        )
    }
}

#[derive(QueryableByName, Debug)]
pub struct Summary {
    #[diesel(sql_type=Nullable<BigInt>)]
    pub previous_missed: Option<i64>,
    #[diesel(sql_type=Nullable<Double>)]
    pub previous_error_ms: Option<f64>,
    #[diesel(sql_type=Nullable<Double>)]
    pub previous_accuracy: Option<f64>,
    #[diesel(sql_type=Nullable<Double>)]
    pub error_ms: Option<f64>,
    #[diesel(sql_type=Nullable<Text>)]
    pub awards: Option<String>,
    #[diesel(sql_type=Text)]
    pub finished_at: String,
    #[diesel(sql_type=Text)]
    pub title: String,
    #[diesel(sql_type=Text)]
    pub kind: String,
    #[diesel(sql_type=Text)]
    pub mode: String,
    #[diesel(sql_type=Text)]
    pub hands: String,
    #[diesel(sql_type=Double)]
    pub speed: f64,
    #[diesel(sql_type=BigInt)]
    pub wrong: i64,
    #[diesel(sql_type=BigInt)]
    pub judged: i64,
    #[diesel(sql_type=BigInt)]
    pub missed: i64,
    #[diesel(sql_type=Nullable<Double>)]
    pub bias_ms: Option<f64>,
    #[diesel(sql_type=Double)]
    pub accuracy: f64,
}

#[derive(QueryableByName, Debug)]
pub struct Passage {
    #[diesel(sql_type=BigInt)]
    pub bar: i64,
    #[diesel(sql_type=Text)]
    pub mode: String,
    #[diesel(sql_type=Text)]
    pub hands: String,
    #[diesel(sql_type=Double)]
    pub speed: f64,
    #[diesel(sql_type=BigInt)]
    pub judged: i64,
    #[diesel(sql_type=Nullable<Double>)]
    pub bias_ms: Option<f64>,
    #[diesel(sql_type=Double)]
    pub accuracy: f64,
}

#[derive(QueryableByName)]
struct Attempt {
    #[diesel(sql_type=Text)]
    finished_at: String,
    #[diesel(sql_type=BigInt)]
    bar: i64,
    #[diesel(sql_type=BigInt)]
    judged: i64,
    #[diesel(sql_type=BigInt)]
    perfect: i64,
}

impl History {
    /// Wrong presses are recorded per take, so only attribute them to a bar
    /// when the whole take covered that one bar.
    pub fn reviews(
        &mut self,
        song: SongId,
        mode: PlayMode,
        hands: crate::performance::Hands,
        speed: Speed,
    ) -> Result<Vec<crate::lesson::Review>, HistoryError> {
        let attempts = sql_query(
            "SELECT finished_at, bar, count(*) AS judged,
              min(grade='PERFECT') AND (wrong=0 OR count(*) OVER (PARTITION BY id)>1) AS perfect
             FROM takes JOIN judgements ON take_id=id
             WHERE song_id=? AND mode=? AND hands=? AND abs(speed-?)<0.0001
               AND kind!='practice'
             GROUP BY id, bar ORDER BY id, bar",
        )
        .bind::<Text, _>(song.to_string())
        .bind::<Text, _>(mode.label())
        .bind::<Text, _>(hands.label())
        .bind::<Double, _>(f64::from(speed.get()))
        .load::<Attempt>(&mut self.0)?;
        Ok(attempts
            .into_iter()
            .filter_map(|a| {
                let instant = chrono::DateTime::parse_from_rfc3339(&a.finished_at).ok()?;
                Some(crate::lesson::Review {
                    day: crate::streak::Day::from_local(instant.with_timezone(&chrono::Local)),
                    bar: usize::try_from(a.bar).ok()?.checked_sub(1)?,
                    judged: usize::try_from(a.judged).ok()?,
                    perfect: a.perfect != 0,
                })
            })
            .collect())
    }
}
