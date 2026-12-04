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

pub use cody_glue::system_lang;
use cody_reverb_core::engine::Engine;
use cody_reverb_core::i18n::Param;
use cody_reverb_core::model::{MODEL, NAME};
use cody_reverb_core::random::Locks;
use nih_plug::prelude::*;

pub mod editor;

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

cody_glue::params! {
    /// The parameters that hosts automate and save with a project, built from the core's parameter
    /// model (`cody_reverb_core::params`). Their IDs never change and are the core's; their names
    /// and values are in the language of the operating system. Hosts list them in this order.
    pub struct CodyReverbParams for Param {
        model: MODEL,
        locks: Locks,
        window: editor::SIZE,
        bypass: Bypass,
    }
    #[id = "output"] output: FloatParam = Output,
    #[id = "bypass"] bypass: BoolParam = Bypass,
    #[id = "rev_mix"] mix: FloatParam = Mix,
    #[id = "rev_size"] size: FloatParam = Size,
    #[id = "rev_time"] time: FloatParam = Time,
    #[id = "rev_bass"] bass: FloatParam = Bass,
    #[id = "rev_damping"] damping: FloatParam = Damping,
    #[id = "rev_low_xover"] low_crossover: FloatParam = LowCrossover,
    #[id = "rev_high_xover"] high_crossover: FloatParam = HighCrossover,
    #[id = "rev_diffusion"] diffusion: FloatParam = Diffusion,
    #[id = "rev_mod_depth"] mod_depth: FloatParam = ModDepth,
    #[id = "rev_mod_rate"] mod_rate: FloatParam = ModRate,
    #[id = "rev_predelay"] pre_delay: FloatParam = PreDelay,
    #[id = "rev_echo_feedback"] echo_feedback: FloatParam = EchoFeedback,
    #[id = "rev_echo_mix"] echo_mix: FloatParam = EchoMix,
    #[id = "rev_duck_amount"] duck_amount: FloatParam = DuckAmount,
    #[id = "rev_duck_threshold"] duck_threshold: FloatParam = DuckThreshold,
    #[id = "rev_duck_release"] duck_release: FloatParam = DuckRelease,
    #[id = "rev_width"] width: FloatParam = Width,
    #[id = "rev_freeze"] freeze: BoolParam = Freeze,
    #[id = "dry_wet"] dry_wet: FloatParam = DryWet,
    #[id = "wet_gain"] wet_gain: FloatParam = WetGain,
    #[id = "fx_order"] order: IntParam = Order,
    #[id = "deg_on"] degrade_on: BoolParam = DegradeOn,
    #[id = "deg_mix"] degrade_mix: FloatParam = DegradeMix,
    #[id = "deg_rate"] degrade_rate: FloatParam = DegradeRate,
    #[id = "deg_bits"] degrade_bits: FloatParam = DegradeBits,
    #[id = "fl_on"] flanger_on: BoolParam = FlangerOn,
    #[id = "fl_mix"] flanger_mix: FloatParam = FlangerMix,
    #[id = "fl_rate"] flanger_rate: FloatParam = FlangerRate,
    #[id = "fl_depth"] flanger_depth: FloatParam = FlangerDepth,
    #[id = "fl_feedback"] flanger_feedback: FloatParam = FlangerFeedback,
    #[id = "ch_on"] chorus_on: BoolParam = ChorusOn,
    #[id = "ch_mix"] chorus_mix: FloatParam = ChorusMix,
    #[id = "ch_rate"] chorus_rate: FloatParam = ChorusRate,
    #[id = "ch_depth"] chorus_depth: FloatParam = ChorusDepth,
    #[id = "dist_on"] distortion_on: BoolParam = DistortionOn,
    #[id = "dist_mix"] distortion_mix: FloatParam = DistortionMix,
    #[id = "dist_drive"] distortion_drive: FloatParam = DistortionDrive,
    #[id = "dist_hardness"] distortion_hardness: FloatParam = DistortionHardness,
    #[id = "dist_low_cut"] distortion_low_cut: FloatParam = DistortionLowCut,
    #[id = "dist_high_cut"] distortion_high_cut: FloatParam = DistortionHighCut,
    #[id = "pre_eq_on"] pre_eq_on: BoolParam = PreEqOn,
    #[id = "pre_low_cut"] pre_low_cut: FloatParam = PreLowCut,
    #[id = "pre_bass_freq"] pre_bass_frequency: FloatParam = PreBassFrequency,
    #[id = "pre_bass"] pre_bass: FloatParam = PreBass,
    #[id = "pre_treble_freq"] pre_treble_frequency: FloatParam = PreTrebleFrequency,
    #[id = "pre_treble"] pre_treble: FloatParam = PreTreble,
    #[id = "pre_high_cut"] pre_high_cut: FloatParam = PreHighCut,
    #[id = "post_eq_on"] post_eq_on: BoolParam = PostEqOn,
    #[id = "post_low_cut"] post_low_cut: FloatParam = PostLowCut,
    #[id = "post_bass_freq"] post_bass_frequency: FloatParam = PostBassFrequency,
    #[id = "post_bass"] post_bass: FloatParam = PostBass,
    #[id = "post_treble_freq"] post_treble_frequency: FloatParam = PostTrebleFrequency,
    #[id = "post_treble"] post_treble: FloatParam = PostTreble,
    #[id = "post_high_cut"] post_high_cut: FloatParam = PostHighCut,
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
    const NAME: &'static str = NAME;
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

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone())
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
    use nih_plug::prelude::{Param as _, ParamFlags, Plugin as _};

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
        assert_eq!(*de.preset_name.read().unwrap(), "Standard");
        // Only the bypass is the hosts' bypass.
        assert!(de.bypass.flags().contains(ParamFlags::BYPASS));
        assert!(!de.freeze.flags().contains(ParamFlags::BYPASS));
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
