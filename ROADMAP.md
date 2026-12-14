# Keybard improvement loop

Work through the open items in order, in small independently tested changes.
Check the current implementation first. Update this list and the README as
behaviour changes. Keep working through unrelated items if one needs hardware
or an external decision. Only mark work complete when verified.

## Reliability and timing

- [x] Prevent accumulated rounding drift across an hour of subframe steps. Limit playback advance during extra redraws and handle backwards device timestamps.
- [x] Preserve MIDI timestamps through grading, use real-time scoring windows at all speeds, fix count-in and follow imported tempo and meter throughout playback, notation and practice.
- [x] Keep command-line autopilot demonstrations out of player saves.
- [x] Separate full runs from practice. Prevent seeking, loops, setting changes and partial runs from inflating bests, challenge results or achievements. Keep useful practice feedback.
- [x] Track physical key ownership across octave changes, overlapping inputs, typing, focus loss and MIDI disconnects.
- [x] Replace direct save overwrites with atomic writes and test failures.
- [x] Add stable content-based song identities for records, challenges and library entries.
- [x] Add a guided MIDI tap exercise and a real-time grading offset.
- [x] Add audio output offset and audio scheduling independent of render timing. Test jitter, long runs and frame stalls.
- [x] Test malformed MIDI, overlapping notes, changing meter, generated playback sequences and scoring invariants.

## Instrument and library

- [x] Implement voice-based note on/off, release envelopes, sustain CC64 and repeated notes.
- [x] Add duration feedback and sympathetic resonance.
- [x] Add piano presets and optional sampled playback with user-supplied samples. Test limiting, voice retirement and attack timing in software.
- [ ] Measure end-to-end latency on physical MIDI and audio devices, including sampled playback.
- [x] Import partwise MusicXML and compressed MXL scores through the library, file drops and CLI.
- [x] Add local MIDI import, drag and drop, folder scanning, track preview, track and hand mapping and percussion exclusion.
- [x] Persist the library, search, favourites, recent songs, difficulty estimates and per-song settings. Verify player-specific choices and disconnected file recovery.
- [x] Store completed scored runs and loop passes with per-note judgements in SQLite through Diesel. Include speed-specific passage mastery, settings snapshots, newly earned achievements and a recent history report. Keep live player settings and unlocks in their existing profile files.

## Practice and teaching

- [x] Build an interactive Inspect timeline with seeks, zoom, beat/bar snapping, named loops, section labels and historical accuracy. Headless tests cover the controls, saved selections and history filters.
- [x] Round-trip fixed-tempo bar boundaries, including the immediately preceding representable time.
- [x] Preserve late hit windows at drill boundaries, silence following accompaniment and prevent paused seeks from completing passes.
- [x] Add timing distribution, early/late bias, hand accuracy, most missed pitches, chord synchronisation, duration and velocity feedback, comparable take history and the weakest-section drill.
- [x] Add pitch-by-bar misses, real-time pitch bias, clickable drills and results comparisons against the previous matching take.
- [x] Add transition drills, graduated hands and expanding practice sections. Keep the speed fixed until both hands or the entire passage are in play.
- [x] Schedule daily Inspect lessons from complete bars per speed, mode, hands and player. Refresh streaks and lessons across local midnight.
- [x] Add transposable triads, progressions, inversions, voicings, scales, arpeggios, rhythm and generated sight-reading. Use the declared key for all studies and the built-in C scale.
- [x] Recommend exercise levels per player from song grades and completed exercise runs. Keep the tempo and notes of saved studies fixed.
- [x] Generate repeatable interval, syncopation, contrary motion, hand independence and Alberti bass exercises. Pick the key and variation on the start screen and save studies to the library.
- [x] Add interval recognition and play-by-ear terminal quizzes. Verify question generation, grading and audio rendering in software. Live MIDI echo remains part of hardware validation.

## Engineering

- [x] Benchmark 10k–100k notes with `just bench-song`. Bound press, hint and perfect-bar lookups by onset, skip resolved notes on advance and index repeated fingering passages on large scores. Keep final accuracy as a single end-of-run pass.
- [x] Extract the shared clock into a dependency-free crate. Keep daily scheduling, exercise generation and grading separate from Bevy, devices and SQL. Test backwards device timestamps and clock jitter independently.
- [x] Compare offscreen scale and sight-reading frames with reviewed fixtures. Verify both using the local GPU.
- [x] Verify the macOS CI commands locally. Both just check and just bundle passed. Hosted CI has not run.
- [x] Review timing, instrument, library, practice and engineering recommendations against the implementation and document remaining hardware validation in README.md.

## Verification on 14 December 2026

- The workspace suite passed 499 tests, including the hour-long clock simulation and the 60 Hz display with 120 redraws per second. Before the pacing fix, ten seconds of redraws advanced playback by 19.64 seconds.
- Both opt-in checks passed separately. The 100k-note benchmark measured 66 ns per press, 192 ns per perfect-bar query and 27 ns per frame advance on this machine. These are isolated engine costs. The two release GPU captures matched the reviewed scale and reading frames.
- The SQLite schema loaded in memory. The local macOS bundle passed layout, icon, version and signature checks. Nothing was installed or published.
- The release executable reported no MIDI inputs. The remaining physical checks need a keyboard and a reference recording of the audio route. See the hardware procedure in README.md.
