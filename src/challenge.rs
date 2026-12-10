//! Challenges: a dare from the song book, matched to how well you play.
//!
//! "Ode to Joy at 125% speed: no misses", or "Minuet in G, left hand only:
//! every note perfect". A challenge sets the song, speed, hands and whether
//! you read from the staff alone, and names a goal for the run. One is on
//! offer at a time: it lasts the day, and beating it brings the next one
//! straight away. The last [`HISTORY`] are kept.

use clap::ValueEnum;

use crate::builtin::BuiltinSong;
use crate::performance::{Grade, Hands, PlayMode, Score, Speed};
use crate::streak::Day;

/// How many finished challenges are remembered.
pub const HISTORY: usize = 10;

/// A best counts towards your skill at this grade or better.
const SKILLED: Grade = Grade::B;

/// What you read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guide {
    /// The falling bars and key cues, as usual.
    Bars,
    /// Sight-reading: the staff alone.
    StaffOnly,
}

/// What the run has to achieve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// No missed notes (wrong notes are forgiven).
    NoMisses,
    /// No missed or wrong notes: a full combo.
    NoMistakes,
    /// Every note a Perfect.
    AllPerfect,
    /// This grade or better.
    Grade(Grade),
    /// At least this percentage accuracy.
    Accuracy(u8),
}

impl Goal {
    fn met_by(self, score: &Score) -> bool {
        match self {
            Self::NoMisses => score.judged() > 0 && score.missed == 0,
            Self::NoMistakes => score.is_full_combo(),
            Self::AllPerfect => score.is_full_combo() && score.great == 0 && score.good == 0,
            Self::Grade(grade) => score.grade().is_some_and(|g| g <= grade),
            Self::Accuracy(percent) => score
                .accuracy()
                .is_some_and(|a| a * 100.0 >= f32::from(percent) - 1e-3),
        }
    }

    fn describe(self) -> String {
        match self {
            Self::NoMisses => "no misses".to_owned(),
            Self::NoMistakes => "no misses or wrong notes".to_owned(),
            Self::AllPerfect => "every note perfect".to_owned(),
            Self::Grade(grade) => format!("{} or better", grade.label()),
            Self::Accuracy(percent) => format!("{percent}% accuracy or better"),
        }
    }

    fn key(self) -> String {
        match self {
            Self::NoMisses => "no-misses".to_owned(),
            Self::NoMistakes => "no-mistakes".to_owned(),
            Self::AllPerfect => "all-perfect".to_owned(),
            Self::Grade(grade) => format!("grade-{}", grade.label()),
            Self::Accuracy(percent) => format!("accuracy-{percent}"),
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        match key {
            "no-misses" => Some(Self::NoMisses),
            "no-mistakes" => Some(Self::NoMistakes),
            "all-perfect" => Some(Self::AllPerfect),
            _ => {
                if let Some(label) = key.strip_prefix("grade-") {
                    [Grade::S, Grade::A, Grade::B, Grade::C, Grade::D]
                        .into_iter()
                        .find(|g| g.label() == label)
                        .map(Self::Grade)
                } else {
                    key.strip_prefix("accuracy-")?
                        .parse()
                        .ok()
                        .map(Self::Accuracy)
                }
            }
        }
    }
}

/// One challenge: a song, how to play it, and the goal.
#[derive(Debug, Clone, PartialEq)]
pub struct Challenge {
    pub song: BuiltinSong,
    pub speed: Speed,
    pub hands: Hands,
    pub guide: Guide,
    pub goal: Goal,
}

/// A finished run, as a challenge sees it.
#[derive(Debug, Clone, Copy)]
pub struct Try<'a> {
    pub score: &'a Score,
    pub mode: PlayMode,
    pub speed: Speed,
    pub hands: Hands,
    pub guide: Guide,
}

/// How a run went against a challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Met,
    NotMet,
    /// Played on other terms (speed, hands, reading, or with Wait on), so
    /// it doesn't count.
    OffTerms,
}

fn percent(speed: Speed) -> u32 {
    (speed.get() * 100.0).round() as u32
}

impl Challenge {
    /// "Ode to Joy (Beethoven) at 125% speed: no misses".
    pub fn describe(&self) -> String {
        let hands = match self.hands {
            Hands::Both => String::new(),
            one => format!(", {} only", one.label()),
        };
        let speed = match percent(self.speed) {
            100 => String::new(),
            p => format!(" at {p}% speed"),
        };
        let guide = match self.guide {
            Guide::Bars => "",
            Guide::StaffOnly => ", from the staff alone",
        };
        format!(
            "{}{hands}{speed}{guide}: {}",
            self.song.title(),
            self.goal.describe()
        )
    }

    pub fn judge(&self, run: &Try<'_>) -> Verdict {
        let on_terms = run.mode == PlayMode::Play
            && run.hands == self.hands
            && run.guide == self.guide
            && percent(run.speed) == percent(self.speed);
        match (on_terms, self.goal.met_by(run.score)) {
            (false, _) => Verdict::OffTerms,
            (true, true) => Verdict::Met,
            (true, false) => Verdict::NotMet,
        }
    }
}

