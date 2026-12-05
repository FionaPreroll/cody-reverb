//! The window, drawn with egui, in three tabs: the kick, with its pitch curve, tone, level, punch
//! and reverse bass; the points of the pitch curve in a table; and the four stages of the
//! distortion. The first two show the pitch curve, which the mouse drags, over the level
//! (`cody_gui::curve_editor`). The frame around them is the suite's (`cody_gui::window`): the
//! header with the tabs, the presets, the randomizer and the about window.
//!
//! Only showing and setting parameters: the sliders are nih-plug's, the curve's handles set the
//! same parameters with the same gestures.

use std::sync::Arc;

use cody_gui::about::About;
use cody_gui::curve_editor::{self, Editable, Shade};
use cody_gui::window::{self, Window};
use cody_gui::{theme, widgets};
use cody_kick_core::about::{LIBRARIES, SOURCES};
use cody_kick_core::engine::Settings;
use cody_kick_core::i18n::{Param, Text};
use nih_plug::prelude::{Editor, ParamSetter, Plugin as _};
use nih_plug_egui::create_egui_editor;
use nih_plug_egui::egui::{self, Color32, Stroke, Vec2};

use crate::{CodyKick, CodyKickParams};

/// The size of the window, in logical pixels.
pub const SIZE: (u32, u32) = (900, 800);

/// The tabs of the window, by their names.
const TABS: [Text; 3] = [Text::Kick, Text::Curve, Text::Distortion];

/// The semitones between the lines across the curve: an octave.
const OCTAVE: f32 = 12.0;

/// What the window keeps between frames.
struct State {
    params: Arc<CodyKickParams>,
    /// The frame of the window, with the open tab.
    window: Window,
}

/// The window of the plugin, for nih-plug.
#[must_use]
pub fn create(params: Arc<CodyKickParams>) -> Option<Box<dyn Editor>> {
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
        version: CodyKick::VERSION,
        repository: CodyKick::URL,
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
            Some(Text::Curve) => {
                curve(ui, setter, &params);
                ui.add_space(8.0);
                points(ui, setter, &params);
            }
            Some(Text::Distortion) => distortion(ui, setter, &params),
            _ => {
                curve(ui, setter, &params);
                ui.add_space(8.0);
                kick(ui, setter, &params);
            }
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
    params: &CodyKickParams,
    heading: &str,
    rows: &[Param],
) {
    widgets::section(ui, setter, params, heading, &indices(rows));
}

/// The pitch curve, which the mouse drags, over the level, with its legend.
fn curve(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyKickParams) {
    let lang = params.lang;
    let settings = Settings::from_params(&|param| params.value(param));
    let points = Param::POINTS.map(|point| point.map(Param::index));
    theme::card(ui, |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.strong(Text::PitchCurve.get(lang));
                ui.add_space(16.0);
                legend(ui, theme::ACCENT, Text::PitchCurve.get(lang));
                legend(ui, theme::WEAK, Text::Level.get(lang));
            });
            ui.add_space(4.0);
            curve_editor::show(
                ui,
                setter,
                params,
                "pitch curve",
                &Editable {
                    start: Param::PitchStart.index(),
                    points: &points,
                    step: OCTAVE,
                },
                Some(&Shade {
                    start: 0.0,
                    points: &settings.amp,
                }),
                Text::CurveHint.get(lang),
            );
        });
    });
}

/// An entry of the legend: a line in a color and its name.
fn legend(ui: &mut egui::Ui, color: Color32, name: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 12.0), egui::Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(2.0_f32, color));
    ui.small(name);
    ui.add_space(10.0);
}

/// The tab of the kick: its tone and punch on the left, its level and reverse bass on the right,
/// so both columns are about as long.
fn kick(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyKickParams) {
    let lang = params.lang;
    let column = |ui: &mut egui::Ui, sections: [(Text, &[Param]); 2]| {
        ui.vertical(|ui| {
            for (index, (heading, rows)) in sections.into_iter().enumerate() {
                if index > 0 {
                    ui.add_space(6.0);
                }
                section(ui, setter, params, heading.get(lang), rows);
            }
        });
    };
    ui.horizontal_top(|ui| {
        column(
            ui,
            [
                (
                    Text::Tone,
                    &[Param::Tune, Param::Wave, Param::Velocity, Param::Output],
                ),
                (
                    Text::Punch,
                    &[
                        Param::Punch,
                        Param::PunchLevel,
                        Param::PunchDecay,
                        Param::PunchTone,
                        Param::PunchDistorted,
                    ],
                ),
            ],
        );
        column(
            ui,
            [
                (
                    Text::Level,
                    &[Param::Attack, Param::Hold, Param::Decay, Param::DecayBend],
                ),
                (
                    Text::ReverseBass,
                    &[
                        Param::Reverse,
                        Param::ReverseLevel,
                        Param::ReverseLength,
                        Param::ReversePitch,
                        Param::ReverseBend,
                        Param::ReverseDuck,
                    ],
                ),
            ],
        );
    });
}

/// The tab of the pitch curve's points: a table with the start and a row for each point, with
/// its time, pitch and bend, and what the keys do.
fn points(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyKickParams) {
    let lang = params.lang;
    let names: Vec<String> = (1..=Param::POINTS.len())
        .map(|number| format!("{} {number}", Text::Point.get(lang)))
        .collect();
    let start = [None, Some(Param::PitchStart.index()), None];
    let cells = Param::POINTS.map(|point| point.map(|param| Some(param.index())));
    let mut rows: Vec<(&str, &[Option<usize>])> = vec![(Text::Start.get(lang), &start)];
    rows.extend(
        names
            .iter()
            .zip(&cells)
            .map(|(name, cells)| (name.as_str(), cells.as_slice())),
    );
    theme::card(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_min_width(820.0);
            widgets::table(
                ui,
                setter,
                params,
                "points",
                &[Text::Time, Text::Pitch, Text::Bend].map(|text| text.get(lang)),
                &rows,
            );
            ui.add_space(6.0);
            ui.weak(Text::KeysHint.get(lang));
        });
    });
}

/// The tab of the distortion: its four stages, each with its switch, drive, hardness and filters.
fn distortion(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyKickParams) {
    let lang = params.lang;
    let stage = |ui: &mut egui::Ui, stage: [Param; 5]| {
        let heading = stage.first().map_or("", |on| on.name(lang));
        section(ui, setter, params, heading, &stage);
    };
    let [first, second, third, fourth] = Param::STAGES;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            stage(ui, first);
            ui.add_space(6.0);
            stage(ui, third);
        });
        ui.vertical(|ui| {
            stage(ui, second);
            ui.add_space(6.0);
            stage(ui, fourth);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::TABS;
    use cody_kick_core::i18n::Lang;

    #[test]
    fn the_tabs_have_names() {
        for lang in Lang::ALL {
            assert!(TABS.iter().all(|tab| !tab.get(lang).is_empty()));
        }
    }
}
