//! The distortion: a waveshaper from soft (tanh) to hard (clipping), at four times the sample rate,
//! with a highpass before it and a lowpass after it.
//!
//! - **Oversampling:** the signal goes up to four times the rate and back through two doublings by
//!   the halfbands of [`crate::dsp::halfband`], so the harmonics above the Nyquist frequency are
//!   filtered out instead of folding back.
//! - **Antiderivative antialiasing** of the first order (Parker, Zavalishin and Le Bivic, DAFx
//!   2016; Bilbao et al., IEEE SPL 2017): instead of the shape `f(x)`, the difference of its
//!   antiderivative `F` between two samples over their distance, `(F(x) − F(x₋₁)) / (x − x₋₁)`,
//!   which lowers what still folds back by a good deal, at the cost of half a sample's delay.
//! - **Mix:** the dry signal is mixed in at four times the rate too, with the same half-sample
//!   delay, so dry and wet don't comb against each other.
//! - **Folding back:** what still folds back into the band up to 20 kHz stays at least 80 dB below
//!   a tone at 44.1 kHz for a drive up to 24 dB, whatever the hardness, and 70 dB for hard clipping
//!   at 36 dB, which makes almost a square wave of it.
//! - **Level:** the output is lowered by half the drive in dB, so turning the drive up mostly
//!   changes the sound, not the level.

use super::flanger::smoother;
use super::{Effect, Switch};
use crate::dsp::filter::Pass;
use crate::dsp::halfband::{Downsampler, INNER_COEFFICIENTS, INNER_TRANSITION, Upsampler};
use crate::dsp::smooth::Smoother;
use crate::dsp::{capacity, samples};
use crate::eq::{HIGH_CUT_OFF, LOW_CUT_OFF, cut_share};
use crate::gain::{Ramp, db_to_gain};
use crate::i18n::Param;

/// The settings of the distortion, in the units of its parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Switched on.
    pub on: bool,
    /// The share of the distorted signal, from 0 to 1.
    pub mix: f32,
    /// The gain into the shape, in dB.
    pub drive: f32,
    /// From 0, a soft tanh, to 1, hard clipping.
    pub hardness: f32,
    /// The highpass before the shape, in Hz.
    pub low_cut: f32,
    /// The lowpass after the shape, in Hz.
    pub high_cut: f32,
}

impl Settings {
    /// The settings from the parameters' values, each clamped to its range.
    #[must_use]
    pub fn from_params(value: &dyn Fn(Param) -> f32) -> Self {
        let get = |param: Param| param.spec().clamp(value(param));
        Self {
            on: get(Param::DistortionOn) >= 0.5,
            mix: get(Param::DistortionMix),
            drive: get(Param::DistortionDrive),
            hardness: get(Param::DistortionHardness),
            low_cut: get(Param::DistortionLowCut),
            high_cut: get(Param::DistortionHighCut),
        }
    }
}

/// The shape: tanh, clipping, or a blend of both, by the hardness `h`.
#[must_use]
pub fn shape(x: f64, h: f64) -> f64 {
    (1.0 - h) * x.tanh() + h * x.clamp(-1.0, 1.0)
}

/// The antiderivative of [`shape`]: `ln cosh x`, written so it doesn't overflow, and `x²/2`
/// inside the clipping, `|x| − 1/2` outside.
#[must_use]
pub fn antiderivative(x: f64, h: f64) -> f64 {
    let a = x.abs();
    let log_cosh = a + (-2.0 * a).exp().ln_1p() - core::f64::consts::LN_2;
    let clip = if a <= 1.0 { 0.5 * x * x } else { a - 0.5 };
    (1.0 - h) * log_cosh + h * clip
}

/// The first-order antialiased shape between the last input `previous`, with its antiderivative,
/// and the new one.
fn antialiased(x: f64, previous: f64, previous_integral: f64, h: f64) -> (f64, f64) {
    let integral = antiderivative(x, h);
    let difference = x - previous;
    let y = if difference.abs() > 1e-6 {
        (integral - previous_integral) / difference
    } else {
        // Too close for the division: the shape halfway between them.
        shape(f64::midpoint(x, previous), h)
    };
    (y, integral)
}

