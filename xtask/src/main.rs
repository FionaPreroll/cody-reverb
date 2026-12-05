//! The tasks of Cody Reverb's development, see `docs/DEVELOPMENT.md`:
//!
//! - `cargo xtask bundle cody-reverb --release` builds the plugin and writes its VST3 and CLAP
//!   bundles to `target/bundled`.
//! - `cargo xtask render <file.wav> [--rate <Hz>] [--seconds <s>] [<id>=<value> ...]` writes the
//!   reverb's response to an impulse as a stereo WAV file of 32-bit floats.
//! - `cargo xtask measure [--seconds <s>] [<id>=<value> ...]` prints the reverberation time of
//!   each octave band, and the level, at 44.1, 48, 96 and 192 kHz.
//! - `cargo xtask bench [--seconds <s>] [<id>=<value> ...]` processes noise through the whole
//!   engine, at the defaults and with every effect and EQ on, and prints how much of one core it
//!   takes at 44.1, 48, 96 and 192 kHz.
//!
//! Parameters are given by their IDs, with values in their units, e.g. `rev_time=2.5`; the others
//! keep their defaults, except the mix, which is 1, so the response is the reverb's only.

use std::fmt::Write as _;

use anyhow::{Context, bail};
use cody_dsp::analysis::{OCTAVES, decay_by_band, energy_db};
use cody_reverb_core::analysis::impulse_response;
use cody_reverb_core::engine::Engine;
use cody_reverb_core::i18n::Param;
use cody_reverb_core::reverb::Settings;

/// The sample rates `measure` compares.
const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

fn main() -> nice_plug_xtask::Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("render") => {
            let file = args.next().context("render needs the path of a WAV file")?;
            render(&file, &Options::parse(args)?)
        }
        Some("measure") => {
            measure(&Options::parse(args)?);
            Ok(())
        }
        Some("bench") => {
            bench(&Options::parse(args)?);
            Ok(())
        }
        _ => nice_plug_xtask::main(),
    }
}

/// The options of `render` and `measure`.
struct Options {
    rate: f32,
    seconds: f32,
    /// The parameters given, by parameter.
    values: Vec<(Param, f32)>,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> anyhow::Result<Self> {
        let mut options = Self {
            rate: 48_000.0,
            seconds: 4.0,
            values: vec![(Param::Mix, 1.0)],
        };
        let mut args = args.peekable();
        while let Some(arg) = args.next() {
            let mut number = |name: &str| -> anyhow::Result<f32> {
                let value = args
                    .next()
                    .with_context(|| format!("{name} needs a value"))?;
                value.parse().with_context(|| format!("{name} {value}"))
            };
            match arg.as_str() {
                "--rate" => options.rate = number("--rate")?,
                "--seconds" => options.seconds = number("--seconds")?,
                _ => {
                    let Some((id, value)) = arg.split_once('=') else {
                        bail!("{arg}: expected --rate, --seconds or <id>=<value>");
                    };
                    let param = Param::from_id(id).with_context(|| format!("no parameter {id}"))?;
                    let value = value.parse().with_context(|| arg.clone())?;
                    options.values.push((param, value));
                }
            }
        }
        Ok(options)
    }

    fn settings(&self) -> Settings {
        Settings::from_params(&|param| {
            self.values
                .iter()
                .rev()
                .find(|(given, _)| *given == param)
                .map_or(param.spec().default, |(_, value)| *value)
        })
    }
}

fn render(file: &str, options: &Options) -> anyhow::Result<()> {
    let [left, right] = impulse_response(&options.settings(), options.rate, options.seconds);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a sample rate in Hz"
    )]
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: options.rate.round() as u32,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(file, spec).with_context(|| file.to_owned())?;
    for (l, r) in left.iter().zip(&right) {
        writer.write_sample(*l)?;
        writer.write_sample(*r)?;
    }
    writer.finalize()?;
    println!(
        "wrote {file}: {:.1} s at {} Hz",
        options.seconds, options.rate
    );
    Ok(())
}

fn measure(options: &Options) {
    let settings = options.settings();
    println!("{settings:?}\n");
    println!("T60 in s per octave band, and the level of the left channel in dB:\n");
    print!("    rate");
    for centre in OCTAVES {
        print!(" {centre:>7}");
    }
    println!("   level");
    for rate in RATES {
        let [left, _] = impulse_response(&settings, rate, options.seconds);
        let bands = decay_by_band(&left, rate);
        print!("{rate:>8}");
        for centre in OCTAVES {
            match bands.iter().find(|(band, _)| (*band - centre).abs() < 1.0) {
                Some((_, t60)) => print!(" {t60:>7.3}"),
                None => print!("       -"),
            }
        }
        println!(" {:>7.1}", energy_db(&left));
    }
}

/// The switches of the effects and the EQs, for `bench`.
const SWITCHES: [Param; 6] = [
    Param::DegradeOn,
    Param::FlangerOn,
    Param::ChorusOn,
    Param::DistortionOn,
    Param::PreEqOn,
    Param::PostEqOn,
];

fn bench(options: &Options) {
    let given = |param: Param| {
        options
            .values
            .iter()
            .rev()
            .find(|(p, _)| *p == param && *p != Param::Mix)
            .map(|(_, value)| *value)
    };
    println!("Share of one core, in blocks of 256 samples:\n");
    println!("    rate  defaults  all on");
    for rate in RATES {
        let mut line = format!("{rate:>8}");
        for all_on in [false, true] {
            let mut engine = Engine::new(rate);
            engine.set_params(&|param| {
                given(param).unwrap_or(if all_on && SWITCHES.contains(&param) {
                    1.0
                } else {
                    param.spec().default
                })
            });
            engine.reset();
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a count of blocks"
            )]
            let blocks = (options.seconds * rate / 256.0).ceil() as usize;
            let mut state: u32 = 0x2545_f491;
            let mut noise = || {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                #[expect(clippy::cast_precision_loss, reason = "noise")]
                let x = state as f32 / u32::MAX as f32 - 0.5;
                x
            };
            let (mut left, mut right) = (vec![0.0_f32; 256], vec![0.0_f32; 256]);
            let start = std::time::Instant::now();
            for _ in 0..blocks {
                for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                    (*l, *r) = (noise(), noise());
                }
                engine.process(&mut [&mut left, &mut right]);
            }
            #[expect(clippy::cast_precision_loss, reason = "a count of blocks")]
            let audio = blocks as f32 * 256.0 / rate;
            let share = start.elapsed().as_secs_f32() / audio * 100.0;
            // Writing to a String can't fail.
            let _ = write!(line, "  {share:>6.1} %");
        }
        println!("{line}");
    }
}
