//! The randomizer: new values for the parameters that aren't locked, each within the range its
//! plugin gives ([`Model::random_range`]), so a click on the dice gives a starting point rather
//! than noise. Parameters without a range are never randomized, e.g. levels and the bypass.
//!
//! The locks are saved with the project, as the IDs of the locked parameters and curves.

use cody_dsp::curve::Curve;
use cody_dsp::lfo::Rng;

use crate::model::{Model, id_of, index_of};
use crate::preset::Preset;
use crate::spec::{Scale, Unit};

/// The share of the switches with a range that a randomizing switches on, e.g. of effects.
pub const SWITCH_ON: f32 = 0.25;

/// The most IDs read from saved locks.
pub const MAX_LOCKS: usize = 256;

/// The parameters that the randomizer leaves alone, by their indices, and the curves, past them, see
/// [`crate::model::index_of`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Locks {
    locked: Vec<usize>,
}

impl Locks {
    /// The locks of saved IDs: unknown ones are left out, as is anything past [`MAX_LOCKS`].
    #[must_use]
    pub fn from_ids(model: &dyn Model, ids: &[String]) -> Self {
        let mut locks = Self::default();
        for id in ids.iter().take(MAX_LOCKS) {
            if let Some(index) = index_of(model, id) {
                locks.set(index, true);
            }
        }
        locks
    }

    /// The IDs of the locked parameters, to save, in the order they were locked.
    #[must_use]
    pub fn ids(&self, model: &dyn Model) -> Vec<String> {
        self.locked
            .iter()
            .filter_map(|index| id_of(model, *index).map(str::to_owned))
            .collect()
    }

    /// Whether the parameter at an index is locked.
    #[must_use]
    pub fn is_locked(&self, index: usize) -> bool {
        self.locked.contains(&index)
    }

    /// Locks or unlocks the parameter at an index.
    pub fn set(&mut self, index: usize, locked: bool) {
        self.locked.retain(|i| *i != index);
        if locked {
            self.locked.push(index);
        }
    }

    /// The indices of the locked parameters, in the order they were locked.
    #[must_use]
    pub fn locked(&self) -> &[usize] {
        &self.locked
    }
}

/// A share from 0 to 1 from the generator.
fn unit(rng: &mut Rng) -> f32 {
    f32::midpoint(rng.next_bipolar(), 1.0)
}

/// A preset with random values for the parameters that aren't locked, and the current values for
/// the others, by their indices, from a seed, e.g. the time.
///
/// Every parameter draws, so a lock doesn't change the others' values for a seed. A switch with a
/// range is on with the chance [`SWITCH_ON`]; a logarithmic range draws even ratios; choices draw
/// whole numbers.
#[must_use]
pub fn randomize(
    model: &dyn Model,
    name: &str,
    current: &dyn Fn(usize) -> f32,
    locks: &Locks,
    seed: u32,
) -> Preset {
    randomize_with_curves(
        model,
        name,
        current,
        &|index| {
            model
                .curves()
                .get(index)
                .map(crate::curve::CurveSpec::default_curve)
                .unwrap_or_default()
        },
        locks,
        seed,
    )
}

