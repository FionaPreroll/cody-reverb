//! No parameter clicks when it jumps from one end of its range to the other: the reverb smooths or
//! cross-fades every change. A click is a spike in the second difference of the output, which for a
//! low tone is small; the test compares it right after a jump with the time just before.

#![allow(
    clippy::indexing_slicing,
    reason = "test helpers: an index out of range fails the test, as it should"
)]

use cody_reverb_core::i18n::Param;
use cody_reverb_core::reverb::{Reverb, Settings};

const RATE: f32 = 44_100.0;
/// Samples before the jump, so the reverb has built up: 0.4 s, and for the pre-delay, whose
/// longest delay is 1 s, 1.3 s.
const BEFORE: usize = 17_640;
const BEFORE_PRE_DELAY: usize = 57_330;
/// Samples compared on each side of the jump: 50 ms.
const WINDOW: usize = 2_205;

/// A tone of 220 Hz at −12 dB, faded in over 50 ms, so its start doesn't click itself.
fn tone(n: usize) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "a sample index")]
    let t = n as f32 / RATE;
    let fade = (t / 0.05).min(1.0);
    0.25 * fade * fade * (2.0 * core::f32::consts::PI * 220.0 * t).sin()
}

/// The settings with one parameter at a value, the reverb only, at the defaults otherwise.
fn with(param: Param, value: f32) -> Settings {
    Settings::from_params(&|p| {
        if p == param {
            value
        } else if p == Param::Mix {
            1.0
        } else {
            p.spec().default
        }
    })
}

/// The largest second difference of both channels over a range of the outputs, relative to
/// their RMS level, so a change of the level, e.g. of a longer decay, doesn't count as a click.
fn roughness(out: &[(f32, f32)]) -> f32 {
    let peak = out
        .windows(3)
        .flat_map(|w| {
            [
                (w[2].0 - 2.0 * w[1].0 + w[0].0).abs(),
                (w[2].1 - 2.0 * w[1].1 + w[0].1).abs(),
            ]
        })
        .fold(0.0, f32::max);
    #[expect(clippy::cast_precision_loss, reason = "a test count")]
    let rms = (out.iter().map(|(l, r)| l * l + r * r).sum::<f32>() / (2 * out.len()) as f32).sqrt();
    peak / rms.max(1e-9)
}

/// The roughness right after a jump of a parameter, against that just before.
fn jump(param: Param, from: f32, to: f32) -> f32 {
    let samples = if param == Param::PreDelay {
        BEFORE_PRE_DELAY
    } else {
        BEFORE
    };
    let mut reverb = Reverb::new(RATE);
    // Frozen from the start, the reverb would hold nothing: it first takes in the tone.
    let warm_up = if param == Param::Freeze {
        samples / 2
    } else {
        0
    };
    reverb.set(&with(param, if warm_up > 0 { to } else { from }));
    reverb.reset();
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(samples + WINDOW);
    for n in 0..samples {
        if n == warm_up {
            reverb.set(&with(param, from));
        }
        out.push(reverb.process(tone(n), tone(n)));
    }
    reverb.set(&with(param, to));
    out.extend((samples..samples + WINDOW).map(|n| reverb.process(tone(n), tone(n))));
    let before = roughness(&out[samples - WINDOW..samples]);
    let after = roughness(&out[samples - 2..]);
    after / before.max(1e-9)
}

#[test]
fn no_parameter_clicks_when_it_jumps() {
    for param in Param::ALL {
        // The output level and the bypass are faded by the engine, see its tests.
        if matches!(param, Param::Output | Param::Bypass) {
            continue;
        }
        let spec = param.spec();
        for (from, to) in [(spec.min, spec.max), (spec.max, spec.min)] {
            let ratio = jump(param, from, to);
            assert!(ratio < 3.0, "{} from {from} to {to}: {ratio}", spec.id);
        }
    }
}
