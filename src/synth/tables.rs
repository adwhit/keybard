//! Per-key piano data borrowed from other models, as breakpoints on the MIDI
//! key number with straight lines between them.
//!
//! - The Faust-STK commuted piano (`piano.h`, © Romain Michon 2011, CCRMA,
//!   STK 4.3 licence, MIT style): single-string decay, damping on release,
//!   unison detuning and hammer filter poles, tuned by ear for each key.
//!   Its tables stop at key 99; the decay above that is ours, falling fast to
//!   about a second at C8 as real top strings do.
//! - DDSP-Piano (Renault, Mignot and Roebel 2022, Apache-2.0): Rigaud's
//!   two-line inharmonicity model and the stretched tuning built on it, with
//!   constants fitted to recordings of concert grands (see
//!   [`super::strings`]).

/// A curve through `(key, value)` points, flat beyond its ends.
#[derive(Debug, Clone, Copy)]
pub struct Breakpoints(&'static [(f32, f32)]);

impl Breakpoints {
    pub fn at(self, x: f32) -> f32 {
        let points = self.0;
        let (first, last) = (points[0], points[points.len() - 1]);
        if x <= first.0 {
            return first.1;
        }
        if x >= last.0 {
            return last.1;
        }
        points
            .windows(2)
            .find(|pair| x <= pair[1].0)
            .map(|pair| {
                let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
                y0 + (y1 - y0) * (x - x0) / (x1 - x0)
            })
            .unwrap_or(last.1)
    }
}

/// How fast one string's sound decays while held, in dB per second.
pub const SINGLE_STRING_DECAY_DB: Breakpoints = Breakpoints(&[
    (21.0, -1.5),
    (28.0, -1.5),
    (29.0, -6.0),
    (36.0, -6.0),
    (42.0, -6.1),
    (48.0, -7.0),
    (52.836, -7.0),
    (60.0, -7.3),
    (66.0, -7.7),
    (72.0, -8.0),
    (78.0, -8.8),
    (84.0, -10.0),
    (88.619, -11.215),
    (92.368, -12.348),
    (95.684, -13.934),
    (99.0, -15.0),
    // Ours, beyond the Faust table.
    (104.0, -35.0),
    (108.0, -60.0),
]);

/// How much of a string's wave survives each trip along it once the damper
/// is down (before Faust's overall 0.9).
pub const RELEASE_LOOP_GAIN: Breakpoints = Breakpoints(&[
    (21.0, 0.865),
    (24.0, 0.88),
    (29.0, 0.896),
    (36.0, 0.91),
    (48.0, 0.92),
    (60.0, 0.95),
    (72.0, 0.965),
    (84.0, 0.988),
    (88.0, 0.997),
    (99.0, 0.988),
]);

/// Between the outermost unison strings, in Hz at the fundamental.
pub const DETUNING_HZ: Breakpoints = Breakpoints(&[
    (21.0, 0.003),
    (28.0, 0.003),
    (29.0, 0.06),
    (31.0, 0.1),
    (36.0, 0.11),
    (42.0, 0.12),
    (48.0, 0.2),
    (54.0, 0.2),
    (60.0, 0.25),
    (66.0, 0.27),
    (72.232, 0.3),
    (78.0, 0.35),
    (84.0, 0.5),
    (88.531, 0.582),
    (92.116, 0.664),
    (95.844, 0.793),
    (99.0, 1.0),
]);

/// The hammer's four-pole low-pass at full force (Faust adds 0.02).
pub const LOUD_POLE: Breakpoints = Breakpoints(&[
    (21.0, 0.875),
    (23.719, 0.871),
    (27.237, 0.836),
    (28.996, 0.828),
    (32.355, 0.82),
    (36.672, 0.816),
    (40.671, 0.82),
    (45.788, 0.812),
    (47.867, 0.812),
    (54.0, 0.81),
    (60.0, 0.8),
    (66.0, 0.8),
    (72.0, 0.81),
    (78.839, 0.824),
    (84.446, 0.844),
    (89.894, 0.844),
    (96.463, 0.848),
    (103.512, 0.84),
    (107.678, 0.84),
]);

/// The same at the softest touch.
pub const SOFT_POLE: Breakpoints = Breakpoints(&[
    (21.0, 0.99),
    (42.0, 0.99),
    (48.0, 0.985),
    (54.0, 0.97),
    (60.0, 0.96),
    (72.0, 0.96),
    (78.0, 0.97),
    (84.673, 0.975),
    (91.157, 0.99),
    (100.982, 0.97),
    (104.205, 0.95),
]);

/// How far a touch (velocity / 127) moves the hammer from soft to loud.
#[expect(clippy::approx_constant, reason = "Faust's breakpoint, not 1/π")]
pub const VELOCITY_CURVE: Breakpoints = Breakpoints(&[
    (0.0, 0.0),
    (0.17, 0.318),
    (0.316, 0.546),
    (0.46, 0.709),
    (0.599, 0.825),
    (0.717, 0.894),
    (0.841, 0.945),
    (1.0, 1.0),
]);

/// The sample rate the Faust poles were tuned at.
pub const FAUST_SAMPLE_RATE: f32 = 44_100.0;