/// How many times the sample rate the shape runs at.
pub const OVERSAMPLING: f32 = 4.0;

/// One channel's filters and state.
#[derive(Debug, Clone, PartialEq)]
struct Channel {
    /// The doublings from the host's rate up and back down, and those from twice it.
    up: Upsampler,
    up_inner: Upsampler,
    down_inner: Downsampler,
    down: Downsampler,
    low_cut: Pass,
    high_cut: Pass,
    /// The last input of the shape and its antiderivative.
    previous: f64,
    previous_integral: f64,
    /// The last dry sample at four times the rate.
    previous_dry: f32,
}

impl Channel {
    fn new(rate: f32) -> Self {
        Self {
            up: Upsampler::new(),
            up_inner: Upsampler::with(INNER_COEFFICIENTS, INNER_TRANSITION),
            down_inner: Downsampler::with(INNER_COEFFICIENTS, INNER_TRANSITION),
            down: Downsampler::new(),
            low_cut: Pass::highpass(20.0, rate),
            high_cut: Pass::lowpass(20_000.0, rate),
            previous: 0.0,
            previous_integral: 0.0,
            previous_dry: 0.0,
        }
    }

    /// One sample at four times the rate.
    fn shape(&mut self, x: f32, gains: &Gains) -> f32 {
        let cut = x + gains.low_share * (self.low_cut.process(x) - x);
        let driven = f64::from(cut) * f64::from(gains.drive);
        let (y, integral) = antialiased(
            driven,
            self.previous,
            self.previous_integral,
            f64::from(gains.hardness),
        );
        (self.previous, self.previous_integral) = (driven, integral);
        #[expect(clippy::cast_possible_truncation, reason = "the signal is f32")]
        let y = y as f32;
        let wet = (y + gains.high_share * (self.high_cut.process(y) - y)) * gains.level;
        let dry = f32::midpoint(x, self.previous_dry);
        self.previous_dry = x;
        dry + gains.mix * (wet - dry)
    }

    fn process(&mut self, x: f32, gains: &Gains) -> f32 {
        let (first, second) = self.up.process(x);
        let mut twice = [first, second];
        for x in &mut twice {
            let (a, b) = self.up_inner.process(*x);
            let (a, b) = (self.shape(a, gains), self.shape(b, gains));
            *x = self.down_inner.process(a, b);
        }
        let [first, second] = twice;
        self.down.process(first, second)
    }

    fn reset(&mut self) {
        self.up.reset();
        self.up_inner.reset();
        self.down_inner.reset();
        self.down.reset();
        self.low_cut.reset();
        self.high_cut.reset();
        self.previous = 0.0;
        self.previous_integral = 0.0;
        self.previous_dry = 0.0;
    }
}

/// The smoothed values of one sample.
#[derive(Debug, Clone, Copy)]
struct Gains {
    drive: f32,
    level: f32,
    hardness: f32,
    mix: f32,
    /// How much of the low cut's and the high cut's output is heard.
    low_share: f32,
    high_share: f32,
}

/// The distortion.
#[derive(Debug, Clone, PartialEq)]
pub struct Distortion {
    /// [`OVERSAMPLING`] times the host's sample rate.
    rate: f32,
    switch: Switch,
    channels: [Channel; 2],
    drive: Smoother,
    hardness: Smoother,
    mix: Smoother,
    /// The cutoffs as their logarithms, smoothed, and set on the filters every
    /// [`crate::reverb::CONTROL_SECONDS`].
    log_low_cut: Smoother,
    log_high_cut: Smoother,
    /// How much of the cuts' output is heard, ramped between the updates of the cutoffs.
    low_share: Ramp,
    high_share: Ramp,
    control_samples: usize,
    countdown: usize,
}

