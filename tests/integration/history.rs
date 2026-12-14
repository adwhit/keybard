use keybard::history::{History, Take};
use keybard::performance::{Performance, PlayMode, Speed};
use keybard::practice::LoopRegion;
use keybard::song::{Hand, Seconds, Song, Tempo, parse_voice};

fn piece() -> Song {
    let tempo = Tempo::from_bpm(60., 4);
    Song::new(
        "Test",
        tempo,
        parse_voice("C4 E4 G4", Hand::Right, tempo).unwrap(),
    )
    .unwrap()
}

#[test]
fn history_preserves_real_time_offsets_misses_and_loop_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("practice.sqlite3");
    let song = piece();
    let mut performance = Performance::new(&song);
    let speed = Speed::new(0.5);
    performance.press(&song, song.notes()[0].pitch, Seconds(0.025), speed);
    performance.advance(&song, speed, PlayMode::Play, Seconds(0.), Seconds(3.));
    let mut db = History::open(&path).unwrap();
    let take = Take::capture(&song, &performance, PlayMode::Play, speed, 0).unwrap();
    db.record(&take).unwrap();
    performance.set_focus(Some(LoopRegion {
        start: Seconds(1.),
        end: Seconds(2.),
    }));
    let pass = Take::capture(&song, &performance, PlayMode::Play, speed, 1).unwrap();
    db.record(&pass).unwrap();
    drop(db);
    let mut db = History::open(&path).unwrap();
    let rows = db.recent(20).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].judged, rows[0].missed, rows[0].wrong), (1, 1, 1));
    assert_eq!(rows[0].kind, "loop");
    assert_eq!(rows[0].bias_ms, None);
    assert_eq!((rows[1].judged, rows[1].missed), (3, 2));
    assert!((rows[1].bias_ms.unwrap() - 50.).abs() < 0.01);
    assert_eq!(db.mastery(song.id()).unwrap()[0].judged, 4);
    assert!(Take::capture(&song, &performance, PlayMode::Listen, speed, 0).is_none());
}

#[test]
fn comparisons_ignore_other_speeds_and_failed_writes_roll_back() {
    use keybard::achievements::Achievement;
    let mut db = History::open(std::path::Path::new(":memory:")).unwrap();
    let song = piece();
    let mut p = Performance::new(&song);
    p.advance(&song, Speed::FULL, PlayMode::Play, Seconds(0.), Seconds(4.));
    let missed = Take::capture(&song, &p, PlayMode::Play, Speed::FULL, 0).unwrap();
    db.record(&missed).unwrap();
    p.reset(&song);
    for n in song.notes() {
        p.press(&song, n.pitch, n.start, Speed::FULL);
    }
    db.record(&Take::capture(&song, &p, PlayMode::Play, Speed::new(0.8), 0).unwrap())
        .unwrap();
    let mut perfect = Take::capture(&song, &p, PlayMode::Play, Speed::FULL, 0).unwrap();
    perfect.awards = vec![Achievement::FirstClear; 2];
    assert!(db.record(&perfect).is_err());
    perfect.awards.pop();
    db.record(&perfect).unwrap();
    let rows = db.recent(10).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].previous_accuracy, Some(0.));
    assert_eq!(rows[1].previous_accuracy, None);
    assert_eq!(rows[0].accuracy, 1.);
    assert_eq!(rows[0].awards, Some("First Steps".into()));
}

#[test]
fn lessons_space_complete_bars_once_per_due_day_and_retry_lapses() {
    use keybard::lesson::{Lesson, Review, plan};
    use keybard::performance::Hands;
    use keybard::streak::Day;
    let song = piece();
    let mut reviews = vec![];
    let lesson = |day, rows: &[Review]| plan(&song, Hands::Right, Day(day), rows);
    let attempt = |day, perfect| Review {
        day: Day(day),
        bar: 0,
        judged: 3,
        perfect,
    };
    assert_eq!(plan(&song, Hands::Left, Day(1), &[]), Lesson::Empty);
    reviews.push(Review {
        judged: 1,
        ..attempt(1, true)
    });
    assert_eq!(lesson(1, &reviews), Lesson::New(0));
    reviews.extend([attempt(1, false), attempt(1, true), attempt(1, true)]);
    assert_eq!(lesson(1, &reviews), Lesson::Rest(1));
    assert_eq!(lesson(2, &reviews), Lesson::Review(0));
    reviews.extend([attempt(2, true), attempt(3, true)]);
    assert_eq!(lesson(3, &reviews), Lesson::Rest(2));
    reviews.push(attempt(5, true));
    assert_eq!(lesson(5, &reviews), Lesson::Rest(7));
    reviews.push(attempt(6, false));
    assert_eq!(lesson(6, &reviews), Lesson::Retry(0));
    reviews.push(attempt(7, true));
    assert_eq!(lesson(7, &reviews), Lesson::Rest(1));
}

#[test]
fn daily_review_is_specific_to_tempo_mode_and_hands() {
    use keybard::performance::Hands;
    let song = piece();
    let mut db = History::open(std::path::Path::new(":memory:")).unwrap();
    let mut p = Performance::new(&song);
    for n in song.notes() {
        p.press(&song, n.pitch, n.start, Speed::FULL);
    }
    db.record(&Take::capture(&song, &p, PlayMode::Play, Speed::FULL, 0).unwrap())
        .unwrap();
    let mut read = |mode, hands, speed| db.reviews(song.id(), mode, hands, speed).unwrap();
    assert!(read(PlayMode::Wait, Hands::Both, Speed::FULL).is_empty());
    assert!(read(PlayMode::Play, Hands::Right, Speed::FULL).is_empty());
    assert!(read(PlayMode::Play, Hands::Both, Speed::new(0.8)).is_empty());
    let rows = read(PlayMode::Play, Hands::Both, Speed::FULL);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].bar, rows[0].judged, rows[0].perfect), (0, 3, true));
}

#[test]
fn regression_trained_and_manually_selected_speeds_share_history() {
    let mut db = History::open(std::path::Path::new(":memory:")).unwrap();
    let song = piece();
    let trained = (0..10).fold(0.7, |speed, _| {
        keybard::practice::trainer_speed(speed, true)
    });
    for speed in [Speed::new(1.2), Speed::new(trained)] {
        let mut p = Performance::new(&song);
        p.set_focus(Some(LoopRegion {
            start: Seconds(0.),
            end: song.duration(),
        }));
        for note in song.notes() {
            p.press(&song, note.pitch, note.start, speed);
        }
        db.record(&Take::capture(&song, &p, PlayMode::Play, speed, 0).unwrap())
            .unwrap();
    }
    assert_eq!(db.recent(1).unwrap()[0].previous_accuracy, Some(1.));
    assert_eq!(db.mastery(song.id()).unwrap().len(), 1);
}
