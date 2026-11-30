//! The reverb: the pre-delay with its echoes, the diffuser, the feedback delay network, the
//! ducking, the width and the mix of the dry and the wet signal.
//!
//! ```text
//! in ─┬─ pre-delay ─┬─ diffuser ─ (freeze) ─ network ─┬─ + ─ width ─ ducking ─ wet ─┬─ out
//!     │             └──────────── echo mix ───────────│──┘                          │
//!     └──────────────────────────────── dry ──────────┴───────────────────────────────┘
//! ```
//!
//! The settings are those of the parameters, in their units, see [`crate::params`]. Most of them
//! are smoothed, so turning a control doesn't click: the mix, the width, the echo mix, the size and
//! the input of the network sample by sample; the decay, the diffusion and the modulation in steps
//! of [`CONTROL_SECONDS`], which are short enough not to be heard.
//!
//! ```
//! use cody_reverb_core::reverb::{Reverb, Settings};
//!
//! let mut reverb = Reverb::new(48_000.0);
//! reverb.set(&Settings { mix: 1.0, pre_delay: 0.0, ..Settings::default() });
//! reverb.reset();
//! let first = reverb.process(1.0, 1.0);
//! let tail: f32 = (0..48_000).map(|_| reverb.process(0.0, 0.0).0.abs()).sum();
//! assert!(first.0.abs() < 1e-3 && tail > 1.0);
//! ```

pub mod diffuser;
pub mod fdn;
pub mod predelay;

use core::f32::consts::FRAC_PI_2;

use crate::dsp::envelope::Envelope;
use crate::dsp::smooth::Smoother;
use crate::dsp::{capacity, gain_to_db, samples};
use crate::gain::db_to_gain;
use crate::i18n::Param;
use diffuser::Diffuser;
use fdn::{Decay, Fdn, MAX_SIZE};
use predelay::PreDelay;

/// How often the decay, the diffusion, the modulation and the ducking are updated, in seconds:
/// 24 samples at 48 kHz.
pub const CONTROL_SECONDS: f32 = 0.000_5;
/// The time constant of the smoothed settings, in seconds.
pub const SMOOTH_SECONDS: f32 = 0.05;
/// The time constant of each of the two smoothers of the size in series, in seconds: longer, as a
/// change of the size bends the pitch while the lines grow or shrink. Two in series start the
/// change without a kink, so even a jump over the whole range glides instead of clicking.
pub const SIZE_SECONDS: f32 = 0.3;
/// The size factor of the network at a size of 0; at 1 it is [`MAX_SIZE`].
pub const MIN_SIZE: f32 = 0.3;
/// The reverberation time above the high crossover at a damping of 1, as a factor of the time.
pub const MIN_TREBLE: f32 = 0.1;
/// The attack of the ducking, in seconds.
pub const DUCK_ATTACK: f32 = 0.005;
/// The ratio of the ducking: above the threshold, the reverb is lowered by half as many dB as the
/// input rises.
pub const DUCK_RATIO: f32 = 2.0;
/// The width of the ducking's soft knee, in dB.
pub const DUCK_KNEE: f32 = 6.0;
/// The time constant that rounds off the corners of the ducking's gain, in seconds, e.g. where the
/// reduction reaches its limit: a sudden stop of a fast change of the gain would click.
pub const DUCK_SMOOTH_SECONDS: f32 = 0.002;

