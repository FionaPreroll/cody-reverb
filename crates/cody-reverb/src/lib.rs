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
use std::sync::{Arc, PoisonError, RwLock};

use cody_gui::Host;
use cody_model::model::Model;
use cody_reverb_core::engine::Engine;
use cody_reverb_core::i18n::{Factory, Lang, Param};
use cody_reverb_core::model::{MODEL, NAME};
use cody_reverb_core::params::Scale;
use cody_reverb_core::random::Locks;
use nih_plug::prelude::*;
use nih_plug_egui::EguiState;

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

/// The parameters that hosts automate and save with a project, built from the core's parameter
/// model (`cody_reverb_core::params`). Their IDs never change and are the core's; their names and
/// values are in the language of the operating system.
#[derive(Params)]
pub struct CodyReverbParams {
    /// The size of the window, and whether it is open.
    #[persist = "editor-state"]
    pub editor_state: Arc<EguiState>,
    /// The language of the names and values, the system's when the plugin was made.
    pub lang: Lang,
    /// The parameters the randomizer leaves alone.
    #[persist = "locks"]
    pub locks: RwLock<Locks>,
    /// The name of the preset last loaded, saved or randomized, which the window shows.
    #[persist = "preset-name"]
    pub preset_name: RwLock<String>,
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
    #[id = "dry_wet"]
    pub dry_wet: FloatParam,
    #[id = "wet_gain"]
    pub wet_gain: FloatParam,
    #[id = "fx_order"]
    pub order: IntParam,
    #[id = "deg_on"]
    pub degrade_on: BoolParam,
    #[id = "deg_mix"]
    pub degrade_mix: FloatParam,
    #[id = "deg_rate"]
    pub degrade_rate: FloatParam,
    #[id = "deg_bits"]
    pub degrade_bits: FloatParam,
    #[id = "fl_on"]
    pub flanger_on: BoolParam,
    #[id = "fl_mix"]
    pub flanger_mix: FloatParam,
    #[id = "fl_rate"]
    pub flanger_rate: FloatParam,
    #[id = "fl_depth"]
    pub flanger_depth: FloatParam,
    #[id = "fl_feedback"]
    pub flanger_feedback: FloatParam,
    #[id = "ch_on"]
    pub chorus_on: BoolParam,
    #[id = "ch_mix"]
    pub chorus_mix: FloatParam,
    #[id = "ch_rate"]
    pub chorus_rate: FloatParam,
    #[id = "ch_depth"]
    pub chorus_depth: FloatParam,
    #[id = "dist_on"]
    pub distortion_on: BoolParam,
    #[id = "dist_mix"]
    pub distortion_mix: FloatParam,
    #[id = "dist_drive"]
    pub distortion_drive: FloatParam,
    #[id = "dist_hardness"]
    pub distortion_hardness: FloatParam,
    #[id = "dist_low_cut"]
    pub distortion_low_cut: FloatParam,
    #[id = "dist_high_cut"]
    pub distortion_high_cut: FloatParam,
    #[id = "pre_eq_on"]
    pub pre_eq_on: BoolParam,
    #[id = "pre_low_cut"]
    pub pre_low_cut: FloatParam,
    #[id = "pre_bass_freq"]
    pub pre_bass_frequency: FloatParam,
    #[id = "pre_bass"]
    pub pre_bass: FloatParam,
    #[id = "pre_treble_freq"]
    pub pre_treble_frequency: FloatParam,
    #[id = "pre_treble"]
    pub pre_treble: FloatParam,
    #[id = "pre_high_cut"]
    pub pre_high_cut: FloatParam,
    #[id = "post_eq_on"]
    pub post_eq_on: BoolParam,
    #[id = "post_low_cut"]
    pub post_low_cut: FloatParam,
    #[id = "post_bass_freq"]
    pub post_bass_frequency: FloatParam,
    #[id = "post_bass"]
    pub post_bass: FloatParam,
    #[id = "post_treble_freq"]
    pub post_treble_frequency: FloatParam,
    #[id = "post_treble"]
    pub post_treble: FloatParam,
    #[id = "post_high_cut"]
    pub post_high_cut: FloatParam,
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

/// A host parameter for a choice of the core, e.g. the order of the chain, as an index.
fn choice(param: Param, lang: Lang) -> IntParam {
    let spec = param.spec();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the range of a choice is a few hundred whole numbers"
    )]
    let (min, max, default) = (spec.min as i32, spec.max as i32, spec.default as i32);
    IntParam::new(param.name(lang), default, IntRange::Linear { min, max })
        .with_value_to_string(Arc::new(move |value| {
            #[expect(clippy::cast_precision_loss, reason = "an index below 120")]
            let value = value as f32;
            spec.format(value, lang)
        }))
        .with_string_to_value(Arc::new(move |text| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "parsed values are clamped to the range"
            )]
            spec.parse(text).map(|value| value as i32)
        }))
}

