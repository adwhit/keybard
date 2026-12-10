use keybard::builtin::BuiltinSong;
use keybard::challenge::{
    Challenge, ChallengeLog, Goal, Guide, HISTORY, Status, Try, Verdict, skill,
};
use keybard::performance::{Grade, Hands, PlayMode, Score, Speed};
use keybard::streak::Day;

fn ode_faster() -> Challenge {
    Challenge {
        song: BuiltinSong::OdeToJoy,
        speed: Speed::new(1.25),
        hands: Hands::Both,
        guide: Guide::Bars,
        goal: Goal::NoMisses,
    }
}

fn score(perfect: usize, great: usize, missed: usize, wrong: usize) -> Score {
    Score {
        perfect,
        great,
        missed,
        wrong,
        ..Score::default()
    }
}

fn attempt(challenge: &Challenge, score: &Score) -> Verdict {
    challenge.judge(&Try {
        score,
        mode: PlayMode::Play,
        speed: challenge.speed,
        hands: challenge.hands,
        guide: challenge.guide,
    })
}

#[test]
fn challenges_read_like_a_dare() {
    assert_eq!(
        ode_faster().describe(),
        "Ode to Joy (Beethoven) at 125% speed: no misses"
    );
    let minuet = Challenge {
        song: BuiltinSong::Minuet,
        speed: Speed::FULL,
        hands: Hands::Left,
        guide: Guide::Bars,
        goal: Goal::AllPerfect,
    };
    assert_eq!(
        minuet.describe(),
        "Minuet in G (Petzold), simplified, left hand only: every note perfect"
    );
    let reading = Challenge {
        song: BuiltinSong::Twinkle,
        speed: Speed::new(0.8),
        hands: Hands::Both,
        guide: Guide::StaffOnly,
        goal: Goal::Accuracy(85),
    };
    assert_eq!(
        reading.describe(),
        "Twinkle, Twinkle, Little Star at 80% speed, from the staff alone: 85% accuracy or better"
    );
}

#[test]
fn goals_are_judged_on_the_finished_run() {
    let c = ode_faster();
    assert_eq!(
        attempt(&c, &score(20, 5, 0, 3)),
        Verdict::Met,
        "wrong notes aren't misses"
    );
    assert_eq!(attempt(&c, &score(20, 5, 1, 0)), Verdict::NotMet);
    assert_eq!(
        attempt(&c, &score(0, 0, 0, 0)),
        Verdict::NotMet,
        "nothing played"
    );

    let clean = Challenge {
        goal: Goal::NoMistakes,
        ..c.clone()
    };
    assert_eq!(attempt(&clean, &score(20, 5, 0, 1)), Verdict::NotMet);
    assert_eq!(attempt(&clean, &score(20, 5, 0, 0)), Verdict::Met);

    let perfect = Challenge {
        goal: Goal::AllPerfect,
        ..c.clone()
    };
    assert_eq!(attempt(&perfect, &score(20, 1, 0, 0)), Verdict::NotMet);
    assert_eq!(attempt(&perfect, &score(25, 0, 0, 0)), Verdict::Met);

    let graded = Challenge {
        goal: Goal::Grade(Grade::A),
        ..c.clone()
    };
    assert_eq!(
        attempt(&graded, &score(25, 0, 0, 0)),
        Verdict::Met,
        "S beats A"
    );
    assert_eq!(attempt(&graded, &score(5, 0, 20, 0)), Verdict::NotMet);
}

#[test]
fn a_run_on_other_settings_doesnt_count() {
    let c = ode_faster();
    let s = score(25, 0, 0, 0);
    let base = Try {
        score: &s,
        mode: PlayMode::Play,
        speed: c.speed,
        hands: c.hands,
        guide: c.guide,
    };
    assert_eq!(c.judge(&base), Verdict::Met);
    let slower = Try {
        speed: Speed::FULL,
        ..base
    };
    assert_eq!(c.judge(&slower), Verdict::OffTerms);
    let waited = Try {
        mode: PlayMode::Wait,
        ..base
    };
    assert_eq!(c.judge(&waited), Verdict::OffTerms);
    let one_hand = Try {
        hands: Hands::Right,
        ..base
    };
    assert_eq!(c.judge(&one_hand), Verdict::OffTerms);
}

