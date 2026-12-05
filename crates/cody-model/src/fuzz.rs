//! The checks of the fuzz targets that all plugins share, compiled with `--cfg fuzzing`, which
//! cargo fuzz sets, for the tests, and with the feature `fuzz`, which the plugins' cores turn on
//! for their smoke tests. Each core calls them from its own entry points with its [`Model`], see
//! `fuzz/README.md`.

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
    assert!(locked.len() <= MAX_LOCKS.min(model.count()));
    for (i, index) in locked.iter().enumerate() {
        assert!(!locked.iter().skip(i + 1).any(|other| other == index));
    }
    assert_eq!(&Locks::from_ids(model, &locks.ids(model)), locks);
}

#[cfg(test)]
mod tests {
    use crate::model::tests::MODEL;
    use crate::random::Locks;

    #[test]
    fn preset_file_smoke_test() {
        let inputs: [&[u8]; 6] = [
            b"",
            b"\xff\xfe",
            b"{}",
            br#"{"format":"test-preset","version":2}"#,
            br#"{"format":"test-preset","version":1,"name":"\u0000x","values":{"time":1e39,"level":-1e39,"x":0}}"#,
            br#"{"format":"test-preset","version":7,"values":{}}"#,
        ];
        for input in inputs {
            super::preset_file(MODEL, input);
        }
    }

    #[test]
    fn locks_smoke_test() {
        let ids = ["time", "time", "nothing", "shape"].map(String::from);
        super::locks(MODEL, &Locks::from_ids(MODEL, &ids));
        super::locks(MODEL, &Locks::default());
    }
}
