//! The flanger: a short delay that sweeps with a sine, from [`MIN_DELAY`] up to [`SWEEP`] more at
//! full depth, fed back into itself and mixed with the input, so its notches and peaks move. The
//! right channel's sweep is a quarter of a period ahead of the left's, which spreads it in stereo.

use super::{Effect, Switch};
use crate::dsp::delay::DelayLine;
use crate::dsp::lfo::SineLfo;
use crate::dsp::smooth::{Glide, Smoother};
use crate::dsp::{capacity, samples};
use crate::i18n::Param;
use crate::reverb::SMOOTH_SECONDS;

/// The shortest delay, in seconds.
pub const MIN_DELAY: f32 = 0.000_3;
/// How far the delay sweeps at full depth, in seconds.
pub const SWEEP: f32 = 0.005;
/// The strongest feedback, below 1, so the resonances stay finite.
pub const MAX_FEEDBACK: f32 = 0.95;

/// The settings of the flanger, in the units of its parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Switched on.
    pub on: bool,
    /// The share of the delayed signal, from 0 to 1; at 0.5 the notches are deepest.
    pub mix: f32,
    /// How fast the delay sweeps, in Hz.
    pub rate: f32,
    /// How far the delay sweeps, from 0 to 1.
    pub depth: f32,
    /// How much of the delayed signal feeds back, from −0.95 to 0.95; negative values invert it.
    pub feedback: f32,
}

impl Settings {
    /// The settings from the parameters' values, each clamped to its range.
    #[must_use]
    pub fn from_params(value: &dyn Fn(Param) -> f32) -> Self {
        let get = |param: Param| param.spec().clamp(value(param));
        Self {
            on: get(Param::FlangerOn) >= 0.5,
            mix: get(Param::FlangerMix),
            rate: get(Param::FlangerRate),
            depth: get(Param::FlangerDepth),
            feedback: get(Param::FlangerFeedback),
        }
    }
}

/// The flanger.
#[derive(Debug, Clone, PartialEq)]
pub struct Flanger {
    sample_rate: f32,
    switch: Switch,
    lines: [DelayLine; 2],
    lfos: [SineLfo; 2],
    rate: f32,
    /// The depth glides, as its change moves the delay and bends the pitch.
    depth: Glide,
    feedback: Smoother,
    mix: Smoother,
}

/// A smoother at a value with the time of the effects' settings.
pub(crate) fn smoother(value: f32, sample_rate: f32) -> Smoother {
    let mut smoother = Smoother::new(value);
    smoother.set_time(SMOOTH_SECONDS, sample_rate);
    smoother
}

/// A glide at a value with the time of the effects' settings, for depths, whose change moves a
/// delay.
pub(crate) fn glide(value: f32, sample_rate: f32) -> Glide {
    let mut glide = Glide::new(value);
    glide.set_time(SMOOTH_SECONDS, sample_rate);
    glide
}

impl Flanger {
    /// A flanger that is off, at a sample rate in Hz. It allocates its lines.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let length = capacity(samples(MIN_DELAY + SWEEP, sample_rate)) + 4;
        Self {
            sample_rate,
            switch: Switch::new(sample_rate),
            lines: [DelayLine::new(length), DelayLine::new(length)],
            lfos: [SineLfo::new(0.0), SineLfo::new(0.25)],
            rate: 0.0,
            depth: glide(0.0, sample_rate),
            feedback: smoother(0.0, sample_rate),
            mix: smoother(0.5, sample_rate),
        }
    }

    /// Sets the settings, which it moves to smoothly.
    pub fn set(&mut self, settings: &Settings) {
        let finite = |x: f32, min: f32, max: f32| if x.is_nan() { 0.0 } else { x.clamp(min, max) };
        self.switch.set(settings.on);
        self.rate = finite(settings.rate, 0.0, 20.0);
        self.depth.set_target(finite(settings.depth, 0.0, 1.0));
        self.feedback
            .set_target(finite(settings.feedback, -MAX_FEEDBACK, MAX_FEEDBACK));
        self.mix.set_target(finite(settings.mix, 0.0, 1.0));
    }
}

impl Effect for Flanger {
    fn switch(&mut self) -> &mut Switch {
        &mut self.switch
    }

    fn run(&mut self, left: f32, right: f32) -> (f32, f32) {
        let period = 1.0 / self.sample_rate;
        let sweep = self.depth.next_value() * SWEEP;
        let feedback = self.feedback.next_value();
        let mix = self.mix.next_value();
        let mut out = [left, right];
        for ((x, line), lfo) in out.iter_mut().zip(&mut self.lines).zip(&mut self.lfos) {
            let wave = 0.5 + 0.5 * lfo.advance(self.rate, period);
            // Read before the push: a delay of d samples reads d − 1 back.
            let delay = samples(MIN_DELAY + sweep * wave, self.sample_rate) - 1.0;
            let delayed = line.read(delay);
            line.push(*x + feedback * delayed);
            *x += mix * (delayed - *x);
        }
        let [left, right] = out;
        (left, right)
    }

    fn clear(&mut self) {
        for line in &mut self.lines {
            line.clear();
        }
        self.depth.snap();
        self.feedback.snap();
        self.mix.snap();
    }

    fn idle(&mut self, left: f32, right: f32) {
        // The loop runs on while off, with its feedback, so switching on only fades in its output.
        self.run(left, right);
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

    use super::{Flanger, Settings};
    use crate::effects::Effect;

    fn settings(depth: f32, feedback: f32) -> Settings {
        Settings {
            on: true,
            mix: 0.5,
            rate: 0.5,
            depth,
            feedback,
        }
    }

    /// The level of a tone through the flanger, after it settled.
    fn level(flanger: &mut Flanger, frequency: f32, rate: f32) -> f32 {
        let tone = |n: u32| {
            let t = n as f32 / rate;
            (2.0 * core::f32::consts::PI * frequency * t).sin()
        };
        let samples = (0.1 * rate) as u32;
        (0..samples)
            .map(|n| flanger.process(tone(n), tone(n)).0.abs())
            .skip((samples / 2) as usize)
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_fixed_delay_notches_at_the_same_frequency_at_every_rate() {
        // Without depth, the delay is 0.3 ms: the first notch, of the mix of 0.5, at 1667 Hz.
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut flanger = Flanger::new(rate);
            flanger.set(&settings(0.0, 0.0));
            flanger.reset();
            let notch = level(&mut flanger, 1_666.7, rate);
            flanger.reset();
            let peak = level(&mut flanger, 3_333.3, rate);
            assert!(notch < 0.05, "{notch} at {rate}");
            assert!(peak > 0.95, "{peak} at {rate}");
        }
    }

    #[test]
    fn feedback_deepens_and_sweeps_move_and_values_are_clamped() {
        let rate = 48_000.0;
        let mut flanger = Flanger::new(rate);
        flanger.set(&settings(0.0, 0.9));
        flanger.reset();
        // With feedback, the peak between the notches rises above the input.
        assert!(level(&mut flanger, 3_333.3, rate) > 1.5);
        flanger.set(&Settings {
            rate: f32::NAN,
            ..settings(f32::NAN, 7.0)
        });
        flanger.reset();
        assert!(level(&mut flanger, 1_000.0, rate).is_finite());
        flanger.set(&settings(1.0, -0.5));
        flanger.reset();
        assert!(level(&mut flanger, 1_000.0, rate) < 2.0);
    }
}