#[test]
fn skill_follows_your_bests_and_recent_challenges() {
    let none = |_: BuiltinSong, _: Hands| None;
    assert_eq!(skill(none, &[]), 1, "a beginner until shown otherwise");
    // A B on Jingle Bells (difficulty 3) with both hands.
    let jingle = |song: BuiltinSong, hands: Hands| {
        (song == BuiltinSong::JingleBells && hands == Hands::Both).then_some(0.7)
    };
    assert_eq!(skill(jingle, &[]), 3);
    // One hand only counts for a little less; a poor run not at all.
    let one_hand = |song: BuiltinSong, hands: Hands| {
        (song == BuiltinSong::JingleBells && hands == Hands::Left).then_some(0.9)
    };
    assert_eq!(skill(one_hand, &[]), 2);
    let poor = |song: BuiltinSong, _: Hands| (song == BuiltinSong::FurElise).then_some(0.3);
    assert_eq!(skill(poor, &[]), 1);
    // Three in a row done: stretch. Two lapsed: ease off.
    let done = [Status::Done; 3];
    assert_eq!(skill(jingle, &done), 4);
    assert_eq!(
        skill(jingle, &[Status::Done, Status::Lapsed, Status::Lapsed]),
        2
    );
}

#[test]
fn a_challenge_lasts_the_day_unless_you_beat_it() {
    let mut log = ChallengeLog::default();
    let first = log.refresh(Day(100), 3).clone();
    assert_eq!(log.refresh(Day(100), 3), &first, "the same all day");
    assert!(log.recent().next().is_none(), "nothing finished yet");

    // Beaten: a new one straight away, and the old one is history.
    assert!(log.complete());
    assert!(!log.complete(), "only once");
    let second = log.refresh(Day(100), 3).clone();
    assert_ne!(second, first);
    let recent: Vec<_> = log.recent().collect();
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].challenge, first);
    assert_eq!(recent[0].status, Status::Done);

    // Left a day: it lapses and tomorrow brings a new one.
    let third = log.refresh(Day(101), 3).clone();
    assert_ne!(third, second);
    let statuses: Vec<Status> = log.recent().map(|e| e.status).collect();
    assert_eq!(statuses, vec![Status::Lapsed, Status::Done], "newest first");
}

#[test]
fn history_keeps_the_last_ten() {
    let mut log = ChallengeLog::default();
    (0..15).for_each(|d| {
        log.refresh(Day(200 + d), 4);
    });
    assert_eq!(log.recent().count(), HISTORY);
    assert_eq!(HISTORY, 10);
}

#[test]
fn challenges_vary_and_suit_the_player() {
    use std::collections::HashSet;
    let mut log = ChallengeLog::default();
    let picks: Vec<Challenge> = (0..30)
        .map(|d| log.refresh(Day(300 + d), 3).clone())
        .collect();
    let songs: HashSet<_> = picks.iter().map(|c| c.song).collect();
    assert!(songs.len() >= 6, "{songs:?}");
    let goals: HashSet<_> = picks
        .iter()
        .map(|c| std::mem::discriminant(&c.goal))
        .collect();
    assert!(goals.len() >= 4);
    assert!(picks.iter().any(|c| c.hands != Hands::Both));
    assert!(picks.iter().any(|c| c.guide == Guide::StaffOnly));
    assert!(picks.iter().any(|c| c.speed.get() > 1.0));
    // Nothing far beyond a skill of 3, and no song twice running.
    assert!(picks.iter().all(|c| c.song.difficulty().get() <= 5));
    assert!(picks.windows(2).all(|w| w[0].song != w[1].song));
    // A beginner gets beginner songs.
    let mut log = ChallengeLog::default();
    (0..20).for_each(|d| {
        let c = log.refresh(Day(400 + d), 1).clone();
        assert!(c.song.difficulty().get() <= 2, "{c:?}");
    });
}

#[test]
fn the_log_round_trips_through_text() {
    let mut log = ChallengeLog::default();
    log.refresh(Day(500), 2);
    log.complete();
    log.refresh(Day(500), 2);
    log.refresh(Day(501), 2);
    let text = log.to_text();
    let back = ChallengeLog::from_text(&text);
    assert_eq!(back, log);
    // Junk lines are skipped.
    let messy = format!("nonsense\n{text}\n1\tdone\tno-such-song\t100\tboth\tbars\tno-misses\n");
    assert_eq!(ChallengeLog::from_text(&messy), log);
}
