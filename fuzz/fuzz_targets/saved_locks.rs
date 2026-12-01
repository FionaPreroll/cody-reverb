//! The randomizer's locks in the plugin's saved state, see `cody_reverb_core::fuzz::saved_locks`.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| cody_reverb_core::fuzz::saved_locks(data));
