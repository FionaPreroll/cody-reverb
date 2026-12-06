//! Cody Kick's randomizer, the shared one of `cody_model::random`: new values for the parameters
//! and the curves that aren't locked, each within a range that still makes a kick ([`range`],
//! [`curve`]), so a click on the dice gives a starting point rather than noise. The output level,
//! the bypass, the tuning, the velocity, the pitch of the pitch curve's last point and that of
//! the reverse bass are never randomized: the kick stays in its key. The punch is never a sample,
//! which may not be loaded.
//!
//! The locks are saved with the project, as the IDs of the locked parameters and curves.
//!
//! ```
//! use cody_kick_core::i18n::Param;
//! use cody_kick_core::params::Shape;
//! use cody_kick_core::random::{Locks, randomize};
//!
//! let mut locks = Locks::default();
//! locks.set(Param::Wave, true);
//! locks.set_curve(Shape::Level, true);
//! let level = Shape::Level.spec().default_curve();
//! let preset = randomize(
//!     "Random",
//!     &|param| param.spec().default,
//!     &|shape| shape.spec().default_curve(),
//!     &locks,
//!     7,
//! );
//! assert_eq!(preset.value(Param::Wave.index()), Some(0.0));
//! assert_eq!(preset.curve(Shape::Level.index()), Some(&level));
//! ```

use cody_dsp::curve::{Curve, Point};
use cody_dsp::lfo::Rng;
use cody_model::preset::Preset;
pub use cody_model::random::{MAX_LOCKS, SWITCH_ON};
use serde::{Deserialize, Serialize};

use crate::i18n::Param;
use crate::model::MODEL;
use crate::params::Shape;

/// The parameters that the randomizer leaves alone, saved as their IDs.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "Vec<String>", into = "Vec<String>")]
pub struct Locks(cody_model::random::Locks);

impl From<Vec<String>> for Locks {
    /// The locks of saved IDs: unknown ones are left out, as is anything past [`MAX_LOCKS`].
    fn from(ids: Vec<String>) -> Self {
        Self(cody_model::random::Locks::from_ids(MODEL, &ids))
    }
}

impl From<Locks> for Vec<String> {
    fn from(locks: Locks) -> Self {
        locks.0.ids(MODEL)
    }
}

impl Locks {
    /// Whether a parameter is locked.
    #[must_use]
    pub fn is_locked(&self, param: Param) -> bool {
        self.0.is_locked(param.index())
    }

    /// Locks or unlocks a parameter.
    pub fn set(&mut self, param: Param, locked: bool) {
        self.0.set(param.index(), locked);
    }

    /// Whether a curve is locked.
    #[must_use]
    pub fn is_curve_locked(&self, shape: Shape) -> bool {
        self.0.is_locked(Param::ALL.len() + shape.index())
    }

    /// Locks or unlocks a curve; its index among the locks follows the parameters.
    pub fn set_curve(&mut self, shape: Shape, locked: bool) {
        self.0.set(Param::ALL.len() + shape.index(), locked);
    }

    /// The locks as the shared code knows them, by the parameters' indices.
    #[must_use]
    pub fn shared(&self) -> &cody_model::random::Locks {
        &self.0
    }

    /// The locks as the shared code knows them, to change, e.g. from the window.
    pub fn shared_mut(&mut self) -> &mut cody_model::random::Locks {
        &mut self.0
    }
}

