//! The curves in Cody Kick's saved state, see `cody_kick_core::fuzz::saved_curves`.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| cody_kick_core::fuzz::saved_curves(data));