/// How a challenge ended up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// On offer now.
    Open,
    Done,
    /// Its day passed without it being beaten.
    Lapsed,
}

impl Status {
    fn key(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Done => "done",
            Self::Lapsed => "lapsed",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        [Self::Open, Self::Done, Self::Lapsed]
            .into_iter()
            .find(|s| s.key() == key)
    }
}

/// A challenge and how it went.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub issued: Day,
    pub challenge: Challenge,
    pub status: Status,
}

/// Your skill out of ten: the hardest song you've played to a B with both
/// hands (one hand counts a point less), stretched after three challenges
/// beaten in a row and eased after two that lapsed. `best` gives your best
/// accuracy on a song in Play mode with those hands; `recent` is how your
/// finished challenges went, oldest first.
pub fn skill(best: impl Fn(BuiltinSong, Hands) -> Option<f32>, recent: &[Status]) -> u8 {
    let skilled = |song: BuiltinSong, hands: Hands| {
        best(song, hands).is_some_and(|a| Grade::from_accuracy(a) <= SKILLED)
    };
    let base = BuiltinSong::value_variants()
        .iter()
        .filter_map(|&song| {
            let rank = song.difficulty().get();
            if skilled(song, Hands::Both) {
                Some(rank)
            } else if skilled(song, Hands::Right) || skilled(song, Hands::Left) {
                Some(rank.saturating_sub(1))
            } else {
                None
            }
        })
        .max()
        .unwrap_or(1);
    let ends_with = |status: Status, n: usize| {
        recent.len() >= n && recent[recent.len() - n..].iter().all(|s| *s == status)
    };
    let nudge: i16 = if ends_with(Status::Done, 3) {
        1
    } else if ends_with(Status::Lapsed, 2) {
        -1
    } else {
        0
    };
    (i16::from(base) + nudge).clamp(1, 10) as u8
}

/// The kinds of dare, each with songs pitched against your skill.
#[derive(Debug, Clone, Copy)]
enum Recipe {
    /// An easier song, faster: no misses.
    Faster,
    /// An easier song, one hand: every note perfect.
    Perfect,
    /// A song at your level, one hand: a full combo.
    OneHand,
    /// A harder song, slowed down: a B.
    Stretch,
    /// A song you know, from the staff alone.
    StaffOnly,
    /// A song at your level, both hands: an A.
    Polish,
}

const RECIPES: [Recipe; 6] = [
    Recipe::Faster,
    Recipe::Perfect,
    Recipe::OneHand,
    Recipe::Stretch,
    Recipe::StaffOnly,
    Recipe::Polish,
];

impl Recipe {
    /// Song difficulties to pick from, relative to `skill`.
    fn range(self, skill: u8) -> (u8, u8) {
        let (low, high) = match self {
            Self::Faster | Self::Perfect => (skill.saturating_sub(2), skill.saturating_sub(1)),
            Self::OneHand => (skill, skill + 1),
            Self::Stretch => (skill + 1, skill + 1),
            Self::StaffOnly => (skill.saturating_sub(1), skill),
            Self::Polish => (skill, skill),
        };
        (low.max(1), high.max(1))
    }

    fn make(self, song: BuiltinSong, one_hand: Hands) -> Challenge {
        let (speed, hands, guide, goal) = match self {
            Self::Faster => (1.25, Hands::Both, Guide::Bars, Goal::NoMisses),
            Self::Perfect => (1.0, one_hand, Guide::Bars, Goal::AllPerfect),
            Self::OneHand => (1.0, one_hand, Guide::Bars, Goal::NoMistakes),
            Self::Stretch => (0.75, Hands::Both, Guide::Bars, Goal::Grade(Grade::B)),
            Self::StaffOnly => (0.8, Hands::Both, Guide::StaffOnly, Goal::Accuracy(85)),
            Self::Polish => (1.0, Hands::Both, Guide::Bars, Goal::Grade(Grade::A)),
        };
        Challenge {
            song,
            speed: Speed::new(speed),
            hands,
            guide,
            goal,
        }
    }
}

