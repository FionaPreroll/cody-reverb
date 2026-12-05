//! The window, drawn with egui, in three tabs: the kick, with its curves, tone, punch and reverse
//! bass; the points of both curves in tables; and the four stages of the distortion. The first two
//! show the pitch or the level curve, as a switch picks, which the mouse edits, over the other
//! (`cody_gui::curve_editor`). The frame around them is the suite's (`cody_gui::window`): the
//! header with the tabs, the presets, the randomizer and the about window.
//!
//! Only showing and setting parameters and curves: the sliders are nice-plug's, the curves go to
//! the plugin's store (`cody_glue::Curves`). The punch's section has a button that picks a
//! sample's file, which the dialog's thread loads (`crate::sample`), and shows its name.

use std::sync::Arc;
use std::time::Duration;

use cody_glue::Host as _;
use cody_gui::about::About;
use cody_gui::browse::Dialog;
use cody_gui::curve_editor::{self, Headings, Shade};
use cody_gui::window::{self, Window};
use cody_gui::{theme, widgets};
use cody_kick_core::about::{LIBRARIES, SOURCES};
use cody_kick_core::i18n::{Lang, Param, Text};
use cody_kick_core::params::Shape;
use cody_kick_core::sample::EXTENSIONS;
use egui::{self, Color32, Stroke, Vec2};
use nice_plug::prelude::{ParamSetter, Plugin as _};

use crate::sample::Loader;
use crate::{CodyKick, CodyKickParams};

/// The size of the window, in logical pixels.
pub const SIZE: (u32, u32) = (900, 830);

/// How often the window draws again while the dialog is open or a sample loads.
const POLL: Duration = Duration::from_millis(100);

/// The tabs of the window, by their names.
const TABS: [Text; 3] = [Text::Kick, Text::Curve, Text::Distortion];

/// The height of a table of points before it scrolls, in logical pixels.
const TABLE_HEIGHT: f32 = 330.0;

/// What the window keeps between frames.
pub struct State {
    params: Arc<CodyKickParams>,
    /// The frame of the window, with the open tab.
    window: Window,
    /// The punch's sample.
    samples: Samples,
    /// The curve the editor shows.
    shape: Shape,
}

/// The punch's sample, as the window sees it: the dialog that picks its file and the loader that
/// loads it on the dialog's thread and tells what it loaded.
struct Samples {
    dialog: Dialog,
    loader: Loader,
}

/// The window of the plugin, for nice-plug.
#[must_use]
pub fn create(params: Arc<CodyKickParams>, loader: Loader) -> Option<cody_gui::app::Editor<State>> {
    let editor_state = params.editor_state.clone();
    cody_gui::app::editor(
        CodyKick::NAME,
        editor_state,
        State {
            params,
            window: Window::default(),
            samples: Samples {
                dialog: Dialog::default(),
                loader,
            },
            shape: Shape::Pitch,
        },
        draw,
    )
}