/// The settings of the reverb, in the units of the parameters, see [`Param::spec`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// The share of the reverb in the output, from 0 to 1.
    pub mix: f32,
    /// The size of the room, from 0 to 1.
    pub size: f32,
    /// The reverberation time of the middle band, T60, in seconds.
    pub time: f32,
    /// The reverberation time below the low crossover, as a factor of the time.
    pub bass: f32,
    /// How much faster the band above the high crossover dies away, from 0 to 1.
    pub damping: f32,
    /// The crossover between the low and the middle band, in Hz.
    pub low_crossover: f32,
    /// The crossover between the middle and the high band, in Hz.
    pub high_crossover: f32,
    /// How fast the echoes grow dense, from 0 to 1.
    pub diffusion: f32,
    /// How far the delay lines drift, in ms.
    pub mod_depth: f32,
    /// How fast the delay lines drift, in Hz.
    pub mod_rate: f32,
    /// The delay before the reverb, in ms.
    pub pre_delay: f32,
    /// The feedback of the pre-delay, for echoes.
    pub echo_feedback: f32,
    /// The share of the echoes in the output, beside the reverb, from 0 to 1.
    pub echo_mix: f32,
    /// How far the reverb is lowered at most while the input is loud, in dB.
    pub duck_amount: f32,
    /// The level of the input above which the reverb is lowered, in dB.
    pub duck_threshold: f32,
    /// How fast the reverb comes back after the input got quieter, in ms.
    pub duck_release: f32,
    /// The stereo width of the reverb, from 0 (mono) over 1 to 2.
    pub width: f32,
    /// Holds the reverb forever and takes no new input.
    pub freeze: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self::from_params(&|param| param.spec().default)
    }
}

impl Settings {
    /// The settings from the parameters' values, each clamped to its range: e.g. from the host's
    /// parameters, or from a preset.
    #[must_use]
    pub fn from_params(value: &dyn Fn(Param) -> f32) -> Self {
        Self {
            mix: value(Param::Mix),
            size: value(Param::Size),
            time: value(Param::Time),
            bass: value(Param::Bass),
            damping: value(Param::Damping),
            low_crossover: value(Param::LowCrossover),
            high_crossover: value(Param::HighCrossover),
            diffusion: value(Param::Diffusion),
            mod_depth: value(Param::ModDepth),
            mod_rate: value(Param::ModRate),
            pre_delay: value(Param::PreDelay),
            echo_feedback: value(Param::EchoFeedback),
            echo_mix: value(Param::EchoMix),
            duck_amount: value(Param::DuckAmount),
            duck_threshold: value(Param::DuckThreshold),
            duck_release: value(Param::DuckRelease),
            width: value(Param::Width),
            freeze: value(Param::Freeze) >= 0.5,
        }
        .clamped()
    }

    /// The settings with each value clamped to its parameter's range, and the default for NaN.
    #[must_use]
    pub fn clamped(&self) -> Self {
        let clamp = |param: Param, value: f32| param.spec().clamp(value);
        Self {
            mix: clamp(Param::Mix, self.mix),
            size: clamp(Param::Size, self.size),
            time: clamp(Param::Time, self.time),
            bass: clamp(Param::Bass, self.bass),
            damping: clamp(Param::Damping, self.damping),
            low_crossover: clamp(Param::LowCrossover, self.low_crossover),
            high_crossover: clamp(Param::HighCrossover, self.high_crossover),
            diffusion: clamp(Param::Diffusion, self.diffusion),
            mod_depth: clamp(Param::ModDepth, self.mod_depth),
            mod_rate: clamp(Param::ModRate, self.mod_rate),
            pre_delay: clamp(Param::PreDelay, self.pre_delay),
            echo_feedback: clamp(Param::EchoFeedback, self.echo_feedback),
            echo_mix: clamp(Param::EchoMix, self.echo_mix),
            duck_amount: clamp(Param::DuckAmount, self.duck_amount),
            duck_threshold: clamp(Param::DuckThreshold, self.duck_threshold),
            duck_release: clamp(Param::DuckRelease, self.duck_release),
            width: clamp(Param::Width, self.width),
            freeze: self.freeze,
        }
    }
}

/// The size factor of the network for a size from 0 to 1: from [`MIN_SIZE`] to [`MAX_SIZE`] in even
/// ratios.
#[must_use]
pub fn size_factor(size: f32) -> f32 {
    MIN_SIZE * (MAX_SIZE / MIN_SIZE).powf(size.clamp(0.0, 1.0))
}

/// The reverberation time above the high crossover, as a factor of the time, for a damping from 0
/// to 1: from 1 to [`MIN_TREBLE`] in even ratios.
#[must_use]
pub fn treble_factor(damping: f32) -> f32 {
    MIN_TREBLE.powf(damping.clamp(0.0, 1.0))
}

