//! Filters in the topology-preserving transform (TPT): a first-order lowpass and highpass, a DC
//! blocker, and second-order shelves from a state-variable filter after Simper. They stay stable
//! and quiet in f32 even when their cutoff or gain moves quickly, as in the reverb's feedback loop.
//!
//! ```
//! use cody_reverb_core::dsp::filter::OnePole;
//!
//! let mut lowpass = OnePole::new(1_000.0, 48_000.0);
//! let mut y = 0.0;
//! for _ in 0..48_000 {
//!     y = lowpass.lowpass(1.0);
//! }
//! // A constant passes a lowpass unchanged.
//! assert!((y - 1.0).abs() < 1e-4);
//! ```

/// The highest cutoff as a share of the sample rate, below half of it, where the coefficient grows
/// without bound.
pub const MAX_CUTOFF: f32 = 0.49;

/// The prewarped integrator gain g = tan(π · cutoff / rate) of a TPT filter, in f64, with the
/// cutoff clamped from 0 to [`MAX_CUTOFF`] of the rate, and 0 for NaN or a rate of 0 or less.
#[must_use]
pub fn prewarp(cutoff: f32, sample_rate: f32) -> f64 {
    let share = if sample_rate > 0.0 {
        (cutoff / sample_rate).clamp(0.0, MAX_CUTOFF)
    } else {
        0.0
    };
    let share = if share.is_nan() { 0.0 } else { share };
    (std::f64::consts::PI * f64::from(share)).tan()
}

/// The coefficient G = g / (1 + g) of a first-order TPT filter, with g = tan(π · cutoff / rate).
fn coefficient(cutoff: f32, sample_rate: f32) -> f32 {
    let g = prewarp(cutoff, sample_rate);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a coefficient between 0 and 1, computed in f64 for precision"
    )]
    let coefficient = (g / (1.0 + g)) as f32;
    coefficient
}

/// A one-pole lowpass, whose complement is a highpass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnePole {
    coefficient: f32,
    state: f32,
}

impl OnePole {
    /// A filter with a cutoff in Hz, at a sample rate in Hz.
    #[must_use]
    pub fn new(cutoff: f32, sample_rate: f32) -> Self {
        Self {
            coefficient: coefficient(cutoff, sample_rate),
            state: 0.0,
        }
    }

    /// Moves the cutoff, keeping the filter's state, so the signal goes on without a click.
    pub fn set_cutoff(&mut self, cutoff: f32, sample_rate: f32) {
        self.coefficient = coefficient(cutoff, sample_rate);
    }

    /// Filters one sample and returns its lowpass.
    pub fn lowpass(&mut self, x: f32) -> f32 {
        let v = (x - self.state) * self.coefficient;
        let lowpass = v + self.state;
        self.state = super::flush(lowpass + v);
        lowpass
    }

    /// Filters one sample and returns its highpass, the input less its lowpass.
    pub fn highpass(&mut self, x: f32) -> f32 {
        x - self.lowpass(x)
    }

    /// Empties the filter's state.
    pub fn reset(&mut self) {
        self.state = 0.0;
    }
}

/// The damping of the shelves, 1/Q with Q = 1/√2: as steep as they get without overshooting, so
/// their gain stays between 1 and the shelf's gain at every frequency.
const SHELF_DAMPING: f64 = std::f64::consts::SQRT_2;

/// A second-order shelf below or above a crossover frequency, a TPT state-variable filter after
/// Simper ("Linear trapezoidal integrated SVF", 2013): the signal passes at 0 dB on one side and
/// with a gain on the other, at half of it in dB at the crossover.
///
/// A new gain or crossover can move the coefficients linearly over a number of samples, see
/// [`Shelf::set_ramp`]: inside a feedback loop, steps of them would sound like a zipper.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shelf {
    high: bool,
    /// The SVF's coefficients a1, a2 and a3, then the weights of the input, the bandpass and the
    /// lowpass in the output.
    coefficients: [f32; 6],
    /// The coefficients moved to, their change per sample, and the samples until they are reached.
    target: [f32; 6],
    step: [f32; 6],
    remaining: u16,
    /// The samples a change takes, at least 1.
    ramp: u16,
    /// The states of the two integrators.
    ic1: f32,
    ic2: f32,
}

