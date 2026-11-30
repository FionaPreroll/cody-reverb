//! The four effects of the chain: degrade, flanger, chorus and distortion. Each has its own mix and
//! its own switch, which fades over [`FADE_SECONDS`]; once faded out, an effect passes the signal
//! through untouched, costs nothing, and starts empty when switched on again.

pub mod chorus;
pub mod degrade;
pub mod distortion;
pub mod flanger;

use crate::gain::{Ramp, ramp_samples};

/// How long switching an effect on or off fades, in seconds.
pub const FADE_SECONDS: f32 = crate::gain::RAMP_SECONDS;

/// The switch of an effect: a fade from its input to its output and back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Switch {
    fade: Ramp,
}

impl Switch {
    /// A switch that is off, at a sample rate in Hz.
    #[must_use]
    pub fn new(sample_rate: f32) -> Self {
        Self {
            fade: Ramp::new(0.0, ramp_samples(sample_rate)),
        }
    }

    /// Switches on or off, with a fade.
    pub fn set(&mut self, on: bool) {
        self.fade.set_target(if on { 1.0 } else { 0.0 });
    }

    /// Whether the switch is off and done fading, so the effect can rest.
    #[must_use]
    pub fn is_off(&self) -> bool {
        self.fade.value() <= 0.0 && self.fade.target() <= 0.0
    }

    /// Ends the fade.
    pub fn finish(&mut self) {
        self.fade.finish();
    }

    /// The share of the effect's output for the next sample, from 0 to 1.
    pub fn next_value(&mut self) -> f32 {
        self.fade.next_value()
    }
}

/// What the effects have in common: their own processing, their state, and their switch, behind
/// which [`Effect::process`] runs them.
pub trait Effect {
    /// The effect's switch.
    fn switch(&mut self) -> &mut Switch;

    /// The effect's own processing of one stereo sample, with its mix.
    fn run(&mut self, left: f32, right: f32) -> (f32, f32);

    /// Empties the effect's state and ends its smoothing.
    fn clear(&mut self);

    /// Takes in a stereo sample while the effect is off, e.g. into its delay lines, so it has the
    /// recent signal when it is switched on, instead of starting with silence, which would click
    /// once the delayed signal arrives. Nothing by default.
    fn idle(&mut self, _left: f32, _right: f32) {}

    /// Processes one stereo sample behind the switch: the input while off, a fade while
    /// switching, and a clear once it is off.
    fn process(&mut self, left: f32, right: f32) -> (f32, f32) {
        if self.switch().is_off() {
            self.idle(left, right);
            return (left, right);
        }
        let share = self.switch().next_value();
        let (out_left, out_right) = self.run(left, right);
        if self.switch().is_off() {
            self.clear();
        }
        (
            left + share * (out_left - left),
            right + share * (out_right - right),
        )
    }

    /// Empties the effect and ends its fades, e.g. when playback starts again.
    fn reset(&mut self) {
        self.switch().finish();
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::{Effect, Switch};

    /// An effect that adds 1 and counts its clears.
    struct Add {
        switch: Switch,
        clears: u32,
    }

    impl Effect for Add {
        fn switch(&mut self) -> &mut Switch {
            &mut self.switch
        }
        fn run(&mut self, left: f32, right: f32) -> (f32, f32) {
            (left + 1.0, right + 1.0)
        }
        fn clear(&mut self) {
            self.clears += 1;
        }
    }

    #[test]
    #[allow(clippy::float_cmp, reason = "exact sums of quarters")]
    fn a_switch_fades_and_rests() {
        let mut add = Add {
            switch: Switch::new(200.0), // 4 samples per fade
            clears: 0,
        };
        assert!(add.switch.is_off());
        // Off: the input, untouched.
        assert_eq!(add.process(1.0, 1.0), (1.0, 1.0));
        add.switch.set(true);
        assert!(!add.switch.is_off());
        let fading: Vec<f32> = (0..5).map(|_| add.process(1.0, 1.0).0).collect();
        assert_eq!(fading, [1.25, 1.5, 1.75, 2.0, 2.0]);
        add.switch.set(false);
        for _ in 0..4 {
            add.process(1.0, 1.0);
        }
        assert!(add.switch.is_off());
        assert_eq!(add.clears, 1);
        add.switch.set(true);
        add.reset();
        assert_eq!(add.clears, 2);
        assert_eq!(add.process(1.0, 1.0), (2.0, 2.0));
    }
}