/// By how many dB the ducking lowers the reverb for an input level in dB: by `1 − 1/ratio` dB per
/// dB above the threshold, with a soft knee of [`DUCK_KNEE`] dB around it, and by `amount` dB at
/// most.
#[must_use]
pub fn duck_db(level: f32, threshold: f32, amount: f32) -> f32 {
    let over = level - threshold;
    let slope = 1.0 - 1.0 / DUCK_RATIO;
    let reduction = if 2.0 * over <= -DUCK_KNEE {
        0.0
    } else if 2.0 * over >= DUCK_KNEE {
        slope * over
    } else {
        slope * (over + DUCK_KNEE / 2.0).powi(2) / (2.0 * DUCK_KNEE)
    };
    reduction.min(amount.max(0.0))
}

/// How far the reverb is held: 1 while frozen, else 0.
fn hold(settings: &Settings) -> f32 {
    if settings.freeze { 1.0 } else { 0.0 }
}

/// The smoothers of the settings that change in steps of [`CONTROL_SECONDS`]. Times and
/// frequencies are smoothed as their logarithms, so they move in even ratios.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Controls {
    log_time: Smoother,
    bass: Smoother,
    treble: Smoother,
    log_low_crossover: Smoother,
    log_high_crossover: Smoother,
    diffusion: Smoother,
    mod_depth: Smoother,
    /// From 0 to 1 while frozen.
    hold: Smoother,
    echo_feedback: Smoother,
    duck_amount: Smoother,
    duck_threshold: Smoother,
}

impl Controls {
    fn new(settings: &Settings, updates_per_second: f32) -> Self {
        let mut controls = Self {
            log_time: Smoother::new(settings.time.ln()),
            bass: Smoother::new(settings.bass),
            treble: Smoother::new(treble_factor(settings.damping)),
            log_low_crossover: Smoother::new(settings.low_crossover.ln()),
            log_high_crossover: Smoother::new(settings.high_crossover.ln()),
            diffusion: Smoother::new(settings.diffusion),
            mod_depth: Smoother::new(settings.mod_depth / 1_000.0),
            hold: Smoother::new(hold(settings)),
            echo_feedback: Smoother::new(settings.echo_feedback),
            duck_amount: Smoother::new(settings.duck_amount),
            duck_threshold: Smoother::new(settings.duck_threshold),
        };
        for smoother in controls.all() {
            smoother.set_time(SMOOTH_SECONDS, updates_per_second);
        }
        controls
    }

    fn all(&mut self) -> [&mut Smoother; 11] {
        [
            &mut self.log_time,
            &mut self.bass,
            &mut self.treble,
            &mut self.log_low_crossover,
            &mut self.log_high_crossover,
            &mut self.diffusion,
            &mut self.mod_depth,
            &mut self.hold,
            &mut self.echo_feedback,
            &mut self.duck_amount,
            &mut self.duck_threshold,
        ]
    }

    fn set(&mut self, settings: &Settings) {
        self.log_time.set_target(settings.time.ln());
        self.bass.set_target(settings.bass);
        self.treble.set_target(treble_factor(settings.damping));
        self.log_low_crossover
            .set_target(settings.low_crossover.ln());
        self.log_high_crossover
            .set_target(settings.high_crossover.ln());
        self.diffusion.set_target(settings.diffusion);
        self.mod_depth.set_target(settings.mod_depth / 1_000.0);
        self.hold.set_target(hold(settings));
        self.echo_feedback.set_target(settings.echo_feedback);
        self.duck_amount.set_target(settings.duck_amount);
        self.duck_threshold.set_target(settings.duck_threshold);
    }

    fn next(&mut self) {
        for smoother in self.all() {
            smoother.next_value();
        }
    }

    fn snap(&mut self) {
        for smoother in self.all() {
            smoother.snap();
        }
    }
}

/// The smoothers of the settings that change sample by sample.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Gains {
    /// The size factor, smoothed twice: `size` follows the setting, `size_glide` follows `size`.
    size: Smoother,
    size_glide: Smoother,
    dry: Smoother,
    wet: Smoother,
    echo: Smoother,
    width: Smoother,
    /// The input of the network: 1, and 0 while frozen.
    input: Smoother,
}