impl Distortion {
    /// A distortion that is off, at a sample rate in Hz.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let rate = OVERSAMPLING * sample_rate;
        let control_samples =
            capacity(samples(crate::reverb::CONTROL_SECONDS, sample_rate).round());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a count of a few hundred samples"
        )]
        let updates = sample_rate / control_samples as f32;
        Self {
            rate,
            switch: Switch::new(sample_rate),
            channels: [Channel::new(rate), Channel::new(rate)],
            drive: smoother(1.0, sample_rate),
            hardness: smoother(0.0, sample_rate),
            mix: smoother(1.0, sample_rate),
            log_low_cut: smoother(20.0_f32.ln(), updates),
            log_high_cut: smoother(20_000.0_f32.ln(), updates),
            low_share: Ramp::new(0.0, u16::try_from(control_samples).unwrap_or(u16::MAX)),
            high_share: Ramp::new(0.0, u16::try_from(control_samples).unwrap_or(u16::MAX)),
            control_samples,
            countdown: 0,
        }
    }

    /// Sets the settings, which it moves to smoothly.
    pub fn set(&mut self, settings: &Settings) {
        let finite = |x: f32, min: f32, max: f32, default: f32| {
            if x.is_nan() {
                default
            } else {
                x.clamp(min, max)
            }
        };
        self.switch.set(settings.on);
        self.drive
            .set_target(db_to_gain(finite(settings.drive, 0.0, 48.0, 0.0)));
        self.hardness
            .set_target(finite(settings.hardness, 0.0, 1.0, 0.0));
        self.mix.set_target(finite(settings.mix, 0.0, 1.0, 1.0));
        self.log_low_cut
            .set_target(finite(settings.low_cut, 10.0, 20_000.0, 20.0).ln());
        self.log_high_cut
            .set_target(finite(settings.high_cut, 100.0, 20_000.0, 20_000.0).ln());
    }
}

impl Distortion {
    /// Sets the cuts to the next smoothed cutoffs, with how much of them is heard.
    fn update_cuts(&mut self) {
        let low_cut = self.log_low_cut.next_value().exp();
        let high_cut = self.log_high_cut.next_value().exp();
        // At the ends of their ranges the cuts are off, and fade out before, as in the EQs.
        #[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
        let shares = (
            cut_share(f64::from(low_cut), LOW_CUT_OFF, true) as f32,
            cut_share(f64::from(high_cut), HIGH_CUT_OFF, false) as f32,
        );
        for channel in &mut self.channels {
            channel.low_cut.set_cutoff(low_cut, self.rate);
            channel.high_cut.set_cutoff(high_cut, self.rate);
        }
        self.low_share.set_target(shares.0);
        self.high_share.set_target(shares.1);
    }
}

impl Effect for Distortion {
    fn switch(&mut self) -> &mut Switch {
        &mut self.switch
    }

    fn run(&mut self, left: f32, right: f32) -> (f32, f32) {
        if self.countdown == 0 {
            self.update_cuts();
            self.countdown = self.control_samples;
        }
        self.countdown = self.countdown.saturating_sub(1);
        let drive = self.drive.next_value();
        let gains = Gains {
            drive,
            level: 1.0 / drive.sqrt(),
            hardness: self.hardness.next_value(),
            mix: self.mix.next_value(),
            low_share: self.low_share.next_value(),
            high_share: self.high_share.next_value(),
        };
        let [l, r] = &mut self.channels;
        (l.process(left, &gains), r.process(right, &gains))
    }

