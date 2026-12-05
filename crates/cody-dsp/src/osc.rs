//! An oscillator for synthesizers: sine, triangle, saw and square, whose frequency may change with
//! every sample, e.g. by a pitch envelope. Each wave starts at 0 and rises, as a sine does.
//!
//! The steps of the saw and the square and the corners of the triangle are smoothed by polynomial
//! approximations of the band-limited step and ramp over two samples, the polyBLEP (Välimäki and
//! Huovilainen, IEEE Signal Processing Magazine 24, 2007; Välimäki, Pekonen and Nam, JASA 131,
//! 2012) and the polyBLAMP (Esqueda, Välimäki and Bilbao, DAFx 2016), which fold back far less than
//! the naive waves, at almost no cost. The polyBLAMP is the integral of the polyBLEP.
//!
//! ```
//! use cody_dsp::osc::{Oscillator, Wave};
//!
//! let mut osc = Oscillator::new();
//! assert_eq!(osc.next(Wave::Sine, 1_000.0, 48_000.0), 0.0);
//! // A quarter of a period later, at the top.
//! for _ in 1..12 {
//!     osc.next(Wave::Sine, 1_000.0, 48_000.0);
//! }
//! assert!((osc.next(Wave::Sine, 1_000.0, 48_000.0) - 1.0).abs() < 1e-6);
//! ```

use core::f64::consts::TAU;

/// The highest frequency the oscillator plays, in Hz: higher ones play at it, at every sample
/// rate, so a wave sounds the same at 44.1 as at 192 kHz.
pub const MAX_FREQUENCY: f32 = 20_000.0;

/// The shape of a wave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wave {
    /// A sine.
    Sine,
    /// A triangle, its corners smoothed by the polyBLAMP.
    Triangle,
    /// A rising saw, its step smoothed by the polyBLEP.
    Saw,
    /// A square, its steps smoothed by the polyBLEP.
    Square,
}

/// The residual of a step up by 1 at a distance `x` in samples from it, after the step for
/// positive `x`: the polyBLEP minus the naive step, 0 from a sample away on.
fn step(x: f64) -> f64 {
    if (0.0..1.0).contains(&x) {
        -(1.0 - x) * (1.0 - x) / 2.0
    } else if (-1.0..0.0).contains(&x) {
        (x + 1.0) * (x + 1.0) / 2.0
    } else {
        0.0
    }
}

/// The residual of a corner whose slope rises by 1 per sample, at a distance `x` in samples from
/// it: the polyBLAMP minus the naive ramp, the integral of [`step`].
fn corner(x: f64) -> f64 {
    let x = x.abs();
    if x < 1.0 {
        (1.0 - x).powi(3) / 6.0
    } else {
        0.0
    }
}

/// The distance in samples from the phase `at` of a period to the phase `phase`, both from 0 to
/// 1, at a step of `dt` per sample: within half a period either way.
fn distance(phase: f64, at: f64, dt: f64) -> f64 {
    let mut d = phase - at;
    if d >= 0.5 {
        d -= 1.0;
    } else if d < -0.5 {
        d += 1.0;
    }
    d / dt
}

/// An oscillator: its phase.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Oscillator {
    /// From 0 to 1, a period.
    phase: f64,
}

impl Oscillator {
    /// An oscillator at the start of a period.
    #[must_use]
    pub const fn new() -> Self {
        Self { phase: 0.0 }
    }

    /// Goes back to the start of a period.
    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Where it is in a period, from 0 to 1.
    #[must_use]
    pub const fn phase(&self) -> f64 {
        self.phase
    }

    /// The next sample of a wave at a frequency in Hz, up to [`MAX_FREQUENCY`], at a sample rate
    /// in Hz; then moves on by a sample. NaN or negative frequencies stand still.
    pub fn next(&mut self, wave: Wave, frequency: f32, sample_rate: f32) -> f32 {
        let frequency = if frequency.is_nan() {
            0.0
        } else {
            frequency.clamp(0.0, MAX_FREQUENCY)
        };
        let dt = if sample_rate > 0.0 {
            (f64::from(frequency) / f64::from(sample_rate)).min(0.5)
        } else {
            0.0
        };
        let t = self.phase;
        let y = Self::naive(wave, t) + Self::residual(wave, t, dt);
        let next = t + dt;
        self.phase = if next >= 1.0 { next - 1.0 } else { next };
        #[expect(clippy::cast_possible_truncation, reason = "a sample from −1 to 1")]
        let y = y as f32;
        y
    }

    /// The naive wave at a phase.
    fn naive(wave: Wave, t: f64) -> f64 {
        match wave {
            Wave::Sine => (TAU * t).sin(),
            Wave::Triangle if t < 0.25 => 4.0 * t,
            Wave::Triangle if t < 0.75 => 2.0 - 4.0 * t,
            Wave::Triangle => 4.0 * t - 4.0,
            Wave::Saw => {
                let shifted = t + 0.5;
                2.0 * (shifted - shifted.floor()) - 1.0
            }
            Wave::Square if t < 0.5 => 1.0,
            Wave::Square => -1.0,
        }
    }

