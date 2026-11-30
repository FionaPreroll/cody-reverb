//! Biquad filters for the EQs, designed after Martin Vicanek's "Matched Second Order Digital
//! Filters" (2016), as in AudioRef's `biquad`.
//!
//! The usual formulas, e.g. those of Robert Bristow-Johnson's cookbook, warp the frequencies with
//! the bilinear transform: at 44.1 kHz a shelf at 10 kHz comes out steeper than it should, and the
//! response bends down toward half the sample rate. The matched design keeps the poles of the
//! analog filter, by impulse invariance, and chooses the zeros so the magnitude is the analog one
//! at 0 Hz, at the filter's frequency and at half the sample rate: the EQs sound the same at every
//! sample rate, with zero latency.
//!
//! ```
//! use cody_reverb_core::dsp::biquad::{Coefficients, Kind};
//!
//! let shelf = Coefficients::design(Kind::HighShelf { gain_db: 6.0 }, 10_000.0, 44_100.0);
//! // Halfway in dB at the shelf's frequency, as the analog shelf.
//! assert!((shelf.response_db(10_000.0, 44_100.0) - 3.0).abs() < 0.01);
//! ```

use core::f64::consts::PI;

/// The Q of the shelves and the passes: 1/√2, as steep as they get without a bump.
pub const Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// The kinds of filters the EQs use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Lets the frequencies above through, 12 dB per octave, Butterworth.
    HighPass,
    /// Lets the frequencies below through, 12 dB per octave, Butterworth.
    LowPass,
    /// Raises or lowers the frequencies below by a gain in dB.
    LowShelf {
        /// The gain below the frequency, in dB.
        gain_db: f64,
    },
    /// Raises or lowers the frequencies above by a gain in dB.
    HighShelf {
        /// The gain above the frequency, in dB.
        gain_db: f64,
    },
}

/// The coefficients of a biquad, normalized to `a0 = 1`:
/// `y[n] = b0 x[n] + b1 x[n-1] + b2 x[n-2] - a1 y[n-1] - a2 y[n-2]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficients {
    /// The gain of the input.
    pub b0: f64,
    /// The gain of the input one sample ago.
    pub b1: f64,
    /// The gain of the input two samples ago.
    pub b2: f64,
    /// The feedback of the output one sample ago.
    pub a1: f64,
    /// The feedback of the output two samples ago.
    pub a2: f64,
}

impl Coefficients {
    /// The biquad that passes the signal through unchanged.
    pub const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    /// The matched biquad of a kind at a frequency, both in Hz. A frequency is kept below 0.49
    /// of the sample rate and above 1 Hz; a design that isn't stable, e.g. for a gain that isn't a
    /// number, is the identity.
    #[must_use]
    pub fn design(kind: Kind, frequency: f64, sample_rate: f64) -> Self {
        if !(sample_rate.is_finite() && sample_rate > 0.0 && frequency.is_finite()) {
            return Self::IDENTITY;
        }
        let frequency = frequency.clamp(1.0, 0.49 * sample_rate);
        let omega = 2.0 * PI * frequency / sample_rate;
        let coefficients = match kind {
            Kind::LowShelf { gain_db } => {
                let a = 10.0_f64.powf(gain_db / 40.0);
                matched(omega / a.sqrt(), Q, omega, Zeros::Matched, &|w| {
                    let x = w * w;
                    a * a * ((a - x).powi(2) + a * x / (Q * Q))
                        / ((1.0 - a * x).powi(2) + a * x / (Q * Q))
                })
            }
            Kind::HighShelf { gain_db } => {
                let a = 10.0_f64.powf(gain_db / 40.0);
                matched(omega * a.sqrt(), Q, omega, Zeros::Matched, &|w| {
                    let x = w * w;
                    a * a * ((1.0 - a * x).powi(2) + a * x / (Q * Q))
                        / ((a - x).powi(2) + a * x / (Q * Q))
                })
            }
            Kind::LowPass => matched(omega, Q, omega, Zeros::Matched, &|w| {
                let x = w * w;
                1.0 / ((1.0 - x).powi(2) + x / (Q * Q))
            }),
            Kind::HighPass => matched(omega, Q, omega, Zeros::AtZero, &|w| {
                let x = w * w;
                x * x / ((1.0 - x).powi(2) + x / (Q * Q))
            }),
        };
        if coefficients.is_stable() {
            coefficients
        } else {
            Self::IDENTITY
        }
    }