    fn clear(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        for smoother in [
            &mut self.drive,
            &mut self.hardness,
            &mut self.mix,
            &mut self.log_low_cut,
            &mut self.log_high_cut,
        ] {
            smoother.snap();
        }
        self.update_cuts();
        self.low_share.finish();
        self.high_share.finish();
        self.countdown = self.control_samples;
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "test signals, counts and indices"
    )]

    use super::{Distortion, Settings, antialiased, antiderivative, shape};
    use crate::effects::Effect;

    fn settings(drive: f32, hardness: f32) -> Settings {
        Settings {
            on: true,
            mix: 1.0,
            drive,
            hardness,
            low_cut: 10.0,
            high_cut: 20_000.0,
        }
    }

    #[test]
    fn the_antiderivative_fits_the_shape() {
        for h in [0.0, 0.3, 1.0] {
            for x in [-30.0, -2.0, -1.0, -0.4, 0.0, 0.7, 1.0, 3.0, 400.0] {
                let step = 1e-4;
                let slope =
                    (antiderivative(x + step, h) - antiderivative(x - step, h)) / (2.0 * step);
                assert!((slope - shape(x, h)).abs() < 1e-4, "{x} {h}");
            }
        }
        assert!(antiderivative(0.0, 0.0).abs() < 1e-12);
        // Close inputs take the shape halfway, distant ones the difference quotient.
        let (close, _) = antialiased(0.5, 0.5, antiderivative(0.5, 0.0), 0.0);
        assert!((close - 0.5_f64.tanh()).abs() < 1e-9);
        let (far, _) = antialiased(1.0, 0.0, 0.0, 1.0);
        assert!((far - 0.5).abs() < 1e-9);
    }

    /// What folds back into the audible band, in dB against the tone: the energy of the bins from
    /// 20 Hz to 20 kHz that aren't harmonics of a tone of about 1 kHz, which falls on a bin, as do
    /// its harmonics. Below 20 Hz, the low cut's settling from the tone's start would count.
    fn aliasing_db(distortion: &mut Distortion, rate: f32) -> f32 {
        let n = 65_536;
        let bin = (1_000.0 * n as f32 / rate).round() as usize;
        let signal: Vec<f32> = (0..n + 9_600)
            .map(|i| {
                let phase = 2.0 * core::f32::consts::PI * (bin * i % n) as f32 / n as f32;
                distortion.process(0.5 * phase.sin(), 0.0).0
            })
            .skip(9_600)
            .collect();
        let spectrum = crate::analysis::power_spectrum(&signal);
        let audible = (20_000.0 * n as f32 / rate) as usize;
        let lowest = (20.0 * n as f32 / rate).ceil() as usize;
        let aliases: f64 = spectrum
            .iter()
            .enumerate()
            .take(audible)
            .filter(|(k, _)| *k >= lowest && k % bin != 0)
            .map(|(_, p)| p)
            .sum();
        let tone = spectrum.get(bin).copied().unwrap_or(1.0);
        (10.0 * (aliases.max(1e-30) / tone).log10()) as f32
    }

    #[test]
    fn little_folds_back_into_the_audible_band() {
        // At 44.1 kHz, where the least room is left above 20 kHz: at least 80 dB below the tone
        // up to a drive of 24 dB, whatever the hardness; 70 dB for hard clipping at 36 dB, which
        // makes almost a square wave of it.
        for (drive, hardness, limit) in [(36.0, 0.0, -95.0), (24.0, 1.0, -80.0), (36.0, 1.0, -70.0)]
        {
            let mut distortion = Distortion::new(44_100.0);
            // A low cut at 25 Hz settles quickly from the tone's start; at its lowest, off, it
            // would take seconds, and its settling would count.
            distortion.set(&Settings {
                low_cut: 25.0,
                ..settings(drive, hardness)
            });
            distortion.reset();
            let db = aliasing_db(&mut distortion, 44_100.0);
            assert!(db < limit, "{drive} dB, hardness {hardness}: {db:.1} dB");
        }
    }

    #[test]
    fn soft_drive_keeps_a_quiet_tone_and_off_passes() {
        let rate = 48_000.0;
        let mut distortion = Distortion::new(rate);
        distortion.set(&settings(0.0, 0.0));
        distortion.reset();
        let mut peak: f32 = 0.0;
        for i in 0..9_600_u16 {
            let x = 0.01 * (2.0 * core::f32::consts::PI * 500.0 * f32::from(i) / rate).sin();
            let y = distortion.process(x, x).0;
            if i > 4_800 {
                peak = peak.max(y.abs());
            }
        }
        assert!((peak - 0.01).abs() < 2e-4, "{peak}");
        // Hard and driven, the level stays bounded.
        distortion.set(&Settings {
            low_cut: f32::NAN,
            high_cut: f32::NAN,
            mix: f32::NAN,
            ..settings(36.0, 1.0)
        });
        for _ in 0..4_800 {
            assert!(distortion.process(1.0, -1.0).0.abs() < 1.5);
        }
        distortion.set(&Settings {
            on: false,
            drive: f32::NAN,
            hardness: f32::NAN,
            ..settings(0.0, 0.0)
        });
        distortion.reset();
        assert_eq!(distortion.process(0.5, 0.25), (0.5, 0.25));
    }
}
