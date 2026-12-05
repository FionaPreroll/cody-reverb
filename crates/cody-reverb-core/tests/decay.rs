//! The reverb's decay, measured as `cargo xtask measure` does: the reverberation time of each
//! octave band by Schroeder's backward integration, at every sample rate the plugin supports. The
//! time set is the time it takes, and the sound is the same at every rate.

use cody_dsp::analysis::{decay_by_band, energy_db};
use cody_reverb_core::analysis::impulse_response;
use cody_reverb_core::reverb::Settings;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

/// Only the reverb, decaying the same in every band, without pre-delay or modulation.
fn flat(time: f32, size: f32) -> Settings {
    Settings {
        mix: 1.0,
        time,
        size,
        bass: 1.0,
        damping: 0.0,
        pre_delay: 0.0,
        mod_depth: 0.0,
        ..Settings::default()
    }
}

/// The reverberation times of the octave bands of the left and the right channel, averaged.
fn bands(settings: &Settings, rate: f32, seconds: f32) -> Vec<(f32, f32)> {
    let [left, right] = impulse_response(settings, rate, seconds);
    let right = decay_by_band(&right, rate);
    decay_by_band(&left, rate)
        .into_iter()
        .filter_map(|(centre, t60)| {
            right
                .iter()
                .find(|(other, _)| (*other - centre).abs() < 1.0)
                .map(|(_, other)| (centre, 0.5 * (t60 + other)))
        })
        .collect()
}

fn band(bands: &[(f32, f32)], centre: f32) -> f32 {
    bands
        .iter()
        .find(|(band, _)| (*band - centre).abs() < 1.0)
        .map_or(f32::NAN, |(_, t60)| *t60)
}

#[test]
fn the_time_set_is_the_time_it_takes_at_every_rate() {
    let time = 1.0;
    let measured: Vec<Vec<(f32, f32)>> = RATES
        .iter()
        .map(|rate| bands(&flat(time, 0.5), *rate, 1.2))
        .collect();
    for (rate, bands) in RATES.iter().zip(&measured) {
        for centre in [250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0] {
            let t60 = band(bands, centre);
            assert!(
                (t60 / time - 1.0).abs() < 0.05,
                "{t60} s at {centre} Hz, {rate} Hz"
            );
        }
    }
    // The same at every rate, within 2 %.
    for centre in [125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0] {
        let reference = band(&measured[3], centre);
        for (rate, bands) in RATES.iter().zip(&measured) {
            let t60 = band(bands, centre);
            assert!(
                (t60 / reference - 1.0).abs() < 0.02,
                "{t60} s against {reference} s at {centre} Hz, {rate} Hz"
            );
        }
    }
}

#[test]
fn short_and_long_times_in_small_and_large_rooms() {
    for (time, size, seconds) in [(0.3, 0.0, 0.4), (4.0, 1.0, 4.5)] {
        let bands = bands(&flat(time, size), 48_000.0, seconds);
        let middle: f32 = [500.0, 1_000.0, 2_000.0, 4_000.0]
            .iter()
            .map(|centre| band(&bands, *centre))
            .sum::<f32>()
            / 4.0;
        assert!(
            (middle / time - 1.0).abs() < 0.05,
            "{middle} s for {time} s"
        );
    }
}

#[test]
fn modulation_keeps_the_decay() {
    let settings = Settings {
        mod_depth: 1.0,
        ..flat(1.0, 0.5)
    };
    let bands = bands(&settings, 48_000.0, 1.2);
    for centre in [500.0, 1_000.0, 2_000.0, 4_000.0] {
        let t60 = band(&bands, centre);
        assert!((t60 - 1.0).abs() < 0.06, "{t60} s at {centre} Hz");
    }
}

#[test]
fn bass_and_damping_shape_the_bands() {
    let settings = Settings {
        bass: 2.0,
        damping: 1.0,
        ..flat(1.0, 0.5)
    };
    let bands = bands(&settings, 48_000.0, 2.2);
    // Almost twice as long an octave below the low crossover at 250 Hz.
    let low = band(&bands, 125.0);
    assert!(low > 1.6 && low < 2.2, "{low}");
    // The high shelf, here 22 dB per pass, still reaches two octaves below its crossover with a
    // little of it, which shortens the middle band a little at this strongest damping.
    let middle = band(&bands, 1_000.0);
    assert!((middle - 1.0).abs() < 0.15, "{middle}");
    // A tenth one octave above the high crossover at 4 kHz, where the shelf is almost complete.
    let high = band(&bands, 8_000.0);
    assert!(high < 0.2, "{high}");
}

#[test]
fn the_level_follows_the_time_not_the_size() {
    let level = |time: f32, size: f32| {
        let [left, _] = impulse_response(&flat(time, size), 48_000.0, 1.5 * time);
        energy_db(&left)
    };
    // Twice the time, twice the energy.
    let short = level(1.0, 0.5);
    assert!((level(2.0, 0.5) - short - 3.0).abs() < 1.0);
    // The size changes the level by little.
    assert!((level(1.0, 0.0) - short).abs() < 1.5);
    assert!((level(1.0, 1.0) - short).abs() < 1.5);
}
