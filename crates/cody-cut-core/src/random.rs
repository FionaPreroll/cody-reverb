//! Cody Cut's randomizer, the shared one of `cody_model::random`: new values for the parameters
//! that aren't locked, each within a range that still cuts musically ([`range`]), so a click on
//! the dice gives a starting point rather than noise. The levels, the mix, the bypass and the
//! switch of the cutting are never randomized.
//!
//! The locks are saved with the project, as the IDs of the locked parameters.
//!
//! ```
//! use cody_cut_core::i18n::Param;
//! use cody_cut_core::random::{Locks, randomize};
//!
//! let mut locks = Locks::default();
//! locks.set(Param::Style, true);
//! let preset = randomize("Random", &|param| param.spec().default, &locks, 7);
//! assert_eq!(preset.value(Param::Style.index()), Some(0.0));
//! ```

use cody_model::preset::Preset;
pub use cody_model::random::{MAX_LOCKS, SWITCH_ON};
use serde::{Deserialize, Serialize};

use crate::i18n::Param;
use crate::model::MODEL;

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
        Accel, Bypass, Crush, CrushBits, CrushRate, Cutting, Density, Fade, Filter, Gate, Mix,
        Output, Pitch, Reverse, RollChance, Sensitivity, Snap, SnapRange, TapeStop,
    };
    let spec = param.spec();
    Some(match param {
        Output | Bypass | Mix | Cutting | Snap => return None,
        Density => (0.3, 1.0),
        RollChance => (0.0, 0.8),
        Accel => (0.6, 0.9),
        Fade => (1.0, 6.0),
        SnapRange => (5.0, 30.0),
        Sensitivity => (0.3, 0.7),
        Reverse | Pitch | Gate | Filter => (0.0, 0.4),
        TapeStop => (0.0, 0.2),
        Crush => (0.0, 0.3),
        CrushBits => (3.0, 12.0),
        CrushRate => (2_000.0, 16_000.0),
        _ => (spec.min, spec.max),
    })
}

/// A preset with random values for the parameters that aren't locked, and the current values for
/// the others, from a seed, e.g. the time.
#[must_use]
pub fn randomize(name: &str, current: &dyn Fn(Param) -> f32, locks: &Locks, seed: u32) -> Preset {
    cody_model::random::randomize(
        MODEL,
        name,
        &|index| Param::from_index(index).map_or(0.0, current),
        &locks.0,
        seed,
    )
}

#[cfg(test)]
mod tests {
    use super::{Locks, MAX_LOCKS, randomize, range};
    use crate::i18n::Param;

    #[test]
    fn locked_and_level_parameters_keep_their_values() {
        let mut locks = Locks::default();
        locks.set(Param::Style, true);
        let current = |param: Param| match param {
            Param::Style => 2.0,
            Param::Output => -6.0,
            _ => param.spec().default,
        };
        for seed in 0..50 {
            let preset = randomize("R", &current, &locks, seed);
            assert_eq!(preset.value(Param::Style.index()), Some(2.0));
            assert_eq!(preset.value(Param::Output.index()), Some(-6.0));
            assert_eq!(preset.value(Param::Cutting.index()), Some(1.0));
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
            // Whole numbers stay whole.
            for param in [Param::Repeats, Param::Seed, Param::Grid] {
                let value = preset.value(param.index()).unwrap();
                assert!((value - value.round()).abs() < f32::EPSILON);
            }
        }
    }

    #[test]
    fn locks_save_as_ids_and_read_with_care() {
        let mut locks = Locks::default();
        locks.set(Param::Density, true);
        locks.set(Param::Chaos, true);
        locks.set(Param::Chaos, false);
        assert_eq!(locks.shared().locked(), [Param::Density.index()]);
        locks.shared_mut().set(Param::Seed.index(), true);
        assert!(locks.is_locked(Param::Seed));
        let json = serde_json::to_string(&locks).unwrap();
        assert_eq!(json, r#"["density","seed"]"#);
        let back: Locks = serde_json::from_str(r#"["density","no_such","seed"]"#).unwrap();
        assert_eq!(back, locks);
        let many: Vec<String> = (0..MAX_LOCKS + 10).map(|_| String::from("mix")).collect();
        assert_eq!(Locks::from(many).shared().locked(), [Param::Mix.index()]);
        assert!(serde_json::from_str::<Locks>("{}").is_err());
    }
}