    /// The magnitude of the response at a frequency, both in Hz, as a factor.
    #[must_use]
    pub fn response(&self, frequency: f64, sample_rate: f64) -> f64 {
        let phi = Phi::at(2.0 * PI * frequency / sample_rate);
        let numerator = phi.weigh(Squares::of(self.b0, self.b1, self.b2));
        let denominator = phi.weigh(Squares::of(1.0, self.a1, self.a2));
        (numerator.max(0.0) / denominator).sqrt()
    }

    /// The magnitude of the response at a frequency, both in Hz, in dB.
    #[must_use]
    pub fn response_db(&self, frequency: f64, sample_rate: f64) -> f64 {
        20.0 * self.response(frequency, sample_rate).log10()
    }

    /// Whether all coefficients are finite and the poles inside the unit circle, so the filter
    /// neither blows up nor rings forever.
    #[must_use]
    pub fn is_stable(&self) -> bool {
        [self.b0, self.b1, self.b2, self.a1, self.a2]
            .iter()
            .all(|value| value.is_finite())
            && self.a2.abs() < 1.0
            && self.a1.abs() < 1.0 + self.a2
    }
}

/// The squared magnitude of a polynomial `c0 + c1 z⁻¹ + c2 z⁻²` on the unit circle, as Vicanek
/// writes it: `S0 φ0 + S1 φ1 + S2 φ2`.
#[derive(Debug, Clone, Copy)]
struct Squares {
    s0: f64,
    s1: f64,
    s2: f64,
}

impl Squares {
    fn of(c0: f64, c1: f64, c2: f64) -> Self {
        Self {
            s0: (c0 + c1 + c2).powi(2),
            s1: (c0 - c1 + c2).powi(2),
            s2: -4.0 * c0 * c2,
        }
    }
}

/// Vicanek's weights at an angular frequency ω, in radians per sample: `φ1 = sin²(ω/2)`,
/// `φ0 = 1 - φ1` and `φ2 = 4 φ0 φ1`.
#[derive(Debug, Clone, Copy)]
struct Phi {
    phi0: f64,
    phi1: f64,
    phi2: f64,
}

impl Phi {
    fn at(omega: f64) -> Self {
        let phi1 = (omega / 2.0).sin().powi(2);
        let phi0 = 1.0 - phi1;
        Self {
            phi0,
            phi1,
            phi2: 4.0 * phi0 * phi1,
        }
    }

    fn weigh(self, squares: Squares) -> f64 {
        squares.s0 * self.phi0 + squares.s1 * self.phi1 + squares.s2 * self.phi2
    }
}

/// Where a matched biquad puts its zeros.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zeros {
    /// Where the magnitude is the analog one at 0 Hz, at the filter's frequency and at half the
    /// sample rate.
    Matched,
    /// Both at 0 Hz, as for a high pass, with the analog magnitude at half the sample rate.
    AtZero,
}

/// Vicanek's matched biquad: the poles of an analog biquad with its poles at `pole_omega`, in
/// radians per sample, and their Q, and the zeros that `zeros` says, for `magnitude`, the analog
/// squared magnitude as a function of the frequency divided by the filter's, which lies at `omega`.
fn matched(
    pole_omega: f64,
    pole_q: f64,
    omega: f64,
    zeros: Zeros,
    magnitude: &dyn Fn(f64) -> f64,
) -> Coefficients {
    // The Q of the filters here is at least 1/√2, so the poles are complex: ζ ≤ 1/√2.
    let zeta = 1.0 / (2.0 * pole_q);
    let decay = (-zeta * pole_omega).exp();
    let a1 = -2.0 * decay * ((1.0 - zeta * zeta).sqrt() * pole_omega).cos();
    let a2 = decay * decay;
    let poles = Squares::of(1.0, a1, a2);
    let (b0, b1, b2) = match zeros {
        Zeros::Matched => {
            let phi = Phi::at(omega);
            let b0_sq = poles.s0 * magnitude(0.0);
            let b1_sq = poles.s1 * magnitude(PI / omega);
            let b2_sq = (magnitude(1.0) * phi.weigh(poles) - b0_sq * phi.phi0 - b1_sq * phi.phi1)
                / phi.phi2;
            let (root0, root1) = (b0_sq.max(0.0).sqrt(), b1_sq.max(0.0).sqrt());
            let w = f64::midpoint(root0, root1);
            let b0 = f64::midpoint(w, (w * w + b2_sq).max(0.0).sqrt());
            (b0, (root0 - root1) / 2.0, -b2_sq / (4.0 * b0))
        }
        Zeros::AtZero => {
            // (1 - z⁻¹)² is 4 at half the sample rate.
            let b0 = (poles.s1 * magnitude(PI / omega)).sqrt() / 4.0;
            (b0, -2.0 * b0, b0)
        }
    };
    Coefficients { b0, b1, b2, a1, a2 }
}