/// The range a parameter is randomized within, in its units, or None if it never is.
#[must_use]
pub fn range(param: Param) -> Option<(f32, f32)> {
    use Param::{
        Bypass, Output, Punch, PunchDecay, PunchLevel, PunchTone, ReverseBend, ReverseDuck,
        ReverseLength, ReverseLevel, ReversePitch, Stage1Drive, Stage1HighCut, Stage1LowCut,
        Stage2Drive, Stage2HighCut, Stage2LowCut, Stage3Drive, Stage3HighCut, Stage3LowCut,
        Stage4Drive, Stage4HighCut, Stage4LowCut, Tune, Velocity,
    };
    let spec = param.spec();
    Some(match param {
        Output | Bypass | Tune | Velocity | ReversePitch => return None,
        // Click or noise.
        Punch => (0.0, 1.0),
        PunchLevel => (0.1, 0.8),
        PunchDecay => (3.0, 40.0),
        PunchTone => (1_000.0, 8_000.0),
        Stage1Drive | Stage2Drive | Stage3Drive | Stage4Drive => (6.0, 30.0),
        Stage1LowCut | Stage2LowCut | Stage3LowCut | Stage4LowCut => (20.0, 300.0),
        Stage1HighCut | Stage2HighCut | Stage3HighCut | Stage4HighCut => (3_000.0, 20_000.0),
        ReverseLevel => (0.3, 0.9),
        ReverseLength => (0.25, 0.6),
        ReverseBend => (-0.9, 0.3),
        ReverseDuck => (0.5, 1.0),
        _ => (spec.min, spec.max),
    })
}

/// The ranges a random pitch curve draws its five points' times from, in milliseconds, each on a
/// logarithmic scale.
const PITCH_TIMES: [(f32, f32); 5] = [
    (0.5, 10.0),
    (3.0, 30.0),
    (10.0, 60.0),
    (20.0, 120.0),
    (40.0, 250.0),
];

/// The ranges a random pitch curve draws its first four points' pitches from, in semitones above
/// the tail; the last is the tail's, 0.
const PITCHES: [(f32, f32); 4] = [(18.0, 40.0), (10.0, 26.0), (4.0, 14.0), (0.0, 6.0)];

/// A share from 0 to 1 from the generator.
fn unit(rng: &mut Rng) -> f32 {
    f32::midpoint(rng.next_bipolar(), 1.0)
}

/// A value from a range, on a linear or a logarithmic scale.
fn draw(rng: &mut Rng, (low, high): (f32, f32), logarithmic: bool) -> f32 {
    let share = unit(rng);
    if logarithmic {
        low * (high / low).powf(share)
    } else {
        low + (high - low) * share
    }
}

/// A random curve that still makes a kick: a pitch from 24 to 60 semitones above the tail through
/// five points that fall into it, or a level with an attack of up to 3 ms, a hold of 20 to 400 ms
/// and a decay of 150 to 1200 ms.
#[must_use]
pub fn curve(shape: Shape, rng: &mut Rng) -> Curve {
    match shape {
        Shape::Pitch => {
            let start = draw(rng, (24.0, 60.0), false);
            let mut points = [Point {
                seconds: 0.0,
                value: 0.0,
                bend: 0.0,
            }; 5];
            for (index, (point, times)) in points.iter_mut().zip(PITCH_TIMES).enumerate() {
                point.seconds = draw(rng, times, true) / 1_000.0;
                point.value = PITCHES
                    .get(index)
                    .map_or(0.0, |pitches| draw(rng, *pitches, false));
                point.bend = draw(rng, (-0.2, 0.8), false);
            }
            Curve::new(start, &points)
        }
        Shape::Level => {
            let attack = draw(rng, (0.05, 3.0), true);
            let hold = draw(rng, (20.0, 400.0), false);
            let decay = draw(rng, (150.0, 1_200.0), true);
            let bend = draw(rng, (-0.5, 0.8), false);
            Curve::new(
                0.0,
                &[
                    Point {
                        seconds: attack / 1_000.0,
                        value: 1.0,
                        bend: 0.0,
                    },
                    Point {
                        seconds: hold / 1_000.0,
                        value: 1.0,
                        bend: 0.0,
                    },
                    Point {
                        seconds: decay / 1_000.0,
                        value: 0.0,
                        bend,
                    },
                ],
            )
        }
    }
}

/// A preset with random values for the parameters and curves that aren't locked, and the current
/// ones for the others, from a seed, e.g. the time.
#[must_use]
pub fn randomize(
    name: &str,
    current: &dyn Fn(Param) -> f32,
    current_curve: &dyn Fn(Shape) -> Curve,
    locks: &Locks,
    seed: u32,
) -> Preset {
    cody_model::random::randomize_with_curves(
        MODEL,
        name,
        &|index| Param::from_index(index).map_or(0.0, current),
        &|index| {
            Shape::ALL
                .get(index)
                .map(|shape| current_curve(*shape))
                .unwrap_or_default()
        },
        &locks.0,
        seed,
    )
}

