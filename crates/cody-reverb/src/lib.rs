//! Cody Reverb as a VST3 and CLAP plugin: connects the logic of `cody-reverb-core` to the hosts
//! through nih-plug.
//!
//! This crate only translates between nih-plug and `cody-reverb-core`; everything that can be
//! tested without a host lives there. clap-validator and pluginval check the hosts' side in CI,
//! see `docs/DEVELOPMENT.md`.

// The macros of vst3-sys, which nih_export_vst3! expands, end expressions with a semicolon:
// Rust 1.99 warns of it, a later Rust will refuse it. Goes once nih-plug's VST3 bindings are
// fixed, see Dependencies in docs/DEVELOPMENT.md.
#![allow(
    unknown_lints,
    reason = "the lint below is new in Rust 1.99, older versions don't know it"
)]
#![allow(
    semicolon_in_expressions_from_non_local_macros,
    reason = "in the macros of vst3-sys, not in this crate"
)]

use std::num::NonZeroU32;
use std::sync::Arc;

use cody_reverb_core::engine::Engine;
use cody_reverb_core::i18n::{Lang, Param};
use cody_reverb_core::params::Scale;
use nih_plug::prelude::*;

/// The plugin's ID for CLAP hosts. Never change it: hosts find saved plugins by it.
pub const CLAP_ID: &str = "io.github.fionapreroll.cody-reverb";

/// The plugin's ID for VST3 hosts. Never change it: hosts find saved plugins by it.
pub const VST3_CLASS_ID: [u8; 16] = [
    0xa4, 0xad, 0x7e, 0xc9, 0xa9, 0xce, 0x86, 0x5d, 0x22, 0xd4, 0x6f, 0x9e, 0x9d, 0x26, 0xe3, 0x43,
];

/// The plugin, as the hosts load it.
pub struct CodyReverb {
    params: Arc<CodyReverbParams>,
    engine: Engine,
    sample_rate: f32,
}

/// The parameters that hosts automate and save with a project, built from the core's parameter
/// model (`cody_reverb_core::params`). Their IDs never change and are the core's; their names and
/// values are in the language of the operating system.
#[derive(Params)]
pub struct CodyReverbParams {
    #[id = "output"]
    pub output: FloatParam,
    #[id = "bypass"]
    pub bypass: BoolParam,
    #[id = "rev_mix"]
    pub mix: FloatParam,
    #[id = "rev_size"]
    pub size: FloatParam,
    #[id = "rev_time"]
    pub time: FloatParam,
    #[id = "rev_bass"]
    pub bass: FloatParam,
    #[id = "rev_damping"]
    pub damping: FloatParam,
    #[id = "rev_low_xover"]
    pub low_crossover: FloatParam,
    #[id = "rev_high_xover"]
    pub high_crossover: FloatParam,
    #[id = "rev_diffusion"]
    pub diffusion: FloatParam,
    #[id = "rev_mod_depth"]
    pub mod_depth: FloatParam,
    #[id = "rev_mod_rate"]
    pub mod_rate: FloatParam,
    #[id = "rev_predelay"]
    pub pre_delay: FloatParam,
    #[id = "rev_echo_feedback"]
    pub echo_feedback: FloatParam,
    #[id = "rev_echo_mix"]
    pub echo_mix: FloatParam,
    #[id = "rev_duck_amount"]
    pub duck_amount: FloatParam,
    #[id = "rev_duck_threshold"]
    pub duck_threshold: FloatParam,
    #[id = "rev_duck_release"]
    pub duck_release: FloatParam,
    #[id = "rev_width"]
    pub width: FloatParam,
    #[id = "rev_freeze"]
    pub freeze: BoolParam,
}

/// A host parameter for a continuous parameter of the core: its range, scale, default, name, and
/// its values as text in a language.
fn float(param: Param, lang: Lang) -> FloatParam {
    let spec = param.spec();
    let range = match spec.scale {
        Scale::Linear => FloatRange::Linear {
            min: spec.min,
            max: spec.max,
        },
        Scale::Logarithmic => FloatRange::Skewed {
            min: spec.min,
            max: spec.max,
            factor: spec.skew(),
        },
    };
    FloatParam::new(param.name(lang), spec.default, range)
        .with_value_to_string(Arc::new(move |value| spec.format(value, lang)))
        .with_string_to_value(Arc::new(move |text| spec.parse(text)))
}

/// A host parameter for a switch of the core.
fn switch(param: Param, lang: Lang) -> BoolParam {
    let spec = param.spec();
    BoolParam::new(param.name(lang), spec.default >= 0.5)
        .with_value_to_string(Arc::new(move |on| {
            spec.format(if on { 1.0 } else { 0.0 }, lang)
        }))
        .with_string_to_value(Arc::new(move |text| spec.parse(text).map(|v| v >= 0.5)))
}

impl CodyReverbParams {
    /// The parameters with their names and values in a language.
    #[must_use]
    pub fn new(lang: Lang) -> Self {
        Self {
            output: float(Param::Output, lang),
            bypass: switch(Param::Bypass, lang).make_bypass(),
            mix: float(Param::Mix, lang),
            size: float(Param::Size, lang),
            time: float(Param::Time, lang),
            bass: float(Param::Bass, lang),
            damping: float(Param::Damping, lang),
            low_crossover: float(Param::LowCrossover, lang),
            high_crossover: float(Param::HighCrossover, lang),
            diffusion: float(Param::Diffusion, lang),
            mod_depth: float(Param::ModDepth, lang),
            mod_rate: float(Param::ModRate, lang),
            pre_delay: float(Param::PreDelay, lang),
            echo_feedback: float(Param::EchoFeedback, lang),
            echo_mix: float(Param::EchoMix, lang),
            duck_amount: float(Param::DuckAmount, lang),
            duck_threshold: float(Param::DuckThreshold, lang),
            duck_release: float(Param::DuckRelease, lang),
            width: float(Param::Width, lang),
            freeze: switch(Param::Freeze, lang),
        }
    }

