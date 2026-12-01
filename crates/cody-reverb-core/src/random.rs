//! The randomizer: new values for the parameters that aren't locked, each within a range that
//! still sounds like a reverb, so a click on the dice gives a starting point rather than noise.
//! The levels, the bypass and the freeze are never randomized.
//!
//! The locks are saved with the project, as the IDs of the locked parameters.
//!
//! ```
//! use cody_reverb_core::i18n::Param;
//! use cody_reverb_core::random::{Locks, randomize};
//!
//! let mut locks = Locks::default();
//! locks.set(Param::Time, true);
//! let preset = randomize("Random", &|param| param.spec().default, &locks, 7);
//! assert_eq!(preset.value(Param::Time), Param::Time.spec().default);
//! ```

use serde::{Deserialize, Serialize};

use crate::dsp::lfo::Rng;
use crate::i18n::Param;
use crate::params::Scale;
use crate::preset::{Preset, in_presets};

/// The share of the effects and EQs that a randomizing switches on.
pub const SWITCH_ON: f32 = 0.25;

/// The most IDs read from saved locks.
pub const MAX_LOCKS: usize = 256;

/// The parameters that the randomizer leaves alone.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "Vec<String>", into = "Vec<String>")]
pub struct Locks {
    locked: Vec<Param>,
}

impl From<Vec<String>> for Locks {
    /// The locks of saved IDs: unknown ones are left out, as is anything past [`MAX_LOCKS`].
    fn from(ids: Vec<String>) -> Self {
        let mut locks = Self::default();
        for id in ids.iter().take(MAX_LOCKS) {
            if let Some(param) = Param::from_id(id) {
                locks.set(param, true);
            }
        }
        locks
    }
}

impl From<Locks> for Vec<String> {
    fn from(locks: Locks) -> Self {
        locks
            .locked
            .iter()
            .map(|param| param.spec().id.to_owned())
            .collect()
    }
}

impl Locks {
    /// Whether a parameter is locked.
    #[must_use]
    pub fn is_locked(&self, param: Param) -> bool {
        self.locked.contains(&param)
    }

    /// Locks or unlocks a parameter.
    pub fn set(&mut self, param: Param, locked: bool) {
        self.locked.retain(|p| *p != param);
        if locked {
            self.locked.push(param);
        }
    }

    /// The locked parameters, in the order they were locked.
    #[must_use]
    pub fn locked(&self) -> &[Param] {
        &self.locked
    }
}

/// The range a parameter is randomized within, in its units, or None if it never is.
#[must_use]
pub fn range(param: Param) -> Option<(f32, f32)> {
    use Param::{
        Bypass, DegradeBits, DegradeRate, DistortionDrive, DistortionHighCut, DistortionLowCut,
        DryWet, DuckAmount, EchoFeedback, EchoMix, FlangerFeedback, Freeze, Mix, ModDepth, Output,
        PostBass, PostHighCut, PostLowCut, PostTreble, PreBass, PreDelay, PreHighCut, PreLowCut,
        PreTreble, Time, WetGain,
    };
    let spec = param.spec();
    Some(match param {
        Output | Bypass | Freeze | DryWet | WetGain => return None,
        Mix => (0.15, 0.6),
        Time => (0.3, 8.0),
        PreDelay => (0.0, 150.0),
        EchoFeedback => (0.0, 0.6),
        EchoMix => (0.0, 0.5),
        DuckAmount => (0.0, 12.0),
        ModDepth => (0.0, 1.5),
        DegradeRate => (2_000.0, 24_000.0),
        DegradeBits => (4.0, 16.0),
        FlangerFeedback => (-0.7, 0.7),
        DistortionDrive => (0.0, 24.0),
        DistortionLowCut | PreLowCut | PostLowCut => (20.0, 300.0),
        DistortionHighCut | PreHighCut | PostHighCut => (3_000.0, 20_000.0),
        PreBass | PostBass | PreTreble | PostTreble => (-9.0, 9.0),
        _ => (spec.min, spec.max),
    })
}

/// A share from 0 to 1 from the generator.
fn unit(rng: &mut Rng) -> f32 {
    f32::midpoint(rng.next_bipolar(), 1.0)
}

