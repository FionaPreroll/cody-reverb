//! A peak envelope follower with separate attack and release, e.g. for the ducking of the reverb.
//!
//! ```
//! use cody_reverb_core::dsp::envelope::Envelope;
//!
//! let mut envelope = Envelope::new();
//! envelope.set_times(0.005, 0.2, 48_000.0);
//! let mut level = 0.0;
//! for _ in 0..4_800 {
//!     level = envelope.process(0.5);
//! }
//! assert!((level - 0.5).abs() < 1e-3);
//! ```

/// Follows the peak of a signal: rises with the attack, falls with the release.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Envelope {
    level: f32,
    /// The share of the distance that remains per sample while the level rises.
    attack: f32,
    /// The share of the distance that remains per sample while the level falls.
    release: f32,
}

impl Default for Envelope {
    fn default() -> Self {
        Self::new()
    }
}

/// The share that remains per sample for a time constant in seconds.
fn keep(seconds: f32, sample_rate: f32) -> f32 {
    let samples = seconds * sample_rate;
    if samples > 0.0 && samples.is_finite() {
        (-1.0 / samples).exp()
    } else {
        0.0
    }
}

impl Envelope {
    /// An envelope at 0 that follows the signal at once until its times are set.
    #[must_use]
    pub fn new() -> Self {
        Self {
            level: 0.0,
            attack: 0.0,
            release: 0.0,
        }
    }

    /// Sets the attack and release, as time constants in seconds, at a sample rate in Hz.
    pub fn set_times(&mut self, attack: f32, release: f32, sample_rate: f32) {
        self.attack = keep(attack, sample_rate);
        self.release = keep(release, sample_rate);
    }

    /// Takes one sample and returns the envelope's level, linear.
    pub fn process(&mut self, x: f32) -> f32 {
        let magnitude = if x.is_finite() { x.abs() } else { 0.0 };
        let keep = if magnitude > self.level {
            self.attack
        } else {
            self.release
        };
        self.level = super::flush(magnitude + (self.level - magnitude) * keep);
        self.level
    }

    /// Sets the level back to 0.
    pub fn reset(&mut self) {
        self.level = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::Envelope;

    #[test]
    fn it_rises_fast_and_falls_slowly() {
        let mut envelope = Envelope::default();
        envelope.set_times(0.001, 0.1, 1_000.0);
        // The attack of 1 sample reaches 63 % of the step at once.
        assert!((envelope.process(1.0) - 0.632).abs() < 0.01);
        for _ in 0..10 {
            envelope.process(-1.0);
        }
        let peak = envelope.process(0.0);
        // The release of 100 samples falls by 1 % per sample.
        assert!(peak > 0.98);
        envelope.reset();
        assert!(envelope.process(0.0).abs() < f32::EPSILON);
    }

    #[test]
    fn it_ignores_what_isnt_a_number_and_follows_at_once_without_times() {
        let mut envelope = Envelope::new();
        assert!((envelope.process(-0.5) - 0.5).abs() < f32::EPSILON);
        assert!(envelope.process(f32::NAN).abs() < f32::EPSILON);
        envelope.set_times(0.0, f32::INFINITY, 48_000.0);
        assert!((envelope.process(0.25) - 0.25).abs() < f32::EPSILON);
    }
}
