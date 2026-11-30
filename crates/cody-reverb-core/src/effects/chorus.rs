//! The chorus: three voices per channel, each a delay of 12 to 23 ms that a sine moves by up to
//! the depth, mixed with the input, so the copies drift slightly out of tune with each other. The
//! voices of the right channel have other delays and phases than those of the left, which widens
//! the sound.

use super::flanger::{glide, smoother};
use super::{Effect, Switch};
use crate::dsp::delay::DelayLine;
use crate::dsp::lfo::SineLfo;
use crate::dsp::smooth::{Glide, Smoother};
use crate::dsp::{capacity, samples};
use crate::i18n::Param;

/// The number of voices per channel.
pub const VOICES: usize = 3;
/// The delays of the voices at rest, in seconds, for the left and the right channel.
const DELAYS: [[f32; VOICES]; 2] = [[0.012, 0.017, 0.023], [0.014, 0.019, 0.021]];
/// The phases of the voices' sines, in turns.
const PHASES: [[f32; VOICES]; 2] = [[0.0, 1.0 / 3.0, 2.0 / 3.0], [1.0 / 6.0, 0.5, 5.0 / 6.0]];
/// The deepest modulation, in seconds.
pub const MAX_DEPTH: f32 = 0.010;

/// The settings of the chorus, in the units of its parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Switched on.
    pub on: bool,
    /// The share of the voices, from 0 to 1.
    pub mix: f32,
    /// How fast the voices drift, in Hz.
    pub rate: f32,
    /// How far the voices' delays move, in ms.
    pub depth: f32,
}

impl Settings {
    /// The settings from the parameters' values, each clamped to its range.
    #[must_use]
    pub fn from_params(value: &dyn Fn(Param) -> f32) -> Self {
        let get = |param: Param| param.spec().clamp(value(param));
        Self {
            on: get(Param::ChorusOn) >= 0.5,
            mix: get(Param::ChorusMix),
            rate: get(Param::ChorusRate),
            depth: get(Param::ChorusDepth),
        }
    }
}

/// One voice: its delay at rest and its sine.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Voice {
    delay: f32,
    lfo: SineLfo,
}

/// The chorus.
#[derive(Debug, Clone, PartialEq)]
pub struct Chorus {
    sample_rate: f32,
    switch: Switch,
    lines: [DelayLine; 2],
    voices: [[Voice; VOICES]; 2],
    rate: f32,
    /// The depth glides, as its change moves the delays and bends the pitch.
    depth: Glide,
    mix: Smoother,
}

impl Chorus {
    /// A chorus that is off, at a sample rate in Hz. It allocates its lines.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let length = capacity(samples(0.023 + MAX_DEPTH, sample_rate)) + 4;
        let voices = |channel: usize| {
            core::array::from_fn(|v| Voice {
                delay: DELAYS
                    .get(channel)
                    .and_then(|delays| delays.get(v))
                    .copied()
                    .unwrap_or(0.012),
                lfo: SineLfo::new(
                    PHASES
                        .get(channel)
                        .and_then(|phases| phases.get(v))
                        .copied()
                        .unwrap_or(0.0),
                ),
            })
        };
        Self {
            sample_rate,
            switch: Switch::new(sample_rate),
            lines: [DelayLine::new(length), DelayLine::new(length)],
            voices: [voices(0), voices(1)],
            rate: 0.0,
            depth: glide(0.0, sample_rate),
            mix: smoother(0.5, sample_rate),
        }
    }

    /// Sets the settings, which it moves to smoothly.
    pub fn set(&mut self, settings: &Settings) {
        let finite = |x: f32, min: f32, max: f32| if x.is_nan() { 0.0 } else { x.clamp(min, max) };
        self.switch.set(settings.on);
        self.rate = finite(settings.rate, 0.0, 20.0);
        self.depth
            .set_target(finite(settings.depth / 1_000.0, 0.0, MAX_DEPTH));
        self.mix.set_target(finite(settings.mix, 0.0, 1.0));
    }
}

impl Effect for Chorus {
    fn switch(&mut self) -> &mut Switch {
        &mut self.switch
    }

    fn run(&mut self, left: f32, right: f32) -> (f32, f32) {
        let period = 1.0 / self.sample_rate;
        let (rate, sample_rate) = (self.rate, self.sample_rate);
        let depth = self.depth.next_value();
        let mix = self.mix.next_value();
        let mut out = [left, right];
        for ((x, line), voices) in out.iter_mut().zip(&mut self.lines).zip(&mut self.voices) {
            line.push(*x);
            #[expect(clippy::cast_precision_loss, reason = "a count of 3")]
            let share = 1.0 / VOICES as f32;
            let wet: f32 = voices
                .iter_mut()
                .map(|voice| {
                    let wave = 0.5 + 0.5 * voice.lfo.advance(rate, period);
                    line.read(samples(voice.delay + depth * wave, sample_rate))
                })
                .sum::<f32>()
                * share;
            *x += mix * (wet - *x);
        }
        let [left, right] = out;
        (left, right)
    }

    fn clear(&mut self) {
        for line in &mut self.lines {
            line.clear();
        }
        self.depth.snap();
        self.mix.snap();
    }

    fn idle(&mut self, left: f32, right: f32) {
        for (line, x) in self.lines.iter_mut().zip([left, right]) {
            line.push(x);
        }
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

    use super::{Chorus, Settings};
    use crate::effects::Effect;

    #[test]
    fn the_voices_come_after_their_delays_at_every_rate() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut chorus = Chorus::new(rate);
            chorus.set(&Settings {
                on: true,
                mix: 1.0,
                rate: 1.0,
                depth: 0.0,
            });
            chorus.reset();
            let response: Vec<f32> = (0..4_800 * 4)
                .map(|n| chorus.process(if n == 0 { 1.0 } else { 0.0 }, 0.0).0)
                .collect();
            // Three echoes of a third each, at 12, 17 and 23 ms, spread over the few samples of
            // the interpolation where the delay falls between two.
            for delay in [0.012, 0.017, 0.023] {
                let at = (delay * rate).round() as usize;
                let echo: f32 = response[at - 3..=at + 3].iter().sum();
                assert!((echo - 1.0 / 3.0).abs() < 0.01, "{echo}: {delay} at {rate}");
            }
            let total: f32 = response.iter().sum();
            assert!((total - 1.0).abs() < 1e-3, "{total}");
        }
    }

    #[test]
    fn depth_moves_the_voices_and_odd_values_are_clamped() {
        let rate = 48_000.0;
        let mut chorus = Chorus::new(rate);
        chorus.set(&Settings {
            on: true,
            mix: 0.5,
            rate: 3.0,
            depth: 100.0,
        });
        chorus.reset();
        let mut peak: f32 = 0.0;
        for n in 0..48_000_u32 {
            let x = (n as f32 * 0.05).sin();
            peak = peak.max(chorus.process(x, x).1.abs());
        }
        assert!(peak > 0.5 && peak <= 1.0 + 1e-3, "{peak}");
        chorus.set(&Settings {
            on: true,
            mix: f32::NAN,
            rate: f32::NAN,
            depth: f32::NAN,
        });
        assert!(chorus.process(0.5, 0.5).0.is_finite());
    }
}
