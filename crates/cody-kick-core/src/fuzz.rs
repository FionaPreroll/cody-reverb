//! Entry points for the fuzz targets in `fuzz/`, compiled with `--cfg fuzzing`, which cargo fuzz
//! sets, and for the tests, which run each of them on a few inputs: a smoke test that needs
//! neither nightly Rust nor cargo-fuzz. See `fuzz/README.md`.

use crate::model::MODEL;
use crate::random::Locks;
use crate::sample::{MAX_SECONDS, Sample};

/// The text of a preset file, as bytes: the shared checks of
/// [`cody_model::fuzz::preset_file`] for Cody Kick's presets.
///
/// # Panics
///
/// If one of these checks fails, which is what the fuzz target looks for.
pub fn preset_file(data: &[u8]) {
    cody_model::fuzz::preset_file(MODEL, data);
}

/// The JSON of the randomizer's locks in the plugin's saved state.
///
/// Checks beyond not crashing: locks that are read name each parameter at most once, at most
/// [`cody_model::random::MAX_LOCKS`] of them, and write and read back as the same locks.
///
/// # Panics
///
/// If one of these checks fails, which is what the fuzz target looks for.
pub fn saved_locks(data: &[u8]) {
    let Ok(locks) = serde_json::from_slice::<Locks>(data) else {
        return;
    };
    cody_model::fuzz::locks(MODEL, locks.shared());
    let json = serde_json::to_vec(&locks).unwrap_or_default();
    assert_eq!(serde_json::from_slice::<Locks>(&json).ok(), Some(locks));
}

/// The JSON of the curves in the plugin's saved state: the shared checks of
/// [`cody_model::fuzz::saved_curves`] for Cody Kick's curves.
///
/// # Panics
///
/// If one of these checks fails, which is what the fuzz target looks for.
pub fn saved_curves(data: &[u8]) {
    cody_model::fuzz::saved_curves(MODEL, data);
}

/// The bytes of a sample's WAV file.
///
/// Checks beyond not crashing: a sample that is read has at least one frame and at most
/// [`MAX_SECONDS`] of them, a sample rate the engine plays, and every frame finite and within full
/// scale, so the plugin's output can't overflow.
///
/// # Panics
///
/// If one of these checks fails, which is what the fuzz target looks for.
pub fn sample_file(data: &[u8]) {
    let Ok(sample) = Sample::decode(data) else {
        return;
    };
    assert!((8_000.0..=384_000.0).contains(&sample.rate()));
    assert_ne!(sample.frames().len(), 0);
    assert!(sample.seconds() <= MAX_SECONDS + 1.0 / sample.rate());
    assert!(
        sample
            .frames()
            .iter()
            .all(|frame| frame.is_finite() && frame.abs() <= 1.0)
    );
}

#[cfg(test)]
mod tests {
    use crate::i18n::{Factory, Lang};
    use crate::model::MODEL;

    #[test]
    fn preset_file_smoke_test() {
        let factory = crate::factory::preset(Factory::Rawstyle, Lang::De).to_json(MODEL);
        let inputs: [&[u8]; 7] = [
            b"",
            b"\xff\xfe",
            b"{}",
            br#"{"format":"cody-kick-preset","version":1}"#,
            br#"{"format":"cody-kick-preset","version":1,"name":"\u0000x","values":{"punch_decay":1e39,"wave":-1e39,"x":0},"curves":{"level":{"start":1,"points":[[1e9,2,-3]]}}}"#,
            br#"{"format":"cody-kick-preset","version":7,"values":{}}"#,
            factory.as_bytes(),
        ];
        for input in inputs {
            super::preset_file(input);
        }
    }

    #[test]
    fn sample_file_smoke_test() {
        /// A WAV file's header of a format, followed by the data chunk with some bytes.
        fn wav(tag: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
            let block = channels * bits.div_ceil(8);
            let length = u32::try_from(data.len()).unwrap();
            let mut bytes = Vec::new();
            bytes.extend_from_slice(b"RIFF");
            bytes.extend_from_slice(&(36 + length).to_le_bytes());
            bytes.extend_from_slice(b"WAVEfmt ");
            bytes.extend_from_slice(&16_u32.to_le_bytes());
            bytes.extend_from_slice(&tag.to_le_bytes());
            bytes.extend_from_slice(&channels.to_le_bytes());
            bytes.extend_from_slice(&rate.to_le_bytes());
            bytes.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
            bytes.extend_from_slice(&block.to_le_bytes());
            bytes.extend_from_slice(&bits.to_le_bytes());
            bytes.extend_from_slice(b"data");
            bytes.extend_from_slice(&length.to_le_bytes());
            bytes.extend_from_slice(data);
            bytes
        }
        let nan = f32::NAN.to_le_bytes();
        let inputs = [
            Vec::new(),
            b"RIFF".to_vec(),
            wav(1, 1, 48_000, 16, &[0, 64, 0, 192]),
            wav(1, 2, 44_100, 24, &[1, 2, 3, 4, 5]),
            wav(3, 1, 96_000, 32, &nan),
            wav(1, 1, 1, 16, &[0, 0]),
            wav(1, 0, 48_000, 16, &[]),
            wav(2, 1, 48_000, 4, &[0; 8]),
        ];
        for input in &inputs {
            super::sample_file(input);
        }
    }

    #[test]
    fn saved_locks_smoke_test() {
        let inputs: [&[u8]; 5] = [
            b"",
            b"[]",
            br#"["punch_decay","punch_decay","nonsense",7]"#,
            br#"["punch_decay","wave","rb_on","pitch","level"]"#,
            b"{\"a\":1}",
        ];
        for input in inputs {
            super::saved_locks(input);
        }
    }

    #[test]
    fn saved_curves_smoke_test() {
        let rawstyle = crate::factory::curves(crate::i18n::Factory::Rawstyle);
        let saved = cody_model::curve::save(&crate::params::CURVES, &rawstyle);
        let saved = serde_json::to_vec(&saved).unwrap();
        let inputs: [&[u8]; 4] = [
            b"",
            b"{}",
            br#"{"pitch":{"start":-1e39,"points":[[0,1e9,7]]},"level":{"start":1,"points":[[1,1,1]]}}"#,
            &saved,
        ];
        for input in inputs {
            super::saved_curves(input);
        }
    }
}
