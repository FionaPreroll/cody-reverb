//! Entry points for the fuzz targets in `fuzz/`, compiled with `--cfg fuzzing`, which cargo fuzz
//! sets, and for the tests, which run each of them on a few inputs: a smoke test that needs
//! neither nightly Rust nor cargo-fuzz. See `fuzz/README.md`.

use crate::i18n::Param;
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
pub fn preset_file(data: &[u8]) {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(preset) = Preset::from_json(text) else {
        return;
    };
    assert!(preset.name().chars().count() <= MAX_NAME);
    assert!(!preset.name().chars().any(char::is_control));
    for param in Param::ALL {
        let spec = param.spec();
        let value = preset.value(param);
        assert!(
            (spec.min..=spec.max).contains(&value),
            "{}: {value}",
            spec.id
        );
    }
    assert_eq!(Preset::from_json(&preset.to_json()), Ok(preset));
}

/// The JSON of the randomizer's locks in the plugin's saved state.
///
/// Checks beyond not crashing: locks that are read name each parameter at most once, at most
/// [`MAX_LOCKS`] of them, and write and read back as the same locks.
///
/// # Panics
///
/// If one of these checks fails, which is what the fuzz target looks for.
pub fn saved_locks(data: &[u8]) {
    let Ok(locks) = serde_json::from_slice::<Locks>(data) else {
        return;
    };
    let locked = locks.locked();
    assert!(locked.len() <= MAX_LOCKS.min(Param::ALL.len()));
    for (i, param) in locked.iter().enumerate() {
        assert!(!locked.iter().skip(i + 1).any(|other| other == param));
    }
    let json = serde_json::to_vec(&locks).unwrap_or_default();
    assert_eq!(serde_json::from_slice::<Locks>(&json).ok(), Some(locks));
}

#[cfg(test)]
mod tests {
    use crate::i18n::{Factory, Lang};

    #[test]
    fn preset_file_smoke_test() {
        let factory = crate::factory::preset(Factory::Cathedral, Lang::De).to_json();
        let inputs: [&[u8]; 7] = [
            b"",
            b"\xff\xfe",
            b"{}",
            br#"{"format":"cody-reverb-preset","version":1}"#,
            br#"{"format":"cody-reverb-preset","version":1,"name":"\u0000x","values":{"rev_time":1e39,"rev_mix":-1e39,"x":0}}"#,
            br#"{"format":"cody-reverb-preset","version":7,"values":{}}"#,
            factory.as_bytes(),
        ];
        for input in inputs {
            super::preset_file(input);
        }
    }

    #[test]
    fn saved_locks_smoke_test() {
        let inputs: [&[u8]; 7] = [
            b"",
            b"null",
            b"[]",
            br#"["rev_time","rev_time","nothing"]"#,
            br#"["rev_time","rev_size","fl_on"]"#,
            br#"{"rev_time":true}"#,
            br#"["rev_time",1]"#,
        ];
        for input in inputs {
            super::saved_locks(input);
        }
    }
}