    /// The residuals of a wave's steps or corners at a phase, at a step of `dt` per sample: none
    /// while it stands still.
    fn residual(wave: Wave, t: f64, dt: f64) -> f64 {
        if dt <= 0.0 {
            return 0.0;
        }
        match wave {
            Wave::Sine => 0.0,
            Wave::Triangle => {
                // The slope, 4 per period, turns by 8 at the top and the bottom.
                let turn = 8.0 * dt;
                turn * (corner(distance(t, 0.75, dt)) - corner(distance(t, 0.25, dt)))
            }
            Wave::Saw => -2.0 * step(distance(t, 0.5, dt)),
            Wave::Square => 2.0 * (step(distance(t, 0.0, dt)) - step(distance(t, 0.5, dt))),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "test signals, counts and bins"
    )]

    use super::{MAX_FREQUENCY, Oscillator, Wave, corner, step};
    use crate::fft::Fft;

    const WAVES: [Wave; 4] = [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Square];

    #[test]
    fn the_residuals_join_the_naive_waves() {
        // The step's residual leaves a jump of 1 where the naive step jumps: continuous overall.
        assert!((step(-1e-9) - step(0.0) - 1.0).abs() < 1e-6);
        assert_eq!((step(-1.0), step(1.0), step(2.0)), (0.0, 0.0, 0.0));
        // The corner's is continuous, as is its slope plus the ramp's.
        assert!((corner(0.0) - 1.0 / 6.0).abs() < 1e-12);
        assert_eq!((corner(1.0), corner(-3.0)), (0.0, 0.0));
        let slope = |x: f64| (corner(x + 1e-6) - corner(x - 1e-6)) / 2e-6;
        assert!((slope(1e-3) - slope(-1e-3) + 1.0).abs() < 1e-2);
    }

    #[test]
    fn waves_start_at_zero_and_stay_in_range() {
        for wave in WAVES {
            let mut osc = Oscillator::new();
            let first = osc.next(wave, 100.0, 48_000.0);
            assert!(first.abs() < 1e-6, "{wave:?} {first}");
            for _ in 0..48_000 {
                let y = osc.next(wave, 3_000.0, 48_000.0);
                assert!(y.abs() <= 1.05, "{wave:?} {y}");
            }
        }
    }

    #[test]
    fn periods_follow_the_frequency_at_every_rate() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut osc = Oscillator::new();
            // A second at 55 Hz is 55 periods: the phase comes back to the start.
            for _ in 0..rate as usize {
                osc.next(Wave::Saw, 55.0, rate);
            }
            let phase = osc.phase();
            assert!(phase.min(1.0 - phase) < 1e-6, "{rate} {phase}");
        }
    }

    #[test]
    fn odd_frequencies_and_rates_are_safe() {
        let mut osc = Oscillator::new();
        osc.next(Wave::Saw, 1_000.0, 48_000.0);
        let phase = osc.phase();
        // NaN, negative or none: it stands still, and the waves stay naive.
        for frequency in [f32::NAN, -5.0, 0.0] {
            let y = osc.next(Wave::Square, frequency, 48_000.0);
            assert!((y - 1.0).abs() < 1e-6);
        }
        assert!(osc.next(Wave::Triangle, 0.0, 48_000.0).is_finite());
        osc.next(Wave::Triangle, 1_000.0, 0.0);
        assert!((osc.phase() - phase).abs() < 1e-12);
        // Above the highest frequency, at it.
        let mut high = Oscillator::new();
        high.next(Wave::Sine, 1e9, 96_000.0);
        assert!((high.phase() - f64::from(MAX_FREQUENCY) / 96_000.0).abs() < 1e-9);
        high.reset();
        assert!(high.phase().abs() < f64::EPSILON);
        assert_eq!(Oscillator::default(), Oscillator::new());
    }

    /// The share of a wave's power that folds back, in dB: what lies between its harmonics, for a
    /// frequency that fits a whole number of periods into the block.
    fn aliasing_db(wave: Wave, naive: bool) -> f64 {
        const SIZE: usize = 8_192;
        const PERIODS: usize = 811; // about 4.75 kHz at 48 kHz
        let rate = 48_000.0_f32;
        let frequency = PERIODS as f32 * rate / SIZE as f32;
        let mut osc = Oscillator::new();
        let mut re: Vec<f32> = (0..SIZE)
            .map(|_| {
                if naive {
                    let t = osc.phase();
                    osc.next(wave, frequency, rate);
                    Oscillator::naive(wave, t) as f32
                } else {
                    osc.next(wave, frequency, rate)
                }
            })
            .collect();
        let mut im = vec![0.0; SIZE];
        Fft::new(SIZE).forward(&mut re, &mut im);
        let (mut harmonics, mut folded) = (0.0, 0.0);
        for (bin, (r, i)) in re.iter().zip(&im).enumerate().take(SIZE / 2).skip(1) {
            let power = f64::from(r * r + i * i);
            if bin % PERIODS == 0 {
                harmonics += power;
            } else {
                folded += power;
            }
        }
        10.0 * (folded / harmonics).log10()
    }

    #[test]
    fn smoothed_waves_fold_back_less() {
        // The sine has nothing to fold back.
        assert!(aliasing_db(Wave::Sine, false) < -100.0);
        for (wave, at_most, better) in [
            (Wave::Saw, -25.0, 15.0),
            (Wave::Square, -30.0, 15.0),
            (Wave::Triangle, -45.0, 15.0),
        ] {
            let smoothed = aliasing_db(wave, false);
            let naive = aliasing_db(wave, true);
            assert!(smoothed < at_most, "{wave:?} {smoothed}");
            assert!(smoothed < naive - better, "{wave:?} {smoothed} {naive}");
        }
    }
}