/// A preset with random values for the parameters that aren't locked, and the current values for
/// the others, from a seed, e.g. the time.
#[must_use]
pub fn randomize(name: &str, current: &dyn Fn(Param) -> f32, locks: &Locks, seed: u32) -> Preset {
    let mut rng = Rng::new(seed.max(1));
    let mut values = [0.0_f32; Param::ALL.len()];
    for (slot, param) in values.iter_mut().zip(Param::ALL) {
        // Every parameter draws, so a lock doesn't change the others' values for a seed.
        let draw = unit(&mut rng);
        let spec = param.spec();
        *slot = match range(param) {
            Some(_) if spec.unit == crate::params::Unit::Toggle => {
                if draw < SWITCH_ON {
                    1.0
                } else {
                    0.0
                }
            }
            Some((low, high)) if !locks.is_locked(param) && in_presets(param) => {
                if spec.scale == Scale::Logarithmic {
                    low * (high / low).powf(draw)
                } else if spec.unit == crate::params::Unit::Order {
                    (draw * spec.max).round()
                } else {
                    low + (high - low) * draw
                }
            }
            _ => current(param),
        };
        if locks.is_locked(param) {
            *slot = current(param);
        }
    }
    Preset::capture(name, &|param| {
        Param::ALL
            .iter()
            .zip(values)
            .find(|(p, _)| **p == param)
            .map_or(param.spec().default, |(_, value)| value)
    })
}

#[cfg(test)]
mod tests {
    use super::{Locks, MAX_LOCKS, randomize, range};
    use crate::i18n::Param;

    #[test]
    fn locked_and_level_parameters_keep_their_values() {
        let mut locks = Locks::default();
        locks.set(Param::Size, true);
        locks.set(Param::FlangerOn, true);
        let current = |param: Param| match param {
            Param::Size => 0.9,
            Param::Output => -6.0,
            _ => param.spec().default,
        };
        for seed in 0..50 {
            let preset = randomize("R", &current, &locks, seed);
            assert!((preset.value(Param::Size) - 0.9).abs() < f32::EPSILON);
            assert!((preset.value(Param::Output) + 6.0).abs() < f32::EPSILON);
            assert!(preset.value(Param::FlangerOn).abs() < f32::EPSILON);
            assert!(preset.value(Param::Freeze).abs() < f32::EPSILON);
            for param in Param::ALL {
                if let Some((low, high)) = range(param) {
                    let value = preset.value(param);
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
    fn seeds_give_different_values_and_the_same_seed_the_same() {
        let locks = Locks::default();
        let current = |param: Param| param.spec().default;
        let a = randomize("R", &current, &locks, 1);
        let b = randomize("R", &current, &locks, 2);
        assert_ne!(a, b);
        assert_eq!(a, randomize("R", &current, &locks, 1));
        // Over many seeds, some effects are switched on and some off.
        let ons: usize = (0..100)
            .map(|seed| {
                let p = randomize("R", &current, &locks, seed);
                usize::from(p.value(Param::ChorusOn) > 0.5)
            })
            .sum();
        assert!((10..50).contains(&ons), "{ons}");
    }

    #[test]
    fn locks_save_as_ids_and_read_with_care() {
        let mut locks = Locks::default();
        locks.set(Param::Time, true);
        locks.set(Param::Mix, true);
        locks.set(Param::Time, true);
        locks.set(Param::Mix, false);
        assert_eq!(locks.locked(), [Param::Time]);
        let json = serde_json::to_string(&locks).unwrap();
        assert_eq!(json, r#"["rev_time"]"#);
        let back: Locks = serde_json::from_str(r#"["rev_time","no_such","rev_size"]"#).unwrap();
        assert!(back.is_locked(Param::Time) && back.is_locked(Param::Size));
        assert_eq!(back.locked().len(), 2);
        let many: Vec<String> = (0..MAX_LOCKS + 10)
            .map(|_| String::from("rev_mix"))
            .collect();
        assert_eq!(Locks::from(many).locked(), [Param::Mix]);
        assert!(serde_json::from_str::<Locks>("{}").is_err());
    }
}