impl CodyReverbParams {
    /// The parameters with their names and values in a language.
    #[must_use]
    pub fn new(lang: Lang) -> Self {
        Self {
            editor_state: EguiState::from_size(editor::SIZE.0, editor::SIZE.1),
            lang,
            locks: RwLock::new(Locks::default()),
            preset_name: RwLock::new(Factory::Default.name(lang).to_owned()),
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
            dry_wet: float(Param::DryWet, lang),
            wet_gain: float(Param::WetGain, lang),
            order: choice(Param::Order, lang),
            degrade_on: switch(Param::DegradeOn, lang),
            degrade_mix: float(Param::DegradeMix, lang),
            degrade_rate: float(Param::DegradeRate, lang),
            degrade_bits: float(Param::DegradeBits, lang),
            flanger_on: switch(Param::FlangerOn, lang),
            flanger_mix: float(Param::FlangerMix, lang),
            flanger_rate: float(Param::FlangerRate, lang),
            flanger_depth: float(Param::FlangerDepth, lang),
            flanger_feedback: float(Param::FlangerFeedback, lang),
            chorus_on: switch(Param::ChorusOn, lang),
            chorus_mix: float(Param::ChorusMix, lang),
            chorus_rate: float(Param::ChorusRate, lang),
            chorus_depth: float(Param::ChorusDepth, lang),
            distortion_on: switch(Param::DistortionOn, lang),
            distortion_mix: float(Param::DistortionMix, lang),
            distortion_drive: float(Param::DistortionDrive, lang),
            distortion_hardness: float(Param::DistortionHardness, lang),
            distortion_low_cut: float(Param::DistortionLowCut, lang),
            distortion_high_cut: float(Param::DistortionHighCut, lang),
            pre_eq_on: switch(Param::PreEqOn, lang),
            pre_low_cut: float(Param::PreLowCut, lang),
            pre_bass_frequency: float(Param::PreBassFrequency, lang),
            pre_bass: float(Param::PreBass, lang),
            pre_treble_frequency: float(Param::PreTrebleFrequency, lang),
            pre_treble: float(Param::PreTreble, lang),
            pre_high_cut: float(Param::PreHighCut, lang),
            post_eq_on: switch(Param::PostEqOn, lang),
            post_low_cut: float(Param::PostLowCut, lang),
            post_bass_frequency: float(Param::PostBassFrequency, lang),
            post_bass: float(Param::PostBass, lang),
            post_treble_frequency: float(Param::PostTrebleFrequency, lang),
            post_treble: float(Param::PostTreble, lang),
            post_high_cut: float(Param::PostHighCut, lang),
        }
    }

