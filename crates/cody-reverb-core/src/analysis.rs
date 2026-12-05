//! The reverb's response to an impulse, for the tests and for `cargo xtask render` and `measure`,
//! which measure it with `cody_dsp::analysis`. It runs offline and allocates, unlike the signal
//! processing.

use crate::reverb::{Reverb, Settings};

/// The left and the right channel of the reverb's wet response to an impulse in both channels, for
/// `seconds` at a sample rate in Hz.
#[must_use]
pub fn impulse_response(settings: &Settings, sample_rate: f32, seconds: f32) -> [Vec<f32>; 2] {
    let mut reverb = Reverb::new(sample_rate);
    reverb.set(settings);
    reverb.reset();
    let length = cody_dsp::capacity(cody_dsp::samples(seconds, sample_rate));
    let (left, right) = (0..length)
        .map(|n| {
            let x = if n == 0 { 1.0 } else { 0.0 };
            reverb.process(x, x)
        })
        .unzip();
    [left, right]
}

#[cfg(test)]
mod tests {
    use cody_dsp::analysis::energy_db;

    use super::impulse_response;
    use crate::reverb::Settings;

    #[test]
    fn the_impulse_response_has_both_channels() {
        let settings = Settings {
            mix: 1.0,
            ..Settings::default()
        };
        let [left, right] = impulse_response(&settings, 48_000.0, 0.5);
        assert_eq!(left.len(), 24_000);
        assert_eq!(right.len(), 24_000);
        assert!(energy_db(&left) > -40.0);
    }
}
