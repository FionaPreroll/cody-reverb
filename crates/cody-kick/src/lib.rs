//! Cody Kick as a VST3 and CLAP plugin: connects the logic of `cody-kick-core` to the hosts
//! through nice-plug.
//!
//! This crate only translates between nice-plug and `cody-kick-core`: the host's parameters, its
//! tempo and its notes, the pitch and level curves, which the window draws and the project saves
//! beside the parameters (`cody_glue::Curves`), and the files of the punch's samples, which it reads outside the audio
//! thread and hands to it without locks (`sample`); everything that can be tested without a host
//! lives there. clap-validator and pluginval check the hosts' side in CI, see
//! `docs/DEVELOPMENT.md`.

use std::num::NonZeroU32;
use std::sync::Arc;

use cody_dsp::curve::Curve;
use cody_dsp::time::{Note, Transport};
pub use cody_glue::system_lang;
use cody_kick_core::engine::Engine;
use cody_kick_core::i18n::Param;
use cody_kick_core::model::{MODEL, NAME};
use cody_kick_core::params::Shape;
use cody_kick_core::random::Locks;
use nice_plug::prelude::*;

use crate::sample::Handover;

pub mod editor;
pub mod sample;

/// The plugin's ID for CLAP hosts. Never change it: hosts find saved plugins by it.
pub const CLAP_ID: &str = "io.github.fionapreroll.cody-kick";

/// The plugin's ID for VST3 hosts. Never change it: hosts find saved plugins by it.
pub const VST3_CLASS_ID: [u8; 16] = [
    0xe7, 0x38, 0x00, 0xea, 0x18, 0x51, 0x97, 0x47, 0x15, 0xd8, 0x76, 0xa7, 0xb2, 0x40, 0x01, 0xa6,
];

/// The most notes the plugin takes in a block; it leaves out further ones.
const MAX_NOTES: usize = 1_024;

/// The plugin, as the hosts load it.
pub struct CodyKick {
    params: Arc<CodyKickParams>,
    engine: Engine,
    sample_rate: f32,
    /// The notes of a block, made once, so the audio thread doesn't allocate.
    notes: Vec<Note>,
    /// The samples of the punch on their way to the audio thread and back.
    samples: Handover,
    /// The curves the engine plays, and the versions of the window's it took them from.
    curves: [(Curve, u32); 2],
}

cody_glue::params! {
    /// The parameters that hosts automate and save with a project, built from the core's parameter
    /// model (`cody_kick_core::params`). Their IDs never change and are the core's; their names
    /// and values are in the language of the operating system. Hosts list them in this order.
    pub struct CodyKickParams for Param {
        model: MODEL,
        locks: Locks,
        window: editor::SIZE,
        bypass: Bypass,
        saved: {
            /// Where the punch's sample is, which the plugin loads again with the project; empty
            /// for none.
            sample: String = "punch-sample",
        },
    }
    #[id = "output"] output: FloatParam = Output,
    #[id = "bypass"] bypass: BoolParam = Bypass,
    #[id = "tune"] tune: FloatParam = Tune,
    #[id = "velocity"] velocity: FloatParam = Velocity,
    #[id = "wave"] wave: IntParam = Wave,
    #[id = "punch"] punch: IntParam = Punch,
    #[id = "punch_level"] punch_level: FloatParam = PunchLevel,
    #[id = "punch_decay"] punch_decay: FloatParam = PunchDecay,
    #[id = "punch_tone"] punch_tone: FloatParam = PunchTone,
    #[id = "punch_distort"] punch_distorted: BoolParam = PunchDistorted,
    #[id = "dist_1_on"] stage_1: BoolParam = Stage1,
    #[id = "dist_1_drive"] stage_1_drive: FloatParam = Stage1Drive,
    #[id = "dist_1_hardness"] stage_1_hardness: FloatParam = Stage1Hardness,
    #[id = "dist_1_low_cut"] stage_1_low_cut: FloatParam = Stage1LowCut,
    #[id = "dist_1_high_cut"] stage_1_high_cut: FloatParam = Stage1HighCut,
    #[id = "dist_2_on"] stage_2: BoolParam = Stage2,
    #[id = "dist_2_drive"] stage_2_drive: FloatParam = Stage2Drive,
    #[id = "dist_2_hardness"] stage_2_hardness: FloatParam = Stage2Hardness,
    #[id = "dist_2_low_cut"] stage_2_low_cut: FloatParam = Stage2LowCut,
    #[id = "dist_2_high_cut"] stage_2_high_cut: FloatParam = Stage2HighCut,
    #[id = "dist_3_on"] stage_3: BoolParam = Stage3,
    #[id = "dist_3_drive"] stage_3_drive: FloatParam = Stage3Drive,
    #[id = "dist_3_hardness"] stage_3_hardness: FloatParam = Stage3Hardness,
    #[id = "dist_3_low_cut"] stage_3_low_cut: FloatParam = Stage3LowCut,
    #[id = "dist_3_high_cut"] stage_3_high_cut: FloatParam = Stage3HighCut,
    #[id = "dist_4_on"] stage_4: BoolParam = Stage4,
    #[id = "dist_4_drive"] stage_4_drive: FloatParam = Stage4Drive,
    #[id = "dist_4_hardness"] stage_4_hardness: FloatParam = Stage4Hardness,
    #[id = "dist_4_low_cut"] stage_4_low_cut: FloatParam = Stage4LowCut,
    #[id = "dist_4_high_cut"] stage_4_high_cut: FloatParam = Stage4HighCut,
    #[id = "rb_on"] reverse: BoolParam = Reverse,
    #[id = "rb_level"] reverse_level: FloatParam = ReverseLevel,
    #[id = "rb_length"] reverse_length: FloatParam = ReverseLength,
    #[id = "rb_pitch"] reverse_pitch: FloatParam = ReversePitch,
    #[id = "rb_bend"] reverse_bend: FloatParam = ReverseBend,
    #[id = "rb_duck"] reverse_duck: FloatParam = ReverseDuck,
}

