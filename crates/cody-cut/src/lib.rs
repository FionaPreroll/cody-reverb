//! Cody Cut as a VST3 and CLAP plugin: connects the logic of `cody-cut-core` to the hosts through
//! nice-plug.
//!
//! This crate only translates between nice-plug and `cody-cut-core`: the host's parameters, its
//! transport and its notes; everything that can be tested without a host lives there.
//! clap-validator and pluginval check the hosts' side in CI, see `docs/DEVELOPMENT.md`.

use std::num::NonZeroU32;
use std::sync::Arc;

use cody_cut_core::engine::Engine;
use cody_cut_core::i18n::Param;
use cody_cut_core::model::{MODEL, NAME};
use cody_cut_core::random::Locks;
use cody_dsp::time::{Note, Transport};
use cody_glue::Playhead;
pub use cody_glue::system_lang;
use nice_plug::prelude::*;

pub mod editor;

/// The plugin's ID for CLAP hosts. Never change it: hosts find saved plugins by it.
pub const CLAP_ID: &str = "io.github.fionapreroll.cody-cut";

/// The plugin's ID for VST3 hosts. Never change it: hosts find saved plugins by it.
pub const VST3_CLASS_ID: [u8; 16] = [
    0xe0, 0xfc, 0x9a, 0xd0, 0x27, 0xb8, 0xac, 0xb0, 0x42, 0x90, 0x20, 0xa1, 0xcb, 0x0e, 0xe3, 0xfd,
];

/// The most notes the plugin takes in a block; it leaves out further ones.
const MAX_NOTES: usize = 1_024;

/// The plugin, as the hosts load it.
pub struct CodyCut {
    params: Arc<CodyCutParams>,
    engine: Engine,
    sample_rate: f32,
    /// The notes of a block, made once, so the audio thread doesn't allocate.
    notes: Vec<Note>,
    /// Where the transport stands, for the window.
    playhead: Arc<Playhead>,
}

cody_glue::params! {
    /// The parameters that hosts automate and save with a project, built from the core's parameter
    /// model (`cody_cut_core::params`). Their IDs never change and are the core's; their names
    /// and values are in the language of the operating system. Hosts list them in this order.
    pub struct CodyCutParams for Param {
        model: MODEL,
        locks: Locks,
        window: editor::SIZE,
        bypass: Bypass,
    }
    #[id = "output"] output: FloatParam = Output,
    #[id = "bypass"] bypass: BoolParam = Bypass,
    #[id = "mix"] mix: FloatParam = Mix,
    #[id = "cut_on"] cutting: BoolParam = Cutting,
    #[id = "style"] style: IntParam = Style,
    #[id = "grid"] grid: IntParam = Grid,
    #[id = "phrase"] phrase: IntParam = Phrase,
    #[id = "density"] density: FloatParam = Density,
    #[id = "repeats"] repeats: FloatParam = Repeats,
    #[id = "chaos"] chaos: FloatParam = Chaos,
    #[id = "roll_chance"] roll_chance: FloatParam = RollChance,
    #[id = "roll_length"] roll_length: FloatParam = RollLength,
    #[id = "roll_speed"] roll_speed: FloatParam = RollSpeed,
    #[id = "accel"] accel: FloatParam = Accel,
    #[id = "seed"] seed: FloatParam = Seed,
    #[id = "fade"] fade: FloatParam = Fade,
    #[id = "snap"] snap: BoolParam = Snap,
    #[id = "snap_range"] snap_range: FloatParam = SnapRange,
    #[id = "snap_sensitivity"] sensitivity: FloatParam = Sensitivity,
    #[id = "fx_reverse"] reverse: FloatParam = Reverse,
    #[id = "fx_pitch"] pitch: FloatParam = Pitch,
    #[id = "fx_pitch_range"] pitch_range: FloatParam = PitchRange,
    #[id = "fx_tape"] tape_stop: FloatParam = TapeStop,
    #[id = "fx_gate"] gate: FloatParam = Gate,
    #[id = "fx_gate_length"] gate_length: FloatParam = GateLength,
    #[id = "fx_crush"] crush: FloatParam = Crush,
    #[id = "fx_crush_bits"] crush_bits: FloatParam = CrushBits,
    #[id = "fx_crush_rate"] crush_rate: FloatParam = CrushRate,
    #[id = "fx_filter"] filter: FloatParam = Filter,
}

