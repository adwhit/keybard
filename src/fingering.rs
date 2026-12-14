//! Automatic piano fingering.
//!
//! Each hand's notes are grouped into chords (notes starting together), and a
//! dynamic programme picks the finger assignment with the lowest total cost.
//! The costs are a simplified piano-ergonomics model:
//!
//! * each finger naturally covers one white key, so stretching or squeezing
//!   between consecutive notes costs the mismatch;
//! * passing the thumb under (going up) or a finger over the thumb (going
//!   down) is allowed at a moderate cost, cheapest with the middle finger;
//!   any other crossing is heavily penalised;
//! * moving to a new note with the same finger costs a lot, repeating a note
//!   with the same finger costs nothing;
//! * thumbs (and to a lesser degree pinkies) prefer white keys, and a thumb
//!   reaching in to a black key between notes other fingers play on white
//!   keys costs more again;
//! * a crossing is easiest with the thumb on a white key and the finger
//!   crossing it on a black one: the black key sits higher and further in,
//!   out of the thumb's way;
//! * after a held note or a rest the hand has time to lift and resettle, so
//!   moving it costs only a little. The next phrase then can't bend the
//!   fingering of the one before to suit itself.
//!
//! The left hand is handled by mirroring pitch, so finger 1 is always the
//! finger nearest the middle of the keyboard.
//!
//! A passage that comes back (same notes, rhythm and written fingers,
//! starting at the same point in the bar) is fingered the same way every time: learners memorise fingering with the
//! notes, so a reprise shouldn't change it because of what came just before.

use crate::music::{KeyColor, MidiNote};
use crate::song::{Hand, Note, Seconds};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Finger {
    Thumb,
    Index,
    Middle,
    Ring,
    Pinky,
}

impl Finger {
    pub const ALL: [Self; 5] = [
        Self::Thumb,
        Self::Index,
        Self::Middle,
        Self::Ring,
        Self::Pinky,
    ];

    pub fn from_number(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.number() == number)
    }

    /// Conventional piano finger number, 1 (thumb) to 5 (pinky).
    pub fn number(self) -> u8 {
        match self {
            Self::Thumb => 1,
            Self::Index => 2,
            Self::Middle => 3,
            Self::Ring => 4,
            Self::Pinky => 5,
        }
    }

    fn index(self) -> i32 {
        i32::from(self.number())
    }
}

/// A note as the fingering model sees it.
#[derive(Debug, Clone, Copy)]
struct Key {
    /// Diatonic position, mirrored for the left hand so it always increases
    /// away from the thumb.
    x: i32,
    pitch: MidiNote,
}

impl Key {
    fn new(note: &Note) -> Self {
        let step = note.pitch.diatonic_step();
        Self {
            x: match note.hand {
                Hand::Right => step,
                Hand::Left => -step,
            },
            pitch: note.pitch,
        }
    }
}

const SAME_FINGER_MOVE: f32 = 8.0;
/// Changing finger on a repeated note is a deliberate technique, not a free
/// way to reposition: it costs more than a one-key stretch.
const FINGER_SWAP_ON_REPEAT: f32 = 2.0;
const FORBIDDEN_CROSSING: f32 = 20.0;
const THUMB_ON_BLACK: f32 = 1.0;
/// The thumb moving onto a black key from a white key another finger
/// played (or off one onto a white key for another finger): the whole hand
/// has to push in towards the fallboard and come back out.
const THUMB_REACHES_IN: f32 = 2.0;
const PINKY_ON_BLACK: f32 = 0.5;
/// Seconds from one chord to the next that give the hand time to lift and
/// resettle anywhere.
const TIME_TO_LIFT: f32 = 0.9;
/// What lifting and resettling the hand costs: less than awkward fingering,
/// more than nothing, so a hand that can stay put still does.
const LIFT: f32 = 0.5;
/// Lifting further costs more, per white key the thumb moves.
const LIFT_PER_KEY: f32 = 0.25;

