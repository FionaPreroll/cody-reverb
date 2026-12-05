//! The signal processing that the plugins of the suite share, as plain Rust: delay lines, filters,
//! the Hadamard matrix, LFOs, smoothers, the envelope detector, the halfbands of oversampling,
//! levels and ramps, the effects and the EQ, a stereo recorder, the FFT and an onset detector, the
//! host's musical time and notes as plain values, and the measurements of the sound that the tests
//! use.
//!
//! Every length, time and rate is given in seconds or Hz and converted to samples with the sample
//! rate, so the blocks behave the same at every sample rate. None of them allocates after it was
//! made, so the audio thread can use them. The crate knows nothing of plugins, parameters, GUIs or
//! files, and depends on no other crate: the plugins' cores bind their parameters to the settings
//! of its blocks.

pub mod analysis;
pub mod biquad;
pub mod curve;
pub mod delay;
pub mod effects;
pub mod envelope;
pub mod eq;
pub mod fft;
pub mod filter;
pub mod gain;
pub mod hadamard;
pub mod halfband;
pub mod lfo;
pub mod onset;
pub mod osc;
pub mod record;
pub mod smooth;
pub mod time;

/// How often settings that move smoothly are updated where that costs too much for every sample,
/// e.g. the design of filters, in seconds: 24 samples at 48 kHz. In between, they ramp.
pub const CONTROL_SECONDS: f32 = 0.000_5;
/// The time constant of smoothed settings, in seconds.
pub const SMOOTH_SECONDS: f32 = 0.05;

/// The smallest magnitude [`flush`] keeps: 10⁻²⁰, 400 dB below full scale.
pub const FLUSH_BELOW: f32 = 1e-20;

/// A value of the signal, or 0 below [`FLUSH_BELOW`]: far below anything audible, and far above the
/// subnormal numbers below 1.2·10⁻³⁸, which slow most processors down many times. A decaying
/// feedback loop reaches them within seconds, should the host not flush them itself, so every delay
/// line and every state of a recursive filter goes through this.
#[must_use]
pub fn flush(x: f32) -> f32 {
    if x.abs() < FLUSH_BELOW { 0.0 } else { x }
}

/// The number of samples a time in seconds takes at a sample rate in Hz, as a fraction.
#[must_use]
pub fn samples(seconds: f32, sample_rate: f32) -> f32 {
    seconds * sample_rate
}

/// A count of samples as a whole number, for the capacity of a buffer: rounded up, at least 1,
/// and 1 for NaN or negative counts.
#[must_use]
pub fn capacity(samples: f32) -> usize {
    let samples = samples.ceil();
    if samples.is_nan() || samples < 1.0 {
        return 1;
    }
    // At most 2^24 samples, about 87 s at 192 kHz, more than any delay of the plugin needs.
    let samples = samples.min(16_777_216.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a whole number from 1 to 2^24, which fits in usize"
    )]
    let count = samples as usize;
    count
}

/// The level in dB of a linear factor, e.g. about −6 for 0.5, and −200 for 0 or less.
#[must_use]
pub fn gain_to_db(gain: f32) -> f32 {
    if gain > 1e-10 {
        20.0 * gain.log10()
    } else {
        -200.0
    }
}

#[cfg(test)]
mod tests {
    use super::{FLUSH_BELOW, capacity, flush, gain_to_db, samples};

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "flushing keeps the very same value or gives 0"
    )]
    fn tiny_values_flush_to_zero() {
        assert_eq!(flush(0.5), 0.5);
        assert_eq!(flush(-FLUSH_BELOW), -FLUSH_BELOW);
        assert_eq!(flush(FLUSH_BELOW * 0.5), 0.0);
        assert_eq!(flush(f32::MIN_POSITIVE / 4.0), 0.0);
    }

    #[test]
    fn seconds_to_samples() {
        assert!((samples(0.5, 48_000.0) - 24_000.0).abs() < 1e-3);
        assert!((samples(0.001, 192_000.0) - 192.0).abs() < 1e-3);
    }

    #[test]
    fn capacities_round_up() {
        assert_eq!(capacity(10.2), 11);
        assert_eq!(capacity(10.0), 10);
        assert_eq!(capacity(0.0), 1);
        assert_eq!(capacity(-5.0), 1);
        assert_eq!(capacity(f32::NAN), 1);
        assert_eq!(capacity(f32::INFINITY), 16_777_216);
    }

    #[test]
    fn decibels_of_factors() {
        assert!(gain_to_db(1.0).abs() < 1e-6);
        assert!((gain_to_db(0.5) + 6.0206).abs() < 1e-3);
        assert!((gain_to_db(0.0) + 200.0).abs() < 1e-6);
        assert!((gain_to_db(-1.0) + 200.0).abs() < 1e-6);
    }
}
