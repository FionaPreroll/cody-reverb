//! Degrade: a lower sample rate and fewer bits. The signal is held for the length of a sample of
//! the rate set, in Hz, without a filter, so it aliases as old samplers do, and rounded to the
//! levels of the bits set.
//!
//! The rate is set in Hz, but what folds back depends on the host's rate: above it, the images of
//! the held samples fall beyond its Nyquist frequency. So degrade sounds a little brighter at
//! 192 kHz than at 44.1 kHz, the one part of the plugin that does.

use super::{Effect, Switch};
use crate::dsp::smooth::Smoother;
use crate::i18n::Param;

/// The settings of the degrade, in the units of its parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Switched on.
    pub on: bool,
    /// The share of the degraded signal, from 0 to 1.
    pub mix: f32,
    /// The sample rate it holds the signal at, in Hz.
    pub rate: f32,
    /// The bits it rounds the signal to, from 2 to 24.
    pub bits: f32,
}

impl Settings {
    /// The settings from the parameters' values, each clamped to its range.
    #[must_use]
    pub fn from_params(value: &dyn Fn(Param) -> f32) -> Self {
        let get = |param: Param| param.spec().clamp(value(param));
        Self {
            on: get(Param::DegradeOn) >= 0.5,
            mix: get(Param::DegradeMix),
            rate: get(Param::DegradeRate),
            bits: get(Param::DegradeBits),
        }
    }
}

/// The degrade.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Degrade {
    sample_rate: f32,
    switch: Switch,
    mix: Smoother,
    /// How far the current held sample has come, from 0 to 1, and its step per sample.
    phase: f32,
    step: f32,
    /// The number of levels on each side of 0.
    levels: f32,
    held: (f32, f32),
}

impl Degrade {
    /// A degrade that is off, at a sample rate in Hz.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let mut mix = Smoother::new(1.0);
        mix.set_time(crate::reverb::SMOOTH_SECONDS, sample_rate);
        Self {
            sample_rate,
            switch: Switch::new(sample_rate),
            mix,
            phase: 1.0,
            step: 1.0,
            levels: 128.0,
            held: (0.0, 0.0),
        }
    }

    /// Sets the settings, which it moves to smoothly, or at once where a step can't click.
    pub fn set(&mut self, settings: &Settings) {
        self.switch.set(settings.on);
        self.mix.set_target(settings.mix.clamp(0.0, 1.0));
        let step = settings.rate / self.sample_rate;
        self.step = if step.is_finite() {
            step.clamp(1e-4, 1.0)
        } else {
            1.0
        };
        let bits = if settings.bits.is_nan() {
            24.0
        } else {
            settings.bits.clamp(2.0, 24.0)
        };
        self.levels = (bits - 1.0).exp2();
    }
}

impl Effect for Degrade {
    fn switch(&mut self) -> &mut Switch {
        &mut self.switch
    }

    fn run(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.phase += self.step;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            let round = |x: f32| (x * self.levels).round() / self.levels;
            self.held = (round(left), round(right));
        }
        let mix = self.mix.next_value();
        (
            left + mix * (self.held.0 - left),
            right + mix * (self.held.1 - right),
        )
    }

    fn clear(&mut self) {
        self.phase = 1.0;
        self.held = (0.0, 0.0);
        self.mix.snap();
    }
}

#[cfg(test)]
mod tests {
    use super::{Degrade, Settings};
    use crate::effects::Effect;

    fn on(rate: f32, bits: f32) -> Settings {
        Settings {
            on: true,
            mix: 1.0,
            rate,
            bits,
        }
    }

    #[test]
    fn it_holds_at_the_rate_set_and_rounds_to_the_bits() {
        let mut degrade = Degrade::new(48_000.0);
        degrade.set(&on(12_000.0, 3.0));
        degrade.reset();
        // At a quarter of the rate, each value is held for four samples, rounded to 3 bits:
        // steps of a quarter.
        let out: Vec<f32> = (0..8_u8)
            .map(|n| degrade.process(f32::from(n) / 10.0, 0.0).0)
            .collect();
        assert_eq!(out, [0.0, 0.0, 0.0, 0.25, 0.25, 0.25, 0.25, 0.75]);
    }

    #[test]
    fn off_and_full_resolution_leave_the_signal() {
        let mut degrade = Degrade::new(48_000.0);
        degrade.set(&on(96_000.0, 24.0));
        degrade.reset();
        for x in [0.123_f32, -0.5, 0.75] {
            let (l, r) = degrade.process(x, -x);
            assert!((l - x).abs() < 1e-6 && (r + x).abs() < 1e-6);
        }
        degrade.set(&Settings {
            on: false,
            ..on(1_000.0, 2.0)
        });
        degrade.reset();
        assert_eq!(degrade.process(0.3, 0.2), (0.3, 0.2));
        // Odd values don't break it.
        degrade.set(&on(f32::NAN, f32::NAN));
        degrade.reset();
        assert!(degrade.process(0.3, 0.2).0.is_finite());
        // Switched off, it fades out and then rests, empty.
        degrade.set(&on(1_000.0, 2.0));
        degrade.reset();
        degrade.process(1.0, 1.0);
        degrade.set(&Settings {
            on: false,
            ..on(1_000.0, 2.0)
        });
        for _ in 0..2_000 {
            degrade.process(0.0, 0.0);
        }
        assert_eq!(degrade.process(0.25, 0.25), (0.25, 0.25));
    }
}
