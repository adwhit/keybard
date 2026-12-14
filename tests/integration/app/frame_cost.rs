use super::*;
use std::time::Instant;

fn score(size: usize) -> Song {
    let tempo = Tempo::from_bpm(120., 4);
    let seed = parse_voice("C4 D4 E4 F4 G4 A4 B4 C5", Hand::Right, tempo).unwrap();
    let notes = (0..size)
        .map(|i| {
            let mut n = seed[i % seed.len()];
            n.start = Seconds(i as f32 * 0.125);
            n.duration = Seconds(0.22);
            n
        })
        .collect();
    Song::new("frame benchmark", tempo, notes).unwrap()
}

#[test]
#[ignore = "full Bevy update benchmark via just bench-app"]
fn large_song_frames() {
    for size in [10_000, 100_000] {
        let song = score(size);
        let start = song.notes()[size - 512].start;
        let begin = Instant::now();
        let mut h = Harness::new(song, PlayMode::Listen);
        let startup = begin.elapsed();
        h.world().resource_mut::<Transport>().time = start;
        h.world().resource_scope(|world, mut judge: Mut<Judge>| {
            judge.0.seek(&world.resource::<ActiveSong>().0, start);
        });
        h.frames(10);
        let mut frames = (0..240)
            .map(|_| {
                let now = Instant::now();
                h.app.update();
                now.elapsed()
            })
            .collect::<Vec<_>>();
        frames.sort_unstable();
        assert!(h.time().0 > start.0 + 4.);
        println!(
            "{size} notes · startup {startup:?} · {} bars · {} heads · p50 {:?} · p95 {:?} · p99 {:?}",
            h.count::<FallingBar>(),
            h.count::<NoteHead>(),
            frames[119],
            frames[227],
            frames[237]
        );
    }
}

#[test]
fn long_scores_recycle_roots_and_retain_sustains_across_seeks() {
    let seed = score(3000);
    let mut notes = seed.notes().to_vec();
    notes[0].duration = Seconds(300.);
    let song = Song::new("sustain", seed.tempo, notes).unwrap();
    let mut h = Harness::new(song, PlayMode::Listen);
    h.frames(2);
    let bars = |h: &mut Harness| {
        h.world()
            .query::<(Entity, &FallingBar)>()
            .iter(h.app.world())
            .map(|(e, b)| (e, b.0.0))
            .collect::<Vec<_>>()
    };
    let initial = bars(&mut h);
    assert!(initial.len() < 200);
    h.world().resource_mut::<Transport>().time = Seconds(200.);
    h.frames(1);
    let current = bars(&mut h);
    assert!(current.iter().any(|(_, i)| *i == 0));
    assert!(current.iter().any(|(_, i)| *i == 1600));
    assert!(
        current
            .iter()
            .any(|(e, i)| *i > 0 && initial.iter().any(|(old, _)| e == old))
    );
    assert_eq!(current.len(), h.count::<NoteHead>());
    h.world().resource_mut::<Transport>().time = Seconds(0.);
    h.frames(1);
    assert!(bars(&mut h).iter().all(|(_, i)| *i < 200));
}