    /// The host parameter of a continuous parameter, if it is one.
    #[must_use]
    pub fn float(&self, param: Param) -> Option<&FloatParam> {
        match param {
            Param::Output => Some(&self.output),
            Param::Mix => Some(&self.mix),
            Param::Size => Some(&self.size),
            Param::Time => Some(&self.time),
            Param::Bass => Some(&self.bass),
            Param::Damping => Some(&self.damping),
            Param::LowCrossover => Some(&self.low_crossover),
            Param::HighCrossover => Some(&self.high_crossover),
            Param::Diffusion => Some(&self.diffusion),
            Param::ModDepth => Some(&self.mod_depth),
            Param::ModRate => Some(&self.mod_rate),
            Param::PreDelay => Some(&self.pre_delay),
            Param::EchoFeedback => Some(&self.echo_feedback),
            Param::EchoMix => Some(&self.echo_mix),
            Param::DuckAmount => Some(&self.duck_amount),
            Param::DuckThreshold => Some(&self.duck_threshold),
            Param::DuckRelease => Some(&self.duck_release),
            Param::Width => Some(&self.width),
            Param::DryWet => Some(&self.dry_wet),
            Param::WetGain => Some(&self.wet_gain),
            Param::DegradeMix => Some(&self.degrade_mix),
            Param::DegradeRate => Some(&self.degrade_rate),
            Param::DegradeBits => Some(&self.degrade_bits),
            Param::FlangerMix => Some(&self.flanger_mix),
            Param::FlangerRate => Some(&self.flanger_rate),
            Param::FlangerDepth => Some(&self.flanger_depth),
            Param::FlangerFeedback => Some(&self.flanger_feedback),
            Param::ChorusMix => Some(&self.chorus_mix),
            Param::ChorusRate => Some(&self.chorus_rate),
            Param::ChorusDepth => Some(&self.chorus_depth),
            Param::DistortionMix => Some(&self.distortion_mix),
            Param::DistortionDrive => Some(&self.distortion_drive),
            Param::DistortionHardness => Some(&self.distortion_hardness),
            Param::DistortionLowCut => Some(&self.distortion_low_cut),
            Param::DistortionHighCut => Some(&self.distortion_high_cut),
            Param::PreLowCut => Some(&self.pre_low_cut),
            Param::PreBassFrequency => Some(&self.pre_bass_frequency),
            Param::PreBass => Some(&self.pre_bass),
            Param::PreTrebleFrequency => Some(&self.pre_treble_frequency),
            Param::PreTreble => Some(&self.pre_treble),
            Param::PreHighCut => Some(&self.pre_high_cut),
            Param::PostLowCut => Some(&self.post_low_cut),
            Param::PostBassFrequency => Some(&self.post_bass_frequency),
            Param::PostBass => Some(&self.post_bass),
            Param::PostTrebleFrequency => Some(&self.post_treble_frequency),
            Param::PostTreble => Some(&self.post_treble),
            Param::PostHighCut => Some(&self.post_high_cut),
            _ => None,
        }
    }

    /// The host parameter of a switch, if it is one.
    #[must_use]
    pub fn switch(&self, param: Param) -> Option<&BoolParam> {
        match param {
            Param::Bypass => Some(&self.bypass),
            Param::Freeze => Some(&self.freeze),
            Param::DegradeOn => Some(&self.degrade_on),
            Param::FlangerOn => Some(&self.flanger_on),
            Param::ChorusOn => Some(&self.chorus_on),
            Param::DistortionOn => Some(&self.distortion_on),
            Param::PreEqOn => Some(&self.pre_eq_on),
            Param::PostEqOn => Some(&self.post_eq_on),
            _ => None,
        }
    }

    /// The host parameter of a choice, if it is one.
    #[must_use]
    pub fn choice(&self, param: Param) -> Option<&IntParam> {
        match param {
            Param::Order => Some(&self.order),
            _ => None,
        }
    }

