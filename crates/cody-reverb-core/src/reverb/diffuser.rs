//! The input diffuser of the reverb: four Schroeder allpasses per channel in series, which smear
//! each transient into a dense cloud of echoes before it enters the feedback delay network. Their
//! gain, set by the diffusion, decides how fast the echo density grows.

use crate::dsp::delay::{AllpassReader, DelayLine};
use crate::dsp::{capacity, samples};
use crate::gain::Ramp;

/// The lengths of the allpasses at size 1, in seconds, for the left and the right channel: no two
/// in a simple ratio, so their echoes don't line up.
const LENGTHS: [[f32; 4]; 2] = [
    [0.004_1, 0.006_7, 0.009_3, 0.012_9],
    [0.004_5, 0.007_3, 0.010_1, 0.013_7],
];

/// The highest allpass gain, at a diffusion of 1.
pub const MAX_GAIN: f32 = 0.75;

/// The factor on the allpass lengths for a size factor of the network: the square root, so the
/// early diffusion stays short in large rooms.
#[must_use]
pub fn length_factor(size: f32) -> f32 {
    size.max(0.0).sqrt()
}

/// The largest factor [`length_factor`] gives for the plugin's sizes, which the lines are made for.
const MAX_LENGTH_FACTOR: f32 = 1.6;

/// One allpass: `w = x − g·d`, `y = d + g·w`, with `d` the line's output. The line is read
/// through an allpass too, as the cubic interpolation would lower the highest frequencies in each
/// round through the loop.
#[derive(Debug, Clone, PartialEq)]
struct Allpass {
    line: DelayLine,
    reader: AllpassReader,
    /// The length at size 1, in seconds.
    length: f32,
}

impl Allpass {
    fn process(&mut self, x: f32, length: f32, gain: f32) -> f32 {
        let delayed = self.reader.read(&self.line, length - 1.0);
        let w = x - gain * delayed;
        self.line.push(w);
        delayed + gain * w
    }
}

/// The stereo diffuser.
#[derive(Debug, Clone, PartialEq)]
pub struct Diffuser {
    sample_rate: f32,
    channels: [[Allpass; 4]; 2],
    /// The allpasses' gain, which moves linearly to a new value: steps of it would sound like a
    /// zipper.
    gain: Ramp,
}

impl Diffuser {
    /// A diffuser without diffusion, at a sample rate in Hz. It allocates its lines.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        let make = |length: f32| Allpass {
            line: DelayLine::new(capacity(samples(length * MAX_LENGTH_FACTOR, sample_rate)) + 4),
            reader: AllpassReader::default(),
            length,
        };
        Self {
            sample_rate,
            channels: LENGTHS.map(|lengths| lengths.map(make)),
            gain: Ramp::new(0.0, 1),
        }
    }

    /// Sets how many samples a change of the diffusion takes, e.g. the time between two of its
    /// updates; 1 at first.
    pub fn set_ramp(&mut self, samples: u16) {
        self.gain.set_length(samples);
    }

    /// Sets the diffusion, from 0 (none) to 1 (an allpass gain of [`MAX_GAIN`]).
    pub fn set_diffusion(&mut self, diffusion: f32) {
        let diffusion = if diffusion.is_nan() {
            0.0
        } else {
            diffusion.clamp(0.0, 1.0)
        };
        self.gain.set_target(MAX_GAIN * diffusion);
    }

    /// Processes one stereo sample, with the allpass lengths of a size factor of the network.
    pub fn process(&mut self, left: f32, right: f32, size: f32) -> (f32, f32) {
        let factor = length_factor(size).min(MAX_LENGTH_FACTOR) * self.sample_rate;
        let gain = self.gain.next_value();
        let [left_stages, right_stages] = &mut self.channels;
        let run = |stages: &mut [Allpass; 4], x: f32| {
            stages
                .iter_mut()
                .fold(x, |x, stage| stage.process(x, stage.length * factor, gain))
        };
        (run(left_stages, left), run(right_stages, right))
    }

    /// Empties the lines.
    pub fn reset(&mut self) {
        for stage in self.channels.iter_mut().flatten() {
            stage.line.clear();
            stage.reader.reset();
        }
        self.gain.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::{Diffuser, length_factor};

    fn energy(signal: &[f32]) -> f32 {
        signal.iter().map(|x| x * x).sum()
    }

    /// The left channel's response to an impulse.
    fn response(diffuser: &mut Diffuser, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|n| {
                let x = if n == 0 { 1.0 } else { 0.0 };
                diffuser.process(x, x, 1.0).0
            })
            .collect()
    }

    #[test]
    fn without_diffusion_it_only_delays() {
        let mut diffuser = Diffuser::new(48_000.0);
        diffuser.set_diffusion(0.0);
        let out = response(&mut diffuser, 4_800);
        let nonzero = out.iter().filter(|x| x.abs() > 1e-6).count();
        // The interpolation of the fractional lengths smears the impulse over a few samples, no more.
        assert!(nonzero <= 16, "{nonzero}");
    }

    #[test]
    fn diffusion_spreads_the_impulse_and_keeps_its_energy() {
        let mut diffuser = Diffuser::new(48_000.0);
        diffuser.set_diffusion(1.0);
        let out = response(&mut diffuser, 48_000);
        let nonzero = out.iter().filter(|x| x.abs() > 1e-4).count();
        assert!(nonzero > 200, "{nonzero}");
        // Allpasses pass every frequency at 0 dB, so the energy stays the same.
        assert!((energy(&out) - 1.0).abs() < 0.01, "{}", energy(&out));
        diffuser.reset();
        diffuser.set_diffusion(f32::NAN);
        assert!(diffuser.process(0.0, 0.0, 1.0).0.abs() < f32::EPSILON);
    }

    #[test]
    fn lengths_follow_the_square_root_of_the_size() {
        assert!((length_factor(4.0) - 2.0).abs() < 1e-6);
        assert!(length_factor(-1.0).abs() < 1e-6);
    }
}
