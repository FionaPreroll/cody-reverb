//! The bytes of a WAV file loaded as Cody Kick's punch, see `cody_kick_core::fuzz::sample_file`.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| cody_kick_core::fuzz::sample_file(data));
