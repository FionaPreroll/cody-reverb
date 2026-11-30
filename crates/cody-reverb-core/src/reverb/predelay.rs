//! The pre-delay of the reverb, with echoes: a stereo delay of up to [`MAX_SECONDS`] whose output
//! can feed back into it, darkened, thinned and softly saturated in the loop.
//!
//! The delay has no lookahead: the time set is the time it takes. A new time doesn't move the read
//! position, which would shift the pitch, but cross-fades over [`FADE_SECONDS`] from the old one
//! to the new one.

use crate::dsp::delay::DelayLine;
use crate::dsp::filter::OnePole;
use crate::dsp::{capacity, samples};

/// The longest pre-delay, in seconds.
pub const MAX_SECONDS: f32 = 1.0;
/// How long a change of the time cross-fades, in seconds.
pub const FADE_SECONDS: f32 = 0.03;
/// The highest feedback, below 1, so the echoes always die away.
pub const MAX_FEEDBACK: f32 = 0.95;
/// The lowpass in the feedback loop, in Hz: each echo is a little darker than the one before.
pub const LOOP_LOWPASS: f32 = 8_000.0;
/// The highpass in the feedback loop, in Hz: each echo is a little thinner than the one before.
pub const LOOP_HIGHPASS: f32 = 100.0;

/// One channel's delay line and the filters of its loop.
#[derive(Debug, Clone, PartialEq)]
struct Channel {
    line: DelayLine,
    lowpass: OnePole,
    highpass: OnePole,
}

impl Channel {
    fn new(sample_rate: f32) -> Self {
        Self {
            line: DelayLine::new(capacity(samples(MAX_SECONDS, sample_rate)) + 4),
            lowpass: OnePole::new(LOOP_LOWPASS, sample_rate),
            highpass: OnePole::new(LOOP_HIGHPASS, sample_rate),
        }
    }

    /// The output at two delays, cross-faded, and the input pushed with the feedback.
    fn process(&mut self, x: f32, from: f32, to: f32, fade: f32, feedback: f32) -> f32 {
        // Read before the push: a delay of d samples reads d − 1 back.
        let old = self.line.read(from - 1.0);
        let new = self.line.read(to - 1.0);
        let out = old + (new - old) * fade;
        let looped = self.highpass.highpass(self.lowpass.lowpass(out));
        self.line.push(x + feedback * looped.tanh());
        out
    }

    fn reset(&mut self) {
        self.line.clear();
        self.lowpass.reset();
        self.highpass.reset();
    }
}

/// The stereo pre-delay with echoes.
#[derive(Debug, Clone, PartialEq)]
pub struct PreDelay {
    sample_rate: f32,
    left: Channel,
    right: Channel,
    /// The delay faded from, in samples.
    from: f32,
    /// The delay faded to, in samples.
    to: f32,
    /// The delay to fade to next, once the current fade is over.
    target: f32,
    /// How far the fade from `from` to `to` has come, from 0 to 1.
    fade: f32,
    fade_step: f32,
    feedback: f32,
}

impl PreDelay {
    /// A pre-delay of 0 s without feedback, at a sample rate in Hz. It allocates its lines.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            left: Channel::new(sample_rate),
            right: Channel::new(sample_rate),
            from: 0.0,
            to: 0.0,
            target: 0.0,
            fade: 1.0,
            fade_step: 1.0 / samples(FADE_SECONDS, sample_rate).max(1.0),
            feedback: 0.0,
        }
    }

    /// Sets the delay in seconds, from 0 to [`MAX_SECONDS`], and the feedback, from 0 to
    /// [`MAX_FEEDBACK`].
    pub fn set(&mut self, seconds: f32, feedback: f32) {
        let seconds = if seconds.is_nan() {
            0.0
        } else {
            seconds.clamp(0.0, MAX_SECONDS)
        };
        self.target = samples(seconds, self.sample_rate);
        self.feedback = if feedback.is_nan() {
            0.0
        } else {
            feedback.clamp(0.0, MAX_FEEDBACK)
        };
    }

    /// Processes one stereo sample and returns the delayed signal, with its echoes.
    pub fn process(&mut self, left: f32, right: f32) -> (f32, f32) {
        if self.fade >= 1.0 && (self.target - self.to).abs() > f32::EPSILON {
            self.from = self.to;
            self.to = self.target;
            self.fade = 0.0;
        }
        let (from, to, fade, feedback) = (self.from, self.to, self.fade, self.feedback);
        let out = (
            self.left.process(left, from, to, fade, feedback),
            self.right.process(right, from, to, fade, feedback),
        );
        self.fade = (self.fade + self.fade_step).min(1.0);
        out
    }

    /// Empties the lines and ends a fade, e.g. when the host starts playback again.
    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.from = self.target;
        self.to = self.target;
        self.fade = 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_FEEDBACK, PreDelay};

    /// The index of the first sample whose magnitude exceeds a threshold.
    fn first_above(signal: &[f32], threshold: f32) -> Option<usize> {
        signal.iter().position(|x| x.abs() > threshold)
    }

    fn impulse_response(delay: &mut PreDelay, length: usize) -> Vec<f32> {
        (0..length)
            .map(|n| {
                let x = if n == 0 { 1.0 } else { 0.0 };
                delay.process(x, -x).0
            })
            .collect()
    }

    #[test]
    fn the_time_set_is_the_time_it_takes() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut delay = PreDelay::new(rate);
            delay.set(0.01, 0.0);
            delay.reset();
            let response = impulse_response(&mut delay, 4_000);
            let expected = (0.01 * rate).round();
            #[expect(clippy::cast_precision_loss, reason = "a test index")]
            let found = first_above(&response, 0.5).unwrap() as f32;
            assert!((found - expected).abs() <= 1.0, "{found} at {rate}");
        }
    }

    #[test]
    fn feedback_repeats_and_dies_away() {
        let mut delay = PreDelay::new(48_000.0);
        delay.set(0.005, 2.0);
        delay.reset();
        let response = impulse_response(&mut delay, 48_000);
        let echo = response[480..720]
            .iter()
            .fold(0.0_f32, |m, x| m.max(x.abs()));
        assert!(echo > 0.2 && echo < MAX_FEEDBACK);
        let tail = response[40_000..]
            .iter()
            .fold(0.0_f32, |m, x| m.max(x.abs()));
        assert!(tail < 1e-3);
    }

    #[test]
    fn a_new_time_cross_fades() {
        let mut delay = PreDelay::new(1_000.0);
        delay.set(0.0, 0.0);
        delay.reset();
        // Fill the whole line, so every delay reads the same constant.
        for _ in 0..1_100 {
            delay.process(1.0, 1.0);
        }
        delay.set(0.5, f32::NAN);
        // A constant input stays constant while the read position fades.
        for _ in 0..20 {
            let (l, r) = delay.process(1.0, 1.0);
            assert!((l - 1.0).abs() < 1e-5 && (r - 1.0).abs() < 1e-5);
        }
        delay.set(f32::NAN, 0.0);
        assert!(delay.process(1.0, 1.0).0.is_finite());
    }
}
