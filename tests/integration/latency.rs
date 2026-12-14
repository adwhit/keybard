use hound::{SampleFormat, WavSpec, WavWriter};

#[test]
fn stereo_recording_pairs_isolated_transients_and_counts_missing_responses() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.wav");
    let mut writer = WavWriter::create(
        &path,
        WavSpec {
            channels: 2,
            sample_rate: 8000,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        },
    )
    .unwrap();
    for delay in [80, 160, 240, 320, 4000] {
        for frame in 0..4000 {
            writer
                .write_sample(if frame == 1000 { 12000i16 } else { 0 })
                .unwrap();
            writer
                .write_sample(if frame == 1000 + delay { -9000i16 } else { 0 })
                .unwrap();
        }
    }
    writer.finalize().unwrap();
    let report = keybard::latency::analyse(&path).unwrap();
    assert_eq!((report.pairs, report.rejected), (4, 1));
    assert_eq!(
        (report.median_ms, report.p95_ms, report.p99_ms),
        (25., 40., 40.)
    );
}