impl Gains {
    fn new(sample_rate: f32) -> Self {
        let mut gains = Self {
            size: Smoother::new(1.0),
            size_glide: Smoother::new(1.0),
            dry: Smoother::new(1.0),
            wet: Smoother::new(0.0),
            echo: Smoother::new(0.0),
            width: Smoother::new(1.0),
            input: Smoother::new(1.0),
        };
        for smoother in gains.all() {
            smoother.set_time(SMOOTH_SECONDS, sample_rate);
        }
        gains.size.set_time(SIZE_SECONDS, sample_rate);
        gains.size_glide.set_time(SIZE_SECONDS, sample_rate);
        gains
    }

    fn all(&mut self) -> [&mut Smoother; 7] {
        [
            &mut self.size,
            &mut self.size_glide,
            &mut self.dry,
            &mut self.wet,
            &mut self.echo,
            &mut self.width,
            &mut self.input,
        ]
    }

    fn set(&mut self, settings: &Settings) {
        let angle = settings.mix * FRAC_PI_2;
        self.size.set_target(size_factor(settings.size));
        self.size_glide.set_target(self.size.target());
        self.dry.set_target(angle.cos());
        self.wet.set_target(angle.sin());
        self.echo.set_target(settings.echo_mix);
        self.width.set_target(settings.width);
        self.input.set_target(1.0 - hold(settings));
    }

    fn snap(&mut self) {
        for smoother in self.all() {
            smoother.snap();
        }
    }
}

/// The stereo reverb.
#[derive(Debug, Clone, PartialEq)]
pub struct Reverb {
    sample_rate: f32,
    settings: Settings,
    pre_delay: PreDelay,
    diffuser: Diffuser,
    fdn: Fdn,
    /// The samples between two updates of the controls, and those left until the next one.
    control_samples: usize,
    countdown: usize,
    /// The time between two updates of the controls, in seconds.
    control_period: f32,
    controls: Controls,
    gains: Gains,
    envelope: Envelope,
    /// The envelope's last level, linear.
    level: f32,
    /// The ducking's gain, linear, and its change per sample until the next update.
    duck: f32,
    duck_step: f32,
    /// The ducking's gain, rounded off.
    duck_smooth: Smoother,
    /// The decay and size, and the modulation, that the network has, so an update only sets them
    /// when they changed: once the smoothers have settled, they don't.
    applied_decay: Option<(Decay, f32)>,
    applied_modulation: Option<(f32, f32)>,
}