/// Where the thumb rests for a chord: its first note's position less that
/// finger's offset from the thumb.
fn thumb_at(keys: &[Key], fingers: &[Finger]) -> i32 {
    keys.first()
        .zip(fingers.first())
        .map_or(0, |(key, finger)| key.x - (finger.index() - 1))
}

/// Lifting the hand from one position and resettling it at another.
fn lift_cost(prev: &[Key], prev_f: &[Finger], next: &[Key], next_f: &[Finger]) -> f32 {
    let distance = (thumb_at(next, next_f) - thumb_at(prev, prev_f)).abs();
    LIFT + LIFT_PER_KEY * distance as f32
}

/// Cost of passing the thumb under (or a finger over it), by the finger
/// involved: the middle finger is the classic pivot.
fn crossing_cost(finger: Finger) -> f32 {
    match finger {
        Finger::Thumb => FORBIDDEN_CROSSING,
        Finger::Index => 2.5,
        Finger::Middle => 2.0,
        Finger::Ring => 2.8,
        Finger::Pinky => 8.0,
    }
}

fn key_cost(key: Key, finger: Finger) -> f32 {
    match (key.pitch.key_color(), finger) {
        (KeyColor::Black, Finger::Thumb) => THUMB_ON_BLACK,
        (KeyColor::Black, Finger::Pinky) => PINKY_ON_BLACK,
        _ => 0.0,
    }
}

/// The extra cost of the thumb reaching in to a black key between white
/// keys other fingers play, counted on the way in and on the way out.
fn reach_cost(from: Key, f: Finger, to: Key, g: Finger) -> f32 {
    let colours = (from.pitch.key_color(), to.pitch.key_color());
    let onto = g == Finger::Thumb && f != Finger::Thumb;
    let off = f == Finger::Thumb && g != Finger::Thumb;
    match colours {
        (KeyColor::White, KeyColor::Black) if onto => THUMB_REACHES_IN,
        (KeyColor::Black, KeyColor::White) if off => THUMB_REACHES_IN,
        _ => 0.0,
    }
}

/// Cost of a crossing with the thumb on a white key and the finger on a
/// black one. The black key sits above the thumb, so the index, the
/// nearest finger, crosses most easily.
fn crossing_onto_black_cost(finger: Finger) -> f32 {
    match finger {
        Finger::Thumb => FORBIDDEN_CROSSING,
        Finger::Index => 1.0,
        Finger::Middle => 1.2,
        Finger::Ring => 1.7,
        Finger::Pinky => 5.0,
    }
}

/// A crossing between the thumb on `thumb` and `finger` on `other`.
fn crossing(thumb: Key, other: Key, finger: Finger) -> f32 {
    match (thumb.pitch.key_color(), other.pitch.key_color()) {
        (KeyColor::White, KeyColor::Black) => crossing_onto_black_cost(finger),
        _ => crossing_cost(finger),
    }
}

/// Cost of playing `to` with `g` right after `from` with `f`.
fn move_cost(from: Key, f: Finger, to: Key, g: Finger) -> f32 {
    if from.pitch == to.pitch {
        return if f == g { 0.0 } else { FINGER_SWAP_ON_REPEAT };
    }
    let dx = to.x - from.x;
    let df = g.index() - f.index();
    let stretch = |want: i32| (dx.abs() - want).abs() as f32;
    let reach = reach_cost(from, f, to, g);
    reach
        + match (dx.signum(), df.signum()) {
            (_, 0) => SAME_FINGER_MOVE + dx.abs() as f32,
            // A sharp and its natural share a diatonic step.
            (0, _) => df.abs() as f32 * 0.5,
            (1, 1) | (-1, -1) => stretch(df.abs()),
            // Going up with a lower finger: only the thumb can pass under.
            (1, -1) if g == Finger::Thumb => crossing(to, from, f) + stretch(1),
            // Going down with a higher finger: only over the thumb.
            (-1, 1) if f == Finger::Thumb => crossing(from, to, g) + stretch(1),
            _ => FORBIDDEN_CROSSING,
        }
}