    /// The current value of a parameter, in the units of the core; 0 or 1 for a switch.
    #[must_use]
    pub fn value(&self, param: Param) -> f32 {
        match param {
            Param::Output => self.output.value(),
            Param::Bypass => f32::from(u8::from(self.bypass.value())),
            Param::Mix => self.mix.value(),
            Param::Size => self.size.value(),
            Param::Time => self.time.value(),
            Param::Bass => self.bass.value(),
            Param::Damping => self.damping.value(),
            Param::LowCrossover => self.low_crossover.value(),
            Param::HighCrossover => self.high_crossover.value(),
            Param::Diffusion => self.diffusion.value(),
            Param::ModDepth => self.mod_depth.value(),
            Param::ModRate => self.mod_rate.value(),
            Param::PreDelay => self.pre_delay.value(),
            Param::EchoFeedback => self.echo_feedback.value(),
            Param::EchoMix => self.echo_mix.value(),
            Param::DuckAmount => self.duck_amount.value(),
            Param::DuckThreshold => self.duck_threshold.value(),
            Param::DuckRelease => self.duck_release.value(),
            Param::Width => self.width.value(),
            Param::Freeze => f32::from(u8::from(self.freeze.value())),
            Param::DryWet => self.dry_wet.value(),
            Param::WetGain => self.wet_gain.value(),
            #[expect(clippy::cast_precision_loss, reason = "an index below 120")]
            Param::Order => self.order.value() as f32,
            Param::DegradeOn => f32::from(u8::from(self.degrade_on.value())),
            Param::DegradeMix => self.degrade_mix.value(),
            Param::DegradeRate => self.degrade_rate.value(),
            Param::DegradeBits => self.degrade_bits.value(),
            Param::FlangerOn => f32::from(u8::from(self.flanger_on.value())),
            Param::FlangerMix => self.flanger_mix.value(),
            Param::FlangerRate => self.flanger_rate.value(),
            Param::FlangerDepth => self.flanger_depth.value(),
            Param::FlangerFeedback => self.flanger_feedback.value(),
            Param::ChorusOn => f32::from(u8::from(self.chorus_on.value())),
            Param::ChorusMix => self.chorus_mix.value(),
            Param::ChorusRate => self.chorus_rate.value(),
            Param::ChorusDepth => self.chorus_depth.value(),
            Param::DistortionOn => f32::from(u8::from(self.distortion_on.value())),
            Param::DistortionMix => self.distortion_mix.value(),
            Param::DistortionDrive => self.distortion_drive.value(),
            Param::DistortionHardness => self.distortion_hardness.value(),
            Param::DistortionLowCut => self.distortion_low_cut.value(),
            Param::DistortionHighCut => self.distortion_high_cut.value(),
            Param::PreEqOn => f32::from(u8::from(self.pre_eq_on.value())),
            Param::PreLowCut => self.pre_low_cut.value(),
            Param::PreBassFrequency => self.pre_bass_frequency.value(),
            Param::PreBass => self.pre_bass.value(),
            Param::PreTrebleFrequency => self.pre_treble_frequency.value(),
            Param::PreTreble => self.pre_treble.value(),
            Param::PreHighCut => self.pre_high_cut.value(),
            Param::PostEqOn => f32::from(u8::from(self.post_eq_on.value())),
            Param::PostLowCut => self.post_low_cut.value(),
            Param::PostBassFrequency => self.post_bass_frequency.value(),
            Param::PostBass => self.post_bass.value(),
            Param::PostTrebleFrequency => self.post_treble_frequency.value(),
            Param::PostTreble => self.post_treble.value(),
            Param::PostHighCut => self.post_high_cut.value(),
        }
    }
}

/// The parameters as the shared window sees them: by their indices in the core's model.
impl Host for CodyReverbParams {
    fn model(&self) -> &'static dyn Model {
        MODEL
    }

    fn lang(&self) -> Lang {
        self.lang
    }

    fn float(&self, index: usize) -> Option<&FloatParam> {
        Param::from_index(index).and_then(|param| Self::float(self, param))
    }

    fn switch(&self, index: usize) -> Option<&BoolParam> {
        Param::from_index(index).and_then(|param| Self::switch(self, param))
    }

    fn choice(&self, index: usize) -> Option<&IntParam> {
        Param::from_index(index).and_then(|param| Self::choice(self, param))
    }

    fn bypass(&self) -> Option<&BoolParam> {
        Some(&self.bypass)
    }

    fn is_locked(&self, index: usize) -> bool {
        self.locks
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .shared()
            .is_locked(index)
    }

    fn set_locked(&self, index: usize, locked: bool) {
        if let Some(param) = Param::from_index(index) {
            self.locks
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .set(param, locked);
        }
    }

    fn locks(&self) -> cody_model::random::Locks {
        self.locks
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .shared()
            .clone()
    }

    fn preset_name(&self) -> &RwLock<String> {
        &self.preset_name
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
