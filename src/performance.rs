//! Game rules: how song time advances in each play mode, and how key presses
//! are judged against the score. Pure logic, no Bevy.

mod insights;
mod pitches;
pub use pitches::{PitchCount, PitchRow};
mod score;

pub use insights::{Expression, Insights, LOUDNESS_LEAN, MOST_MISSED, Tendency, TimingSpread};
pub use keybard_clock::Speed;
pub use score::{Grade, HIT_WINDOW, Heat, Score, Timing};

use crate::dynamics::{self, Touch, Velocity};
use crate::music::MidiNote;
use crate::practice::LoopRegion;
use crate::song::{Hand, Note, NoteId, Seconds, Song};

/// Whose notes to consider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Anyone,
    Player,
    Computer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum PlayMode {
    /// Time keeps flowing; notes you don't play in time are missed.
    #[default]
    Play,
    /// The song plays itself, with sound.
    Listen,
    /// Time stops at each note until you play it.
    Wait,
}

impl PlayMode {
    /// In the order offered: playing first.
    pub const ALL: [Self; 3] = [Self::Play, Self::Listen, Self::Wait];

    /// The mode a `run` is played in, given the Wait toggle.
    pub fn of(run: Run, wait: Wait) -> Self {
        match (run, wait) {
            (Run::Listen, _) => Self::Listen,
            (Run::Play, Wait::Off) => Self::Play,
            (Run::Play, Wait::On) => Self::Wait,
        }
    }

    /// The kind of run this is, and the Wait toggle that gives it. A listen
    /// says nothing about the toggle, so it comes back off.
    pub fn split(self) -> (Run, Wait) {
        match self {
            Self::Listen => (Run::Listen, Wait::Off),
            Self::Play => (Run::Play, Wait::Off),
            Self::Wait => (Run::Play, Wait::On),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Listen => "Listen",
            Self::Wait => "Wait",
            Self::Play => "Play",
        }
    }

    /// Whether the player's presses are judged and scored.
    pub fn is_scored(self) -> bool {
        self != Self::Listen
    }
}

/// What a run of the song is: you playing it, or it playing itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Run {
    #[default]
    Play,
    Listen,
}

/// Whether your runs wait at each note until you play it, instead of
/// keeping time. A setting, kept between runs; listening ignores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Wait {
    #[default]
    Off,
    On,
}

impl Wait {
    pub fn toggled(self) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On => Self::Off,
        }
    }
}

/// Which hands the player is practising; the rest is played automatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Hands {
    #[default]
    Both,
    Right,
    Left,
}

impl Hands {
    pub const ALL: [Self; 3] = [Self::Both, Self::Right, Self::Left];