/// The coefficients of a biquad as a TPT state-variable filter after Simper, which has the same
/// response: its `a1 = 1 / (1 + g (g + k))`, `a2 = g a1`, `a3 = g a2`, and the weights of the input,
/// the bandpass and the lowpass in the output. From the biquad's poles,
/// `g² = (1 + a1 + a2) / (1 − a1 + a2)` and `k = (1 − a2) c / (2 g)` with `c = 4 / (1 − a1 + a2)`;
/// the weights follow from its zeros. A biquad whose poles leave no `g`, e.g. one at 0 Hz, is the
/// identity.
fn svf(c: Coefficients) -> [f64; 6] {
    const IDENTITY: [f64; 6] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let Coefficients { b0, b1, b2, a1, a2 } = c;
    let below = 1.0 - a1 + a2;
    let g2 = (1.0 + a1 + a2) / below;
    if !(c.is_stable() && g2 > 1e-24 && g2.is_finite()) {
        return IDENTITY;
    }
    let g = g2.sqrt();
    let c = 4.0 / below;
    let k = (1.0 - a2) * c / (2.0 * g);
    let m0 = (b0 - b1 + b2) / below;
    let m2 = c * (b1 - m0 * a1) / (2.0 * g2);
    let m1 = (c * (b0 - m0) - m2 * g2) / g;
    let s1 = 1.0 / (1.0 + g * (g + k));
    let s2 = g * s1;
    [s1, s2, g * s2, m0, m1, m2]
}

/// A stereo biquad, run as a TPT state-variable filter in f64 (see `svf`), whose coefficients can
/// move linearly to new ones over a number of samples, see [`Biquad::set_ramp`]. Unlike the direct
/// forms, the state-variable filter stays quiet while its coefficients move, as an EQ's do while a
/// gain or a frequency is turned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Biquad {
    coefficients: [f64; 6],
    target: [f64; 6],
    step: [f64; 6],
    remaining: u16,
    ramp: u16,
    /// The states of the two integrators of each channel.
    states: [[f64; 2]; 2],
}

impl Default for Biquad {
    fn default() -> Self {
        Self::new(Coefficients::IDENTITY)
    }
}

impl Biquad {
    /// A biquad with coefficients, which changes them at once until a ramp is set.
    #[must_use]
    pub fn new(coefficients: Coefficients) -> Self {
        let coefficients = svf(coefficients);
        Self {
            coefficients,
            target: coefficients,
            step: [0.0; 6],
            remaining: 0,
            ramp: 1,
            states: [[0.0; 2]; 2],
        }
    }

    /// Sets how many samples, at least 1, a change of the coefficients takes from now on.
    pub fn set_ramp(&mut self, samples: u16) {
        self.ramp = samples.max(1);
    }

    /// Moves to new coefficients over the ramp, keeping the state, so the signal goes on.
    pub fn set(&mut self, coefficients: Coefficients) {
        self.set_with_share(coefficients, 1.0);
    }

    /// Moves to new coefficients over the ramp, with a share from 0 to 1 of the filter's output
    /// against its input: the state-variable filter runs on, only its weights blend toward the
    /// input, so a filter fades in and out without a click.
    pub fn set_with_share(&mut self, coefficients: Coefficients, share: f64) {
        let share = if share.is_nan() {
            1.0
        } else {
            share.clamp(0.0, 1.0)
        };
        let mut target = svf(coefficients);
        let [_, _, _, m0, m1, m2] = &mut target;
        *m0 = 1.0 + share * (*m0 - 1.0);
        *m1 *= share;
        *m2 *= share;
        let unchanged = target
            .iter()
            .zip(&self.target)
            .all(|(a, b)| a.to_bits() == b.to_bits());
        if unchanged {
            return;
        }
        self.target = target;
        if self.ramp <= 1 {
            self.coefficients = target;
            self.remaining = 0;
        } else {
            let samples = f64::from(self.ramp);
            for ((step, to), from) in self.step.iter_mut().zip(target).zip(self.coefficients) {
                *step = (to - from) / samples;
            }
            self.remaining = self.ramp;
        }
    }

