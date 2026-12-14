//! Repeatable engine measurements without rendering, audio or disk.
use keybard::performance::{Performance, PlayMode, Speed};
use keybard::song::{Hand, Seconds, Song, Tempo, parse_voice};
use std::hint::black_box;
use std::time::Instant;

#[test]
#[ignore = "benchmark via just bench-song"]
fn large_song_clock() {
    for size in [10_000, 100_000] {
        let tempo = Tempo::from_bpm(120., 4);
        let seed = parse_voice("C4 D4 E4 F4 G4 A4 B4 C5", Hand::Right, tempo).unwrap();
        let notes = (0..size)
            .map(|i| {
                let mut note = seed[i % seed.len()];
                note.start = Seconds(i as f32 * 0.125);
                note.duration = Seconds(0.1);
                note
            })
            .collect();
        let song = Song::new("bench", tempo, notes).unwrap();
        let mut judge = Performance::new(&song);
        let first = size - 512;
        let start = song.notes()[first].start;
        judge.seek(&song, start);
        let begin = Instant::now();
        for note in &song.notes()[first..] {
            black_box(judge.press(&song, note.pitch, note.start, Speed::FULL));
        }
        let press = begin.elapsed();
        assert_eq!(judge.score().hits(), 512);
        let begin = Instant::now();
        for bar in first / 16..size / 16 {
            assert!(black_box(judge.bar_is_perfect(&song, bar)));
        }
        let bars = begin.elapsed();
        judge.seek(&song, start);
        let begin = Instant::now();
        for frame in 0..1024 {
            let at = |i: u32| Seconds(start.0 + i as f32 / 60.);
            black_box(judge.advance(&song, Speed::FULL, PlayMode::Play, at(frame), at(frame + 1)));
        }
        println!(
            "{size} notes · press {:?} · perfect bar {:?} · advance {:?}",
            press / 512,
            bars / 32,
            begin.elapsed() / 1024
        );
    }
}
