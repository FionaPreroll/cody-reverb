//! The text of a preset file of Cody Cut, see `cody_cut_core::fuzz::preset_file`.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| cody_cut_core::fuzz::preset_file(data));
