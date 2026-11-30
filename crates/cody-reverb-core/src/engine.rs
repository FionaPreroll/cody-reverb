//! The processing of the plugin: the reverb, then the output level, with the bypass faded around
//! both. The plugin hands it the parameters' values and the host's buffers.
//!
//! ```
//! use cody_reverb_core::engine::Engine;
//! use cody_reverb_core::i18n::Param;
//!
//! let mut engine = Engine::new(48_000.0);
//! // All parameters at their defaults, except the mix: only the dry signal.
//! engine.set_params(&|param| match param {
//!     Param::Mix => 0.0,
//!     _ => param.spec().default,
//! });
//! engine.reset();
//! let mut left = [0.5_f32; 4];
//! let mut right = [0.25_f32; 4];
//! engine.process(&mut [&mut left, &mut right]);
//! assert!((left[3] - 0.5).abs() < 1e-6 && (right[3] - 0.25).abs() < 1e-6);
//! ```

use crate::gain::{Ramp, db_to_gain, ramp_samples};
use crate::i18n::Param;
use crate::reverb::{Reverb, Settings};

/// The plugin's processing.
#[derive(Debug, Clone, PartialEq)]
pub struct Engine {
    reverb: Reverb,
    gain: Ramp,
    /// 1 while processing, 0 while bypassed.
    wet: Ramp,
}

/// A sample as it is, or 0 if it is NaN or infinite, which would stay in the reverb's loops for
/// good.
fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