impl Shelf {
    /// A low shelf at a crossover in Hz, flat until its gain is set.
    #[must_use]
    pub fn low(crossover: f32, sample_rate: f32) -> Self {
        let mut shelf = Self {
            high: false,
            coefficients: [0.0; 6],
            target: [0.0; 6],
            step: [0.0; 6],
            remaining: 0,
            ramp: 1,
            ic1: 0.0,
            ic2: 0.0,
        };
        shelf.set(crossover, 1.0, sample_rate);
        shelf
    }

    /// A high shelf at a crossover in Hz, flat until its gain is set.
    #[must_use]
    pub fn high(crossover: f32, sample_rate: f32) -> Self {
        let mut shelf = Self {
            high: true,
            ..Self::low(crossover, sample_rate)
        };
        shelf.set(crossover, 1.0, sample_rate);
        shelf
    }

    /// Sets how many samples, at least 1, a change of the gain or the crossover takes from now on.
    pub fn set_ramp(&mut self, samples: u16) {
        self.ramp = samples.max(1);
    }

    /// Sets the crossover in Hz and the linear gain of the shelved side, from 10⁻⁶ to 10⁶. It keeps
    /// the filter's state, so the signal goes on without a click.
    pub fn set(&mut self, crossover: f32, gain: f32, sample_rate: f32) {
        self.set_prewarped(prewarp(crossover, sample_rate), gain);
    }

    /// Sets the crossover as its [`prewarp`]ed gain, e.g. computed once for many shelves, and the
    /// linear gain of the shelved side.
    pub fn set_prewarped(&mut self, tan: f64, gain: f32) {
        let gain = if gain.is_nan() {
            1.0
        } else {
            f64::from(gain).clamp(1e-6, 1e6)
        };
        // A is the square root of the gain; the cutoff moves by the square root of A, so the
        // crossover is where the gain is halfway in dB.
        let a = gain.sqrt();
        let k = SHELF_DAMPING;
        let (g, [m0, m1, m2]) = if self.high {
            (tan * a.sqrt(), [gain, k * (1.0 - a) * a, 1.0 - gain])
        } else {
            (tan / a.sqrt(), [1.0, k * (a - 1.0), gain - 1.0])
        };
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "coefficients computed in f64 for precision"
        )]
        let target = [a1, a2, a3, m0, m1, m2].map(|c| c as f32);
        self.target = target;
        if self.ramp <= 1 {
            self.coefficients = target;
            self.remaining = 0;
        } else {
            let samples = f32::from(self.ramp);
            for ((step, to), from) in self.step.iter_mut().zip(target).zip(self.coefficients) {
                *step = (to - from) / samples;
            }
            self.remaining = self.ramp;
        }
    }

    /// Filters one sample.
    pub fn process(&mut self, x: f32) -> f32 {
        if self.remaining > 0 {
            self.remaining -= 1;
            if self.remaining == 0 {
                self.coefficients = self.target;
            } else {
                for (c, step) in self.coefficients.iter_mut().zip(self.step) {
                    *c += step;
                }
            }
        }
        let [a1, a2, a3, m0, m1, m2] = self.coefficients;
        let v3 = x - self.ic2;
        let band = a1 * self.ic1 + a2 * v3;
        let low = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = super::flush(2.0 * band - self.ic1);
        self.ic2 = super::flush(2.0 * low - self.ic2);
        m0 * x + m1 * band + m2 * low
    }

    /// Empties the filter's state and ends a ramp.
    pub fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
        self.coefficients = self.target;
        self.remaining = 0;
    }
}

/// A second-order low or high pass, 12 dB per octave, Butterworth, as a TPT state-variable filter
/// after Simper: stable while its cutoff moves, e.g. in the distortion. It computes in f64, as at
/// four times the sample rate a low cutoff leaves f32 too few digits, which would add noise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pass {
    high: bool,
    /// The SVF's coefficients a1, a2 and a3.
    a: [f64; 3],
    ic1: f64,
    ic2: f64,
}

impl Pass {
    /// A lowpass at a cutoff in Hz, at a sample rate in Hz.
    #[must_use]
    pub fn lowpass(cutoff: f32, sample_rate: f32) -> Self {
        let mut pass = Self {
            high: false,
            a: [0.0; 3],
            ic1: 0.0,
            ic2: 0.0,
        };
        pass.set_cutoff(cutoff, sample_rate);
        pass
    }