/// A well-mixed number from `seed` (SplitMix64).
fn mix(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A challenge for `skill`, steering clear of the songs in `avoid`.
fn pick(skill: u8, seed: u64, avoid: &[BuiltinSong]) -> Challenge {
    let roll = mix(seed);
    let recipe = RECIPES[(roll % RECIPES.len() as u64) as usize];
    let (low, high) = recipe.range(skill);
    let fresh: Vec<BuiltinSong> = BuiltinSong::value_variants()
        .iter()
        .copied()
        .filter(|s| !avoid.contains(s))
        .collect();
    let in_range: Vec<BuiltinSong> = fresh
        .iter()
        .copied()
        .filter(|s| (low..=high).contains(&s.difficulty().get()))
        .collect();
    let candidates = if in_range.is_empty() {
        // Nothing fresh at that level: the nearest fresh songs instead.
        let distance = |s: &BuiltinSong| {
            let d = s.difficulty().get();
            low.saturating_sub(d).max(d.saturating_sub(high))
        };
        let nearest = fresh.iter().map(distance).min().unwrap_or(0);
        fresh
            .into_iter()
            .filter(|s| distance(s) == nearest)
            .collect()
    } else {
        in_range
    };
    let song = candidates
        .get(((roll >> 8) % candidates.len().max(1) as u64) as usize)
        .copied()
        .unwrap_or(BuiltinSong::Twinkle);
    let one_hand = if (roll >> 20) & 1 == 0 {
        Hands::Right
    } else {
        Hands::Left
    };
    recipe.make(song, one_hand)
}

/// The challenge on offer and the ones before it, oldest first.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChallengeLog {
    entries: Vec<Entry>,
}

/// Songs of this many latest challenges aren't picked again.
const FRESH_FOR: usize = 3;

impl ChallengeLog {
    /// The challenge on offer, if there is one.
    pub fn current(&self) -> Option<&Challenge> {
        self.entries
            .last()
            .filter(|e| e.status == Status::Open)
            .map(|e| &e.challenge)
    }

    /// The challenge on offer `today`: yesterday's lapses, and a new one is
    /// picked for `skill` when there's none.
    pub fn refresh(&mut self, today: Day, skill: u8) -> &Challenge {
        if let Some(last) = self.entries.last_mut()
            && last.status == Status::Open
            && last.issued != today
        {
            last.status = Status::Lapsed;
        }
        if self.current().is_none() {
            let avoid: Vec<BuiltinSong> = self
                .entries
                .iter()
                .rev()
                .take(FRESH_FOR)
                .map(|e| e.challenge.song)
                .collect();
            let seed = u64::from(today.0) << 16 | self.entries.len() as u64;
            self.entries.push(Entry {
                issued: today,
                challenge: pick(skill, seed, &avoid),
                status: Status::Open,
            });
            let excess = self.entries.len().saturating_sub(HISTORY + 1);
            self.entries.drain(..excess);
        }
        &self.entries[self.entries.len() - 1].challenge
    }

    /// Mark the challenge on offer beaten; false if there's none.
    pub fn complete(&mut self) -> bool {
        match self.entries.last_mut() {
            Some(last) if last.status == Status::Open => {
                last.status = Status::Done;
                true
            }
            _ => false,
        }
    }

    /// Finished challenges, newest first, at most [`HISTORY`].
    pub fn recent(&self) -> impl Iterator<Item = &Entry> {
        self.entries
            .iter()
            .rev()
            .filter(|e| e.status != Status::Open)
            .take(HISTORY)
    }

    /// How the finished challenges went, oldest first (for [`skill`]).
    pub fn statuses(&self) -> Vec<Status> {
        let mut statuses: Vec<Status> = self.recent().map(|e| e.status).collect();
        statuses.reverse();
        statuses
    }

    /// One line per challenge: day, status, song, speed %, hands, reading
    /// and goal, tab-separated.
    pub fn to_text(&self) -> String {
        self.entries
            .iter()
            .map(|e| {
                let c = &e.challenge;
                let song = c
                    .song
                    .to_possible_value()
                    .map(|v| v.get_name().to_owned())
                    .unwrap_or_default();
                let hands = match c.hands {
                    Hands::Both => "both",
                    Hands::Right => "right",
                    Hands::Left => "left",
                };
                let guide = match c.guide {
                    Guide::Bars => "bars",
                    Guide::StaffOnly => "staff",
                };
                format!(
                    "{}\t{}\t{song}\t{}\t{hands}\t{guide}\t{}\n",
                    e.issued.0,
                    e.status.key(),
                    percent(c.speed),
                    c.goal.key()
                )
            })
            .collect()
    }

    /// Read [`Self::to_text`]'s lines, skipping any that don't parse.
    pub fn from_text(text: &str) -> Self {
        let entries = text.lines().filter_map(parse_entry).collect();
        Self { entries }
    }
}

fn parse_entry(line: &str) -> Option<Entry> {
    let mut fields = line.split('\t');
    let mut next = || fields.next();
    let issued = Day(next()?.parse().ok()?);
    let status = Status::from_key(next()?)?;
    let song = BuiltinSong::from_str(next()?, false).ok()?;
    let speed = Speed::new(next()?.parse::<f32>().ok()? / 100.0);
    let hands = match next()? {
        "both" => Hands::Both,
        "right" => Hands::Right,
        "left" => Hands::Left,
        _ => return None,
    };
    let guide = match next()? {
        "bars" => Guide::Bars,
        "staff" => Guide::StaffOnly,
        _ => return None,
    };
    let goal = Goal::from_key(next()?)?;
    Some(Entry {
        issued,
        challenge: Challenge {
            song,
            speed,
            hands,
            guide,
            goal,
        },
        status,
    })
}
