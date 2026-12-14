#[test]
fn live_voice_obeys_release_pedal_and_repeated_attacks() {
    use keybard::app::input::InputSource;
    use keybard::app::voices::{LiveKeys, Pedal};
    use keybard::dynamics::Velocity;
    use keybard::music::MidiNote;
    let note = MidiNote::new(60).unwrap();
    let mut keys = LiveKeys::default();
    let mut first = keys.press(InputSource::Midi, note, Velocity::DEFAULT);
    let second = keys.press(InputSource::Midi, note, Velocity::DEFAULT);
    assert!(first.by_ref().take(48000).count() < 48000);
    keys.pedal(Pedal::Down);
    keys.release(InputSource::Midi, note);
    let mut second = second.skip(48000);
    assert!(second.next().is_some(), "pedal sustains beyond a second");
    keys.pedal(Pedal::Up);
    assert_eq!(second.count(), 19200);
}

#[test]
fn midi_pedal_threshold_and_channel_are_respected() {
    use keybard::app::voices::Pedal;
    assert_eq!(Pedal::parse(&[0xbf, 64, 63]), Some(Pedal::Up));
    assert_eq!(Pedal::parse(&[0xb0, 64, 64]), Some(Pedal::Down));
    assert_eq!(Pedal::parse(&[0x90, 64, 127]), None);
    assert_eq!(Pedal::parse(&[0xb0, 65, 127]), None);
}
