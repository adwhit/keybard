use keybard::{
    app::songs::{Playlist, SongSource},
    musicxml,
    saves::Saves,
    song::{Hand, NoteId, Seconds},
};
use std::io::Write;

const SCORE: &str = include_str!("../fixtures/piano.musicxml");

#[test]
fn written_timing_and_hands_survive_a_tempo_change() {
    let song = musicxml::parse("fallback", SCORE).unwrap();
    assert_eq!(song.title, "Study & Air");
    assert_eq!(song.key().accidentals(), -1);
    assert_eq!(song.notes().len(), 4);
    let notes = song.notes();
    assert_eq!((notes[0].pitch.value(), notes[0].hand), (58, Hand::Right));
    assert_eq!(song.finger(NoteId(0)).number(), 2);
    assert_eq!(notes[0].velocity.value(), 45);
    assert_eq!(notes[1].start, Seconds(0.));
    assert_eq!(notes[2].hand, Hand::Left);
    assert_eq!(
        (notes[3].start, notes[3].duration),
        (Seconds(0.5), Seconds(1.))
    );
    assert_eq!(song.bar_start(1), Seconds(1.));
    assert_eq!(song.duration(), Seconds(2.5));
    assert_eq!(song.pulse_at(4), Seconds(2.));
}

#[test]
fn mixed_library_restores_plain_and_compressed_scores() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.musicxml"), SCORE).unwrap();
    let path = dir.path().join("b.MXL");
    let mut archive = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (name, data) in [
        (
            "META-INF/container.xml",
            r#"<container><rootfiles><rootfile full-path="music/score.xml"/></rootfiles></container>"#,
        ),
        ("music/score.xml", SCORE),
    ] {
        archive
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        archive.write_all(data.as_bytes()).unwrap();
    }
    archive.finish().unwrap();
    let saves = Saves::at(dir.path());
    let mut list = Playlist::default();
    list.add_folder(dir.path().into());
    list.remember_files(&saves).unwrap();
    let mut restored = Playlist::default();
    restored.restore_files(&saves);
    assert_eq!(restored.entries().len(), 2);
    assert_eq!(
        restored.entries()[0].load().unwrap(),
        SongSource::File(path, Default::default()).load().unwrap()
    );
}

#[test]
fn invalid_data_returns_errors() {
    for text in [
        "<html/>",
        "<score-partwise>",
        &SCORE.replace("<divisions>2", "<divisions>0"),
        &SCORE.replace("tempo=\"60\"", "tempo=\"NaN\""),
        &SCORE.replace("<alter>-1", "<alter>0.5"),
    ] {
        assert!(musicxml::parse("invalid", text).is_err());
    }
}

#[test]
fn repeats_choose_endings_and_reset_the_tempo() {
    let xml = r#"<score-partwise><part>
 <measure><barline location="left"><repeat direction="forward"/></barline>
 <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note></measure>
 <measure><barline location="left"><ending number="1" type="start"/></barline>
 <sound tempo="60"/><note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
 <barline location="right"><ending number="1" type="stop"/><repeat direction="backward"/></barline></measure>
 <measure><barline location="left"><ending number="2" type="start"/></barline>
 <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration></note></measure>
 </part></score-partwise>"#;
    let song = musicxml::parse("Repeat", xml).unwrap();
    assert_eq!(
        song.notes()
            .iter()
            .map(|n| (n.pitch.value(), n.start.0, n.duration.0))
            .collect::<Vec<_>>(),
        [(60, 0., 0.5), (62, 0.5, 1.), (60, 1.5, 0.5), (64, 2., 0.5)]
    );
    assert_eq!(song.bar_count(), 4);
}

#[test]
fn two_parts_share_one_clock_even_with_different_divisions() {
    let xml = r#"<score-partwise>
 <part><measure><attributes><divisions>2</divisions></attributes>
 <direction><direction-type><metronome><beat-unit>eighth</beat-unit><per-minute>120</per-minute></metronome></direction-type></direction>
 <forward><duration>1</duration></forward>
 <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note></measure></part>
 <part><measure><attributes><divisions>12</divisions></attributes>
 <note><pitch><step>A</step><octave>3</octave></pitch><duration>12</duration><staff>1</staff></note></measure></part>
 </score-partwise>"#;
    let song = musicxml::parse("Duo", xml).unwrap();
    assert_eq!(song.notes()[0].hand, Hand::Left);
    assert_eq!(song.notes()[1].start, Seconds(0.5));
    assert_eq!(song.duration(), Seconds(1.));
}
