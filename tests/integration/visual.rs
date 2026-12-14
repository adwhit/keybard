//! Opt-in GPU regression checks. Each capture uses a fresh output directory
//! so stale screenshots can never satisfy the app's flush condition.
use std::io::BufReader;
use std::path::Path;
use std::process::Command;

fn pixels(path: &Path) -> Vec<u8> {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    let image = reader.next_frame(&mut bytes).unwrap();
    assert_eq!((image.width, image.height), (1280, 800));
    assert_eq!(image.bit_depth, png::BitDepth::Eight);
    assert!(matches!(
        image.color_type,
        png::ColorType::Rgb | png::ColorType::Rgba
    ));
    bytes[..image.buffer_size()]
        .chunks_exact(image.color_type.samples())
        .flat_map(|p| p[..3].iter().copied())
        .collect()
}

fn check_regions(expected: &[u8], actual: &[u8], name: &str) {
    // Ignore minor anti-aliasing differences. Check each band separately
    // so a missing staff can't hide behind a large unchanged background.
    for (label, first, last) in [("staff", 0, 240), ("bars", 240, 640), ("keys", 640, 800)] {
        let band = first * 1280 * 3..last * 1280 * 3;
        let changed = expected[band.clone()]
            .as_chunks::<3>()
            .0
            .iter()
            .zip(actual[band].as_chunks::<3>().0)
            .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 24))
            .count();
        let ratio = changed as f64 / ((last - first) * 1280) as f64;
        println!("{name} {label} · {:.3}% changed", ratio * 100.);
        assert!(
            ratio < 0.005,
            "{name} {label} changed. Inspect target/visual/{name}.png"
        );
    }
}

#[test]
fn visual_rejects_missing_notation() {
    let blank = vec![255; 1280 * 800 * 3];
    let mut staff = blank.clone();
    for row in [40, 50, 60, 70, 80] {
        staff[row * 1280 * 3..(row + 1) * 1280 * 3].fill(0);
    }
    assert!(std::panic::catch_unwind(|| check_regions(&staff, &blank, "fixture")).is_err());
}

#[test]
#[ignore = "requires GPU, run just visual"]
fn visual_gpu_regression() {
    let out = Path::new("target/visual");
    std::fs::create_dir_all(out).unwrap();
    for (name, args) in [
        ("scale", &["--song", "scale"][..]),
        (
            "reading",
            &[
                "--exercise",
                "reading",
                "--level",
                "standard",
                "--tonic",
                "Bb",
                "--seed",
                "29",
            ][..],
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let status = Command::new(env!("CARGO_BIN_EXE_keybard"))
            .args(args)
            .args(["--no-midi", "--mode", "play", "--at", "1", "--snapshot"])
            .arg(dir.path())
            .status()
            .unwrap();
        assert!(status.success(), "GPU snapshot failed");
        let actual = out.join(format!("{name}.png"));
        std::fs::copy(dir.path().join("t001.00.png"), &actual).unwrap();
        let current = pixels(&actual);
        let reference = Path::new("tests/visual").join(format!("{name}.png"));
        if std::env::var_os("KEYBARD_REFRESH_VISUALS").as_deref() == Some(std::ffi::OsStr::new("1"))
        {
            std::fs::copy(&actual, &reference).unwrap();
        } else {
            check_regions(&pixels(&reference), &current, name);
        }
    }
}
