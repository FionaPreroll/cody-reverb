//! The window, drawn with egui, in three tabs: the main controls with the effects and their order;
//! all parameters of the reverb and the effects; and the EQs with their curves. The frame around
//! them is the suite's (`cody_gui::window`): the header with the tabs, the presets, the
//! randomizer, which leaves the locked parameters alone, and the about window, which names the
//! libraries and the research.
//!
//! Only showing and setting parameters: the sliders are nih-plug's, which tell the host where an
//! automation gesture starts and ends, reset on a double click, and take typed values in the
//! system's language, through the core's parameter model. The curves come from the core too.

use std::sync::Arc;

use cody_gui::about::About;
use cody_gui::window::{self, Window};
use cody_gui::{theme, widgets};
use cody_reverb_core::about::{LIBRARIES, SOURCES};
use cody_reverb_core::chain::{Order, SLOTS};
use cody_reverb_core::eq::{self, Place};
use cody_reverb_core::i18n::{Lang, Param, Slot, Text};
use nih_plug::prelude::{Editor, ParamSetter, Plugin as _};
use nih_plug_egui::create_egui_editor;
use nih_plug_egui::egui;

use crate::{CodyReverb, CodyReverbParams};

/// The size of the window, in logical pixels.
pub const SIZE: (u32, u32) = (900, 640);

/// The tabs of the window, by their names.
const TABS: [Text; 3] = [Text::Main, Text::Details, Text::Eq];

/// What the window keeps between frames.
struct State {
    params: Arc<CodyReverbParams>,
    /// The frame of the window, with the open tab.
    window: Window,
}

/// The window of the plugin, for nih-plug.
#[must_use]
pub fn create(params: Arc<CodyReverbParams>) -> Option<Box<dyn Editor>> {
    let egui_state = params.editor_state.clone();
    create_egui_editor(
        egui_state,
        State {
            params,
            window: Window::default(),
        },
        |ctx, _| theme::apply(ctx),
        draw,
    )
}

/// Draws a frame of the window.
fn draw(ctx: &egui::Context, setter: &ParamSetter, state: &mut State) {
    let params = state.params.clone();
    let lang = params.lang;
    let about = About {
        description: Text::Description.get(lang),
        version: CodyReverb::VERSION,
        repository: CodyReverb::URL,
        libraries: &LIBRARIES,
        sources: &SOURCES,
    };
    window::draw(
        ctx,
        setter,
        params.as_ref(),
        &mut state.window,
        &TABS.map(|tab| tab.get(lang)),
        &about,
        |ui, tab| match TABS.get(tab) {
            Some(Text::Details) => details(ui, setter, &params),
            Some(Text::Eq) => eqs(ui, setter, &params),
            _ => main(ui, setter, &params),
        },
    );
}

/// The indices of parameters in the core's model, for the shared widgets.
fn indices(params: &[Param]) -> Vec<usize> {
    params.iter().map(|param| param.index()).collect()
}

/// A card with a heading and a grid of parameters.
fn section(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &CodyReverbParams,
    heading: &str,
    rows: &[Param],
) {
    widgets::section(ui, setter, params, heading, &indices(rows));
}

/// The main tab: the reverb's main controls, the effects with their switches and mixes, their
/// order, and the levels.
fn main(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyReverbParams) {
    let lang = params.lang;
    ui.horizontal_top(|ui| {
        section(
            ui,
            setter,
            params,
            Text::Reverb.get(lang),
            &[
                Param::Mix,
                Param::Size,
                Param::Time,
                Param::Damping,
                Param::Diffusion,
                Param::PreDelay,
                Param::Width,
                Param::Freeze,
            ],
        );
        section(
            ui,
            setter,
            params,
            Text::Effects.get(lang),
            &[
                Param::DegradeOn,
                Param::DegradeMix,
                Param::FlangerOn,
                Param::FlangerMix,
                Param::ChorusOn,
                Param::ChorusMix,
                Param::DistortionOn,
                Param::DistortionMix,
            ],
        );
    });
    ui.add_space(8.0);
    order(ui, setter, params);
    ui.add_space(8.0);
    section(
        ui,
        setter,
        params,
        Text::Levels.get(lang),
        &[Param::DryWet, Param::WetGain, Param::Output],
    );
}

