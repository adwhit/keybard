PRAGMA busy_timeout = 2500;
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

CREATE TABLE IF NOT EXISTS takes (
    id INTEGER PRIMARY KEY,
    finished_at TEXT NOT NULL,
    song_id TEXT NOT NULL,
    title TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('full','practice','loop')),
    mode TEXT NOT NULL,
    hands TEXT NOT NULL,
    speed REAL NOT NULL CHECK(speed > 0),
    wrong INTEGER NOT NULL CHECK(wrong >= 0),
    loop_start REAL,
    loop_end REAL,
    preferences TEXT NOT NULL,
    CHECK ((kind = 'loop') = (loop_start IS NOT NULL AND loop_end IS NOT NULL))
);
CREATE INDEX IF NOT EXISTS song_takes ON takes(song_id, mode, hands, speed);
CREATE TABLE IF NOT EXISTS judgements (
    take_id INTEGER NOT NULL REFERENCES takes(id) ON DELETE CASCADE,
    note_index INTEGER NOT NULL,
    bar INTEGER NOT NULL,
    pitch INTEGER NOT NULL CHECK(pitch BETWEEN 0 AND 127),
    hand TEXT NOT NULL,
    onset REAL NOT NULL,
    written REAL NOT NULL,
    held REAL,
    target_velocity INTEGER NOT NULL,
    velocity INTEGER,
    grade TEXT NOT NULL,
    weight REAL NOT NULL CHECK(weight BETWEEN 0 AND 1),
    offset_ms REAL,
    PRIMARY KEY(take_id,note_index),
    CHECK ((grade = 'MISS') = (offset_ms IS NULL))
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS awards (
    take_id INTEGER NOT NULL REFERENCES takes(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    PRIMARY KEY(take_id,title)
) WITHOUT ROWID;
CREATE VIEW IF NOT EXISTS passage_mastery AS
SELECT song_id, bar, mode, hands, speed, count(*) AS judged,
       avg(weight) AS accuracy, avg(offset_ms) AS bias_ms
FROM takes JOIN judgements ON take_id = id
WHERE kind != 'practice'
GROUP BY song_id, bar, mode, hands, speed;