/// The sample rate the plugin starts with, until the host activates it with its own.
const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;

impl Default for CodyKick {
    fn default() -> Self {
        Self {
            params: Arc::new(CodyKickParams::new(system_lang())),
            engine: Engine::new(DEFAULT_SAMPLE_RATE),
            sample_rate: DEFAULT_SAMPLE_RATE,
            notes: Vec::with_capacity(MAX_NOTES),
            samples: Handover::default(),
            curves: [(Curve::default(), u32::MAX); 2],
        }
    }
}

impl CodyKick {
    /// Hands the engine the parameters' current values, and the curves the window changed since
    /// it last looked, without locks or allocations.
    fn update_engine(&mut self) {
        let params = &self.params;
        self.engine.set_params(&|param| params.value(param));
        let store = params.curves.store();
        for (shape, (curve, seen)) in Shape::ALL.into_iter().zip(&mut self.curves) {
            if store.take(shape.index(), curve, seen) {
                self.engine.set_curve(shape, curve);
            }
        }
    }
}

/// A note of nice-plug as the core's, if it starts or ends one on a key. CLAP hosts may also end
/// notes on any key, which nih-plug handed over as a key that no control has; those are left out.
fn note(event: &NoteEvent<()>) -> Option<Note> {
    let (timing, key, velocity, on) = match *event {
        NoteEvent::NoteOn {
            timing,
            key,
            velocity,
            ..
        } => (timing, key, velocity, true),
        NoteEvent::NoteOff {
            timing,
            key,
            velocity,
            ..
        } => (timing, key, velocity, false),
        _ => return None,
    };
    Some(Note {
        at: usize::try_from(timing).unwrap_or(usize::MAX),
        key: key.number()?,
        velocity,
        on,
    })
}

impl Plugin for CodyKick {
    const NAME: &'static str = NAME;
    const VENDOR: &'static str = "FionaPreroll";
    const URL: &'static str = "https://github.com/FionaPreroll/cody-sound-suite";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    /// An instrument: no input, the kick on both channels of the output.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    /// The keys that strike the kick, see `cody_kick_core::engine`.
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;

    type SysExMessage = ();
    // Not for the samples, see `sample`.
    type BackgroundTask = ();
    type Editor = cody_gui::app::Editor<editor::State>;

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(
            self.params.clone(),
            self.samples.loader(self.params.clone()),
        )
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        // The filters of the distortion depend on the rate: made here, outside the audio thread,
        // with the sample the engine plays.
        if (buffer_config.sample_rate - self.sample_rate).abs() > f32::EPSILON {
            self.sample_rate = buffer_config.sample_rate;
            let sample = self.engine.swap_sample(None);
            self.engine = Engine::new(self.sample_rate);
            self.engine.swap_sample(sample);
            // The new engine has the default curves: it takes the window's anew.
            for (_, seen) in &mut self.curves {
                *seen = u32::MAX;
            }
        }
        // The sample the project names, e.g. one it was saved with; outside the audio thread.
        self.samples.settle(&mut self.engine, &self.params);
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
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        self.update_engine();
        self.samples.take(&mut self.engine);
        let host = context.transport();
        let transport = Transport::from_host(
            host.playing,
            host.tempo,
            host.pos_beats(),
            host.time_sig_numerator.zip(host.time_sig_denominator),
        );
        self.notes.clear();
        while let Some(event) = context.next_event() {
            if let Some(note) = note(&event)
                && self.notes.len() < MAX_NOTES
            {
                self.notes.push(note);
            }
        }
        self.engine
            .process(buffer.as_slice(), &transport, &self.notes);
        // A reverse bass swells after a silence into the next beat: until it has, the host must
        // not put the plugin to sleep.
        if self.engine.is_sounding() {
            ProcessStatus::KeepAlive
        } else {
            ProcessStatus::Normal
        }
    }
}

