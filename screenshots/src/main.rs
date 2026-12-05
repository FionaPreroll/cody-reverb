//! Cody Reverb as a standalone program, with nice-plug's host for standalone plugins: the window
//! without a DAW, for utils/screenshots.sh.

use std::process::ExitCode;

fn main() -> ExitCode {
    if nice_plug::nice_export_standalone::<cody_reverb::CodyReverb>() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
