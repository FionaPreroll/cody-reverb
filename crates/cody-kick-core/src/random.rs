//! Cody Kick's randomizer, the shared one of `cody_model::random`: new values for the parameters
//! that aren't locked, each within a range that still makes a kick ([`range`]), so a click on the
//! dice gives a starting point rather than noise. The output level, the bypass, the tuning, the
//! velocity, the last point of the pitch curve and the pitch of the reverse bass are never
//! randomized: the kick stays in its key. The punch is never a sample, which may not be loaded.
//!
//! The locks are saved with the project, as the IDs of the locked parameters.
//!
//! ```
//! use cody_kick_core::i18n::Param;
//! use cody_kick_core::random::{Locks, randomize};
//!
//! let mut locks = Locks::default();
//! locks.set(Param::Wave, true);
//! let preset = randomize("Random", &|param| param.spec().default, &locks, 7);
//! assert_eq!(preset.value(Param::Wave.index()), Some(0.0));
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
        Attack, Bypass, Decay, DecayBend, Hold, Output, PitchStart, Point1Bend, Point1Pitch,
        Point1Time, Point2Bend, Point2Pitch, Point2Time, Point3Bend, Point3Pitch, Point3Time,
        Point4Bend, Point4Pitch, Point4Time, Point5Bend, Point5Pitch, Point5Time, Punch,
        PunchDecay, PunchLevel, PunchTone, ReverseBend, ReverseDuck, ReverseLength, ReverseLevel,
        ReversePitch, Stage1Drive, Stage1HighCut, Stage1LowCut, Stage2Drive, Stage2HighCut,
        Stage2LowCut, Stage3Drive, Stage3HighCut, Stage3LowCut, Stage4Drive, Stage4HighCut,
        Stage4LowCut, Tune, Velocity,
    };
    let spec = param.spec();
    Some(match param {
        Output | Bypass | Tune | Velocity | Point5Pitch | ReversePitch => return None,
        PitchStart => (24.0, 60.0),
        Point1Time => (0.5, 10.0),
        Point2Time => (3.0, 30.0),
        Point3Time => (10.0, 60.0),
        Point4Time => (20.0, 120.0),
        Point5Time => (40.0, 250.0),
        Point1Pitch => (18.0, 40.0),
        Point2Pitch => (10.0, 26.0),
        Point3Pitch => (4.0, 14.0),
        Point4Pitch => (0.0, 6.0),
        Point1Bend | Point2Bend | Point3Bend | Point4Bend | Point5Bend => (-0.2, 0.8),
        Attack => (0.05, 3.0),
        Hold => (20.0, 400.0),
        Decay => (150.0, 1_200.0),
        DecayBend => (-0.5, 0.8),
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
        locks.set(Param::Wave, true);
        let current = |param: Param| match param {
            Param::Wave => 2.0,
            Param::Output => -6.0,
            Param::Tune => 5.0,
            _ => param.spec().default,
        };
        for seed in 0..50 {
            let preset = randomize("R", &current, &locks, seed);
            assert_eq!(preset.value(Param::Wave.index()), Some(2.0));
            assert_eq!(preset.value(Param::Output.index()), Some(-6.0));
            assert_eq!(preset.value(Param::Tune.index()), Some(5.0));
            assert_eq!(preset.value(Param::Point5Pitch.index()), Some(0.0));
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
        locks.set(Param::Decay, true);
        locks.set(Param::Hold, true);
        locks.set(Param::Hold, false);
        assert_eq!(locks.shared().locked(), [Param::Decay.index()]);
        locks.shared_mut().set(Param::Reverse.index(), true);
        assert!(locks.is_locked(Param::Reverse));
        let json = serde_json::to_string(&locks).unwrap();
        assert_eq!(json, r#"["amp_decay","rb_on"]"#);
        let back: Locks = serde_json::from_str(r#"["amp_decay","no_such","rb_on"]"#).unwrap();
        assert_eq!(back, locks);
        let many: Vec<String> = (0..MAX_LOCKS + 10).map(|_| String::from("wave")).collect();
        assert_eq!(Locks::from(many).shared().locked(), [Param::Wave.index()]);
        assert!(serde_json::from_str::<Locks>("{}").is_err());
    }
}