    /// Filters one stereo sample.
    pub fn process(&mut self, left: f32, right: f32) -> (f32, f32) {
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
        let [s1, s2, s3, m0, m1, m2] = self.coefficients;
        let [left_state, right_state] = &mut self.states;
        let step = |state: &mut [f64; 2], x: f32| {
            let x = f64::from(x);
            let [ic1, ic2] = *state;
            let v3 = x - ic2;
            let band = s1 * ic1 + s2 * v3;
            let low = ic2 + s2 * ic1 + s3 * v3;
            *state = [2.0 * band - ic1, 2.0 * low - ic2].map(flush);
            #[expect(clippy::cast_possible_truncation, reason = "the signal is f32")]
            let y = (m0 * x + m1 * band + m2 * low) as f32;
            y
        };
        (step(left_state, left), step(right_state, right))
    }

    /// Empties the state and ends a ramp.
    pub fn reset(&mut self) {
        self.states = [[0.0; 2]; 2];
        self.coefficients = self.target;
        self.remaining = 0;
    }
}

/// A state of 0 below [`super::FLUSH_BELOW`], as [`super::flush`] does for f32.
fn flush(x: f64) -> f64 {
    if x.abs() < f64::from(super::FLUSH_BELOW) {
        0.0
    } else {
        x
    }
}

#[cfg(test)]
mod tests {
    use super::{Biquad, Coefficients, Kind, Q};

    /// The analog responses in dB, at a frequency, for comparison.
    fn analog_db(kind: Kind, centre: f64, frequency: f64) -> f64 {
        let w = frequency / centre;
        let x = w * w;
        let q2 = Q * Q;
        let squared = match kind {
            Kind::LowShelf { gain_db } => {
                let a = 10.0_f64.powf(gain_db / 40.0);
                a * a * ((a - x).powi(2) + a * x / q2) / ((1.0 - a * x).powi(2) + a * x / q2)
            }
            Kind::HighShelf { gain_db } => {
                let a = 10.0_f64.powf(gain_db / 40.0);
                a * a * ((1.0 - a * x).powi(2) + a * x / q2) / ((a - x).powi(2) + a * x / q2)
            }
            Kind::LowPass => 1.0 / (1.0 + x * x),
            Kind::HighPass => x * x / (1.0 + x * x),
        };
        10.0 * squared.log10()
    }

