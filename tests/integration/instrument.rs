use keybard::dynamics::Velocity;
use keybard::music::MidiNote;
use keybard::song::Seconds;
use keybard::synth::{Instrument, PianoVoice, Preset, SAMPLE_RATE};

fn tone(instrument: &Instrument, key: u8) -> Vec<f32> {
    instrument
        .voice(MidiNote::new(key).unwrap(), Seconds(0.5), Velocity::DEFAULT)
        .collect()
}

#[test]
fn presets_preserve_attack_and_default_tone_but_change_colour() {
    let original: Vec<_> =
        PianoVoice::new(MidiNote::MIDDLE_C, Seconds(0.5), Velocity::DEFAULT).collect();
    assert_eq!(tone(&Instrument::default(), 60), original);
    let roughness = |data: &[f32]| {
        data.windows(2)
            .map(|pair| (pair[1] - pair[0]).powi(2))
            .sum::<f32>()
    };
    let mellow = tone(&Instrument::new(Preset::Mellow), 60);
    let bright = tone(&Instrument::new(Preset::Bright), 60);
    assert!(roughness(&mellow) < roughness(&original));
    assert!(roughness(&bright) > roughness(&original));
    for data in [mellow, bright] {
        assert!(data[..48].iter().any(|x| x.abs() > 1e-5));
        assert!(data.iter().all(|x| x.is_finite() && x.abs() <= 1.));
    }
}

#[test]
fn samples_are_loaded_once_transposed_and_fall_back_outside_range() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("60.wav");
    let data = vec![0.4; SAMPLE_RATE as usize / 4];
    keybard::render::write_wav(&path, &data).unwrap();
    let instrument = Instrument::load(Preset::Grand, folder.path()).unwrap();
    drop(folder);
    let root = tone(&instrument, 60);
    assert_eq!(root.len(), 12000);
    assert!((root[500] - 0.4 * Velocity::DEFAULT.gain()).abs() < 1e-4);
    assert!(root[47] > 0.);
    assert!(root.last().unwrap().abs() < 0.002);
    assert!(tone(&instrument, 63).len() < root.len());
    assert_eq!(tone(&instrument, 72), tone(&Instrument::default(), 72));
}

#[test]
fn sample_loading_rejects_empty_and_malformed_banks() {
    let dir = tempfile::tempdir().unwrap();
    assert!(Instrument::load(Preset::Grand, dir.path()).is_err());
    std::fs::write(dir.path().join("64.wav"), b"invalid").unwrap();
    assert!(Instrument::load(Preset::Grand, dir.path()).is_err());
}

#[test]
fn oldest_voice_fades_at_polyphony_limit_and_new_note_starts_immediately() {
    use keybard::synth::VoicePool;
    let mut pool = VoicePool::<2>::default();
    let mut first = pool.start(std::iter::repeat(0.25));
    let mut second = pool.start(std::iter::repeat(0.5));
    assert_eq!(first.next(), Some(0.25));
    let mut third = pool.start(std::iter::repeat(0.75));
    assert_eq!(third.next(), Some(0.75));
    assert_eq!(second.next(), Some(0.5));
    let tail: Vec<_> = first.take(500).collect();
    assert_eq!(tail.len(), 240);
    assert!(tail.windows(2).all(|w| w[0] > w[1]));
    assert!(tail.last().unwrap().abs() < 0.002);
    drop(third);
    let _fourth = pool.start(std::iter::repeat(0.1));
    assert_eq!(second.nth(500), Some(0.5));
}

#[test]
fn limiter_preserves_quiet_samples_and_bounds_loud_chords() {
    use keybard::synth::limit;
    for sample in [-0.8, 0., 0.25, 0.8] {
        assert_eq!(limit(sample), sample);
    }
    for i in 1..=1000 {
        let input = i as f32 * 0.01;
        assert!(limit(input) <= 1.);
        assert_eq!(limit(-input), -limit(input));
        assert!(limit(input) >= limit(input - 0.01));
    }
}
