-- Bound the scan before joining notes. The upper ID also lets the writer
-- retrieve one exact take even when a second app has written since then.
WITH recent AS (
    SELECT * FROM takes WHERE id <= ? ORDER BY id DESC LIMIT ?
), matched AS (
    SELECT t.*, (
        SELECT p.id FROM takes p WHERE p.id < t.id
        AND t.kind != 'practice' AND p.kind = t.kind
        AND p.song_id = t.song_id AND p.mode = t.mode
        AND p.hands = t.hands AND p.speed = t.speed
        AND p.loop_start IS t.loop_start AND p.loop_end IS t.loop_end
        ORDER BY p.id DESC LIMIT 1
    ) AS previous_id FROM recent t
)
SELECT t.finished_at, t.title, t.kind, t.mode, t.hands, t.speed, t.wrong,
       count(*) AS judged, sum(j.grade = 'MISS') AS missed,
       avg(j.offset_ms) AS bias_ms, avg(abs(j.offset_ms)) AS error_ms,
       avg(j.weight) AS accuracy,
       (SELECT group_concat(title, ', ') FROM awards WHERE take_id = t.id) AS awards,
       (SELECT avg(weight) FROM judgements WHERE take_id = t.previous_id) AS previous_accuracy,
       (SELECT sum(grade = 'MISS') FROM judgements WHERE take_id = t.previous_id) AS previous_missed,
       (SELECT avg(abs(offset_ms)) FROM judgements WHERE take_id = t.previous_id) AS previous_error_ms
FROM matched t JOIN judgements j ON j.take_id = t.id
GROUP BY t.id ORDER BY t.id DESC
