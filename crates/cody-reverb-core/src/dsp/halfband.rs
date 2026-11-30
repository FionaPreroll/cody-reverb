//! Twice the sample rate and back, for the distortion: polyphase IIR halfband filters after
//! Laurent de Soras' HIIR, two chains of first-order allpasses in the decimated domain. Their
//! coefficients come from the elliptic design of HIIR's `PolyphaseIir2Designer`.
//!
//! With [`COEFFICIENTS`] coefficients and a transition band of [`TRANSITION`] of the doubled rate,
//! the filters pass up to 0.46 of the base sample rate, 20.3 kHz at 44.1 kHz, and attenuate from
//! 0.54 of it on by about 99 dB, so the harmonics of the distortion above the base rate's Nyquist
//! frequency don't fold back. A further doubling only has to keep that band, so its filters need
//! [`INNER_COEFFICIENTS`] coefficients with a transition of [`INNER_TRANSITION`] for 100 dB. They
//! have no latency to report, but the phase of an IIR filter.
//!
//! ```
//! use cody_reverb_core::dsp::halfband::{Downsampler, Upsampler};
//!
//! let (mut up, mut down) = (Upsampler::new(), Downsampler::new());
//! let mut y = 0.0;
//! for _ in 0..1_000 {
//!     let (a, b) = up.process(0.5);
//!     y = down.process(a, b);
//! }
//! // A constant comes back unchanged.
//! assert!((y - 0.5).abs() < 1e-4);
//! ```

/// The number of allpass coefficients, half of them in each path.
pub const COEFFICIENTS: usize = 8;
/// The width of the transition band, as a share of the doubled sample rate.
pub const TRANSITION: f64 = 0.04;
/// The number of coefficients of a further doubling, see the module's documentation.
pub const INNER_COEFFICIENTS: usize = 4;
/// The transition band of a further doubling.
pub const INNER_TRANSITION: f64 = 0.2;

/// The coefficients of a halfband of `count` allpasses and a transition band, as a share of the
/// rate, after HIIR's elliptic design: for the transition, the elliptic modulus `k` and the nome
/// `q`; for each coefficient, a ratio of theta series in `q`.
#[must_use]
#[expect(
    clippy::many_single_char_names,
    reason = "the names of the elliptic design's formulas"
)]
pub fn design(count: usize, transition: f64) -> Vec<f64> {
    use core::f64::consts::PI;
    let k = ((1.0 - transition * 2.0) * PI / 4.0).tan().powi(2);
    let root = (1.0 - k * k).sqrt().sqrt();
    let e = 0.5 * (1.0 - root) / (1.0 + root);
    let e4 = e.powi(4);
    let q = e * (1.0 + e4 * (2.0 + e4 * (15.0 + 150.0 * e4)));
    #[expect(clippy::cast_precision_loss, reason = "a count of a few dozen")]
    let order = (count * 2 + 1) as f64;
    // The terms of the theta series fall so fast that a few dozen of them reach f64's precision.
    let series = |c: f64, numerator: bool| -> f64 {
        (0..64_i32)
            .map(|i| {
                let i_f = f64::from(i);
                let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                if numerator {
                    sign * q.powf(i_f * (i_f + 1.0)) * ((2.0 * i_f + 1.0) * c * PI / order).sin()
                } else {
                    -sign * q.powf((i_f + 1.0).powi(2)) * (2.0 * (i_f + 1.0) * c * PI / order).cos()
                }
            })
            .sum()
    };
    (1..=count)
        .map(|index| {
            #[expect(clippy::cast_precision_loss, reason = "an index of a few dozen")]
            let c = index as f64;
            let w = series(c, true) * q.powf(0.25) / (series(c, false) + 0.5);
            let w2 = w * w;
            let x = ((1.0 - w2 * k) * (1.0 - w2 / k)).sqrt() / (1.0 + w2);
            (1.0 - x) / (1.0 + x)
        })
        .collect()
}

/// A first-order allpass in the decimated domain: `y[n] = c·(x[n] − y[n−1]) + x[n−1]`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Allpass {
    coefficient: f32,
    x1: f32,
    y1: f32,
}

impl Allpass {
    fn process(&mut self, x: f32) -> f32 {
        let y = self.coefficient * (x - self.y1) + self.x1;
        self.x1 = x;
        self.y1 = super::flush(y);
        y
    }
}

/// The two paths of a halfband: the even coefficients and the odd ones.
#[derive(Debug, Clone, PartialEq)]
struct Paths {
    even: Vec<Allpass>,
    odd: Vec<Allpass>,
}

impl Paths {
    fn new(count: usize, transition: f64) -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "coefficients between 0 and 1"
        )]
        let allpasses: Vec<Allpass> = design(count, transition)
            .into_iter()
            .map(|c| Allpass {
                coefficient: c as f32,
                x1: 0.0,
                y1: 0.0,
            })
            .collect();
        Self {
            even: allpasses.iter().step_by(2).copied().collect(),
            odd: allpasses.iter().skip(1).step_by(2).copied().collect(),
        }
    }

    fn process(&mut self, even: f32, odd: f32) -> (f32, f32) {
        (
            self.even.iter_mut().fold(even, |x, stage| stage.process(x)),
            self.odd.iter_mut().fold(odd, |x, stage| stage.process(x)),
        )
    }

    fn reset(&mut self) {
        for stage in self.even.iter_mut().chain(self.odd.iter_mut()) {
            stage.x1 = 0.0;
            stage.y1 = 0.0;
        }
    }
}

/// Doubles the sample rate of one channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Upsampler {
    paths: Paths,
}

