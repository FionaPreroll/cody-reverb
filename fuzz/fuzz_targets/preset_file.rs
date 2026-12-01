//! The text of a preset file, see `cody_reverb_core::fuzz::preset_file`.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| cody_reverb_core::fuzz::preset_file(data));