#[cfg(test)]
mod tests {
    use cody_dsp::curve::Curve;
    use cody_dsp::lfo::Rng;

    use super::{Locks, MAX_LOCKS, curve, randomize, range};
    use crate::i18n::Param;
    use crate::params::Shape;

    fn default_curve(shape: Shape) -> Curve {
        shape.spec().default_curve()
    }

    #[test]
    fn locked_and_level_parameters_keep_their_values() {
        let mut locks = Locks::default();
        locks.set(Param::Wave, true);
        let current = |param: Param| match param {
            Param::Wave => 2.0,
            Param::Output => -6.0,
            Param::Tune => 5.0,
            _ => param.spec().default,
        };
        for seed in 0..50 {
            let preset = randomize("R", &current, &default_curve, &locks, seed);
            assert_eq!(preset.value(Param::Wave.index()), Some(2.0));
            assert_eq!(preset.value(Param::Output.index()), Some(-6.0));
            assert_eq!(preset.value(Param::Tune.index()), Some(5.0));
            // The tail stays in the key.
            let pitch = preset.curve(Shape::Pitch.index()).unwrap();
            assert_eq!(pitch.points().last().map(|point| point.value), Some(0.0));
            // Never a sample.
            assert!(preset.value(Param::Punch.index()) <= Some(1.0));
            for param in Param::ALL {
                if let (Some((low, high)), Some(value)) =
                    (range(param), preset.value(param.index()))
                {
                    let free = !locks.is_locked(param);
                    assert!(
                        !free || (low - 1e-3..=high + 1e-3).contains(&value),
                        "{param:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn locks_save_as_ids_and_read_with_care() {
        let mut locks = Locks::default();
        locks.set(Param::PunchDecay, true);
        locks.set(Param::Velocity, true);
        locks.set(Param::Velocity, false);
        assert_eq!(locks.shared().locked(), [Param::PunchDecay.index()]);
        locks.shared_mut().set(Param::Reverse.index(), true);
        assert!(locks.is_locked(Param::Reverse));
        locks.set_curve(Shape::Pitch, true);
        assert!(locks.is_curve_locked(Shape::Pitch) && !locks.is_curve_locked(Shape::Level));
        let json = serde_json::to_string(&locks).unwrap();
        assert_eq!(json, r#"["punch_decay","rb_on","pitch"]"#);
        let back: Locks =
            serde_json::from_str(r#"["punch_decay","no_such","rb_on","pitch"]"#).unwrap();
        assert_eq!(back, locks);
        let many: Vec<String> = (0..MAX_LOCKS + 10).map(|_| String::from("wave")).collect();
        assert_eq!(Locks::from(many).shared().locked(), [Param::Wave.index()]);
        assert!(serde_json::from_str::<Locks>("{}").is_err());
    }

    #[test]
    fn random_curves_make_kicks_within_their_specs() {
        let mut rng = Rng::new(9);
        for _ in 0..50 {
            for shape in Shape::ALL {
                let drawn = curve(shape, &mut rng);
                let spec = shape.spec();
                assert_eq!(spec.clamp(&drawn), drawn, "{shape:?}");
            }
            let pitch = curve(Shape::Pitch, &mut rng);
            assert!((24.0..=60.0).contains(&pitch.start));
            let level = curve(Shape::Level, &mut rng);
            assert!((0.17..=1.61).contains(&level.length()));
        }
        // A locked curve keeps the current one; the others are drawn.
        let mut locks = Locks::default();
        locks.set_curve(Shape::Pitch, true);
        let current = |param: Param| param.spec().default;
        let preset = randomize("R", &current, &default_curve, &locks, 3);
        assert_eq!(
            preset.curve(Shape::Pitch.index()),
            Some(&default_curve(Shape::Pitch))
        );
        assert_ne!(
            preset.curve(Shape::Level.index()),
            Some(&default_curve(Shape::Level))
        );
    }
}