/// Every way to give `k` notes (sorted by `x`) strictly increasing fingers.
fn assignments(k: usize) -> Vec<Vec<Finger>> {
    fn extend(from: usize, left: usize, current: &mut Vec<Finger>, out: &mut Vec<Vec<Finger>>) {
        if left == 0 {
            out.push(current.clone());
            return;
        }
        (from..Finger::ALL.len()).for_each(|i| {
            current.push(Finger::ALL[i]);
            extend(i + 1, left - 1, current, out);
            current.pop();
        });
    }
    let mut out = Vec::new();
    extend(0, k.min(Finger::ALL.len()), &mut Vec::new(), &mut out);
    out
}

fn chord_cost(keys: &[Key], fingers: &[Finger]) -> f32 {
    let inner: f32 = keys
        .windows(2)
        .zip(fingers.windows(2))
        .map(|(k, f)| {
            let dx = k[1].x - k[0].x;
            let df = f[1].index() - f[0].index();
            (dx - df).abs() as f32
        })
        .sum();
    inner
        + keys
            .iter()
            .zip(fingers)
            .map(|(k, f)| key_cost(*k, *f))
            .sum::<f32>()
}

fn transition_cost(prev: &[Key], prev_f: &[Finger], next: &[Key], next_f: &[Finger]) -> f32 {
    next.iter()
        .zip(next_f)
        .map(|(to, g)| {
            // Measure each new note from the nearest note just played.
            prev.iter()
                .zip(prev_f)
                .min_by_key(|(from, _)| (from.x - to.x).abs())
                .map_or(0.0, |(from, f)| move_cost(*from, *f, *to, *g))
        })
        .sum()
}

/// One chord (or single note): note indices sorted by mirrored position.
struct Group {
    /// When the chord is played, in seconds.
    start: f32,
    notes: Vec<usize>,
    keys: Vec<Key>,
    options: Vec<Vec<Finger>>,
}

fn groups_for(notes: &[Note], hand: Hand) -> Vec<Group> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    notes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.hand == hand)
        .for_each(|(i, n)| match groups.last_mut() {
            Some(g) if (notes[g[0]].start.0 - n.start.0).abs() < 1e-4 => g.push(i),
            _ => groups.push(vec![i]),
        });
    groups
        .into_iter()
        .map(|mut indices| {
            indices.sort_by_key(|i| Key::new(&notes[*i]).x);
            // Chords wider than a hand: only the outer five are fingered;
            // the rest reuse the nearest finger.
            indices.truncate(Finger::ALL.len());
            let keys: Vec<Key> = indices.iter().map(|i| Key::new(&notes[*i])).collect();
            // Fingers written into the score rule out every other option.
            let pinned: Vec<Option<Finger>> = indices.iter().map(|i| notes[*i].finger).collect();
            let all = assignments(keys.len());
            let respecting: Vec<Vec<Finger>> = all
                .iter()
                .filter(|option| {
                    option
                        .iter()
                        .zip(&pinned)
                        .all(|(f, pin)| pin.is_none_or(|p| p == *f))
                })
                .cloned()
                .collect();
            Group {
                start: notes[indices[0]].start.0,
                // Contradictory pins (e.g. out of order) fall back to free choice.
                options: if respecting.is_empty() {
                    all
                } else {
                    respecting
                },
                notes: indices,
                keys,
            }
        })
        .collect()
}

