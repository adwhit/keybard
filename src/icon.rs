//! The app icon: `assets/icon.svg`, rasterised on demand. `just bundle`
//! turns it into `Keybard.icns` (via the `make-iconset` binary), and a bare
//! `cargo run` shows it in the Dock (see [`set_dock_icon`]).

use resvg::{tiny_skia, usvg};

use crate::Error;

/// The icon's source, compiled in.
pub const SVG: &[u8] = include_bytes!("../assets/icon.svg");

/// One image in a macOS `.iconset` directory: `icon_<points>x<points>`, at
/// 1x or 2x pixel density.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconsetImage {
    pub points: u32,
    pub density: Density,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    Standard,
    Retina,
}

impl IconsetImage {
    /// The sizes `iconutil` expects in an `.iconset` (16 to 512 points).
    pub const ALL: [Self; 10] = {
        const fn image(points: u32, density: Density) -> IconsetImage {
            IconsetImage { points, density }
        }
        use Density::{Retina, Standard};
        [
            image(16, Standard),
            image(16, Retina),
            image(32, Standard),
            image(32, Retina),
            image(128, Standard),
            image(128, Retina),
            image(256, Standard),
            image(256, Retina),
            image(512, Standard),
            image(512, Retina),
        ]
    };

    /// Width and height in pixels.
    pub fn pixels(self) -> u32 {
        match self.density {
            Density::Standard => self.points,
            Density::Retina => self.points * 2,
        }
    }

    /// The file name `iconutil` looks for, e.g. `icon_32x32@2x.png`.
    pub fn file_name(self) -> String {
        let suffix = match self.density {
            Density::Standard => "",
            Density::Retina => "@2x",
        };
        format!("icon_{0}x{0}{suffix}.png", self.points)
    }
}

/// Render the icon as a `size`×`size` RGBA pixmap.
pub fn pixmap(size: u32) -> Result<tiny_skia::Pixmap, Error> {
    let tree = usvg::Tree::from_data(SVG, &usvg::Options::default())
        .map_err(|err| Error::Icon(err.to_string()))?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size)
        .ok_or_else(|| Error::Icon(format!("can't draw at {size}x{size}")))?;
    let scale = size as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    tracing::debug!(size, "rendered the icon");
    Ok(pixmap)
}

/// Render the icon as a `size`×`size` PNG.
pub fn png(size: u32) -> Result<Vec<u8>, Error> {
    pixmap(size)?
        .encode_png()
        .map_err(|err| Error::Icon(err.to_string()))
}

/// Show the icon in the Dock and app switcher. Inside `Keybard.app` the
/// bundle's icon already does this; a bare binary would otherwise get a
/// blank tile. Must run on the main thread once the app has launched.
#[cfg(target_os = "macos")]
pub fn set_dock_icon() {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let Some(mtm) = MainThreadMarker::new() else {
        tracing::warn!("the Dock icon can only be set on the main thread");
        return;
    };
    let png = match png(512) {
        Ok(png) => png,
        Err(err) => {
            tracing::warn!(%err, "could not render the Dock icon");
            return;
        }
    };
    let data = NSData::with_bytes(&png);
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
        tracing::warn!("NSImage rejected the Dock icon");
        return;
    };
    // SAFETY: on the main thread (checked above), with a valid image.
    unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
    tracing::info!("set the Dock icon");
}