/// Draws a frame of the window.
fn draw(ui: &mut egui::Ui, setter: &ParamSetter, state: &mut State) {
    let params = state.params.clone();
    let lang = params.lang;
    let about = About {
        description: Text::Description.get(lang),
        version: CodyKick::VERSION,
        repository: CodyKick::URL,
        libraries: &LIBRARIES,
        sources: &SOURCES,
    };
    // The dialog stays open until the sample is loaded.
    if state.samples.dialog.is_open() {
        ui.ctx().request_repaint_after(POLL);
    }
    let samples = &state.samples;
    let shape = &mut state.shape;
    window::draw(
        ui,
        setter,
        params.as_ref(),
        &mut state.window,
        &TABS.map(|tab| tab.get(lang)),
        &about,
        |ui, tab| match TABS.get(tab) {
            Some(Text::Curve) => {
                curve(ui, setter, &params, shape);
                ui.add_space(8.0);
                points(ui, setter, &params);
            }
            Some(Text::Distortion) => distortion(ui, setter, &params),
            _ => {
                curve(ui, setter, &params, shape);
                ui.add_space(8.0);
                kick(ui, setter, &params, samples);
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

/// The name of a curve, in the legend and over its table.
const fn name(shape: Shape) -> Text {
    match shape {
        Shape::Pitch => Text::PitchCurve,
        Shape::Level => Text::LevelCurve,
    }
}

/// The curve the switch picks, which the mouse edits, over the other one, with the switch, the
/// randomizer's lock of the curve, and the legend.
fn curve(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyKickParams, shape: &mut Shape) {
    let lang = params.lang;
    let other = match shape {
        Shape::Pitch => Shape::Level,
        Shape::Level => Shape::Pitch,
    };
    let behind = params.curve(other.index());
    let spec = other.spec();
    theme::card(ui, |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                for (choice, text) in [(Shape::Pitch, Text::Pitch), (Shape::Level, Text::Level)] {
                    ui.selectable_value(shape, choice, text.get(lang));
                }
                widgets::curve_lock(ui, params, shape.index());
                ui.add_space(16.0);
                legend(ui, theme::ACCENT, name(*shape).get(lang));
                legend(ui, theme::WEAK, name(other).get(lang));
            });
            ui.add_space(4.0);
            curve_editor::show(
                ui,
                setter,
                params,
                ("kick curve", shape.index()),
                Some(&Shade {
                    curve: &behind,
                    low: spec.min,
                    high: spec.max,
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

/// The tab of the kick: its tone and reverse bass on the left, its punch with its sample on the
/// right, so both columns are about as long.
fn kick(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyKickParams, samples: &Samples) {
    let lang = params.lang;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            section(
                ui,
                setter,
                params,
                Text::Tone.get(lang),
                &[Param::Tune, Param::Wave, Param::Velocity, Param::Output],
            );
            ui.add_space(6.0);
            section(
                ui,
                setter,
                params,
                Text::ReverseBass.get(lang),
                &[
                    Param::Reverse,
                    Param::ReverseLevel,
                    Param::ReverseLength,
                    Param::ReversePitch,
                    Param::ReverseBend,
                    Param::ReverseDuck,
                ],
            );
        });
        ui.vertical(|ui| {
            let punch = [
                Param::Punch,
                Param::PunchLevel,
                Param::PunchDecay,
                Param::PunchTone,
                Param::PunchDistorted,
            ];
            widgets::section_with(
                ui,
                setter,
                params,
                Text::Punch.get(lang),
                &indices(&punch),
                |ui| sample(ui, lang, samples),
            );
        });
    });
}

/// The punch's sample: the button that picks its file, its name, and why the last one couldn't
/// be loaded.
fn sample(ui: &mut egui::Ui, lang: Lang, samples: &Samples) {
    let status = samples.loader.status();
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button(Text::LoadSample.get(lang)).clicked() {
            let loader = samples.loader.clone();
            samples.dialog.pick(
                Text::LoadSampleTitle.get(lang),
                Text::SampleFiles.get(lang),
                &EXTENSIONS,
                move |path| loader.load(path),
            );
        }
        let name = if status.name.is_empty() {
            Text::NoSample.get(lang)
        } else {
            status.name.as_str()
        };
        ui.add(egui::Label::new(name).truncate())
            .on_hover_text(Text::SampleHint.get(lang));
    });
    if let Some(error) = status.error {
        ui.weak(error.get(lang));
    }
}

/// The tab of the curves' points: a table for each curve, side by side, with the start and a row
/// for each point, its time, value and bend; under the pitch curve's, what the keys do.
fn points(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyKickParams) {
    let lang = params.lang;
    ui.horizontal_top(|ui| {
        for (shape, value) in [(Shape::Pitch, Text::Pitch), (Shape::Level, Text::Level)] {
            theme::card(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(390.0);
                    ui.strong(name(shape).get(lang));
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt(shape.spec().id)
                        .max_height(TABLE_HEIGHT)
                        .show(ui, |ui| {
                            curve_editor::table(
                                ui,
                                setter,
                                params,
                                (shape.spec().id, shape.index()),
                                &Headings {
                                    start: Text::Start.get(lang),
                                    point: Text::Point.get(lang),
                                    time: Text::Time.get(lang),
                                    value: value.get(lang),
                                    bend: Text::Bend.get(lang),
                                },
                            );
                        });
                    if shape == Shape::Pitch {
                        ui.add_space(6.0);
                        ui.weak(Text::KeysHint.get(lang));
                    }
                });
            });
        }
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