impl Reverb {
    /// A reverb with the default settings at a sample rate in Hz. It allocates its delay lines, so
    /// make it outside the audio thread, e.g. when the host activates the plugin.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let control_samples = capacity(samples(CONTROL_SECONDS, sample_rate).round());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a count of a few hundred samples"
        )]
        let control_period = control_samples as f32 / sample_rate;
        let settings = Settings::default();
        let mut reverb = Self {
            sample_rate,
            settings,
            pre_delay: PreDelay::new(sample_rate),
            diffuser: Diffuser::new(sample_rate),
            fdn: Fdn::new(sample_rate),
            control_samples,
            countdown: 0,
            control_period,
            controls: Controls::new(&settings, 1.0 / control_period),
            gains: Gains::new(sample_rate),
            envelope: Envelope::new(),
            level: 0.0,
            duck: 1.0,
            duck_step: 0.0,
            duck_smooth: {
                let mut smoother = Smoother::new(1.0);
                smoother.set_time(DUCK_SMOOTH_SECONDS, sample_rate);
                smoother
            },
            applied_decay: None,
            applied_modulation: None,
        };
        let ramp = u16::try_from(control_samples).unwrap_or(u16::MAX);
        reverb.fdn.set_ramp(ramp);
        reverb.diffuser.set_ramp(ramp);
        reverb.set(&settings);
        reverb.reset();
        reverb
    }

    /// The settings last set, clamped to their ranges.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// How long the reverb goes on after the input stopped, in seconds, until it is 90 dB down,
    /// e.g. for hosts that stop processing silent tracks: the pre-delay and its echoes, then 1.5
    /// times the longest reverberation time. None while frozen, when it never ends.
    #[must_use]
    pub fn tail_seconds(&self) -> Option<f32> {
        let settings = &self.settings;
        if settings.freeze {
            return None;
        }
        let delay = settings.pre_delay / 1_000.0;
        let echoes = if settings.echo_feedback > 0.0 {
            // Each round through the loop loses 20·log10(feedback) dB.
            delay * 90.0 / -gain_to_db(settings.echo_feedback)
        } else {
            0.0
        };
        Some(delay + echoes + 1.5 * settings.time * settings.bass.max(1.0))
    }

    /// Sets the settings, which the reverb then moves to smoothly. Values out of their ranges are
    /// clamped, NaN is the default.
    pub fn set(&mut self, settings: &Settings) {
        let settings = settings.clamped();
        self.settings = settings;
        self.envelope.set_times(
            DUCK_ATTACK,
            settings.duck_release / 1_000.0,
            self.sample_rate,
        );
        self.controls.set(&settings);
        self.gains.set(&settings);
    }

    /// Empties the reverb and ends all smoothing, e.g. when the host starts playback again.
    pub fn reset(&mut self) {
        // The pre-delay starts at its time, without a fade from the one before.
        self.pre_delay.set(
            self.settings.pre_delay / 1_000.0,
            self.settings.echo_feedback,
        );
        self.pre_delay.reset();
        self.diffuser.reset();
        self.fdn.reset();
        self.controls.snap();
        self.gains.snap();
        self.envelope.reset();
        self.level = 0.0;
        self.duck = 1.0;
        self.duck_step = 0.0;
        self.duck_smooth.set_target(1.0);
        self.duck_smooth.snap();
        self.countdown = 0;
        self.applied_decay = None;
        self.applied_modulation = None;
        self.update();
    }

    /// Updates the decay, the diffusion, the modulation and the ducking from the smoothed settings.
    fn update(&mut self) {
        self.controls.next();
        let controls = &self.controls;
        let decay = Decay {
            time: controls.log_time.value().exp(),
            bass: controls.bass.value(),
            treble: controls.treble.value(),
            low_crossover: controls.log_low_crossover.value().exp(),
            high_crossover: controls.log_high_crossover.value().exp(),
            hold: controls.hold.value(),
        };
        let size = self.gains.size_glide.value();
        if self.applied_decay != Some((decay, size)) {
            self.fdn.set_decay(&decay, size);
            self.applied_decay = Some((decay, size));
        }
        let modulation = (controls.mod_depth.value(), self.settings.mod_rate);
        if self.applied_modulation != Some(modulation) {
            self.fdn.set_modulation(modulation.0, modulation.1);
            self.applied_modulation = Some(modulation);
        }
        self.fdn.turn(self.control_period);
        self.diffuser.set_diffusion(controls.diffusion.value());
        // A new pre-delay cross-fades by itself; the feedback is smoothed here.
        self.pre_delay.set(
            self.settings.pre_delay / 1_000.0,
            controls.echo_feedback.value(),
        );

        let amount = controls.duck_amount.value();
        let target = if amount > 0.0 {
            let reduction = duck_db(
                gain_to_db(self.level),
                controls.duck_threshold.value(),
                amount,
            );
            db_to_gain(-reduction)
        } else {
            1.0
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "a count of a few hundred samples"
        )]
        let steps = self.control_samples as f32;
        self.duck_step = (target - self.duck) / steps;
        self.countdown = self.control_samples;
    }

    /// Processes one stereo sample.
    pub fn process(&mut self, left: f32, right: f32) -> (f32, f32) {
        if self.countdown == 0 {
            self.update();
        }
        self.countdown = self.countdown.saturating_sub(1);

        let gains = &mut self.gains;
        let size = {
            let follow = gains.size.next_value();
            gains.size_glide.set_target(follow);
            gains.size_glide.next_value()
        };
        let (delayed_left, delayed_right) = self.pre_delay.process(left, right);
        let (diffused_left, diffused_right) =
            self.diffuser.process(delayed_left, delayed_right, size);
        let input = gains.input.next_value();
        let (reverb_left, reverb_right) =
            self.fdn
                .process(input * diffused_left, input * diffused_right, size);

        let echo = gains.echo.next_value();
        let wet_left = reverb_left + echo * delayed_left;
        let wet_right = reverb_right + echo * delayed_right;
        // Mid and side: the width scales the side.
        let mid = f32::midpoint(wet_left, wet_right);
        let stereo = 0.5 * (wet_left - wet_right) * gains.width.next_value();

        self.level = self.envelope.process(left.abs().max(right.abs()));
        self.duck += self.duck_step;
        self.duck_smooth.set_target(self.duck);
        let wet = gains.wet.next_value() * self.duck_smooth.next_value();
        let dry = gains.dry.next_value();
        (
            dry * left + wet * (mid + stereo),
            dry * right + wet * (mid - stereo),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DUCK_KNEE, MIN_SIZE, MIN_TREBLE, Reverb, Settings, duck_db, size_factor, treble_factor,
    };
    use crate::i18n::Param;
    use crate::reverb::fdn::MAX_SIZE;

    fn close(a: f32, b: f32, tolerance: f32) -> bool {
        (a - b).abs() <= tolerance
    }

    /// Settings with only the reverb, no pre-delay and no modulation.
    fn wet_only() -> Settings {
        Settings {
            mix: 1.0,
            pre_delay: 0.0,
            mod_depth: 0.0,
            ..Settings::default()
        }
    }

    fn peak(signal: impl Iterator<Item = f32>) -> f32 {
        signal.fold(0.0, |peak, x| peak.max(x.abs()))
    }

    #[test]
    fn defaults_come_from_the_parameters() {
        let settings = Settings::default();
        assert!(close(settings.mix, Param::Mix.spec().default, 0.0));
        assert!(close(settings.time, Param::Time.spec().default, 0.0));
        assert!(!settings.freeze);
        assert_eq!(settings.clamped(), settings);
    }

    #[test]
    fn out_of_range_settings_are_clamped() {
        let wild = Settings {
            mix: 7.0,
            time: f32::NAN,
            width: -3.0,
            pre_delay: 1e9,
            freeze: true,
            ..Settings::default()
        };
        let clamped = wild.clamped();
        assert!(close(clamped.mix, 1.0, 0.0));
        assert!(close(clamped.time, Param::Time.spec().default, 0.0));
        assert!(close(clamped.width, 0.0, 0.0));
        assert!(close(clamped.pre_delay, Param::PreDelay.spec().max, 0.0));
        assert!(clamped.freeze);

        let mut reverb = Reverb::new(48_000.0);
        reverb.set(&wild);
        assert_eq!(reverb.settings(), &clamped);
        for n in 0..2_000 {
            let x = if n == 0 { 1.0 } else { 0.0 };
            let (l, r) = reverb.process(x, x);
            assert!(l.is_finite() && r.is_finite());
        }
    }

    #[test]
    fn the_size_and_the_damping_spread_in_even_ratios() {
        assert!(close(size_factor(0.0), MIN_SIZE, 1e-6));
        assert!(close(size_factor(1.0), MAX_SIZE, 1e-5));
        assert!(close(size_factor(0.5), (MIN_SIZE * MAX_SIZE).sqrt(), 1e-5));
        assert!(close(size_factor(-1.0), MIN_SIZE, 1e-6));
        assert!(close(treble_factor(0.0), 1.0, 1e-6));
        assert!(close(treble_factor(1.0), MIN_TREBLE, 1e-6));
        assert!(close(treble_factor(2.0), MIN_TREBLE, 1e-6));
    }

    #[test]
    fn ducking_has_a_soft_knee_a_ratio_and_a_limit() {
        // Far below the threshold: nothing.
        assert!(close(duck_db(-40.0, -20.0, 30.0), 0.0, 0.0));
        // At the threshold: in the middle of the knee.
        assert!(close(
            duck_db(-20.0, -20.0, 30.0),
            0.5 * DUCK_KNEE / 8.0,
            1e-5
        ));
        // Above the knee: half of the excess at 2:1.
        assert!(close(duck_db(-10.0, -20.0, 30.0), 5.0, 1e-5));
        // Never more than the amount, never less than 0.
        assert!(close(duck_db(0.0, -60.0, 12.0), 12.0, 1e-5));
        assert!(close(duck_db(0.0, -60.0, -5.0), 0.0, 0.0));
        // Continuous at the edges of the knee.
        let edge = DUCK_KNEE / 2.0;
        assert!(close(
            duck_db(edge, 0.0, 30.0),
            duck_db(edge + 1e-4, 0.0, 30.0),
            1e-3
        ));
        assert!(close(duck_db(-edge + 1e-4, 0.0, 30.0), 0.0, 1e-3));
    }

    #[test]
    fn dry_passes_unchanged_and_wet_has_no_dry_signal() {
        let mut reverb = Reverb::new(48_000.0);
        reverb.set(&Settings {
            mix: 0.0,
            ..wet_only()
        });
        reverb.reset();
        for x in [0.5, -0.25, 1.0, 0.0] {
            let (l, r) = reverb.process(x, -x);
            assert!(close(l, x, 1e-6) && close(r, -x, 1e-6));
        }

        reverb.set(&wet_only());
        reverb.reset();
        // The reverb's first echo comes after the shortest line, not at once.
        let (l, r) = reverb.process(1.0, 1.0);
        assert!(l.abs() < 1e-3 && r.abs() < 1e-3);
    }

    /// The RMS level of the left output over a number of samples, with an input from a function of
    /// the sample's index.
    fn rms(reverb: &mut Reverb, samples: usize, input: impl Fn(usize) -> f32) -> f32 {
        let energy: f32 = (0..samples)
            .map(|n| reverb.process(input(n), input(n)).0.powi(2))
            .sum();
        #[expect(clippy::cast_precision_loss, reason = "a test count")]
        let mean = energy / samples as f32;
        mean.sqrt()
    }

    fn silence(_: usize) -> f32 {
        0.0
    }

    #[test]
    fn the_tail_dies_away_and_freeze_holds_it() {
        let rate = 48_000.0;
        let tenth = 4_800;
        let mut reverb = Reverb::new(rate);
        reverb.set(&Settings {
            time: 0.5,
            ..wet_only()
        });
        reverb.reset();
        let early = rms(&mut reverb, tenth, |n| if n == 0 { 1.0 } else { 0.0 });
        rms(&mut reverb, 8 * tenth, silence);
        // 0.9 s and so 108 dB later.
        let late = rms(&mut reverb, tenth, silence);
        assert!(early > 1e-3, "{early}");
        assert!(late < early * 1e-4, "{late} {early}");

        reverb.reset();
        rms(&mut reverb, tenth, |n| if n == 0 { 1.0 } else { 0.0 });
        reverb.set(&Settings {
            freeze: true,
            ..wet_only()
        });
        rms(&mut reverb, 2 * tenth, silence);
        let held = rms(&mut reverb, tenth, silence);
        rms(&mut reverb, 8 * tenth, silence);
        // Frozen, the reverb keeps its level, and new input stays out of it.
        let tone = |n: usize| {
            #[expect(clippy::cast_precision_loss, reason = "a test index")]
            let t = n as f32 / 48_000.0;
            0.5 * (2.0 * core::f32::consts::PI * 440.0 * t).sin()
        };
        let later = rms(&mut reverb, tenth, tone);
        assert!(held > 1e-4, "{held}");
        assert!(later > 0.5 * held && later < 2.0 * held, "{later} {held}");
    }

    #[test]
    fn width_zero_is_mono_and_echo_mix_adds_the_pre_delay() {
        let mut reverb = Reverb::new(48_000.0);
        reverb.set(&Settings {
            width: 0.0,
            ..wet_only()
        });
        reverb.reset();
        for n in 0..9_600 {
            let x = if n == 0 { 1.0 } else { 0.0 };
            let (l, r) = reverb.process(x, -0.5 * x);
            assert!(close(l, r, 1e-6), "{n}");
        }

        reverb.set(&Settings {
            echo_mix: 1.0,
            pre_delay: 10.0,
            time: 0.1,
            ..wet_only()
        });
        reverb.reset();
        let response: Vec<f32> = (0..1_000)
            .map(|n| reverb.process(if n == 0 { 1.0 } else { 0.0 }, 0.0).0)
            .collect();
        // The pre-delay's output, 10 ms late, reaches the output beside the reverb, half in each
        // channel at width 1.
        assert!(response[480] > 0.4, "{}", response[480]);
    }

    #[test]
    fn ducking_lowers_the_reverb_while_the_input_is_loud() {
        let rate = 48_000.0;
        let loud = |amount: f32| {
            let mut reverb = Reverb::new(rate);
            reverb.set(&Settings {
                duck_amount: amount,
                duck_threshold: -40.0,
                time: 5.0,
                ..wet_only()
            });
            reverb.reset();
            // A steady tone well above the threshold.
            let tone = |n: usize| {
                #[expect(clippy::cast_precision_loss, reason = "a test index")]
                let t = n as f32 / rate;
                0.5 * (2.0 * core::f32::consts::PI * 440.0 * t).sin()
            };
            for n in 0..24_000 {
                reverb.process(tone(n), tone(n));
            }
            peak((24_000..28_800).map(|n| reverb.process(tone(n), tone(n)).0))
        };
        let free = loud(0.0);
        let ducked = loud(30.0);
        // The input is about 34 dB above the threshold: ducked by about 17 dB, a factor of 7.
        assert!(ducked < free / 4.0, "{ducked} {free}");
        assert!(ducked > free / 12.0, "{ducked} {free}");
    }

    #[test]
    fn the_tail_ends_in_zeros_not_in_subnormal_numbers() {
        let mut reverb = Reverb::new(48_000.0);
        reverb.set(&Settings {
            time: 0.1,
            echo_feedback: 0.5,
            echo_mix: 1.0,
            duck_amount: 10.0,
            ..wet_only()
        });
        reverb.reset();
        reverb.process(1.0, 1.0);
        let mut last = (1.0, 1.0);
        for _ in 0..96_000 {
            last = reverb.process(0.0, 0.0);
            for x in [last.0, last.1] {
                assert!(x == 0.0 || x.abs() >= f32::MIN_POSITIVE, "{x:e}");
            }
        }
        // After 20 times T60, only zeros are left.
        assert!(last.0.abs() < f32::MIN_POSITIVE && last.1.abs() < f32::MIN_POSITIVE);
    }

    #[test]
    fn the_tail_lasts_until_the_reverb_is_90_db_down() {
        let mut reverb = Reverb::new(48_000.0);
        reverb.set(&Settings {
            pre_delay: 100.0,
            time: 2.0,
            bass: 1.5,
            ..Settings::default()
        });
        assert!(close(reverb.tail_seconds().unwrap(), 0.1 + 4.5, 1e-4));
        reverb.set(&Settings {
            pre_delay: 100.0,
            echo_feedback: 0.5,
            time: 2.0,
            bass: 0.5,
            ..Settings::default()
        });
        // 0.5 loses 6 dB per round: 15 rounds of 0.1 s.
        assert!(close(
            reverb.tail_seconds().unwrap(),
            0.1 + 1.495 + 3.0,
            0.01
        ));
        reverb.set(&Settings {
            freeze: true,
            ..Settings::default()
        });
        assert!(reverb.tail_seconds().is_none());
    }

    #[test]
    fn the_mix_keeps_the_power() {
        let mut reverb = Reverb::new(48_000.0);
        reverb.set(&Settings {
            mix: 0.5,
            ..wet_only()
        });
        reverb.reset();
        let (l, _) = reverb.process(1.0, 0.0);
        // Equal power: the dry signal at cos(45°).
        assert!(close(l, core::f32::consts::FRAC_1_SQRT_2, 1e-3), "{l}");
    }
}
