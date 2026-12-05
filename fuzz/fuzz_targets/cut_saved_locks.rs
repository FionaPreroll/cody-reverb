//! The randomizer's locks in Cody Cut's saved state, see `cody_cut_core::fuzz::saved_locks`.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| cody_cut_core::fuzz::saved_locks(data));
