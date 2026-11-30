//! The processing of the plugin. The input goes two ways: dry, and through the wet path, the EQ
//! before the effects, the chain of the reverb and the effects in their order, the EQ after them
//! and the wet level. Dry and wet mix linearly by the dry/wet, as the wet path holds the dry
//! signal too, e.g. in the reverb's own mix; then the output level, with the bypass faded around
//! all of it. The plugin hands the engine the parameters' values and the host's buffers.
//!
//! ```
//! use cody_reverb_core::engine::Engine;
//! use cody_reverb_core::i18n::Param;
//!
//! let mut engine = Engine::new(48_000.0);
//! // All parameters at their defaults, except the reverb's mix: only the dry signal.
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

use crate::chain::{self, Chain};
use crate::dsp::smooth::Smoother;
use crate::effects::Effect;
use crate::eq::{self, Eq, Place};
use crate::gain::{Ramp, db_to_gain, ramp_samples};
use crate::i18n::Param;
use crate::reverb::{SMOOTH_SECONDS, Settings};

/// The plugin's processing.
#[derive(Debug, Clone, PartialEq)]
pub struct Engine {
    pre_eq: Eq,
    chain: Chain,
    post_eq: Eq,
    dry_wet: Smoother,
    wet_gain: Smoother,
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
    /// allocates the delay lines, so make it outside the audio thread, e.g. when the host
    /// activates the plugin.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let length = ramp_samples(sample_rate);
        let smoother = |value: f32| {
            let mut smoother = Smoother::new(value);
            smoother.set_time(SMOOTH_SECONDS, sample_rate);
            smoother
        };
        Self {
            pre_eq: Eq::new(sample_rate),
            chain: Chain::new(sample_rate),
            post_eq: Eq::new(sample_rate),
            dry_wet: smoother(1.0),
            wet_gain: smoother(1.0),
            gain: Ramp::new(1.0, length),
            wet: Ramp::new(1.0, length),
        }
    }

    /// Sets all parameters from their values, e.g. those of the host, in the units of
    /// [`Param::spec`]. It doesn't allocate, so the audio thread can call it for each block.
    pub fn set_params(&mut self, value: &dyn Fn(Param) -> f32) {
        let get = |param: Param| param.spec().clamp(value(param));
        self.set_output_db(get(Param::Output));
        self.set_bypass(get(Param::Bypass) >= 0.5);
        self.dry_wet.set_target(get(Param::DryWet));
        self.wet_gain.set_target(db_to_gain(get(Param::WetGain)));
        self.set_reverb(&Settings::from_params(value));
        self.chain.set(&chain::Settings::from_params(value));
        self.pre_eq
            .set(&eq::Settings::from_params(Place::Pre, value));
        self.post_eq
            .set(&eq::Settings::from_params(Place::Post, value));
    }

    /// Sets the reverb's settings, which it moves to smoothly.
    pub fn set_reverb(&mut self, settings: &Settings) {
        self.chain.reverb.set(settings);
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
    /// [`Chain::tail_seconds`]; None while frozen.
    #[must_use]
    pub fn tail_seconds(&self) -> Option<f32> {
        self.chain.tail_seconds()
    }

    /// Empties the reverb, the effects and the EQs and ends all fades, e.g. when playback starts
    /// again.
    pub fn reset(&mut self) {
        self.pre_eq.reset();
        self.chain.reset();
        self.post_eq.reset();
        self.dry_wet.snap();
        self.wet_gain.snap();
        self.gain.finish();
        self.wet.finish();
    }

    /// Processes one stereo sample.
    fn frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (left, right) = (finite(left), finite(right));
        let (a, b) = self.pre_eq.process(left, right);
        let (a, b) = self.chain.process(a, b);
        let (a, b) = self.post_eq.process(a, b);
        let wet_gain = self.wet_gain.next_value();
        let dry_wet = self.dry_wet.next_value();
        let mixed = (
            left + dry_wet * (wet_gain * a - left),
            right + dry_wet * (wet_gain * b - right),
        );
        let gain = self.gain.next_value();
        let wet = self.wet.next_value();
        (
            left + wet * (gain * mixed.0 - left),
            right + wet * (gain * mixed.1 - right),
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
    fn dry_wet_and_wet_level_mix_the_wet_path_with_the_input() {
        let rate = 48_000.0;
        let run = |values: &dyn Fn(Param) -> Option<f32>| {
            let mut engine = Engine::new(rate);
            engine.set_params(&|param| values(param).unwrap_or(param.spec().default));
            engine.reset();
            let mut samples = [0.5_f32; 8];
            engine.process(&mut [&mut samples]);
            samples[7]
        };
        // With the reverb's mix at 0 and the effects off, the wet path is the input: a wet level
        // of −6 dB halves it.
        let wet_only = run(&|param| match param {
            Param::Mix => Some(0.0),
            Param::WetGain => Some(-6.020_6),
            _ => None,
        });
        assert!((wet_only - 0.25).abs() < 1e-3, "{wet_only}");
        let half = run(&|param| match param {
            Param::Mix => Some(0.0),
            Param::WetGain => Some(-6.020_6),
            Param::DryWet => Some(0.5),
            _ => None,
        });
        assert!((half - 0.375).abs() < 1e-3, "{half}");
        // The EQs and the effects take part: a pre-EQ low cut takes out a constant.
        let cut = run(&|param| match param {
            Param::Mix => Some(0.0),
            Param::PreEqOn => Some(1.0),
            Param::PreLowCut => Some(2_000.0),
            _ => None,
        });
        assert!(cut < 0.5, "{cut}");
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