impl ClapPlugin for CodyKick {
    const CLAP_ID: &'static str = CLAP_ID;
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A kick drum synthesizer.");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> =
        Some("https://github.com/FionaPreroll/cody-sound-suite/issues");
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Drum,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for CodyKick {
    const VST3_CLASS_ID: [u8; 16] = VST3_CLASS_ID;
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Instrument,
        Vst3SubCategory::Drum,
        Vst3SubCategory::Synth,
    ];
}

nice_export_clap!(CodyKick);
nice_export_vst3!(CodyKick);

#[cfg(test)]
mod tests {
    use super::{CodyKick, CodyKickParams, note, system_lang};
    use cody_kick_core::i18n::{Lang, Param};
    use cody_kick_core::params::Shape;
    use nice_plug::midi::{Channel, Key, VoiceID};
    use nice_plug::prelude::{NoteEvent, Param as _, ParamFlags, Plugin as _};

    #[test]
    fn parameters_have_names_in_both_languages() {
        for lang in Lang::ALL {
            let params = CodyKickParams::new(lang);
            assert_eq!(params.output.name(), Param::Output.name(lang));
            assert_eq!(params.bypass.name(), Param::Bypass.name(lang));
            assert_eq!(params.wave.name(), Param::Wave.name(lang));
            assert_eq!(params.punch_tone.name(), Param::PunchTone.name(lang));
            assert_eq!(params.stage_2.name(), Param::Stage2.name(lang));
        }
        let de = CodyKickParams::new(Lang::De);
        assert_eq!(de.wave.to_string(), "Sinus");
        assert_eq!(de.punch.to_string(), "Klick");
        assert_eq!(de.stage_1.to_string(), "An");
        assert_eq!(*de.preset_name.read().unwrap(), "Standard");
        // Only the bypass is the hosts' bypass.
        assert!(de.bypass.flags().contains(ParamFlags::BYPASS));
        assert!(!de.reverse.flags().contains(ParamFlags::BYPASS));
    }

    #[test]
    fn host_parameters_start_at_the_cores_defaults() {
        let params = CodyKickParams::new(Lang::En);
        for param in Param::ALL {
            let spec = param.spec();
            assert!(
                (params.value(param) - spec.default).abs() < 1e-3,
                "{}",
                spec.id
            );
        }
    }

    #[test]
    fn the_plugin_lists_its_parameters_by_the_cores_ids() {
        let plugin = CodyKick::default();
        let ids: Vec<String> = plugin
            .params()
            .param_map()
            .into_iter()
            .map(|(id, ..)| id)
            .collect();
        let expected: Vec<&str> = Param::ALL.iter().map(|param| param.spec().id).collect();
        assert_eq!(ids, expected);
        assert!(Lang::ALL.contains(&system_lang()));
    }

    #[test]
    fn the_engine_takes_the_curves_of_the_window() {
        let mut plugin = CodyKick::default();
        plugin.update_engine();
        let level = Shape::Level.spec().default_curve();
        assert_eq!(plugin.engine.settings().curve(Shape::Level), &level);
        let mut short = level;
        if let Some(last) = short.points_mut().last_mut() {
            last.seconds = 0.05;
        }
        plugin
            .params
            .curves
            .store()
            .set(Shape::Level.index(), &short);
        plugin.update_engine();
        assert_eq!(plugin.engine.settings().curve(Shape::Level), &short);
    }

    #[test]
    fn notes_of_the_host_as_the_cores() {
        let on = NoteEvent::NoteOn {
            timing: 12,
            voice_id: VoiceID::Wildcard,
            channel: Channel::Number(0),
            key: Key::Number(36),
            velocity: 0.5,
        };
        let core = note(&on).unwrap();
        assert_eq!((core.at, core.key, core.on), (12, 36, true));
        let off = NoteEvent::NoteOff {
            timing: 3,
            voice_id: VoiceID::Wildcard,
            channel: Channel::Number(0),
            key: Key::Number(38),
            velocity: 0.0,
        };
        assert!(!note(&off).unwrap().on);
        let choke = NoteEvent::Choke {
            timing: 0,
            voice_id: VoiceID::Wildcard,
            channel: Channel::Number(0),
            key: Key::Number(36),
        };
        assert_eq!(note(&choke), None);
        let off_on_any_key = NoteEvent::NoteOff {
            timing: 0,
            voice_id: VoiceID::Wildcard,
            channel: Channel::Wildcard,
            key: Key::Wildcard,
            velocity: 0.0,
        };
        assert_eq!(note(&off_on_any_key), None);
    }
}
