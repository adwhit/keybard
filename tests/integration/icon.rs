use keybard::icon::{self, Density, IconsetImage};

/// Alpha of the pixel at (x, y).
fn alpha(pixmap: &resvg::tiny_skia::Pixmap, x: u32, y: u32) -> u8 {
    pixmap.pixel(x, y).expect("pixel inside the icon").alpha()
}

#[test]
fn the_icon_renders_at_every_iconset_size() {
    IconsetImage::ALL.into_iter().for_each(|image| {
        let size = image.pixels();
        let pixmap = icon::pixmap(size).expect("icon renders");
        assert_eq!((pixmap.width(), pixmap.height()), (size, size));
    });
}

#[test]
fn the_icon_is_a_rounded_tile_with_transparent_corners() {
    let pixmap = icon::pixmap(256).expect("icon renders");
    // Outside the tile (inset on the macOS grid) and in its rounded corners.
    [(2, 2), (253, 2), (2, 253), (253, 253), (32, 32), (224, 224)]
        .into_iter()
        .for_each(|(x, y)| assert_eq!(alpha(&pixmap, x, y), 0, "clear at ({x}, {y})"));
    // Solid across the middle: backdrop, bars and keys.
    [(128, 60), (128, 128), (128, 200), (60, 128), (200, 128)]
        .into_iter()
        .for_each(|(x, y)| assert_eq!(alpha(&pixmap, x, y), 255, "solid at ({x}, {y})"));
}

#[test]
fn the_icon_encodes_as_png() {
    let png = icon::png(32).expect("icon encodes");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn an_empty_icon_is_an_error() {
    assert!(icon::png(0).is_err());
}

#[test]
fn iconset_files_are_named_as_iconutil_expects() {
    let names: Vec<String> = IconsetImage::ALL
        .into_iter()
        .map(IconsetImage::file_name)
        .collect();
    let expected: Vec<String> = [16, 32, 128, 256, 512]
        .into_iter()
        .flat_map(|points| {
            [
                format!("icon_{points}x{points}.png"),
                format!("icon_{points}x{points}@2x.png"),
            ]
        })
        .collect();
    assert_eq!(names, expected);
    let retina = IconsetImage {
        points: 512,
        density: Density::Retina,
    };
    assert_eq!(retina.pixels(), 1024);
}

/// The Info.plist template `just bundle` fills in.
#[cfg(target_os = "macos")]
mod info_plist {
    use std::process::Command;

    fn key(key: &str) -> String {
        let plist = concat!(env!("CARGO_MANIFEST_DIR"), "/packaging/Info.plist");
        let out = Command::new("plutil")
            .args(["-extract", key, "raw", "-o", "-", plist])
            .output()
            .expect("plutil runs");
        assert!(out.status.success(), "Info.plist has {key}");
        String::from_utf8(out.stdout)
            .expect("UTF-8")
            .trim()
            .to_owned()
    }

    #[test]
    fn it_launches_the_keybard_binary() {
        assert_eq!(key("CFBundleExecutable"), "keybard");
        assert_eq!(key("CFBundlePackageType"), "APPL");
    }

    #[test]
    fn it_names_the_icon_just_bundle_writes() {
        assert_eq!(key("CFBundleIconFile"), "Keybard");
    }

    #[test]
    fn its_version_is_filled_in_from_cargo_toml() {
        assert_eq!(key("CFBundleShortVersionString"), "__VERSION__");
        assert_eq!(key("CFBundleVersion"), "__VERSION__");
    }
}
