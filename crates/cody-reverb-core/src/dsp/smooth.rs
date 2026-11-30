//! A one-pole smoother, which moves a value exponentially toward its target, e.g. a parameter
//! that the host changes in steps.
//!
//! ```
//! use cody_reverb_core::dsp::smooth::Smoother;
//!
//! let mut size = Smoother::new(0.0);
//! size.set_time(0.1, 1_000.0); // reaches 63 % of a change in 0.1 s at 1000 updates per second
//! size.set_target(1.0);
//! for _ in 0..100 {
//!     size.next_value();
//! }
//! assert!((size.value() - 0.632).abs() < 0.01);
//! ```

/// A value that moves toward its target by the same share in each update.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Smoother {
    value: f32,
    target: f32,
    /// The share of the distance to the target that remains after one update.
    keep: f32,
}

impl Smoother {
    /// A smoother that rests at `value` and follows changes at once until its time is set.
    #[must_use]
    pub fn new(value: f32) -> Self {
        Self {
            value,
            target: value,
            keep: 0.0,
        }
    }

    /// Sets the time constant in seconds, the time to reach 63 % of a change, for a number of
    /// updates per second, e.g. the sample rate.
    pub fn set_time(&mut self, seconds: f32, updates_per_second: f32) {
        let updates = seconds * updates_per_second;
        self.keep = if updates > 0.0 && updates.is_finite() {
            (-1.0 / updates).exp()
        } else {
            0.0
        };
    }

    /// Sets the value to move toward.
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Jumps to the target, e.g. when playback starts again.
    pub fn snap(&mut self) {
        self.value = self.target;
    }

    /// The current value.
    #[must_use]
    pub fn value(&self) -> f32 {
        self.value
    }

    /// The value it moves toward.
    #[must_use]
    pub fn target(&self) -> f32 {
        self.target
    }

    /// Moves one update on and returns the new value.
    pub fn next_value(&mut self) -> f32 {
        // The distance flushes, so the value arrives at its target, e.g. at 0, instead of
        // creeping on through the subnormal numbers.
        self.value = self.target + super::flush((self.value - self.target) * self.keep);
        self.value
    }
}

/// Two smoothers in series, for values whose speed of change is heard, e.g. a delay's length,
/// whose change bends the pitch: the change starts and ends without a kink, so a jump glides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glide {
    first: Smoother,
    second: Smoother,
}

impl Glide {
    /// A glide that rests at `value` and follows changes at once until its time is set.
    #[must_use]
    pub fn new(value: f32) -> Self {
        Self {
            first: Smoother::new(value),
            second: Smoother::new(value),
        }
    }

    /// Sets the time constant of each of the two smoothers, in seconds, for a number of updates
    /// per second.
    pub fn set_time(&mut self, seconds: f32, updates_per_second: f32) {
        self.first.set_time(seconds, updates_per_second);
        self.second.set_time(seconds, updates_per_second);
    }

    /// Sets the value to glide to.
    pub fn set_target(&mut self, target: f32) {
        self.first.set_target(target);
    }

    /// The value glided to.
    #[must_use]
    pub fn target(&self) -> f32 {
        self.first.target()
    }

    /// Jumps to the target.
    pub fn snap(&mut self) {
        self.first.snap();
        self.second.set_target(self.first.value());
        self.second.snap();
    }

    /// The current value.
    #[must_use]
    pub fn value(&self) -> f32 {
        self.second.value()
    }

    /// Moves one update on and returns the new value.
    pub fn next_value(&mut self) -> f32 {
        let first = self.first.next_value();
        self.second.set_target(first);
        self.second.next_value()
    }
}

#[cfg(test)]
mod tests {
    use super::{Glide, Smoother};

    #[test]
    fn a_glide_starts_without_a_kink() {
        let mut glide = Glide::new(0.0);
        glide.set_time(0.01, 1_000.0);
        glide.set_target(1.0);
        let steps: Vec<f32> = (0..3).map(|_| glide.next_value()).collect();
        // The second step is larger than the first: the speed rises from 0.
        assert!(
            steps[0] > 0.0 && steps[1] - steps[0] > steps[0],
            "{steps:?}"
        );
        for _ in 0..1_000 {
            glide.next_value();
        }
        assert!((glide.value() - 1.0).abs() < 1e-3);
        assert!((glide.target() - 1.0).abs() < f32::EPSILON);
        glide.set_target(-2.0);
        glide.snap();
        assert!((glide.value() + 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn without_a_time_it_follows_at_once() {
        let mut smoother = Smoother::new(1.0);
        smoother.set_target(3.0);
        assert!((smoother.target() - 3.0).abs() < f32::EPSILON);
        assert!((smoother.next_value() - 3.0).abs() < f32::EPSILON);
        smoother.set_time(0.0, 48_000.0);
        smoother.set_target(-1.0);
        assert!((smoother.next_value() + 1.0).abs() < f32::EPSILON);
        smoother.set_time(f32::INFINITY, 48_000.0);
        smoother.set_target(2.0);
        assert!((smoother.next_value() - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn it_approaches_and_snaps() {
        let mut smoother = Smoother::new(0.0);
        smoother.set_time(0.01, 48_000.0);
        smoother.set_target(1.0);
        for _ in 0..4_800 {
            smoother.next_value();
        }
        assert!((smoother.value() - 1.0).abs() < 1e-3);
        smoother.set_target(5.0);
        smoother.snap();
        assert!((smoother.value() - 5.0).abs() < f32::EPSILON);
    }
}