    /// A highpass at a cutoff in Hz, at a sample rate in Hz.
    #[must_use]
    pub fn highpass(cutoff: f32, sample_rate: f32) -> Self {
        Self {
            high: true,
            ..Self::lowpass(cutoff, sample_rate)
        }
    }

    /// Moves the cutoff, keeping the state.
    pub fn set_cutoff(&mut self, cutoff: f32, sample_rate: f32) {
        let g = prewarp(cutoff, sample_rate);
        let a1 = 1.0 / (1.0 + g * (g + SHELF_DAMPING));
        let a2 = g * a1;
        self.a = [a1, a2, g * a2];
    }

    /// Filters one sample.
    pub fn process(&mut self, x: f32) -> f32 {
        let [a1, a2, a3] = self.a;
        let x = f64::from(x);
        let v3 = x - self.ic2;
        let band = a1 * self.ic1 + a2 * v3;
        let low = self.ic2 + a2 * self.ic1 + a3 * v3;
        let flush = |v: f64| if v.abs() < 1e-30 { 0.0 } else { v };
        self.ic1 = flush(2.0 * band - self.ic1);
        self.ic2 = flush(2.0 * low - self.ic2);
        let y = if self.high {
            x - SHELF_DAMPING * band - low
        } else {
            low
        };
        #[expect(clippy::cast_possible_truncation, reason = "the signal is f32")]
        let y = y as f32;
        y
    }

    /// Empties the state.
    pub fn reset(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }
}

/// The cutoff of the DC blocker in Hz, well below the lowest note.
pub const DC_CUTOFF: f32 = 5.0;

/// A highpass at [`DC_CUTOFF`] that keeps a DC offset from building up, e.g. in a feedback loop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlocker {
    filter: OnePole,
}