    pub fn includes(self, hand: Hand) -> bool {
        match (self, hand) {
            (Self::Both, _) | (Self::Right, Hand::Right) | (Self::Left, Hand::Left) => true,
            (Self::Right, Hand::Left) | (Self::Left, Hand::Right) => false,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Both => Self::Right,
            Self::Right => Self::Left,
            Self::Left => Self::Both,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Both => "both hands",
            Self::Right => "right hand",
            Self::Left => "left hand",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteStatus {
    Pending,
    Hit(Timing),
    /// Played by the computer in Listen mode; not scored.
    AutoPlayed,
    Missed,
    /// Jumped over by seeking; not scored.
    Skipped,
}

/// A successful press.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Judgement {
    pub note: NoteId,
    pub timing: Timing,
    /// How far from the note's start the press was (negative = early).
    pub offset: Seconds,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PressOutcome {
    Hit(Judgement),
    /// Matched no pending note.
    Wrong,
}

/// Result of moving the clock forward.
#[derive(Debug, Clone, PartialEq)]
pub struct Advance {
    pub time: Seconds,
    /// Notes the computer played for you (Listen mode), to be sounded.
    pub auto_played: Vec<NoteId>,
    /// Notes that slipped past unplayed (Play mode).
    pub missed: Vec<NoteId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Performance {
    statuses: Vec<NoteStatus>,
    /// All notes before this cursor are resolved. Only seek can rearm them.
    resolved_prefix: usize,
    practice_only: bool,
    midi_offset: Seconds,
    score: Score,
    /// In Wait mode, the blocking onset and elapsed real time at that onset.
    waiting: Option<WaitGate>,
    hands: Hands,
    training_hands: Option<Hands>,
    /// A drilled section: only notes starting in it are the player's.
    focus: Option<LoopRegion>,
    /// Timing of each hit note (negative = early), for insights.
    pub(crate) offsets: Vec<Seconds>,
    /// How hard each hit note was played, when the keyboard can tell.
    pub(crate) touches: Vec<Option<Velocity>>,
    down: std::collections::HashMap<MidiNote, (NoteId, Seconds)>,
    pub(crate) lengths: Vec<Option<Seconds>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct WaitGate {
    onset: Seconds,
    elapsed: Seconds,
}

impl Performance {
    pub fn new(song: &Song) -> Self {
        Self {
            practice_only: false,
            midi_offset: Seconds(0.),
            resolved_prefix: 0,
            statuses: vec![NoteStatus::Pending; song.notes().len()],
            score: Score::default(),
            waiting: None,
            hands: Hands::Both,
            training_hands: None,
            focus: None,
            offsets: vec![Seconds(0.0); song.notes().len()],
            touches: vec![None; song.notes().len()],
            down: Default::default(),
            lengths: vec![None; song.notes().len()],
        }
    }

    pub fn set_midi_offset(&mut self, ms: i16) {
        self.midi_offset = Seconds(f32::from(ms.clamp(-150, 150)) / 1000.);
    }

    pub fn late_window(&self, speed: Speed) -> Seconds {
        Timing::Good
            .bounds(speed, Seconds(self.midi_offset.0.max(0.)))
            .1
    }

    pub fn hands(&self) -> Hands {
        self.training_hands.unwrap_or(self.hands)
    }

    pub(crate) fn set_training_hands(&mut self, hands: Option<Hands>) {
        self.training_hands = hands;
    }

    pub(crate) fn preferred_hands(&self) -> Hands {
        self.hands
    }

    /// Choose which hands the player is responsible for.
    pub fn set_hands(&mut self, hands: Hands) {
        self.hands = hands;
    }

    /// Limit the player's part to notes starting in `region` (a drilled
    /// section); the computer plays the rest, as a warm-up and a tail.
    pub fn set_focus(&mut self, region: Option<LoopRegion>) {
        self.practice_only |= region.is_some();
        self.focus = region;
    }

    pub fn focus(&self) -> Option<LoopRegion> {
        self.focus
    }

    /// Whether the player (rather than the computer) plays this note.
    pub fn is_players(&self, song: &Song, id: NoteId) -> bool {
        self.owns(song.note(id))
    }

    /// The player's notes: their hands, within the focus if there is one.
    fn owns(&self, note: &Note) -> bool {
        self.hands().includes(note.hand) && self.focus.is_none_or(|r| r.contains(note.start))
    }

    pub fn status(&self, id: NoteId) -> NoteStatus {
        self.statuses[id.0]
    }

    pub fn score(&self) -> &Score {
        &self.score
    }

    /// During count-in the player can still configure a fresh attempt.
    pub fn settings_changed(&mut self, time: Seconds) {
        self.practice_only |= time.0 >= 0. || self.score.judged() > 0 || self.score.wrong > 0;
    }

    pub fn practice_only(&self) -> bool {
        self.practice_only
    }

    /// Each owned note must be judged exactly once to qualify.
    pub fn complete_run(&self, song: &Song) -> bool {
        !self.practice_only
            && self.score.judged() > 0
            && self.score.judged() == song.notes().iter().filter(|note| self.owns(note)).count()
    }

    /// Prepare to play from `time`: everything from there on is pending again,
    /// anything earlier that was never played is skipped.
    pub fn seek(&mut self, song: &Song, time: Seconds) {
        self.settings_changed(time);
        self.down.clear();
        self.resolved_prefix = song.notes().partition_point(|n| n.start < time);
        song.iter()
            .filter(|(_, note)| note.start >= time)
            .for_each(|(id, _)| {
                self.touches[id.0] = None;
                self.lengths[id.0] = None;
            });
        song.iter().for_each(|(id, note)| {
            let status = &mut self.statuses[id.0];
            *status = match *status {
                _ if note.start >= time => NoteStatus::Pending,
                NoteStatus::Pending => NoteStatus::Skipped,
                other => other,
            };
        });
        self.waiting = None;
    }

    /// Start the streak again from nothing, as at a drilled section's
    /// restart: unlike a miss, nothing counts against the player.
    pub fn restart_streak(&mut self) {
        self.score.combo = 0;
    }

    pub fn reset(&mut self, song: &Song) {
        let (hands, focus) = (self.hands, self.focus);
        *self = Self::new(song);
        self.hands = hands;
        self.set_focus(focus);
    }

    fn region_statuses<'a>(
        &'a self,
        song: &'a Song,
        region: LoopRegion,
    ) -> impl Iterator<Item = NoteStatus> {
        let notes = song.notes();
        let first = notes.partition_point(|n| n.start < region.start);
        let end = notes.partition_point(|n| n.start < region.end);
        (first..end)
            .filter(|&i| self.owns(&notes[i]))
            .map(|i| self.statuses[i])
    }

    pub(crate) fn started_in(&self, song: &Song, region: LoopRegion) -> bool {
        self.region_statuses(song, region)
            .any(|s| s != NoteStatus::Pending)
    }

    pub(crate) fn has_pending_in(&self, song: &Song, region: LoopRegion) -> bool {
        self.region_statuses(song, region)
            .any(|s| s == NoteStatus::Pending)
    }

    /// Pending notes up to a monotonic cutoff, clipped to the drill.
    fn pending_while(
        &mut self,
        song: &Song,
        owner: Owner,
        due: impl Fn(Seconds) -> bool,
    ) -> Vec<NoteId> {
        while self
            .statuses
            .get(self.resolved_prefix)
            .is_some_and(|s| *s != NoteStatus::Pending)
        {
            self.resolved_prefix += 1;
        }
        song.notes()
            .iter()
            .enumerate()
            .skip(self.resolved_prefix)
            .map(|(i, n)| (NoteId(i), n))
            .take_while(|(_, n)| self.focus.is_none_or(|r| n.start < r.end) && due(n.start))
            .filter(|(id, _)| self.statuses[id.0] == NoteStatus::Pending)
            .filter(|(_, n)| match owner {
                Owner::Anyone => true,
                Owner::Player => self.owns(n),
                Owner::Computer => !self.owns(n),
            })
            .map(|(id, _)| id)
            .collect()
    }

    fn auto_play(&mut self, ids: &[NoteId]) {
        ids.iter()
            .for_each(|id| self.statuses[id.0] = NoteStatus::AutoPlayed);
    }

    /// Move the clock from `from` towards `to` according to the play mode.
    pub fn advance(
        &mut self,
        song: &Song,
        speed: Speed,
        mode: PlayMode,
        from: Seconds,
        to: Seconds,
    ) -> Advance {
        let previous_gate = self.waiting.take();
        match mode {
            PlayMode::Listen => {
                let auto_played = self.pending_while(song, Owner::Anyone, |start| start < to);
                self.auto_play(&auto_played);
                Advance {
                    time: to,
                    auto_played,
                    missed: Vec::new(),
                }
            }
            PlayMode::Wait => {
                let gate = self
                    .pending_while(song, Owner::Player, |start| start <= to)
                    .first()
                    .map(|id| song.note(*id).start);
                let time = if let Some(onset) = gate {
                    let stop = Seconds(onset.0.max(from.0));
                    let elapsed = previous_gate
                        .filter(|g| g.onset == onset)
                        .map_or(Seconds(0.), |g| g.elapsed);
                    self.waiting = Some(WaitGate {
                        onset,
                        elapsed: elapsed + Seconds((to - stop).0 / speed.get()),
                    });
                    stop
                } else {
                    to
                };
                // The computer's part sounds as soon as the clock reaches it,
                // even while it waits for the player at the same instant.
                let auto_played = self.pending_while(song, Owner::Computer, |start| start <= time);
                self.auto_play(&auto_played);
                Advance {
                    time,
                    auto_played,
                    missed: Vec::new(),
                }
            }
            PlayMode::Play => {
                let auto_played = self.pending_while(song, Owner::Computer, |start| start < to);
                self.auto_play(&auto_played);
                let late = self.late_window(speed);
                let missed = self.pending_while(song, Owner::Player, |start| start + late < to);
                missed.iter().for_each(|id| {
                    self.statuses[id.0] = NoteStatus::Missed;
                    self.score.record_miss();
                });
                Advance {
                    time: to,
                    auto_played,
                    missed,
                }
            }
        }
    }

    /// Accuracy of the player's judged notes in each bar (`None` where
    /// nothing has been judged yet), for spotting weak sections.
    pub fn bar_accuracy(&self, song: &Song) -> Vec<Option<f32>> {
        let bars = song.bar_count();
        let mut sums = vec![(0.0_f32, 0_u32); bars];
        song.iter()
            .filter(|(_, n)| self.owns(n))
            .filter_map(|(id, n)| {
                let earned = match self.statuses[id.0] {
                    NoteStatus::Hit(timing) => timing.weight(),
                    NoteStatus::Missed => 0.0,
                    NoteStatus::Pending | NoteStatus::AutoPlayed | NoteStatus::Skipped => {
                        return None;
                    }
                };
                let index = song.bar_index(n.start).min(bars - 1);
                Some((index, earned))
            })
            .for_each(|(index, earned)| {
                sums[index].0 += earned;
                sums[index].1 += 1;
            });
        sums.into_iter()
            .map(|(earned, count)| (count > 0).then_some(earned / count as f32))
            .collect()
    }

    /// Whether every one of the player's notes in a (0-based) bar was hit
    /// Perfect. Bars with none of the player's notes never count.
    pub fn bar_is_perfect(&self, song: &Song, bar: usize) -> bool {
        let first = song
            .notes()
            .partition_point(|n| song.bar_index(n.start) < bar);
        let mut notes = song
            .notes()
            .iter()
            .enumerate()
            .skip(first)
            .take_while(|(_, n)| song.bar_index(n.start) == bar)
            .map(|(i, n)| (NoteId(i), n))
            .filter(|(_, n)| self.owns(n))
            .peekable();
        notes.peek().is_some()
            && notes.all(|(id, _)| self.statuses[id.0] == NoteStatus::Hit(Timing::Perfect))
    }

    /// Physical key duration in score time. Pedal sustain is independent.
    pub fn release(&mut self, pitch: MidiNote, time: Seconds) {
        if let Some((id, start)) = self.down.remove(&pitch)
            && time > start
        {
            self.lengths[id.0] = Some(time - start);
        }
    }

    /// What to work on, from the player's judged notes.
    pub fn insights(&self, song: &Song) -> Insights {
        let judged = |hand: Hand| {
            let weights: Vec<f32> = song
                .iter()
                .filter(|(_, n)| n.hand == hand && self.owns(n))
                .filter_map(|(id, _)| match self.statuses[id.0] {
                    NoteStatus::Hit(t) => Some(t.weight()),
                    NoteStatus::Missed => Some(0.0),
                    NoteStatus::Pending | NoteStatus::AutoPlayed | NoteStatus::Skipped => None,
                })
                .collect();
            (!weights.is_empty()).then(|| weights.iter().sum::<f32>() / weights.len() as f32)
        };
        let hit_offsets: Vec<(Seconds, f32)> = song
            .iter()
            .filter(|(id, n)| self.owns(n) && matches!(self.statuses[id.0], NoteStatus::Hit(_)))
            .map(|(id, n)| (n.start, self.offsets[id.0].0))
            .collect();
        let mean_offset = (!hit_offsets.is_empty()).then(|| {
            Seconds(
                hit_offsets.iter().map(|(_, offset)| offset).sum::<f32>()
                    / hit_offsets.len() as f32,
            )
        });
        let mut misses: Vec<(MidiNote, usize)> = Vec::new();
        song.iter()
            .filter(|(id, n)| self.owns(n) && self.statuses[id.0] == NoteStatus::Missed)
            .for_each(
                |(_, n)| match misses.iter_mut().find(|(p, _)| *p == n.pitch) {
                    Some((_, count)) => *count += 1,
                    None => misses.push((n.pitch, 1)),
                },
            );
        misses.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        misses.truncate(MOST_MISSED);
        let (held, written) = song
            .iter()
            .filter_map(|(id, n)| {
                let duration = self.lengths[id.0]?;
                (self.owns(n) && n.duration.0 > 0.).then_some((duration.0, n.duration.0))
            })
            .fold((0., 0.), |(held, written), (h, w)| (held + h, written + w));
        Insights {
            spread: TimingSpread::measure(&hit_offsets),
            held_fraction: (written > 0.).then(|| held / written),
            right_accuracy: judged(Hand::Right),
            left_accuracy: judged(Hand::Left),
            mean_offset,
            most_missed: misses,
            dynamics: self.expression(song),
        }
    }

    /// Record how hard a hit note was played (touch-sensitive input only).
    pub fn touch(&mut self, id: NoteId, velocity: Velocity) {
        self.touches[id.0] = Some(velocity);
    }

    /// How the touch of hit notes compares with their marked dynamics.
    fn expression(&self, song: &Song) -> Option<Expression> {
        let steps: Vec<i32> = song
            .iter()
            .filter(|(id, _)| matches!(self.statuses[id.0], NoteStatus::Hit(_)))
            .filter_map(|(id, n)| self.touches[id.0].map(|v| dynamics::level_steps(v, n.velocity)))
            .collect();
        (!steps.is_empty()).then(|| {
            let count = steps.len() as f32;
            let as_marked = steps
                .iter()
                .filter(|s| s.abs() <= dynamics::TOUCH_TOLERANCE)
                .count() as f32
                / count;
            let mean = steps.iter().sum::<i32>() as f32 / count;
            Expression {
                as_marked,
                lean: match mean {
                    m if m > LOUDNESS_LEAN => Touch::TooLoud,
                    m if m < -LOUDNESS_LEAN => Touch::TooSoft,
                    _ => Touch::AsMarked,
                },
            }
        })
    }

    /// Bound both hints and grading by the same inclusive time window.
    fn candidates<'a>(
        &'a self,
        song: &'a Song,
        time: Seconds,
        speed: Speed,
        latency: Seconds,
    ) -> impl Iterator<Item = (NoteId, &'a Note)> {
        // Round the endpoints once on the score clock. Subtracting two
        // hour-long timestamps first can move an exact hit outside the window.
        let (early, late) = Timing::Good.bounds(speed, latency);
        let first = song.notes().partition_point(|n| n.start + late < time);
        song.notes()
            .iter()
            .enumerate()
            .skip(first)
            .take_while(move |(_, n)| n.start + early <= time)
            .filter(|(i, n)| self.statuses[*i] == NoteStatus::Pending && self.owns(n))
            .map(|(i, n)| (NoteId(i), n))
    }

    /// The player's pending note due near `time` whose pitch is closest to
    /// `pitch`, to suggest after a wrong press.
    pub fn expected_near(
        &self,
        song: &Song,
        speed: Speed,
        pitch: MidiNote,
        time: Seconds,
    ) -> Option<NoteId> {
        self.candidates(song, time, speed, Seconds(0.))
            .min_by_key(|(_, n)| (i16::from(n.pitch.value()) - i16::from(pitch.value())).abs())
            .map(|(id, _)| id)
    }

    /// Judge a press at `time`, played at `speed` (which scales the points).
    pub fn press(
        &mut self,
        song: &Song,
        pitch: MidiNote,
        time: Seconds,
        speed: Speed,
    ) -> PressOutcome {
        self.judge_press(song, pitch, time, speed, Seconds(0.))
    }

    pub fn press_midi(
        &mut self,
        song: &Song,
        pitch: MidiNote,
        time: Seconds,
        speed: Speed,
    ) -> PressOutcome {
        self.judge_press(song, pitch, time, speed, self.midi_offset)
    }

    fn judge_press(
        &mut self,
        song: &Song,
        pitch: MidiNote,
        time: Seconds,
        speed: Speed,
        latency: Seconds,
    ) -> PressOutcome {
        let adjusted = time - Seconds(latency.0 * speed.get());
        let candidate = self
            .candidates(song, time, speed, latency)
            .filter(|(_, n)| n.pitch == pitch)
            .min_by(|(_, a), (_, b)| {
                // Calibration may put the next repetition closer than the
                // onset holding Wait mode. Release that onset first.
                let blocking = |n: &Note| self.waiting.is_some_and(|g| g.onset == n.start);
                blocking(b).cmp(&blocking(a)).then_with(|| {
                    (a.start.0 - adjusted.0)
                        .abs()
                        .total_cmp(&(b.start.0 - adjusted.0).abs())
                })
            });
        match candidate {
            Some((id, note)) => {
                let waited = self
                    .waiting
                    .filter(|g| g.onset == note.start)
                    .map_or(Seconds(0.), |g| g.elapsed);
                let offset = Seconds((time - note.start).0 / speed.get()) + waited - latency;
                // Wait mode still accepts a late answer after a long stop.
                let timing =
                    Timing::at(note.start, time, speed, latency - waited).unwrap_or(Timing::Good);
                self.statuses[id.0] = NoteStatus::Hit(timing);
                self.offsets[id.0] = offset;
                self.down.insert(pitch, (id, time));
                self.score.record_hit(timing, speed);
                PressOutcome::Hit(Judgement {
                    note: id,
                    timing,
                    offset,
                })
            }
            None => {
                self.score.record_wrong();
                PressOutcome::Wrong
            }
        }
    }
}