    /// The current value of a parameter, in the units of the core; 0 or 1 for a switch.
    #[must_use]
    pub fn value(&self, param: Param) -> f32 {
        let float = match param {
            Param::Output => &self.output,
            Param::Mix => &self.mix,
            Param::Size => &self.size,
            Param::Time => &self.time,
            Param::Bass => &self.bass,
            Param::Damping => &self.damping,
            Param::LowCrossover => &self.low_crossover,
            Param::HighCrossover => &self.high_crossover,
            Param::Diffusion => &self.diffusion,
            Param::ModDepth => &self.mod_depth,
            Param::ModRate => &self.mod_rate,
            Param::PreDelay => &self.pre_delay,
            Param::EchoFeedback => &self.echo_feedback,
            Param::EchoMix => &self.echo_mix,
            Param::DuckAmount => &self.duck_amount,
            Param::DuckThreshold => &self.duck_threshold,
            Param::DuckRelease => &self.duck_release,
            Param::Width => &self.width,
            Param::Bypass => return f32::from(u8::from(self.bypass.value())),
            Param::Freeze => return f32::from(u8::from(self.freeze.value())),
        };
        float.value()
    }
}

/// The language of the operating system's locale, English if it reports none.
#[must_use]
pub fn system_lang() -> Lang {
    sys_locale::get_locale().map_or(Lang::En, |locale| Lang::from_locale(&locale))
}

/// The sample rate the plugin starts with, until the host activates it with its own.
const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;

impl Default for CodyReverb {
    fn default() -> Self {
        Self {
            params: Arc::new(CodyReverbParams::new(system_lang())),
            engine: Engine::new(DEFAULT_SAMPLE_RATE),
            sample_rate: DEFAULT_SAMPLE_RATE,
        }
    }
}

impl CodyReverb {
    /// Hands the engine the parameters' current values.
    fn update_engine(&mut self) {
        let params = &self.params;
        self.engine.set_params(&|param| params.value(param));
    }
}

impl Plugin for CodyReverb {
    const NAME: &'static str = "Cody Reverb";
    const VENDOR: &'static str = "FionaPreroll";
    const URL: &'static str = "https://github.com/FionaPreroll/cody-reverb";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        // The delay lines depend on the rate: allocated here, outside the audio thread.
        if (buffer_config.sample_rate - self.sample_rate).abs() > f32::EPSILON {
            self.sample_rate = buffer_config.sample_rate;
            self.engine = Engine::new(self.sample_rate);
        }
        true
    }

    fn reset(&mut self) {
        self.update_engine();
        self.engine.reset();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        self.update_engine();
        self.engine.process(buffer.as_slice());
        match self.engine.tail_seconds() {
            // At most u32::MAX samples, far more than any tail of the plugin.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a positive count of samples, saturated by the cast"
            )]
            Some(seconds) => ProcessStatus::Tail((seconds * self.sample_rate).ceil() as u32),
            None => ProcessStatus::KeepAlive,
        }
    }
}

impl ClapPlugin for CodyReverb {
    const CLAP_ID: &'static str = CLAP_ID;
    const CLAP_DESCRIPTION: Option<&'static str> = Some("An algorithmic stereo reverb.");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> =
        Some("https://github.com/FionaPreroll/cody-reverb/issues");
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Reverb,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for CodyReverb {
    const VST3_CLASS_ID: [u8; 16] = VST3_CLASS_ID;
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Reverb];
}

nih_export_clap!(CodyReverb);
nih_export_vst3!(CodyReverb);

#[cfg(test)]
mod tests {
    use super::{CodyReverb, CodyReverbParams, system_lang};
    use cody_reverb_core::i18n::{Lang, Param};
    use nih_plug::prelude::{Param as _, Plugin as _};

    #[test]
    fn parameters_have_names_in_both_languages() {
        for lang in Lang::ALL {
            let params = CodyReverbParams::new(lang);
            assert_eq!(params.output.name(), Param::Output.name(lang));
            assert_eq!(params.bypass.name(), Param::Bypass.name(lang));
            assert_eq!(params.time.name(), Param::Time.name(lang));
            assert_eq!(params.freeze.name(), Param::Freeze.name(lang));
        }
        let de = CodyReverbParams::new(Lang::De);
        assert_eq!(de.time.to_string(), "2,50 s");
        assert_eq!(de.freeze.to_string(), "Aus");
    }

    #[test]
    fn host_parameters_start_at_the_cores_defaults() {
        let params = CodyReverbParams::new(Lang::En);
        for param in Param::ALL {
            let spec = param.spec();
            assert!(
                (params.value(param) - spec.default).abs() < 1e-6,
                "{}",
                spec.id
            );
        }
    }

    #[test]
    fn the_plugin_lists_its_parameters_by_the_cores_ids() {
        let plugin = CodyReverb::default();
        let ids: Vec<String> = plugin
            .params()
            .param_map()
            .into_iter()
            .map(|(id, ..)| id)
            .collect();
        let expected: Vec<&str> = Param::ALL.iter().map(|param| param.spec().id).collect();
        assert_eq!(ids, expected);
        // Whatever the system's locale, it is one of the languages.
        assert!(Lang::ALL.contains(&system_lang()));
    }
}
