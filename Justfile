# List recipes
default:
    @just --list

# Run everything CI would: format check, lints, tests
check: fmt-check lint loc test

# Run all unit and integration tests (headless; no window opens)
test *ARGS:
    cargo test --workspace {{ARGS}}

# Fail if any Rust file reaches 1000 lines (AGENTS.md: keep files small)
loc:
    @! find src tests crates -name '*.rs' -exec wc -l {} + | awk '$2 != "total" && $1 >= 1000 {print "too long: " $2 " (" $1 " lines)"; found=1} END {exit !found}'

# Clippy with warnings as errors
lint:
    cargo clippy --workspace --all-targets -- -D warnings

# Format the code
fmt:
    cargo fmt --all

# Verify formatting without changing files
fmt-check:
    cargo fmt --all --check

# Start the app in release mode with its defaults
run:
    cargo run --release

# Tap along on a MIDI keyboard to estimate timing correction
calibrate *ARGS:
    cargo run --release -- --calibrate {{ARGS}}

# Play a song in the window. e.g. `just play --song twinkle --mode wait`
play *ARGS:
    cargo run --release -- {{ARGS}}

# Open a MusicXML or MIDI score, including paths with spaces
play-score FILE *ARGS:
    cargo run --release -- {{quote(FILE)}} {{ARGS}}

# Play a MIDI file in the window
play-midi FILE *ARGS:
    cargo run --release -- {{quote(FILE)}} {{ARGS}}

# List parts in a MIDI file before selecting hands
tracks FILE:
    cargo run -- {{quote(FILE)}} --list-tracks

# Run a whole song headlessly (no window, GPU or audio) and exit at the end
smoke SONG="scale":
    cargo run -- --headless --no-midi --song {{SONG}}

# Render offscreen PNGs (no window) at the given song times into target/snapshots
snapshot SONG="ode-to-joy" *TIMES="--at 1 --at 6 --at 12":
    rm -rf target/snapshots && mkdir -p target/snapshots
    cargo run -- --no-midi --song {{SONG}} --snapshot target/snapshots {{TIMES}}

# Render the chord book or its flash cards offscreen into target/snapshots.
# e.g. `just snapshot-book flash-cards --data-dir DIR --player NAME` (needs cleared chords)
snapshot-book SCREEN="chord-book" *ARGS="":
    rm -rf target/snapshots && mkdir -p target/snapshots
    cargo run -- --no-midi --open {{SCREEN}} --snapshot target/snapshots --at=-100 {{ARGS}}

# Render a song through the synth to target/<song>.wav, to listen without the app
listen SONG="ode-to-joy" *ARGS:
    cargo run --release -- --song {{SONG}} --render-wav target/{{SONG}}.wav {{ARGS}}

app := "target/Keybard.app"

# Render assets/icon.svg into target/Keybard.iconset (PNGs, 16 to 1024 px)
icon:
    rm -rf target/Keybard.iconset
    cargo run --release --bin make-iconset -- target/Keybard.iconset

# Build target/Keybard.app (release build, icon, Info.plist) and verify it without launching
bundle: icon
    cargo build --release --bin keybard
    rm -rf "{{app}}"
    mkdir -p "{{app}}/Contents/MacOS" "{{app}}/Contents/Resources"
    iconutil -c icns target/Keybard.iconset -o "{{app}}/Contents/Resources/Keybard.icns"
    cp target/release/keybard "{{app}}/Contents/MacOS/keybard"
    sed "s/__VERSION__/$(cargo pkgid | sed 's/.*[#@]//')/" packaging/Info.plist > "{{app}}/Contents/Info.plist"
    codesign --force --sign - "{{app}}"
    packaging/verify-bundle.sh "{{app}}"

# Install Keybard.app into ~/Applications (quits a running copy first)
install: bundle
    -pgrep -qf 'Keybard.app/Contents/MacOS/keybard' && osascript -e 'quit app "Keybard"'
    mkdir -p ~/Applications
    rm -rf ~/Applications/Keybard.app
    cp -R "{{app}}" ~/Applications/Keybard.app
    @echo "installed ~/Applications/Keybard.app"

# Remove the installed app (players and saves stay in ~/Library/Application Support/keybard)
uninstall:
    rm -rf ~/Applications/Keybard.app

# Inspect recent practice results, e.g. just history --player Alex
history *ARGS:
    cargo run -- --history {{ARGS}}

# Check the initial SQLite schema against an empty database
history-schema:
    sqlite3 :memory: < src/history/schema.sql

# Measure late-song engine calls on 10k and 100k notes
bench-song:
    cargo test large_song_clock -- --ignored --nocapture

# Play a generated study, e.g. just exercise independence --seed 29 --tonic Bb
exercise KIND *ARGS:
    cargo run --release -- --exercise {{quote(KIND)}} {{ARGS}}

# Twelve terminal ear-training questions, e.g. just ear echo --midi-port Yamaha
ear KIND="intervals" *ARGS:
    cargo run --release -- --ear {{quote(KIND)}} {{ARGS}}

# Compare local GPU output with the reviewed reference frames
visual:
    cargo test visual_gpu_regression -- --ignored --nocapture

# Deliberately replace the visual references after reviewing target/visual
visual-update:
    KEYBARD_REFRESH_VISUALS=1 cargo test visual_gpu_regression -- --ignored --nocapture

# Test the isolated timing model without compiling Bevy
clock-test:
    cargo test -p keybard-clock

# Measure complete headless Bevy updates with 10k and 100k notes
bench-app:
    cargo test --release large_song_frames -- --ignored --nocapture

# Analyse a stereo recording with trigger on left and response on right
latency wav:
    cargo run --release -- --latency '{{wav}}'