/// The order of the chain: its places from first to last, each with buttons that move it
/// earlier or later.
fn order(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyReverbParams) {
    let lang = params.lang;
    let param = &params.order;
    let current = Order::from_value(params.value(Param::Order));
    theme::card(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_min_width(820.0);
            ui.strong(Text::Order.get(lang));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (position, slot) in current.slots().iter().enumerate() {
                    let mut moved = None;
                    ui.vertical(|ui| {
                        ui.set_width(150.0);
                        ui.label(format!("{}. {}", position + 1, slot_name(*slot, lang)));
                        ui.horizontal(|ui| {
                            let earlier = ui
                                .add_enabled(position > 0, egui::Button::new("<"))
                                .on_hover_text(Text::MoveEarlier.get(lang));
                            let later = ui
                                .add_enabled(position + 1 < SLOTS, egui::Button::new(">"))
                                .on_hover_text(Text::MoveLater.get(lang));
                            if earlier.clicked() {
                                moved = Some(current.moved(position, true));
                            } else if later.clicked() {
                                moved = Some(current.moved(position, false));
                            }
                        });
                    });
                    if let Some(moved) = moved {
                        let index = i32::try_from(moved.index()).unwrap_or(0);
                        setter.begin_set_parameter(param);
                        setter.set_parameter(param, index);
                        setter.end_set_parameter(param);
                    }
                }
            });
        });
    });
}

/// A place's name.
fn slot_name(slot: Slot, lang: Lang) -> &'static str {
    slot.name(lang)
}

/// The details tab: every parameter of the reverb and the effects, by section.
fn details(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyReverbParams) {
    let lang = params.lang;
    let left: [(&str, &[Param]); 4] = [
        (
            Text::Reverb.get(lang),
            &[
                Param::Size,
                Param::Time,
                Param::Bass,
                Param::Damping,
                Param::LowCrossover,
                Param::HighCrossover,
                Param::Diffusion,
            ],
        ),
        (
            Text::Modulation.get(lang),
            &[Param::ModDepth, Param::ModRate],
        ),
        (
            Text::Echoes.get(lang),
            &[Param::PreDelay, Param::EchoFeedback, Param::EchoMix],
        ),
        (
            Text::Ducking.get(lang),
            &[Param::DuckAmount, Param::DuckThreshold, Param::DuckRelease],
        ),
    ];
    let right: [(&str, &[Param]); 4] = [
        (
            Slot::Degrade.name(lang),
            &[
                Param::DegradeOn,
                Param::DegradeMix,
                Param::DegradeRate,
                Param::DegradeBits,
            ],
        ),
        (
            Slot::Flanger.name(lang),
            &[
                Param::FlangerOn,
                Param::FlangerMix,
                Param::FlangerRate,
                Param::FlangerDepth,
                Param::FlangerFeedback,
            ],
        ),
        (
            Slot::Chorus.name(lang),
            &[
                Param::ChorusOn,
                Param::ChorusMix,
                Param::ChorusRate,
                Param::ChorusDepth,
            ],
        ),
        (
            Slot::Distortion.name(lang),
            &[
                Param::DistortionOn,
                Param::DistortionMix,
                Param::DistortionDrive,
                Param::DistortionHardness,
                Param::DistortionLowCut,
                Param::DistortionHighCut,
            ],
        ),
    ];
    ui.horizontal_top(|ui| {
        for column in [left, right] {
            ui.vertical(|ui| {
                for (heading, rows) in column {
                    section(ui, setter, params, heading, rows);
                    ui.add_space(6.0);
                }
            });
        }
    });
}

/// The EQ tab: each EQ's curve and its parameters.
fn eqs(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyReverbParams) {
    let lang = params.lang;
    ui.horizontal_top(|ui| {
        for place in [Place::Pre, Place::Post] {
            let rows = match place {
                Place::Pre => [
                    Param::PreEqOn,
                    Param::PreLowCut,
                    Param::PreBassFrequency,
                    Param::PreBass,
                    Param::PreTrebleFrequency,
                    Param::PreTreble,
                    Param::PreHighCut,
                ],
                Place::Post => [
                    Param::PostEqOn,
                    Param::PostLowCut,
                    Param::PostBassFrequency,
                    Param::PostBass,
                    Param::PostTrebleFrequency,
                    Param::PostTreble,
                    Param::PostHighCut,
                ],
            };
            let settings = eq::settings(place, &|param| params.value(param));
            theme::card(ui, |ui| {
                ui.vertical(|ui| {
                    ui.strong(rows[0].name(lang));
                    ui.add_space(4.0);
                    widgets::curve(ui, &settings);
                    ui.add_space(6.0);
                    widgets::grid(ui, setter, params, rows[0].name(lang), &indices(&rows));
                });
            });
        }
    });
}