/// [`randomize`] for a plugin with curves: after the parameters, the curves that aren't locked
/// are drawn ([`Model::random_curve`]), and the others are the current ones, by their indices.
/// Every curve draws, as every parameter does.
#[must_use]
pub fn randomize_with_curves(
    model: &dyn Model,
    name: &str,
    current: &dyn Fn(usize) -> f32,
    current_curve: &dyn Fn(usize) -> Curve,
    locks: &Locks,
    seed: u32,
) -> Preset {
    let mut rng = Rng::new(seed.max(1));
    let values: Vec<f32> = (0..model.count())
        .filter_map(|index| {
            let draw = unit(&mut rng);
            Some((index, model.spec(index)?, draw))
        })
        .map(|(index, spec, draw)| {
            if locks.is_locked(index) {
                return current(index);
            }
            match model.random_range(index) {
                Some(_) if spec.unit == Unit::Toggle => {
                    if draw < SWITCH_ON {
                        1.0
                    } else {
                        0.0
                    }
                }
                Some((low, high)) if model.in_presets(index) => {
                    if spec.scale == Scale::Logarithmic {
                        low * (high / low).powf(draw)
                    } else if matches!(spec.unit, Unit::Choice(_) | Unit::Count) {
                        (low + (high - low) * draw).round()
                    } else {
                        low + (high - low) * draw
                    }
                }
                _ => current(index),
            }
        })
        .collect();
    let curves: Vec<Curve> = (0..model.curves().len())
        .map(|index| {
            let drawn = model.random_curve(index, &mut rng);
            match drawn {
                Some(curve) if !locks.is_locked(model.count() + index) => curve,
                _ => current_curve(index),
            }
        })
        .collect();
    Preset::capture(model, name, &|index| {
        values.get(index).copied().unwrap_or_default()
    })
    .with_curves(model, &|index| {
        curves.get(index).copied().unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use cody_dsp::curve::Curve;

    use super::{Locks, MAX_LOCKS, randomize, randomize_with_curves};
    use crate::curve::CurveSpec;
    use crate::curve::tests::SPECS;
    use crate::model::Model;
    use crate::model::tests::{
        BYPASS, LEVEL, LEVEL_CURVE, MODEL, ON, PITCH, SHAPE_INDEX, TIME, TestModel,
    };

    fn current(index: usize) -> f32 {
        match index {
            LEVEL => -6.0,
            TIME => 1.0,
            _ => TestModel.spec(index).map_or(0.0, |spec| spec.default),
        }
    }

    #[test]
    fn locked_and_level_parameters_keep_their_values() {
        let mut locks = Locks::default();
        locks.set(ON, true);
        for seed in 0..50 {
            let preset = randomize(MODEL, "R", &current, &locks, seed);
            assert_eq!(preset.value(LEVEL), Some(-6.0));
            assert_eq!(preset.value(ON), Some(0.0));
            assert_eq!(preset.value(BYPASS), Some(0.0));
            let time = preset.value(TIME).unwrap();
            assert!((0.3 - 1e-3..=8.0 + 1e-3).contains(&time), "{time}");
            let shape = preset.value(SHAPE_INDEX).unwrap();
            assert!((shape - shape.round()).abs() < f32::EPSILON, "{shape}");
        }
        locks.set(TIME, true);
        assert_eq!(
            randomize(MODEL, "R", &current, &locks, 3).value(TIME),
            Some(1.0)
        );
    }

    #[test]
    fn seeds_give_different_values_and_the_same_seed_the_same() {
        let locks = Locks::default();
        let a = randomize(MODEL, "R", &current, &locks, 1);
        let b = randomize(MODEL, "R", &current, &locks, 2);
        assert_ne!(a, b);
        assert_eq!(a, randomize(MODEL, "R", &current, &locks, 1));
        // Over many seeds, the switch is sometimes on and mostly off.
        let ons: usize = (0..100)
            .map(|seed| {
                let p = randomize(MODEL, "R", &current, &locks, seed);
                usize::from(p.value(ON) > Some(0.5))
            })
            .sum();
        assert!((10..50).contains(&ons), "{ons}");
    }

    #[test]
    fn curves_are_drawn_unless_locked() {
        let current_curve = |index: usize| {
            let mut curve = SPECS.get(index).map(CurveSpec::default_curve).unwrap();
            curve.start = 3.0;
            curve
        };
        let mut locks = Locks::default();
        let drawn = randomize_with_curves(MODEL, "R", &current, &current_curve, &locks, 4);
        let pitch = drawn.curve(PITCH).unwrap();
        assert!((24.0..=48.0).contains(&pitch.start), "{}", pitch.start);
        // The model leaves the level alone: it stays the current one, within its spec.
        assert_eq!(drawn.curve(LEVEL_CURVE), Some(&SPECS[1].default_curve()));
        // A locked curve stays, and the parameters draw the same as without the lock.
        let pitch_lock = TestModel.count() + PITCH;
        locks.set(pitch_lock, true);
        assert_eq!(locks.ids(MODEL), ["pitch"]);
        let locked = randomize_with_curves(MODEL, "R", &current, &current_curve, &locks, 4);
        assert!((locked.curve(PITCH).unwrap().start - 3.0).abs() < f32::EPSILON);
        assert_eq!(locked.value(TIME), drawn.value(TIME));
        // Without curves of its own, the randomizer keeps the defaults.
        let plain = randomize(MODEL, "R", &current, &Locks::default(), 4);
        assert_ne!(plain.curve(PITCH), Some(&Curve::default()));
        assert_eq!(plain.curve(LEVEL_CURVE), Some(&SPECS[1].default_curve()));
    }

    #[test]
    fn locks_save_as_ids_and_read_with_care() {
        let mut locks = Locks::default();
        locks.set(TIME, true);
        locks.set(LEVEL, true);
        locks.set(TIME, true);
        locks.set(LEVEL, false);
        assert_eq!(locks.locked(), [TIME]);
        assert_eq!(locks.ids(MODEL), ["time"]);
        let ids = ["time", "no_such", "shape"].map(String::from);
        let back = Locks::from_ids(MODEL, &ids);
        assert!(back.is_locked(TIME) && back.is_locked(SHAPE_INDEX));
        assert_eq!(back.locked().len(), 2);
        let many: Vec<String> = (0..MAX_LOCKS + 10).map(|_| String::from("on")).collect();
        assert_eq!(Locks::from_ids(MODEL, &many).locked(), [ON]);
        // An index past the parameters has no ID.
        let mut odd = Locks::default();
        odd.set(99, true);
        assert_eq!(odd.ids(MODEL), [] as [String; 0]);
    }
}