impl DcBlocker {
    /// A DC blocker at a sample rate in Hz.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            filter: OnePole::new(DC_CUTOFF, sample_rate),
        }
    }

    /// Filters one sample.
    pub fn process(&mut self, x: f32) -> f32 {
        self.filter.highpass(x)
    }

    /// Empties the filter's state.
    pub fn reset(&mut self) {
        self.filter.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::{DcBlocker, OnePole, Pass, Shelf, coefficient};

    /// The magnitude of a filter's response at a frequency, as a linear factor: the DFT of its
    /// response to an impulse, long enough to have died away.
    fn response(mut filter: impl FnMut(f32) -> f32, frequency: f32, rate: f32) -> f32 {
        let w = 2.0 * std::f64::consts::PI * f64::from(frequency) / f64::from(rate);
        let (re, im) = (0..16_384_u32).fold((0.0, 0.0), |(re, im), n| {
            let y = f64::from(filter(if n == 0 { 1.0 } else { 0.0 }));
            let phase = w * f64::from(n);
            (re + y * phase.cos(), im - y * phase.sin())
        });
        #[expect(clippy::cast_possible_truncation, reason = "a magnitude")]
        let magnitude = f64::hypot(re, im) as f32;
        magnitude
    }

    #[test]
    fn coefficients_stay_in_range() {
        assert!(coefficient(0.0, 48_000.0).abs() < 1e-9);
        assert!(coefficient(1e9, 48_000.0) < 1.0);
        assert!(coefficient(1_000.0, 0.0).abs() < 1e-9);
        assert!(coefficient(f32::NAN, 48_000.0).abs() < 1e-9);
    }

    #[test]
    fn lowpass_and_highpass_meet_at_the_cutoff() {
        let rate = 48_000.0;
        let mut lowpass = OnePole::new(1_000.0, rate);
        let at_cutoff = response(|x| lowpass.lowpass(x), 1_000.0, rate);
        assert!((at_cutoff - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01);
        let mut highpass = OnePole::new(1_000.0, rate);
        assert!(response(|x| highpass.highpass(x), 10_000.0, rate) > 0.99);
        let mut moved = OnePole::new(100.0, rate);
        moved.set_cutoff(10_000.0, rate);
        assert!(response(|x| moved.lowpass(x), 1_000.0, rate) > 0.99);
        moved.reset();
        assert!(moved.lowpass(0.0).abs() < 1e-9);
    }

    #[test]
    fn shelves_change_one_side_only() {
        for rate in [44_100.0, 96_000.0] {
            let mut low = Shelf::low(200.0, rate);
            low.set(200.0, 0.5, rate);
            assert!((response(|x| low.process(x), 20.0, rate) - 0.5).abs() < 0.01);
            low.reset();
            assert!((response(|x| low.process(x), 2_000.0, rate) - 1.0).abs() < 0.01);
            low.reset();
            // Halfway in dB at the crossover.
            let half = response(|x| low.process(x), 200.0, rate);
            assert!((half - 0.5_f32.sqrt()).abs() < 0.01, "{half}");

            let mut high = Shelf::high(4_000.0, rate);
            high.set(4_000.0, 0.25, rate);
            assert!((response(|x| high.process(x), 400.0, rate) - 1.0).abs() < 0.01);
            high.reset();
            assert!((response(|x| high.process(x), 20_000.0, rate) - 0.25).abs() < 0.02);
        }
    }

    #[test]
    fn shelves_dont_overshoot() {
        let rate = 48_000.0;
        for gain in [0.1, 0.9, 1.5, 4.0] {
            for frequency in [30.0, 100.0, 300.0, 1_000.0, 3_000.0, 10_000.0, 20_000.0] {
                let mut low = Shelf::low(300.0, rate);
                low.set(300.0, gain, rate);
                let mut high = Shelf::high(3_000.0, rate);
                high.set(3_000.0, gain, rate);
                for level in [
                    response(|x| low.process(x), frequency, rate),
                    response(|x| high.process(x), frequency, rate),
                ] {
                    let (lowest, highest) = (gain.min(1.0), gain.max(1.0));
                    assert!(level > lowest - 1e-3 && level < highest + 1e-3, "{level}");
                }
            }
        }
        let mut odd = Shelf::low(300.0, rate);
        odd.set(300.0, f32::NAN, rate);
        assert!((response(|x| odd.process(x), 50.0, rate) - 1.0).abs() < 0.01);
    }

    #[test]
    fn a_ramped_shelf_moves_its_gain_over_the_ramp() {
        let rate = 48_000.0;
        let mut ramped = Shelf::low(300.0, rate);
        ramped.set_ramp(4);
        ramped.set(300.0, 0.25, rate);
        let mut direct = Shelf::low(300.0, rate);
        direct.set(300.0, 0.25, rate);
        // A constant reaches the low shelf's gain only once the ramp is over.
        let first = ramped.process(1.0);
        assert!(first > direct.process(1.0));
        for _ in 0..3 {
            ramped.process(1.0);
        }
        ramped.reset();
        direct.reset();
        assert!((response(|x| ramped.process(x), 20.0, rate) - 0.25).abs() < 0.01);
        ramped.set_ramp(0);
        ramped.set(300.0, 1.0, rate);
        ramped.reset();
        assert!((response(|x| ramped.process(x), 20.0, rate) - 1.0).abs() < 0.01);
    }

    #[test]
    fn passes_are_butterworth() {
        let rate = 48_000.0;
        let mut low = Pass::lowpass(1_000.0, rate);
        assert!((response(|x| low.process(x), 100.0, rate) - 1.0).abs() < 0.01);
        low.reset();
        let at_cutoff = response(|x| low.process(x), 1_000.0, rate);
        assert!(
            (at_cutoff - core::f32::consts::FRAC_1_SQRT_2).abs() < 0.01,
            "{at_cutoff}"
        );
        low.reset();
        // 12 dB per octave: a sixteenth two octaves above the cutoff.
        assert!((response(|x| low.process(x), 4_000.0, rate) - 1.0 / 16.0).abs() < 0.01);
        let mut high = Pass::highpass(1_000.0, rate);
        assert!((response(|x| high.process(x), 10_000.0, rate) - 1.0).abs() < 0.01);
        high.reset();
        let at_cutoff = response(|x| high.process(x), 1_000.0, rate);
        assert!(
            (at_cutoff - core::f32::consts::FRAC_1_SQRT_2).abs() < 0.01,
            "{at_cutoff}"
        );
        high.set_cutoff(100.0, rate);
        high.reset();
        assert!((response(|x| high.process(x), 1_000.0, rate) - 1.0).abs() < 0.01);
    }

    #[test]
    fn the_dc_blocker_removes_an_offset() {
        let mut blocker = DcBlocker::new(48_000.0);
        let mut y = 1.0;
        for _ in 0..48_000 {
            y = blocker.process(1.0);
        }
        assert!(y.abs() < 1e-3);
        blocker.reset();
        assert!((blocker.process(1.0) - 1.0).abs() < 0.01);
    }
}
