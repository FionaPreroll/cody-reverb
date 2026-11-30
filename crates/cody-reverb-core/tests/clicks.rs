//! No parameter clicks when it jumps from one end of its range to the other: the engine smooths or
//! cross-fades every change. A click is a spike in the second difference of the output, which for a
//! low tone is small; the test compares its peak right after a jump with that just before. A rise
//! of the level, e.g. of a longer decay, may raise the peak as much as it raises the level.

#![allow(
    clippy::indexing_slicing,
    reason = "test helpers: an index out of range fails the test, as it should"
)]

use cody_reverb_core::engine::Engine;
use cody_reverb_core::i18n::Param;

const RATE: f32 = 44_100.0;
/// Samples before the jump, so the reverb has built up: 0.25 s, and for the pre-delay, whose
/// longest delay is 1 s, 1.3 s.
const BEFORE: usize = 11_025;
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

/// The switch a parameter needs to be heard: that of its effect or EQ.
fn switch_of(param: Param) -> Option<Param> {
    use Param::{
        ChorusDepth, ChorusMix, ChorusOn, ChorusRate, DegradeBits, DegradeMix, DegradeOn,
        DegradeRate, DistortionDrive, DistortionHardness, DistortionHighCut, DistortionLowCut,
        DistortionMix, DistortionOn, FlangerDepth, FlangerFeedback, FlangerMix, FlangerOn,
        FlangerRate, PostBass, PostBassFrequency, PostEqOn, PostHighCut, PostLowCut, PostTreble,
        PostTrebleFrequency, PreBass, PreBassFrequency, PreEqOn, PreHighCut, PreLowCut, PreTreble,
        PreTrebleFrequency,
    };
    match param {
        DegradeMix | DegradeRate | DegradeBits => Some(DegradeOn),
        FlangerMix | FlangerRate | FlangerDepth | FlangerFeedback => Some(FlangerOn),
        ChorusMix | ChorusRate | ChorusDepth => Some(ChorusOn),
        DistortionMix | DistortionDrive | DistortionHardness | DistortionLowCut
        | DistortionHighCut => Some(DistortionOn),
        PreLowCut | PreBassFrequency | PreBass | PreTrebleFrequency | PreTreble | PreHighCut => {
            Some(PreEqOn)
        }
        PostLowCut | PostBassFrequency | PostBass | PostTrebleFrequency | PostTreble
        | PostHighCut => Some(PostEqOn),
        _ => None,
    }
}

/// The parameters' values with one at a value, its switch on, the reverb's mix at 100 %, and the
/// defaults otherwise.
fn with(param: Param, value: f32) -> impl Fn(Param) -> f32 {
    move |p| {
        if p == param {
            value
        } else if Some(p) == switch_of(param) || p == Param::Mix {
            1.0
        } else {
            p.spec().default
        }
    }
}

/// The largest second difference of both channels over a range of the outputs, and their RMS
/// level.
fn roughness(out: &[(f32, f32)]) -> (f32, f32) {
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
    (peak, rms)
}

/// Runs the engine over the tone's samples `from..to`, in blocks of 64.
fn run(engine: &mut Engine, from: usize, to: usize, out: &mut Vec<(f32, f32)>) {
    let mut start = from;
    while start < to {
        let end = (start + 64).min(to);
        let mut left: Vec<f32> = (start..end).map(tone).collect();
        let mut right = left.clone();
        engine.process(&mut [&mut left, &mut right]);
        out.extend(left.into_iter().zip(right));
        start = end;
    }
}

/// How much the peak of the second difference rises right after a jump of a parameter, beyond what
/// the rise of the level explains.
fn jump(param: Param, from: f32, to: f32) -> f32 {
    let samples = if param == Param::PreDelay {
        BEFORE_PRE_DELAY
    } else {
        BEFORE
    };
    let mut engine = Engine::new(RATE);
    // Frozen from the start, the reverb would hold nothing: it first takes in the tone.
    let warm_up = if param == Param::Freeze {
        samples / 2
    } else {
        0
    };
    engine.set_params(&with(param, if warm_up > 0 { to } else { from }));
    engine.reset();
    let mut out = Vec::with_capacity(samples + WINDOW);
    run(&mut engine, 0, warm_up, &mut out);
    engine.set_params(&with(param, from));
    run(&mut engine, warm_up, samples, &mut out);
    engine.set_params(&with(param, to));
    run(&mut engine, samples, samples + WINDOW, &mut out);
    let (peak_before, rms_before) = roughness(&out[samples - WINDOW..samples]);
    let (peak_after, rms_after) = roughness(&out[samples - 2..]);
    let louder = (rms_after / rms_before.max(1e-9)).max(1.0);
    peak_after / peak_before.max(1e-9) / louder
}

#[test]
fn no_parameter_clicks_when_it_jumps() {
    for param in Param::ALL {
        // The output level and the bypass are faded by the engine, see its tests; the order
        // fades through the input, see the chain's tests. The degrade's output is a staircase by
        // design, rough in every sample, and the distortion's drive and hardness sharpen the wave
        // toward a square, so their jumps can't be told from their sound; they are smoothed as
        // the others are.
        if matches!(
            param,
            Param::Output
                | Param::Bypass
                | Param::Order
                | Param::DegradeOn
                | Param::DegradeMix
                | Param::DegradeRate
                | Param::DegradeBits
                | Param::DistortionDrive
                | Param::DistortionHardness
        ) {
            continue;
        }
        let spec = param.spec();
        for (from, to) in [(spec.min, spec.max), (spec.max, spec.min)] {
            let ratio = jump(param, from, to);
            println!("{} from {from} to {to}: {ratio:.2}", spec.id);
            assert!(ratio < 3.0, "{} from {from} to {to}: {ratio}", spec.id);
        }
    }
}
