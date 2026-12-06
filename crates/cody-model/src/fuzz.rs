//! The checks of the fuzz targets that all plugins share, compiled with `--cfg fuzzing`, which
//! cargo fuzz sets, for the tests, and with the feature `fuzz`, which the plugins' cores turn on
//! for their smoke tests. Each core calls them from its own entry points with its [`Model`], see
//! `fuzz/README.md`.

use crate::curve::{self, SavedCurves};
use crate::model::Model;
use crate::preset::{MAX_NAME, Preset};
use crate::random::{Locks, MAX_LOCKS};

/// The text of a preset file, as bytes.
///
/// Checks beyond not crashing: a preset that is read has a name of at most [`MAX_NAME`]
/// characters without control characters, every value in its parameter's range, and its JSON
/// reads back as the same preset.
///
/// # Panics
///
/// If one of these checks fails, which is what the fuzz target looks for.
pub fn preset_file(model: &dyn Model, data: &[u8]) {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(preset) = Preset::from_json(model, text) else {
        return;
    };
    assert!(preset.name().chars().count() <= MAX_NAME);
    assert!(!preset.name().chars().any(char::is_control));
    let values =
        (0..model.count()).filter_map(|index| Some((model.spec(index)?, preset.value(index)?)));
    let mut count = 0;
    for (spec, value) in values {
        assert!(
            (spec.min..=spec.max).contains(&value),
            "{}: {value}",
            spec.id
        );
        count += 1;
    }
    assert_eq!(count, model.count());
    assert_eq!(preset.curves().len(), model.curves().len());
    for (spec, curve) in model.curves().iter().zip(preset.curves()) {
        assert_eq!(&spec.clamp(curve), curve, "{}", spec.id);
    }
    assert_eq!(Preset::from_json(model, &preset.to_json(model)), Ok(preset));
}

/// Locks read from saved IDs.
///
/// Checks beyond not crashing: they name each parameter at most once, at most [`MAX_LOCKS`] of
/// them, and save and read back as the same locks.
///
/// # Panics
///
/// If one of these checks fails, which is what the fuzz target looks for.
pub fn locks(model: &dyn Model, locks: &Locks) {
    let locked = locks.locked();
    assert!(locked.len() <= MAX_LOCKS.min(model.count() + model.curves().len()));
    for (i, index) in locked.iter().enumerate() {
        assert!(!locked.iter().skip(i + 1).any(|other| other == index));
    }
    assert_eq!(&Locks::from_ids(model, &locks.ids(model)), locks);
}

/// The JSON of the curves in a plugin's saved state.
///
/// Checks beyond not crashing: curves that are read are one for each of the model's specs, each
/// within its spec, and save and read back as the same curves.
///
/// # Panics
///
/// If one of these checks fails, which is what the fuzz target looks for.
pub fn saved_curves(model: &dyn Model, data: &[u8]) {
    let Ok(saved) = serde_json::from_slice::<SavedCurves>(data) else {
        return;
    };
    let specs = model.curves();
    let curves = curve::read(specs, &saved);
    assert_eq!(curves.len(), specs.len());
    for (spec, curve) in specs.iter().zip(&curves) {
        assert_eq!(&spec.clamp(curve), curve, "{}", spec.id);
    }
    let json = serde_json::to_vec(&curve::save(specs, &curves)).unwrap_or_default();
    let back = serde_json::from_slice::<SavedCurves>(&json).unwrap_or_default();
    assert_eq!(curve::read(specs, &back), curves);
}

#[cfg(test)]
mod tests {
    use crate::model::tests::MODEL;
    use crate::random::Locks;

    #[test]
    fn preset_file_smoke_test() {
        let inputs: [&[u8]; 7] = [
            b"",
            b"\xff\xfe",
            b"{}",
            br#"{"format":"test-preset","version":2}"#,
            br#"{"format":"test-preset","version":1,"name":"\u0000x","values":{"time":1e39,"level":-1e39,"x":0}}"#,
            br#"{"format":"test-preset","version":7,"values":{}}"#,
            br#"{"format":"test-preset","version":2,"curves":{"pitch":{"start":1e39,"points":[[1e9,-5,2],[0,0,0]]},"level":{"start":0,"points":[]}}}"#,
        ];
        for input in inputs {
            super::preset_file(MODEL, input);
        }
    }

    #[test]
    fn saved_curves_smoke_test() {
        let inputs: [&[u8]; 5] = [
            b"",
            b"[]",
            b"{}",
            br#"{"pitch":{"start":1e39,"points":[[1e9,-5,2],[-1,0,0]]},"level":{"start":3,"points":[]},"x":{"start":0,"points":[]}}"#,
            br#"{"level":{"start":0,"points":[[0.001,1,0],[0.5,1,0.5]]}}"#,
        ];
        for input in inputs {
            super::saved_curves(MODEL, input);
        }
    }

    #[test]
    fn locks_smoke_test() {
        let ids = ["time", "time", "nothing", "shape", "pitch"].map(String::from);
        super::locks(MODEL, &Locks::from_ids(MODEL, &ids));
        super::locks(MODEL, &Locks::default());
    }
}
