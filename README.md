# keybard

A falling-bars piano trainer in the style of Synthesia, written in Rust with
[Bevy](https://bevyengine.org) 0.20.

```
┌──────────────────────────────────────────────┐
│  𝄞 ═══ grand staff, notes scroll ← to the    │  notation
│  𝄢 ═══ burgundy playhead                     │
├──────────────────────────────────────────────┤
│      ▮        ▮                              │
│   ▮  ▮    ▮   ▮     falling bars             │  falling area
│   ▮       ▮         (orchid = right hand,    │
│                      blue = left hand)       │
├━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┤  hit line
│ ▌▌ ▌▌▌ ▌▌ ▌▌▌ ▌▌ ▌▌▌   piano keys            │  keyboard
└──────────────────────────────────────────────┘
```

## Running

Needs a recent stable Rust toolchain and [`just`](https://just.systems)
(pinned in `mise.toml`).

```bash
just run                           # open the start screen (release build)
just play --song twinkle           # straight into a song, Play mode
just play --song twinkle --mode wait
just play-midi path/to/song.mid
just play --mode play --autopilot  # watch the built-in player go for a full combo
just smoke                         # whole song headlessly, no window/GPU/audio
just snapshot                      # render PNGs offscreen into target/snapshots
just snapshot-book flash-cards     # the chord book (or its flash cards) offscreen
just listen twinkle                # render the song to target/twinkle.wav
```

`just run` opens on the start screen: click a song, set it up in the
settings panel beside the song list, then **Play** (or press Enter) to play it
yourself, or **Listen** to hear it play itself first. **Just play** skips the
song and names the chords you play (see below). Escape during a song comes back to it, and Escape
there quits. Giving a song, MIDI file, `--mode`, `--loop` or `--autopilot` on
the command line goes straight into the song (`--start-screen` opens the start
screen anyway). Everything can be driven with the mouse: the results card has
**Play again**, **Listen**, **Drill weakest bars**, **Start screen** and **Settings**
buttons (no Next song there or on the pause panel, as it was too easy to hit
by mistake: use PgDn or the Song menu), and on macOS the menu bar has keybard, Song, Play, Mode, View and
Window menus covering every keyboard shortcut.

Buttons can also be pressed by playing a chord, so you never need to leave
the piano: each one shows its chord in a small yellow badge (Play and Play
again are C, Listen D, Drill F, Start screen Am; songs, hands and
options have their own). Any octave works, from a MIDI keyboard or the
computer keys, but play it simply: the root at the bottom and the other
notes within the octave above it (C4 E4 G4). Inversions don't press buttons,
so a fumbled C major (C E A) isn't taken for Am, and nor do spread or doubled
voicings (C3 E4 G5, or C4 E4 G4 C5). Release everything
before the next chord. While you hold keys, the badges of the chords you're
heading for turn light blue: hold a root (C) and every chord on it lights (C,
Cm, Csus4); add another note above it (E) and only the chords with both stay
lit. Chords only press buttons that are
on screen, so mid-song they're just notes. The start
screen leaves the piano in view and names what you're holding ("You're
playing Csus4 (no button)").

### The settings panel

One settings panel, the same everywhere: beside the song list on the start
screen, on the pause panel, and behind the **Settings** button on the results
card. It has:

- **Speed:** **Slower** (Fsus4) and **Faster** (Gsus4), with the current
  speed between them.
- **Playing:** **Wait for me** (E), a toggle: when on, the music waits at
  each note until you play it; when off, you keep up in time. It applies to
  runs you play, not to listening.
- **Hands:** **Both hands** (Dm), **Right hand** (Em) and **Left hand** (Bm).
- **View:** **Sight-reading** (A♯), **Fingering** (Asus4: finger numbers on
  the bars, keys and staff) and **Note names** (G♯: on the bars).
- **Sound:** **Metronome** (D♯) and **Mute MIDI keyboard** (F♯).

### Pausing from the piano

Hold three neighbouring keys together (C, C♯ and D, say, in any octave) to
pause a song; do it again to carry on. Nothing in a song asks for that
cluster, and its notes are never counted as wrong notes, so pausing costs no
score or combo. While paused (by the cluster or Space) a panel over the song
offers **Resume** (C), **Restart** (Cm), **Exit drill** (F, only while
drilling) and **Start screen** (Am), above the settings panel, each pressed by its
chord. Speed, Wait and hands can all be changed without leaving the song or
touching the computer.

**Inspect** (G) on the pause panel puts it aside so you can look closely at
a passage: a small bar above the keyboard says where you are ("bar 3, beat
2") and steps the song **< Beat** (Fsus4) and **Beat >** (Gsus4) a beat at a
time, while the arrow keys still jump 5 seconds. The song stays paused, so
you can try the passage out on the piano: it sounds but nothing is scored,
and its buttons take sus4 chords, which tunes hardly ever play, so playing
along doesn't press them. **Done** (Csus4) brings back the pause panel, and
Resume carries on from where you were looking; the pause cluster or Space
carry on straight away.

**Just play** (start screen, chord A) is for noodling: no song, no score,
just the piano. Whatever you hold is named in big letters, with the bass
note after a slash when it isn't the root (E G C is "C/E"); anything that
isn't a chord shows as its notes. Chords held for a moment are listed as you
go, the last eight. Chords press no buttons there, so you can play anything.
The magic chord out is the pause cluster (three neighbouring keys, C C♯ D);
Esc or **Back** work too. `--open just-play` starts there.

The **Chord book** (start screen, chord G, or F8) has a page for each of the
24 major and minor triads, easiest first: the chord's notes and makeup, its
keys lit on the piano, and a challenge to play it in root position, first and
second inversion. Each ticks off as you play it, and the book counts the
chords you've mastered. Left/Right or the buttons turn pages. The book's own
buttons have chords that no page is, so playing a page is always practice:
**Previous** Gsus4 (G C D), **Next** Csus4 (C F G), **Flash cards** Dsus4
(D G A) and **Back** Bdim (B D F; also Back on the players screen).

**Flash cards** (that button, Dsus4 or Enter in the book) drill the
challenges you've cleared: each card names a chord and a position, and you
have 5 seconds to play it, with a bar counting down. A miss (another chord,
the wrong position or too slow) says what you played and lights the right
keys, and the card comes back two cards later; cards you miss are dealt more
often for the rest of the session, until you get them right. A round is 10
cards and ends on a summary (right, wrong, too slow, average time, and which
chords to work on) with **Again** (Dsus4 or Enter) and **Back to the book**
(Bdim or Esc). Bdim or Esc also stops a round. Answers are always major or
minor triads, so they never press a button. With nothing cleared yet, the
book says so and points you at its challenges. `--open chord-book` or
`--open flash-cards` starts on either screen.

### Players and saved settings

Each player has their own bests, achievements, practice streak, challenges and settings,
kept in the user data directory under `profiles/<name>/` (the first run makes
"Player 1"). The start screen says who's playing; **Switch player** (chord B,
or the keybard menu) lists everyone to pick from, and **New player** lets you
type a name (Enter adds it, Esc cancels; while typing, the computer keys type
rather than play). keybard remembers who played last.

Settings save themselves as you change them: Wait, hands, sight-reading,
metronome, fingering, note names, MIDI mute, the last song and chord-book progress. Give
`--mode` (play, listen, or wait: play with Wait on), `--hands`, `--song`,
`--sight-reading` or `--mute-midi` to override them for a run; `--player NAME` plays as someone else (created if new) and
`--data-dir DIR` keeps everything somewhere else. Headless and snapshot runs
keep nothing unless given `--data-dir`.

A finished listen ends on a card: **Play it** (start it over for you to
play), **Listen again** or **Start screen**.

Laptop playback requests a small audio buffer for more responsive keypresses
and falls back to standard playback if the output device rejects it. Playback
follows the system default output when you connect or disconnect headphones.

On macOS, playing a MIDI keyboard refreshes the display sleep timer.

If your MIDI keyboard makes its own sound, **Mute MIDI keyboard** (start
screen, Play menu, F7 or `--mute-midi`) stops keybard doubling it. Only your
MIDI notes go quiet: computer keys still sound, and so does everything
keybard plays for you (the other hand, Listen mode, warm-ups, metronome).

The song book (built in, all public-domain tunes) runs from easiest to
hardest, each with a rough difficulty out of ten:

| Song | `--song` | Difficulty |
| --- | --- | --- |
| Mary Had a Little Lamb | `mary` | 1 |
| Twinkle, Twinkle, Little Star | `twinkle` | 2 |
| Ode to Joy | `ode-to-joy` | 2 |
| Au Clair de la Lune | `au-clair-de-la-lune` | 2 |
| London Bridge | `london-bridge` | 2 |
| Frere Jacques | `frere-jacques` | 3 |
| Row, Row, Row Your Boat (6/8) | `row-your-boat` | 3 |
| C major scale, hands together | `scale` | 3 |
| Jingle Bells (the chorus) | `jingle-bells` | 3 |
| When the Saints Go Marching In | `saints` | 3 |
| Amazing Grace (3/4) | `amazing-grace` | 4 |
| Twinkle, Twinkle, full arrangement | `twinkle-full` | 4 |
| Lullaby (Brahms) | `lullaby` | 5 |
| Ode to Joy, full arrangement | `ode-to-joy-full` | 5 |
| Jingle Bells, full arrangement | `jingle-bells-full` | 5 |
| Minuet in G (Petzold), simplified | `minuet` | 6 |
| Fur Elise (the opening) | `fur-elise` | 6 |

The full arrangements put harmony under the tune (thirds, sixths and closing
triads in the right hand), give the left hand a bass and chords or a rolling
Alberti figure, and add little runs where the tune holds and an ending.
Every bar of a built-in score must add up to the time signature, or it won't
load (a slip in one bar would shift everything after it).

Any Standard MIDI File works too: with two or more note tracks the first is
the right hand, and with a single track the split is at middle C.

The start screen offers a **challenge** (chord F): a dare from the song book
matched to how well you play, such as "Ode to Joy at 125% speed: no misses",
"Minuet in G, left hand only: every note perfect" or "Twinkle, Twinkle at 80%
speed, from the staff alone: 85% accuracy or better". Your level is the
hardest song you've played to a B (one hand counts a point less), nudged up
after three challenges beaten in a row and down after two that lapsed. Click
it and the song starts straight away with the speed, hands and view the
challenge asks for (and Wait off); your own settings are put aside and come
back when the attempt ends. Beat it and a "CHALLENGE COMPLETE!" card offers
**Keep playing** (the song again, on your settings) or **Start screen**; fall
short and the results card says so, and Play again retries. A challenge lasts
the day and beating it brings the next one at once. Under the button, a square
for each of your last 10 challenges (lit if beaten) and your day streak; F5
lists them by name. Each player's are kept in `challenges.tsv`.

PgUp/PgDn (or the Song menu) switch songs at any time, cycling through every
built-in plus the MIDI file you opened. The start screen lists eight at a
time, easiest first, each with its difficulty and your best grade and points
for the hands chosen, playing with Wait on or off as it's set. **Easier** and
**Harder** (Csus4 and Dsus4) turn the page; each page's songs take the same
eight minor chords (Cm, Gm, Fm, ...), and the list opens on the page of the
song you're on.

### Play, Listen and Wait

There are two ways to run a song, each a button that starts it straight
away, plus one toggle:

- **Play** (Enter): you play it, scored. The clock keeps running; notes you
  miss by more than 0.2s count as missed.
- **Listen**: the song plays itself, unscored.
- **Wait for me** (Tab): a setting for Play. When on, the clock stops at each
  note until you play it (all notes of a chord). Toggling it mid-run switches
  over where you are; bests are kept separately for each.

### Sound

Notes play through a modelled piano (`src/synth.rs`), synthesised rather than
sampled. Each note is up to 64 overtones (`src/synth/strings.rs`), shaped by
per-key data fitted to or tuned against real pianos (`src/synth/tables.rs`):
- **Stiffness and tuning:** stiff strings stretch the overtones sharp, using
  Rigaud's inharmonicity model with the constants
  [DDSP-Piano](https://github.com/lrenault/ddsp-piano) fitted to concert
  grands. Even the wound bass strings stretch, and the top octave most of all.
  The piano is tuned stretched to match, as real ones are: bass a few cents
  flat, top C tens of cents sharp, A4 at 440.
- **Hammer:** a four-pole felt low-pass for each key, which a harder touch
  opens up, with the poles and touch curve from the
  [Faust-STK commuted piano](https://gist.github.com/DBraun/3d1c735ffb414f7ce371b28a20559e30).
  Its cutoff rises with pitch, as lighter, harder treble hammers reach
  further, so the top keeps its overtones; in the bass it falls only a
  little, leaving the growl of many overtones. It strikes about an eighth of the way along the string, so loud notes sound
  brighter as well as louder.
- **Strings:** the lowest keys have one string, the next two, and the rest
  three, a fraction of a cent to a cent or two apart (Faust-STK's detuning).
  Together they give a quick early decay, then a long aftersound that beats
  gently. A single bass string still swings in two planes a hair apart, so it
  moves slowly too. Each overtone meets the soundboard differently, so their
  levels and decay rates scatter around the trend rather than following it
  exactly, as on a real piano.
- **Hard blows in the bass** (`src/synth/strings/nonlinear.rs`): stretching
  a heavy string couples its overtones into rough "phantom" partials at
  their sums, and it rings lengthways with a metallic zing above 1 kHz. Both
  grow with the square of the blow and fade out by the middle of the
  keyboard.
- **Decay and dampers:** each key decays at Faust-STK's per-key rate for a
  single string, the aftersound at less than half that, and higher overtones
  faster still, so the tone mellows as it rings but keeps going. Dampers stop
  a released note at Faust-STK's per-key strength, slowest in the heavy bass;
  the top keys have none and ring on.
- **Body:** a felt knock marks each strike, longer and louder from the
  heavy bass hammers. Every string drives one
  soundboard (`src/synth/soundboard.rs`), 64 damped wooden resonances that
  ring for up to half a second and add body under the strings.

Everything then plays in a small room (`src/synth/room.rs`), a quiet
Freeverb-style reverb under the direct sound. Every overtone is a decaying
phasor, so even a hard bass note costs well under 1% of a CPU core.
`--render-wav FILE` (or `just listen`) mixes a whole song through it offline,
so you can hear it without running the app.

### Count-in and metronome

Every start, restart and replay begins with at least a bar of lead-in. A
metronome clicks the last bar (accent on the first beat) while a big
countdown shows the beats left before the first note. F4 keeps the metronome clicking
on every beat while you play, accented on each bar's downbeat.

### Drilling a section

A drill loops 4 bars: **Drill weakest bars** on the results card (or F3
there), F3 mid-song for the 4 bars you're in, or `--loop 9` to drill bars
9-12. A drill is a little mode of its own and changes none of your settings.
When the clock reaches the end of the section it rewinds to a lead-in before
it, re-arms the notes and counts a pass. A drill keeps no score: no points,
multiplier, accuracy, combo count or streak glow, just each pass's tally. The
lead-in is a warm-up: the music
before the section falls as greyed-out bars (and grey notes on the staff),
played for you and never scored or waited on. What follows the section shows
greyed out too, so you can see the end coming. The HUD shows the pass number, how
many passes were clean, and the last pass's hits, misses and wrong notes. The
section is highlighted on the progress strip. Restart goes back to the
drill's lead-in. F3 again, **Exit drill** on the pause panel (or the menu bar)
or leaving for the start screen ends the drill, where you are.

In Wait and Play the loop doubles as a speed trainer. Each clean pass (no
misses or wrong notes) raises the speed 5%, with a brief "LEVEL UP · 75%", on
past full tempo up to 200%, and a messy pass holds it. Drilling your weakest
bars from the results card starts at 70%. That speed is the drill's own: it is
never saved, and when the drill ends you're back at the speed you had before.

### Dynamics

Every note keeps how hard it's played (MIDI velocity). Built-in scores mark
dynamics with `!pp` .. `!ff` tokens: Fur Elise opens pianissimo, and Ode to
Joy swells to forte in its middle phrase. The synth plays soft notes quieter and mellower, your MIDI keyboard's
velocity is heard too, and the staff marks pp, p, mp, mf, f or ff between the
staves wherever the bar-by-bar level changes. Falling bars are shaded by
loudness too: soft passages fall in muted tones, loud ones bright. On a
touch-sensitive MIDI
keyboard, the results card also scores your expression: how many hits landed
within one level of the marking, and whether you played mostly too loud or too
soft ("Dynamics 40% as marked: mostly too loud"). While you play, a hit two or
more levels off its marking gets a small "softer" or "louder" cue (at most
one every two seconds).

### Chord symbols

Lead-sheet chord names (C, G7, Am, Bdim...) scroll above the treble staff
wherever the harmony changes. Each stretch between bar lines and left-hand
chord changes is scored against chord shapes by how long each note sounds, so
passing notes don't flip the chord. A third the arrangement leaves out is
filled in from the key, so a bare G-D in C major reads as G.

### Fingering

Every note gets a recommended finger (1 = thumb ... 5 = pinky), computed for
the tune by `src/fingering.rs`. It runs a dynamic programme over each hand's
notes and chords, using a simple ergonomics model: one finger per white key,
thumb-under and finger-over-thumb crossings at a cost (cheapest with the
middle finger, or with the index when it crosses onto a black key above a
thumb on white), no other crossings, the same finger on a repeated note, and
thumbs and pinkies kept off black keys, the thumb most of all between white
keys other fingers play. After a held note or a rest the hand
may lift and resettle for a small cost, so one phrase doesn't bend the
fingering of the one before. It works on any MIDI file.

Scores can pin a finger with `@`, e.g. `E4@3/2` or `C4@1+E4+G4@5`. The
optimiser keeps pinned notes fixed and plans the fingering around them.

Every built-in song has its fingering written in this way, following the
usual beginner editions: the C major scale in both hands (1 2 3 1 2 3 4 5 up,
5 4 3 2 1 3 2 1 down), Twinkle's standard teaching fingering (thumb on middle
C, ring finger on G, pinky reaching to A), Ode to Joy and Jingle Bells in C
position, the Minuet in G and Für Elise as commonly printed, and left-hand
fifths and octaves on 5 and 1. The newer beginner tunes stay in five-finger
positions (Mary and the Saints never leave C position; London Bridge puts
the thumb on D). Amazing Grace, the lullaby and the full arrangements have
no settled teaching fingering: theirs started from the optimiser's and was
checked by hand, keeping five-finger positions and moving the hand on long
notes. Where editions differ (the arpeggios and last
bar of the Für Elise excerpt, the low G in Ode to Joy's middle section, the
Minuet's closing bar) one common choice is written in. The optimiser fingers
MIDI files and anything a score leaves unmarked.

A passage that comes back (the same notes, rhythm and written fingers,
starting at the same point in the bar, at least four notes or chords long)
is fingered exactly as it was the first time, so a reprise doesn't change
fingering just because of what came before it. The optimiser solves once,
holds every repeat and its original to the original's fingering, and solves
again so the moves into and out of each repeat still fit.

The finger shows as a bold digit on each bar, beside each notehead in the
notation, and as a large digit on a key while its note is about to land or
is sounding. **Fingering** in the settings (F9) hides or shows all three;
**Note names** (F1) does the same for the names on the bars.

Where the hand has to move (a thumb-under, a finger crossing over the thumb,
or a jump to a new five-finger position), the bar gets a yellow strip along
its bottom edge and its finger number on a yellow badge, so you can see shifts
coming. Finger digits switch between dark and light ink to stay readable on
every bar colour.

### Sight-reading

F6 (or `--sight-reading`) hides the falling bars and every keyboard cue (hand
colours and finger digits on keys), so you play from the staff
alone. The staff moves from the top to the middle of the screen, with the
progress strip under it; the song and score cards move up to the top, and the
combo and timing readouts sit between the staff and the keys. Your own
presses, hits and misses still show.

### Practising one hand

`--hands right` (or `left`), or F2 in-app, makes you responsible for one hand
only. The computer plays the other hand on time, never scores it, and draws its
bars as translucent ghosts. Bests are kept separately per hand setting.

### Scoring (Wait and Play)

Each hit is graded by timing: **Perfect** (within 50ms, 300 points),
**Great** (within 120ms, 200) or **Good** (within 200ms, 100). In Wait mode,
time spent waiting counts as lateness. Every 10 hits in a row raise the
multiplier, up to x4. A miss or a wrong note resets it. Points also scale
with play speed: at 75% each hit earns x0.75, at 150% x1.5. The speed chip and
the pause panel show the multiplier whenever you are off full speed.

While you play, the score shows the best to chase ("best 5000 | 2800 to go"),
and "BEST BEATEN!" pops the moment you pass it.

At the end you get a grade (S/A/B/C/D, by accuracy), your points, max combo and
a breakdown, compared against your personal best for that song and mode. A
strip of cells shows each bar's accuracy from red to green, and the card names
your weakest 4-bar stretch: press F3 there to start drilling it in a loop.
Coaching lines underneath give accuracy for each hand, your timing tendency
("You rush: hits average 34 ms early") and the notes you missed most.
**Settings** (B major) opens the settings panel below the results (the
coaching and unlock lines fold away to make room), so you can change them
before **Play again**.
Changing the Wait toggle there waits for Play again rather than restarting at once.
Bests are saved per player (see Players below).
Headless and snapshot runs never touch your bests.

Reading ahead: your bars brighten over their last half-second of fall, and
the finger number appears on a key just before one of your notes reaches it.
The key itself stays plain until the note is due.

Achievements: thirteen goals unlock as you play. They include a first clear, a
full combo, an S grade, 50 and 100 combos, 99% accuracy, a both-hands full
combo, beating a song above full speed, 3- and 7-day streaks, a 30-minute day
bests on three songs, and sight-reading a song with an A or better. New ones are announced on the results card with a
running count, and they're saved beside your bests (`achievements.txt`). F5
opens a gallery of all thirteen, ticked off as you earn them.

Practice habit: time spent playing (wall-clock, so slowed practice counts in
full) is logged per day with each player's bests (`practice.tsv`). At least a minute
on a day extends your day streak. The HUD and results card show the streak and
today's minutes, and crossing the day's minute announces "3-DAY STREAK!".
Days follow your local clock.

Feedback while playing: key flashes on hits (no sparkles), small
PERFECT/GREAT/GOOD/MISS/WRONG labels that appear over the key and fade, a
faint combo counter that warms to lavender as the multiplier climbs, combo
milestones, a quiet "Perfect bar"
note at the right edge when every note of a bar is Perfect, streak heat (the
backdrop deepens from violet to burgundy as the multiplier climbs, embers
drift up at x4, and "STREAK LOST" shows when you break it), an early/late readout in ms, and a progress strip
that records every judgement as a coloured tick.

### Controls

| Key | Action |
| --- | --- |
| Space | play / pause (replay when finished); C C♯ D held together on the piano does the same |
| Left / Right | seek ±5s |
| Up / Down or [ / ] | speed ±5% (25%-200%) |
| Enter | Play (start screen, results card, or switching from a listen) |
| Tab | Wait for me on / off |
| F1 | note names on the bars on / off |
| F2 | practise both hands / right / left |
| F3 | drill the current 4 bars (the weakest, on the results card) / end the drill |
| F4 | metronome on / off |
| F5 | achievements gallery |
| F6 | sight-reading mode (no bars or key cues) |
| F7 | mute / unmute notes from the MIDI keyboard |
| F8 | chord book (from the start screen) |
| F9 | finger numbers on / off (bars, keys and staff) |
| PgUp / PgDn | previous / next song |
| Backspace | restart |
| Enter | start the song (start screen); flash cards (chord book) |
| Esc | back: song or chord book to the start screen, flash cards to the book; quit from the start screen |
| Z S X D C V … | play the lower octave (C3 by default) |
| Q 2 W 3 E R … | play the upper octave (C4 by default) |
| - / = | shift the computer-keyboard octave |

A connected MIDI keyboard is picked up automatically (the first input port).
`--list-midi-ports` shows what's available, `--midi-port yamaha` picks the
first port whose name contains "yamaha", and `--no-midi` disables MIDI. The
HUD shows which device is connected, or why none is. Keyboards can be plugged
in or out while the app runs: it checks for ports every second, connects when
the chosen one appears and goes back to waiting when it's unplugged.

## Installing (macOS)

```bash
just install    # build Keybard.app and copy it into ~/Applications
just uninstall  # remove it again
```

`just install` runs `just bundle` first. That does a release build and
assembles `target/Keybard.app` from `packaging/Info.plist` (bundle id
`local.keybard`, version taken from `Cargo.toml`) and the icon. It ad-hoc
signs the app, then checks it with `packaging/verify-bundle.sh` without
launching it. If a copy is running, `just install` quits it before
replacing it. Fonts are compiled into the binary, so the app needs no
assets folder. Players and saves stay in
`~/Library/Application Support/keybard`, whether you run the app or use
`cargo run`, and uninstalling leaves them alone. No permission prompts are
needed, because MIDI input and sound output aren't protected.

The icon is drawn in `assets/icon.svg`: a C major chord falling onto an
octave of keys, in the app's palette. `just icon` renders it into
`target/Keybard.iconset` so you can look at it, and `just bundle` turns that
into `Keybard.icns`. Run outside the bundle, the app sets the same icon in
the Dock itself.

## Development

```bash
just check   # fmt-check + clippy -D warnings + file-length guard + tests
just test
```

Correctness is verified through tests, not by opening the window.
`app::build` takes a `Backend`:

- `Backend::Headless` builds the full app with no window, GPU or audio device,
  using a single-threaded schedule. `tests/integration/app.rs` steps it one
  frame at a time with a fixed clock, injects keyboard and MIDI input (or uses
  the autopilot), and checks ECS state: bar and notehead positions, key colours,
  emitted tones, effects, score, results and saved bests.
- `Backend::Offscreen` renders on the GPU into an image (still no window) and
  saves PNGs at chosen song times. It's for reviewing how things look:
  `just snapshot ode-to-joy "--mode play --autopilot --at 9.2"`.

Test speed notes:

- All integration tests live in one binary (`tests/integration/main.rs`),
  because each Bevy-linked test binary costs a link and a load.
- Dependencies build without debug info, and `.cargo/config.toml` caps test
  threads at 6. Past that, the parallel Bevy apps contend and the suite gets
  slower.
- An edit → `cargo test` cycle takes about 4-5s, mostly compiling and linking.
  Bevy's `dynamic_linking` was tried and was slower here.
- Don't alternate Bevy feature sets in one target directory. Each switch
  rebuilds Bevy (minutes).

Layout:

- `src/music.rs`: pitches, pitch classes, clefs, staff positions
- `src/song.rs`: song model and the small text notation used by `src/builtin.rs`
- `src/builtin.rs`: the song book (difficulty, bar checks); `src/builtin/scores.rs`: the scores
- `src/midi_port.rs`: choosing a MIDI input port
- `src/midi_file.rs`: `.mid` loading with tempo maps
- `src/performance.rs`: game rules (time advance per mode, timing grades, combo)
- `src/records.rs`: personal bests and their TSV file
- `src/saves.rs`: players, their folders and the settings file
- `src/achievements.rs`: achievement rules and persistence
- `src/challenge.rs`: challenges: picking one for your level, judging a run,
  the history of the last 10
- `src/app/inspect.rs`: stepping through a paused song a beat at a time
- `src/app/challenge.rs`: the challenge button, attempt and success card
- `src/streak.rs`: per-day practice log and day streaks
- `src/dynamics.rs`: velocity, dynamic levels and markings
- `src/chords.rs`: chord naming and the song's chord progression
- `src/key.rs`: key-signature inference and pitch spelling
- `src/notation.rs`: where rests go (gaps split at bar lines into standard values)
- `src/fingering.rs`: automatic fingering (dynamic programming, ergonomic costs)
- `src/synth.rs`: modelled piano voice (pure sample generation); `strings.rs` holds the string physics, `tables.rs` the per-key data borrowed from Faust-STK (STK 4.3 licence, MIT style) and DDSP-Piano (Apache-2.0), `soundboard.rs` the body and `room.rs` the reverb
- `src/render.rs`: offline song mixdown to WAV
- `src/practice.rs`: loop regions for drilling sections
- `src/pacing.rs`: frame pacing: the window's clock moves on by whole display
  refreshes (the rate read from the window's screen, learnt from the frames
  only if it won't say), not by the frames' jittery wake-up times, so the
  falling notes glide; `src/app/frame_pacing.rs` applies it, and logs every
  frame's timing with `RUST_LOG=keybard::app::frame_pacing=debug`
- `src/layout.rs`: screen geometry (key placement, fall and staff coordinates)
- `src/glyph.rs`: clefs as filled strokes (treble with engraved
  thick-and-thin widths, bass with a broad-nib pen)
- `src/chord_keys.rs`: triads as button shortcuts (any octave, simple root position)
  and as chord-book pages, and the three-key pause cluster
- `src/drill.rs`: the chord book's flash cards (deck, clock, marking,
  favouring misses), shown by `src/app/drill.rs`
- `src/app/*`: Bevy plugins for transport, input, audio, piano, falling bars,
  notation, HUD, effects, results, autopilot, generated textures and
  offscreen snapshots
- `src/app/controls.rs`: every user command as one `Control` message, sent by
  key shortcuts, buttons (`ControlButton`) and the macOS menu bar
  (`src/app/menubar.rs`); `src/app/menu.rs` is the start screen and
  `src/app/pause.rs` the pause cluster and panel
- `src/app/fonts.rs`: Fira Sans (regular and bold) for all text and Cinzel
  Decorative for the start screen's title, from `assets/fonts` (SIL Open Font
  License, licences alongside) and compiled in
- `src/app/palette.rs`: every colour. Deep navy and indigo surfaces, lavender
  headings, purple for the selected or main button, blue left hand and
  orchid right hand, burgundy for streak heat,
  and yellow kept for emphasis (chord badges, Perfect hits, an S grade);
  `src/app/widgets.rs` draws buttons as plain outlined rectangles

## Status

Working: grand-staff notation (clefs, inferred key signatures with sharps or
flats, accidentals only where needed, ledger lines, stems, flags, beams grouped
by the meter, rests, chord symbols, dynamic markings,
bar lines, noteheads coloured by result), rounded falling bars with note names, a
lit keyboard, three play modes, timing grades, combos, results and personal
bests, a chord book with timed flash cards, fingering hints, one-hand practice, section looping, a count-in, hit effects, an autopilot, MIDI file and MIDI device input, and a
modelled piano synth with a small room.