/// Minimum-cost fingering for one hand, by dynamic programming over groups.
fn solve(groups: &[Group]) -> Vec<Vec<Finger>> {
    let Some(first) = groups.first() else {
        return Vec::new();
    };
    // best[g][o] = (cost to reach option o of group g, back-pointer)
    let mut best: Vec<Vec<(f32, usize)>> = vec![
        first
            .options
            .iter()
            .map(|o| (chord_cost(&first.keys, o), 0))
            .collect(),
    ];
    groups.windows(2).for_each(|pair| {
        let (prev, next) = (&pair[0], &pair[1]);
        let previous = best.last().cloned().unwrap_or_default();
        let row = next
            .options
            .iter()
            .map(|o| {
                let own = chord_cost(&next.keys, o);
                let lifted = next.start - prev.start >= TIME_TO_LIFT;
                previous
                    .iter()
                    .enumerate()
                    .map(|(p, (cost, _))| {
                        let (prev_keys, prev_f) = (&prev.keys, &prev.options[p]);
                        let moving = transition_cost(prev_keys, prev_f, &next.keys, o);
                        let moving = if lifted {
                            moving.min(lift_cost(prev_keys, prev_f, &next.keys, o))
                        } else {
                            moving
                        };
                        (cost + own + moving, p)
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap_or((f32::INFINITY, 0))
            })
            .collect();
        best.push(row);
    });
    // Walk back from the cheapest final option.
    let mut choice = best
        .last()
        .and_then(|row| {
            row.iter()
                .enumerate()
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0))
                .map(|(i, _)| i)
        })
        .unwrap_or(0);
    let mut picks = vec![0; groups.len()];
    (0..groups.len()).rev().for_each(|g| {
        picks[g] = choice;
        choice = best[g][choice].1;
    });
    picks
        .iter()
        .zip(groups)
        .map(|(pick, group)| group.options[*pick].clone())
        .collect()
}

/// The shortest run of chords (or single notes) treated as a repeat.
const MIN_REPEAT: usize = 4;

/// What makes two chords "the same" for spotting repeats: their notes, any
/// written fingers, where they fall in the bar and when the next chord comes.
#[derive(Debug, PartialEq)]
struct Token {
    /// Milliseconds into the bar.
    in_bar: i64,
    pitches: Vec<MidiNote>,
    pins: Vec<Option<Finger>>,
    /// Milliseconds to the next chord in this hand, if there is one.
    gap: Option<i64>,
}

fn tokens(groups: &[Group], notes: &[Note], bar: Seconds) -> Vec<Token> {
    let ms = |seconds: f32| (seconds * 1000.0).round() as i64;
    groups
        .iter()
        .enumerate()
        .map(|(g, group)| Token {
            in_bar: ms(notes[group.notes[0]].start.0.rem_euclid(bar.0.max(1e-3))),
            pitches: group.notes.iter().map(|i| notes[*i].pitch).collect(),
            pins: group.notes.iter().map(|i| notes[*i].finger).collect(),
            gap: groups
                .get(g + 1)
                .map(|next| ms(notes[next.notes[0]].start.0 - notes[group.notes[0]].start.0)),
        })
        .collect()
}

/// How far the passage starting at `later` matches the one at `earlier`
/// without overlapping it. Both must start at the same point in the bar;
/// the last chord's gap to whatever follows doesn't have to match.
fn match_len(tokens: &[Token], earlier: usize, later: usize) -> usize {
    (0..)
        .take_while(|k| {
            let (a, b) = (earlier + k, later + k);
            b < tokens.len()
                && a < later
                && tokens[a].pitches == tokens[b].pitches
                && tokens[a].pins == tokens[b].pins
                && if *k == 0 {
                    tokens[a].in_bar == tokens[b].in_bar
                } else {
                    tokens[a - 1].gap == tokens[b - 1].gap
                }
        })
        .count()
}

/// Whether the match at (`earlier`, `later`) is the tail of one starting a
/// chord before each.
fn extends_back(tokens: &[Token], earlier: usize, later: usize) -> bool {
    earlier > 0 && {
        let (a, b) = (&tokens[earlier - 1], &tokens[later - 1]);
        a.pitches == b.pitches && a.pins == b.pins && a.in_bar == b.in_bar && a.gap == b.gap
    }
}