impl Engine {
    /// An engine with the default settings, at 0 dB and not bypassed, for a sample rate in Hz. It
    /// allocates the reverb's delay lines, so make it outside the audio thread, e.g. when the host
    /// activates the plugin.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let length = ramp_samples(sample_rate);
        Self {
            reverb: Reverb::new(sample_rate),
            gain: Ramp::new(1.0, length),
            wet: Ramp::new(1.0, length),
        }
    }

    /// Sets all parameters from their values, e.g. those of the host, in the units of
    /// [`Param::spec`].
    pub fn set_params(&mut self, value: &dyn Fn(Param) -> f32) {
        self.set_output_db(Param::Output.spec().clamp(value(Param::Output)));
        self.set_bypass(value(Param::Bypass) >= 0.5);
        self.set_reverb(&Settings::from_params(value));
    }

    /// Sets the reverb's settings, which it moves to smoothly.
    pub fn set_reverb(&mut self, settings: &Settings) {
        self.reverb.set(settings);
    }

    /// Fades to an output level in dB.
    pub fn set_output_db(&mut self, db: f32) {
        self.gain.set_target(db_to_gain(db));
    }

    /// Fades to the unchanged signal, or back to the processed one.
    pub fn set_bypass(&mut self, bypass: bool) {
        self.wet.set_target(if bypass { 0.0 } else { 1.0 });
    }

    /// How long the output goes on after the input stopped, in seconds, see
    /// [`Reverb::tail_seconds`]; None while frozen.
    #[must_use]
    pub fn tail_seconds(&self) -> Option<f32> {
        self.reverb.tail_seconds()
    }

    /// Empties the reverb and ends all fades, e.g. when playback starts again.
    pub fn reset(&mut self) {
        self.reverb.reset();
        self.gain.finish();
        self.wet.finish();
    }

    /// Processes one stereo sample.
    fn frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (left, right) = (finite(left), finite(right));
        let (out_left, out_right) = self.reverb.process(left, right);
        let gain = self.gain.next_value();
        let wet = self.wet.next_value();
        (
            left + wet * (gain * out_left - left),
            right + wet * (gain * out_right - right),
        )
    }

    /// Processes one block in place: one slice per channel, all of the same length. Two channels
    /// are left and right; one channel goes into both sides and gets their mean; channels beyond
    /// two stay as they are.
    pub fn process(&mut self, channels: &mut [&mut [f32]]) {
        match channels {
            [left, right, ..] => {
                for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                    (*l, *r) = self.frame(*l, *r);
                }
            }
            [mono] => {
                for x in mono.iter_mut() {
                    let (l, r) = self.frame(*x, *x);
                    *x = f32::midpoint(l, r);
                }
            }
            [] => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Engine;
    use crate::i18n::Param;
    use crate::reverb::Settings;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    /// An engine that passes the dry signal only.
    fn dry(sample_rate: f32) -> Engine {
        let mut engine = Engine::new(sample_rate);
        engine.set_reverb(&Settings {
            mix: 0.0,
            ..Settings::default()
        });
        engine.reset();
        engine
    }

    #[test]
    fn the_dry_signal_passes_unchanged() {
        let mut engine = dry(48_000.0);
        let mut left = [0.1, -0.2, 0.3];
        let mut right = [1.0, 0.0, -1.0];
        engine.process(&mut [&mut left, &mut right]);
        for (a, b) in left.iter().zip([0.1, -0.2, 0.3]) {
            assert!(close(*a, b));
        }
        for (a, b) in right.iter().zip([1.0, 0.0, -1.0]) {
            assert!(close(*a, b));
        }
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "both channels must get the very same factors"
    )]
    fn the_level_fades_the_same_in_every_channel() {
        let mut engine = dry(200.0); // 4 samples per fade
        engine.set_output_db(20.0);
        let mut left = [1.0_f32; 6];
        let mut right = [1.0_f32; 6];
        engine.process(&mut [&mut left, &mut right]);
        assert_eq!(left, right);
        assert!(close(left[0], 3.25));
        assert!(close(left[3], 10.0));
        assert!(close(left[5], 10.0));
    }

    #[test]
    fn bypass_fades_to_the_unchanged_signal() {
        let mut engine = dry(200.0);
        engine.set_output_db(20.0);
        engine.reset();
        engine.set_bypass(true);
        let mut samples = [1.0_f32; 5];
        engine.process(&mut [&mut samples]);
        assert!(close(samples[0], 7.75));
        assert!(close(samples[3], 1.0));
        assert!(close(samples[4], 1.0));
    }

    #[test]
    fn parameters_set_everything() {
        let mut engine = Engine::new(48_000.0);
        engine.set_params(&|param| match param {
            Param::Output => -6.0,
            Param::Bypass => 1.0,
            _ => param.spec().default,
        });
        engine.reset();
        let mut samples = [0.5_f32; 4];
        engine.process(&mut [&mut samples]);
        // Bypassed: unchanged, whatever the level.
        assert!(close(samples[3], 0.5));

        engine.set_params(&|param| match param {
            Param::Output => -6.0,
            Param::Mix => 0.0,
            _ => param.spec().default,
        });
        engine.reset();
        let mut samples = [1.0_f32; 4];
        engine.process(&mut [&mut samples]);
        assert!(close(samples[3], 0.501_187_2));
        assert!(engine.tail_seconds().unwrap() > 1.0);
    }

    #[test]
    #[allow(clippy::float_cmp, reason = "unchanged means the very same samples")]
    fn mono_gets_the_mean_of_both_sides_and_extra_channels_stay() {
        let mut engine = Engine::new(48_000.0);
        engine.set_reverb(&Settings {
            mix: 1.0,
            pre_delay: 0.0,
            ..Settings::default()
        });
        engine.reset();
        let mut mono = vec![0.0_f32; 4_800];
        mono[0] = 1.0;
        engine.process(&mut [&mut mono]);
        assert!(mono.iter().skip(1).any(|x| x.abs() > 1e-3));

        let mut left = [1.0_f32; 2];
        let mut right = [1.0_f32; 2];
        let mut third = [0.25_f32; 2];
        engine.process(&mut [&mut left, &mut right, &mut third]);
        assert_eq!(third, [0.25, 0.25]);
        engine.process(&mut []);
    }

    #[test]
    fn non_finite_input_doesnt_stay_in_the_reverb() {
        let mut engine = Engine::new(48_000.0);
        engine.reset();
        let mut left = [f32::NAN, f32::INFINITY, 0.0, 0.0];
        let mut right = [f32::NEG_INFINITY, 0.0, 0.0, 0.0];
        engine.process(&mut [&mut left, &mut right]);
        let mut tail = vec![0.0_f32; 9_600];
        engine.process(&mut [&mut tail]);
        assert!(
            left.iter()
                .chain(&right)
                .chain(&tail)
                .all(|x| x.is_finite())
        );
    }
}