/// The sample rate the plugin starts with, until the host activates it with its own.
const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;

impl Default for CodyCut {
    fn default() -> Self {
        Self {
            params: Arc::new(CodyCutParams::new(system_lang())),
            engine: Engine::new(DEFAULT_SAMPLE_RATE),
            sample_rate: DEFAULT_SAMPLE_RATE,
            notes: Vec::with_capacity(MAX_NOTES),
            playhead: Arc::new(Playhead::default()),
        }
    }
}

impl CodyCut {
    /// Hands the engine the parameters' current values.
    fn update_engine(&mut self) {
        let params = &self.params;
        self.engine.set_params(&|param| params.value(param));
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

impl Plugin for CodyCut {
    const NAME: &'static str = NAME;
    const VENDOR: &'static str = "FionaPreroll";
    const URL: &'static str = "https://github.com/FionaPreroll/cody-sound-suite";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    /// The keys that cut, roll and reverse, see `cody_cut_core::engine`.
    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;

    type SysExMessage = ();
    type BackgroundTask = ();
    type Editor = cody_gui::app::Editor<editor::State>;

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.params.clone(), self.playhead.clone())
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        // The recording depends on the rate: allocated here, outside the audio thread.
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
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        self.update_engine();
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
        let samples = buffer.samples();
        self.engine
            .process(buffer.as_slice(), &transport, &self.notes);
        self.playhead.set(
            transport.beats_at(samples, self.sample_rate),
            transport.bar_beats,
        );
        // It records the input and plays it later: never silent because its input is.
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for CodyCut {
    const CLAP_ID: &'static str = CLAP_ID;
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A breakbeat cutter.");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> =
        Some("https://github.com/FionaPreroll/cody-sound-suite/issues");
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Glitch,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for CodyCut {
    const VST3_CLASS_ID: [u8; 16] = VST3_CLASS_ID;
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx];
}

nice_export_clap!(CodyCut);
nice_export_vst3!(CodyCut);

#[cfg(test)]
mod tests {
    use super::{CodyCut, CodyCutParams, note, system_lang};
    use cody_cut_core::i18n::{Lang, Param};
    use nice_plug::midi::{Channel, Key, VoiceID};
    use nice_plug::prelude::{NoteEvent, Param as _, ParamFlags, Plugin as _};

    #[test]
    fn parameters_have_names_in_both_languages() {
        for lang in Lang::ALL {
            let params = CodyCutParams::new(lang);
            assert_eq!(params.output.name(), Param::Output.name(lang));
            assert_eq!(params.bypass.name(), Param::Bypass.name(lang));
            assert_eq!(params.style.name(), Param::Style.name(lang));
            assert_eq!(params.snap.name(), Param::Snap.name(lang));
        }
        let de = CodyCutParams::new(Lang::De);
        assert_eq!(de.grid.to_string(), "1/16");
        assert_eq!(de.style.to_string(), "Klassisch");
        assert_eq!(de.snap.to_string(), "An");
        assert_eq!(*de.preset_name.read().unwrap(), "Standard");
        // Only the bypass is the hosts' bypass.
        assert!(de.bypass.flags().contains(ParamFlags::BYPASS));
        assert!(!de.cutting.flags().contains(ParamFlags::BYPASS));
    }

    #[test]
    fn host_parameters_start_at_the_cores_defaults() {
        let params = CodyCutParams::new(Lang::En);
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
        let plugin = CodyCut::default();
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