/// For each chord, the earlier chord it repeats (as part of a passage at
/// least [`MIN_REPEAT`] long), traced back to the first time it was played.
/// The longest repeats are taken first, so a whole phrase coming back wins
/// over a few notes that happen to recur across a phrase boundary.
fn repeats(tokens: &[Token]) -> Vec<Option<usize>> {
    // Only matches that can't be extended backwards: the rest are tails of
    // those, and skipping them keeps very repetitive music quick.
    let mut candidates: Vec<(usize, usize, usize)> = (1..tokens.len())
        .flat_map(|later| {
            (0..later)
                .filter(move |earlier| !extends_back(tokens, *earlier, later))
                .filter_map(move |earlier| {
                    let len = match_len(tokens, earlier, later);
                    (len >= MIN_REPEAT).then_some((len, earlier, later))
                })
        })
        .collect();
    candidates.sort_by_key(|(len, earlier, later)| (std::cmp::Reverse(*len), *later, *earlier));
    let mut source: Vec<Option<usize>> = vec![None; tokens.len()];
    candidates.into_iter().for_each(|(len, earlier, later)| {
        // Whatever of it is still free, if that's still long enough.
        let free = source[later..later + len]
            .iter()
            .take_while(|s| s.is_none())
            .count();
        if free >= MIN_REPEAT {
            (0..free).for_each(|k| source[later + k] = Some(earlier + k));
        }
    });
    // Copies of copies go back to the first playing (sources are always
    // earlier, so this ends).
    (0..source.len()).for_each(|g| {
        if let Some(mut original) = source[g] {
            while let Some(earlier) = source[original] {
                original = earlier;
            }
            source[g] = Some(original);
        }
    });
    source
}

/// Solve, then hold every repeated passage (and the original it repeats)
/// to the original's fingering and solve again, so the joins around them
/// still fit.
fn solve_consistently(
    groups: Vec<Group>,
    notes: &[Note],
    bar: Seconds,
) -> (Vec<Group>, Vec<Vec<Finger>>) {
    let first = solve(&groups);
    let source = repeats(&tokens(&groups, notes, bar));
    let repeated: Vec<bool> = (0..groups.len())
        .map(|g| source[g].is_some() || source.contains(&Some(g)))
        .collect();
    let held: Vec<Group> = groups
        .into_iter()
        .enumerate()
        .map(|(g, mut group)| {
            let want = &first[source[g].unwrap_or(g)];
            if repeated[g] && group.options.contains(want) {
                group.options = vec![want.clone()];
            }
            group
        })
        .collect();
    let chosen = solve(&held);
    (held, chosen)
}

/// A finger for every note, in the same order as `notes`, for music with
/// bars `bar` long.
pub fn assign(notes: &[Note], bar: Seconds) -> Vec<Finger> {
    let mut fingers = vec![Finger::Middle; notes.len()];
    [Hand::Right, Hand::Left].into_iter().for_each(|hand| {
        let (groups, chosen) = solve_consistently(groups_for(notes, hand), notes, bar);
        chosen.into_iter().zip(&groups).for_each(|(chosen, group)| {
            group
                .notes
                .iter()
                .zip(chosen)
                .for_each(|(i, f)| fingers[*i] = f);
        });
    });
    fingers
}

/// Whether each note starts a new hand position: where the thumb would rest
/// (the note's position minus its finger's offset) differs from the previous
/// chord in that hand. The first notes of each hand are the starting
/// position, not a shift.
pub fn position_shifts(notes: &[Note], fingers: &[Finger]) -> Vec<bool> {
    let mut shifts = vec![false; notes.len()];
    [Hand::Right, Hand::Left].into_iter().for_each(|hand| {
        groups_for(notes, hand)
            .iter()
            .map(|group| {
                let first = group.notes[0];
                let thumb = Key::new(&notes[first]).x - (fingers[first].index() - 1);
                (group, thumb)
            })
            .fold(None, |previous: Option<i32>, (group, thumb)| {
                if previous.is_some_and(|p| p != thumb) {
                    group.notes.iter().for_each(|i| shifts[*i] = true);
                }
                Some(thumb)
            });
    });
    shifts
}