impl Default for Upsampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Upsampler {
    /// An upsampler at rest with [`COEFFICIENTS`] and [`TRANSITION`]. It allocates.
    #[must_use]
    pub fn new() -> Self {
        Self::with(COEFFICIENTS, TRANSITION)
    }

    /// An upsampler at rest with a number of coefficients and a transition band. It allocates.
    #[must_use]
    pub fn with(count: usize, transition: f64) -> Self {
        Self {
            paths: Paths::new(count, transition),
        }
    }

    /// Takes one sample and returns two at the doubled rate, the earlier first.
    pub fn process(&mut self, x: f32) -> (f32, f32) {
        self.paths.process(x, x)
    }

    /// Empties the filters.
    pub fn reset(&mut self) {
        self.paths.reset();
    }
}

/// Halves the sample rate of one channel.
#[derive(Debug, Clone, PartialEq)]
pub struct Downsampler {
    paths: Paths,
}

impl Default for Downsampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Downsampler {
    /// A downsampler at rest with [`COEFFICIENTS`] and [`TRANSITION`]. It allocates.
    #[must_use]
    pub fn new() -> Self {
        Self::with(COEFFICIENTS, TRANSITION)
    }

    /// A downsampler at rest with a number of coefficients and a transition band. It allocates.
    #[must_use]
    pub fn with(count: usize, transition: f64) -> Self {
        Self {
            paths: Paths::new(count, transition),
        }
    }

    /// Takes two samples at the doubled rate, the earlier first, and returns one.
    pub fn process(&mut self, first: f32, second: f32) -> f32 {
        let (even, odd) = self.paths.process(second, first);
        f32::midpoint(even, odd)
    }

    /// Empties the filters.
    pub fn reset(&mut self) {
        self.paths.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        COEFFICIENTS, Downsampler, INNER_COEFFICIENTS, INNER_TRANSITION, TRANSITION, Upsampler,
        design,
    };

    /// The magnitude of the halfband at an angular frequency of the doubled rate, from the
    /// coefficients: `0.5 · (A0(z²) + z⁻¹ · A1(z²))`.
    fn magnitude(coefficients: &[f64], omega: f64) -> f64 {
        let (re, im) = (omega.cos(), -omega.sin());
        let (re2, im2) = (re * re - im * im, 2.0 * re * im);
        let multiply = |(a, b): (f64, f64), (c, d): (f64, f64)| (a * c - b * d, a * d + b * c);
        let divide = |(a, b): (f64, f64), (c, d): (f64, f64)| {
            let n = c * c + d * d;
            ((a * c + b * d) / n, (b * c - a * d) / n)
        };
        let mut paths = [(1.0, 0.0), (1.0, 0.0)];
        for (i, c) in coefficients.iter().enumerate() {
            // (c + z⁻²) / (1 + c z⁻²)
            let allpass = divide((c + re2, im2), (1.0 + c * re2, c * im2));
            paths[i % 2] = multiply(paths[i % 2], allpass);
        }
        let odd = multiply(paths[1], (re, im));
        f64::hypot(
            f64::midpoint(paths[0].0, odd.0),
            f64::midpoint(paths[0].1, odd.1),
        )
    }

    #[test]
    fn the_design_passes_flat_and_attenuates_by_99_db() {
        let coefficients = design(COEFFICIENTS, TRANSITION);
        assert_eq!(coefficients.len(), COEFFICIENTS);
        assert!(coefficients.windows(2).all(|pair| pair[0] < pair[1]));
        let pi = core::f64::consts::PI;
        for i in 0..460 {
            let db = 20.0 * magnitude(&coefficients, pi * f64::from(i) / 1_000.0).log10();
            assert!(db.abs() < 1e-6, "{db} at {i}");
        }
        for i in 540..1_000 {
            let db = 20.0 * magnitude(&coefficients, pi * f64::from(i) / 1_000.0).log10();
            assert!(db < -98.0, "{db} at {i}");
        }
    }

    #[test]
    fn the_inner_design_keeps_the_band_and_attenuates_its_images() {
        let coefficients = design(INNER_COEFFICIENTS, INNER_TRANSITION);
        let pi = core::f64::consts::PI;
        // Up to 0.27 of the rate's half, where the first doubling leaves the signal.
        for i in 0..270 {
            let db = 20.0 * magnitude(&coefficients, pi * f64::from(i) / 1_000.0).log10();
            assert!(db.abs() < 1e-4, "{db} at {i}");
        }
        for i in 730..1_000 {
            let db = 20.0 * magnitude(&coefficients, pi * f64::from(i) / 1_000.0).log10();
            assert!(db < -99.0, "{db} at {i}");
        }
        let (mut up, mut down) = (
            Upsampler::with(INNER_COEFFICIENTS, INNER_TRANSITION),
            Downsampler::with(INNER_COEFFICIENTS, INNER_TRANSITION),
        );
        let (a, b) = up.process(1.0);
        assert!(down.process(a, b).is_finite());
    }

    #[test]
    fn up_and_down_keep_a_tone_and_reset() {
        let rate = 48_000.0;
        let (mut up, mut down) = (Upsampler::default(), Downsampler::default());
        let tone = |n: u16| (2.0 * core::f32::consts::PI * 1_000.0 * f32::from(n) / rate).sin();
        let mut peak: f32 = 0.0;
        for n in 0..9_600 {
            let (a, b) = up.process(tone(n));
            let y = down.process(a, b);
            if n > 4_800 {
                peak = peak.max(y.abs());
            }
        }
        assert!((peak - 1.0).abs() < 1e-3, "{peak}");
        up.reset();
        down.reset();
        assert_eq!(up, Upsampler::new());
        assert_eq!(down, Downsampler::new());
    }
}
