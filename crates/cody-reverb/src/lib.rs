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

use cody_reverb_core::gain::Engine;
use cody_reverb_core::i18n::{Lang, Param};
use nih_plug::prelude::*;

/// The plugin's ID for CLAP hosts. Never change it: hosts find saved plugins by it.
pub const CLAP_ID: &str = "io.github.fionapreroll.cody-reverb";

/// The plugin's ID for VST3 hosts. Never change it: hosts find saved plugins by it.
pub const VST3_CLASS_ID: [u8; 16] = [
    0xa4, 0xad, 0x7e, 0xc9, 0xa9, 0xce, 0x86, 0x5d, 0x22, 0xd4, 0x6f, 0x9e, 0x9d, 0x26, 0xe3, 0x43,
];

/// The lowest output level in dB.
pub const OUTPUT_MIN_DB: f32 = -24.0;
/// The highest output level in dB.
pub const OUTPUT_MAX_DB: f32 = 12.0;
// The default, 0 dB, must lie in the range.
const _: () = assert!(OUTPUT_MIN_DB < 0.0 && OUTPUT_MAX_DB > 0.0);

/// The plugin, as the hosts load it.
pub struct CodyReverb {
    params: Arc<CodyReverbParams>,
    engine: Engine,
}

/// The parameters that hosts automate and save with a project. Their IDs never change; their
/// names are in the language of the operating system.
#[derive(Params)]
pub struct CodyReverbParams {
    /// The output level in dB.
    #[id = "output"]
    pub output: FloatParam,
    /// Passes the signal through unchanged.
    #[id = "bypass"]
    pub bypass: BoolParam,
}

impl CodyReverbParams {
    /// The parameters with their names in a language.
    #[must_use]
    pub fn new(lang: Lang) -> Self {
        Self {
            output: FloatParam::new(
                Param::Output.name(lang),
                0.0,
                FloatRange::Linear {
                    min: OUTPUT_MIN_DB,
                    max: OUTPUT_MAX_DB,
                },
            )
            .with_unit(" dB")
            .with_step_size(0.1),
            bypass: BoolParam::new(Param::Bypass.name(lang), false).make_bypass(),
        }
    }
}

/// The language of the operating system's locale, English if it reports none.
#[must_use]
pub fn system_lang() -> Lang {
    sys_locale::get_locale().map_or(Lang::En, |locale| Lang::from_locale(&locale))
}

impl Default for CodyReverb {
    fn default() -> Self {
        Self {
            params: Arc::new(CodyReverbParams::new(system_lang())),
            engine: Engine::new(48_000.0),
        }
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
        self.engine.set_sample_rate(buffer_config.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.engine.set_output_db(self.params.output.value());
        self.engine.set_bypass(self.params.bypass.value());
        self.engine.reset();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        self.engine.set_output_db(self.params.output.value());
        self.engine.set_bypass(self.params.bypass.value());
        self.engine.process(buffer.as_slice());
        ProcessStatus::Normal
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
        }
    }

    #[test]
    fn defaults_leave_the_signal_unchanged() {
        let params = CodyReverbParams::new(Lang::En);
        assert!(params.output.value().abs() < f32::EPSILON);
        assert!(!params.bypass.value());
    }

    #[test]
    fn the_plugin_lists_its_parameters_by_their_ids() {
        let plugin = CodyReverb::default();
        let ids: Vec<String> = plugin
            .params()
            .param_map()
            .into_iter()
            .map(|(id, ..)| id)
            .collect();
        assert_eq!(ids, ["output", "bypass"]);
        // Whatever the system's locale, it is one of the languages.
        assert!(Lang::ALL.contains(&system_lang()));
    }
}