    const RATES: [f64; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

    #[test]
    fn the_filters_follow_the_analog_ones_up_to_half_the_sample_rate() {
        let kinds = [
            Kind::LowShelf { gain_db: 12.0 },
            Kind::LowShelf { gain_db: -9.0 },
            Kind::HighShelf { gain_db: 6.0 },
            Kind::HighShelf { gain_db: -12.0 },
            Kind::LowPass,
            Kind::HighPass,
        ];
        for rate in RATES {
            for kind in kinds {
                for centre in [30.0, 200.0, 1_000.0, 6_000.0, 12_000.0] {
                    let c = Coefficients::design(kind, centre, rate);
                    let mut frequency = 20.0;
                    while frequency < 0.49 * rate {
                        let analog = analog_db(kind, centre, frequency);
                        // Passes are compared where they let through more than −12 dB.
                        if analog > -12.0 {
                            let error = (c.response_db(frequency, rate) - analog).abs();
                            assert!(
                                error < 1.0,
                                "{kind:?} {centre} at {frequency}, {rate}: {error}"
                            );
                        }
                        frequency *= 2.0_f64.powf(1.0 / 3.0);
                    }
                }
            }
        }
    }

    #[test]
    fn odd_designs_are_the_identity_or_clamped() {
        let shelf = Kind::LowShelf { gain_db: 6.0 };
        assert_eq!(
            Coefficients::design(shelf, 1_000.0, f64::NAN),
            Coefficients::IDENTITY
        );
        assert_eq!(
            Coefficients::design(shelf, f64::NAN, 48_000.0),
            Coefficients::IDENTITY
        );
        assert_eq!(
            Coefficients::design(shelf, 1_000.0, 0.0),
            Coefficients::IDENTITY
        );
        let nan = Kind::HighShelf { gain_db: f64::NAN };
        assert_eq!(
            Coefficients::design(nan, 1_000.0, 48_000.0),
            Coefficients::IDENTITY
        );
        // Above 0.49 of the rate, the frequency is clamped, and the filter stays stable.
        assert!(Coefficients::design(Kind::LowPass, 30_000.0, 44_100.0).is_stable());
        assert!(Coefficients::design(Kind::HighPass, 0.0, 44_100.0).is_stable());
    }

    #[test]
    fn stability() {
        assert!(Coefficients::IDENTITY.is_stable());
        for unstable in [
            Coefficients {
                a2: 1.0,
                ..Coefficients::IDENTITY
            },
            Coefficients {
                a1: -2.1,
                a2: 0.5,
                ..Coefficients::IDENTITY
            },
            Coefficients {
                b1: f64::NAN,
                ..Coefficients::IDENTITY
            },
        ] {
            assert!(!unstable.is_stable(), "{unstable:?}");
        }
    }

    /// The magnitude of a processor's response to an impulse at a frequency.
    fn measured(filter: &mut Biquad, frequency: f64, rate: f64) -> f64 {
        filter.reset();
        let w = 2.0 * core::f64::consts::PI * frequency / rate;
        let (re, im) = (0..16_384_u32).fold((0.0, 0.0), |(re, im), n| {
            let y = f64::from(filter.process(if n == 0 { 1.0 } else { 0.0 }, 0.0).0);
            (
                re + y * (w * f64::from(n)).cos(),
                im - y * (w * f64::from(n)).sin(),
            )
        });
        f64::hypot(re, im)
    }

    #[test]
    fn the_state_variable_form_has_the_biquads_response() {
        let rate = 48_000.0;
        for kind in [
            Kind::LowShelf { gain_db: 9.0 },
            Kind::HighShelf { gain_db: -12.0 },
            Kind::LowPass,
            Kind::HighPass,
        ] {
            let c = Coefficients::design(kind, 2_000.0, rate);
            let mut filter = Biquad::new(c);
            for frequency in [50.0, 500.0, 2_000.0, 8_000.0, 20_000.0] {
                let error =
                    (measured(&mut filter, frequency, rate) - c.response(frequency, rate)).abs();
                assert!(error < 1e-5, "{kind:?} at {frequency}: {error}");
            }
        }
        // A share of 0 is the input, whatever the filter.
        let mut faded = Biquad::default();
        faded.set_with_share(Coefficients::design(Kind::LowPass, 100.0, rate), 0.0);
        faded.set_with_share(Coefficients::design(Kind::LowPass, 200.0, rate), f64::NAN);
        faded.set_with_share(Coefficients::design(Kind::LowPass, 100.0, rate), -1.0);
        assert!((measured(&mut faded, 10_000.0, rate) - 1.0).abs() < 1e-6);
        // Poles at 0 Hz leave no state-variable form: the identity.
        let mut odd = Biquad::new(Coefficients {
            a1: -2.0,
            a2: 1.0,
            ..Coefficients::IDENTITY
        });
        assert!((odd.process(0.5, 0.5).0 - 0.5).abs() < 1e-9);
    }

    #[test]
    fn the_processor_filters_both_channels_and_ramps() {
        let rate = 48_000.0;
        let lowpass = Coefficients::design(Kind::LowPass, 1_000.0, rate);
        let mut filter = Biquad::new(lowpass);
        // A constant passes a lowpass unchanged, in both channels.
        let mut out = (0.0, 0.0);
        for _ in 0..4_800 {
            out = filter.process(1.0, -0.5);
        }
        assert!((out.0 - 1.0).abs() < 1e-4 && (out.1 + 0.5).abs() < 1e-4);

        let shelf = Coefficients::design(Kind::LowShelf { gain_db: -6.0 }, 1_000.0, rate);
        filter.set_ramp(48);
        filter.set(shelf);
        filter.set(shelf);
        let first = filter.process(1.0, 1.0).0;
        // Halfway through the ramp, the gain at 0 Hz is between the two.
        assert!(first > 0.9, "{first}");
        for _ in 0..9_600 {
            out = filter.process(1.0, 1.0);
        }
        assert!((out.0 - 0.501).abs() < 1e-3, "{out:?}");
        filter.reset();
        filter.set_ramp(0);
        filter.set(Coefficients::IDENTITY);
        assert!((filter.process(0.25, 0.0).0 - 0.25).abs() < 1e-9);
        assert_eq!(Biquad::default(), Biquad::new(Coefficients::IDENTITY));
    }
}
