//! The window, drawn with egui, in three tabs: the main controls with the effects and their order;
//! all parameters of the reverb and the effects; and the EQs with their curves. Above them the
//! presets: the factory presets, loading and saving files, and the randomizer, which leaves the
//! locked parameters alone. An about window names the libraries and the research.
//!
//! Only showing and setting parameters: the sliders are nih-plug's, which tell the host where an
//! automation gesture starts and ends, reset on a double click, and take typed values in the
//! system's language, through the core's parameter model. The curves come from the core too.

use std::sync::{Arc, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cody_reverb_core::about::{LIBRARIES, SOURCES};
use cody_reverb_core::chain::{Order, SLOTS};
use cody_reverb_core::eq::{self, Place};
use cody_reverb_core::factory;
use cody_reverb_core::i18n::{Factory, Lang, Message, Param, Slot, Text};
use cody_reverb_core::preset::Preset;
use cody_reverb_core::random;
use nih_plug::prelude::{BoolParam, Editor, ParamSetter};
use nih_plug_egui::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2};
use nih_plug_egui::{create_egui_editor, widgets};

use crate::browse::{Dialog, Outcome};
use crate::{CodyReverbParams, theme};

/// The size of the window, in logical pixels.
pub const SIZE: (u32, u32) = (900, 640);

/// The width of the tabs and of the about button, the same in both languages, so they stay where
/// utils/screenshots.sh clicks, in logical pixels.
pub const TAB_WIDTH: f32 = 96.0;

/// The width of a slider, in logical pixels.
const SLIDER_WIDTH: f32 = 140.0;

/// The sample rate the curves of the EQs are drawn at: the matched filters have nearly the same
/// response at every rate, see `cody_reverb_core::dsp::biquad`.
const CURVE_RATE: f64 = 48_000.0;
/// The range of the curves, in dB, and the frequencies they span, in Hz.
const CURVE_DB: f32 = 24.0;
const CURVE_HZ: (f32, f32) = (20.0, 20_000.0);
/// The number of points of a curve.
const CURVE_POINTS: u16 = 200;

/// How often the window looks whether the dialog is done, while it is open.
const POLL_FRAME: Duration = Duration::from_millis(100);

/// The width of the list of presets, in logical pixels.
const PRESETS_WIDTH: f32 = 240.0;

/// The tabs of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    /// The main controls.
    #[default]
    Main,
    /// All parameters.
    Details,
    /// The EQs.
    Eq,
}

/// What the window keeps between frames.
struct State {
    params: Arc<CodyReverbParams>,
    tab: Tab,
    /// Whether the about window is open.
    about: bool,
    /// The dialog that loads or saves a preset file.
    dialog: Dialog,
    /// What the window says of the last preset file, if anything.
    message: Option<Message>,
}

/// The window of the plugin, for nih-plug.
#[must_use]
pub fn create(params: Arc<CodyReverbParams>) -> Option<Box<dyn Editor>> {
    let egui_state = params.editor_state.clone();
    create_egui_editor(
        egui_state,
        State {
            params,
            tab: Tab::Main,
            about: false,
            dialog: Dialog::default(),
            message: None,
        },
        |ctx, _| theme::apply(ctx),
        draw,
    )
}

/// Draws a frame of the window.
fn draw(ctx: &egui::Context, setter: &ParamSetter, state: &mut State) {
    let params = state.params.clone();
    let lang = params.lang;
    egui::TopBottomPanel::top("header").show(ctx, |ui| {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.heading("Cody Reverb");
            ui.add_space(16.0);
            for (tab, text) in [
                (Tab::Main, Text::Main),
                (Tab::Details, Text::Details),
                (Tab::Eq, Text::Eq),
            ] {
                let label = egui::SelectableLabel::new(state.tab == tab, text.get(lang));
                if ui.add_sized([TAB_WIDTH, 24.0], label).clicked() {
                    state.tab = tab;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button = egui::Button::new(Text::About.get(lang));
                if ui.add_sized([TAB_WIDTH, 24.0], button).clicked() {
                    state.about = !state.about;
                }
                switch(ui, setter, &params.bypass, Param::Bypass.name(lang));
            });
        });
        ui.add_space(2.0);
        presets(ui, setter, state);
        ui.add_space(4.0);
    });
    if state.dialog.is_open() {
        ctx.request_repaint_after(POLL_FRAME);
    }
    egui::CentralPanel::default().show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| match state.tab {
            Tab::Main => main(ui, setter, &params),
            Tab::Details => details(ui, setter, &params),
            Tab::Eq => eqs(ui, setter, &params),
        });
    });
    if state.about {
        about(ctx, lang, &mut state.about);
    }
}

/// Sets the parameters to a preset's values, each as one gesture, and shows its name.
fn apply(setter: &ParamSetter, params: &CodyReverbParams, preset: &Preset) {
    for (param, value) in preset.values() {
        if let Some(float) = params.float(param) {
            setter.begin_set_parameter(float);
            setter.set_parameter(float, value);
            setter.end_set_parameter(float);
        } else if let Some(on) = params.switch(param) {
            setter.begin_set_parameter(on);
            setter.set_parameter(on, value >= 0.5);
            setter.end_set_parameter(on);
        } else if let Some(choice) = params.choice(param) {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a preset's values are in their ranges"
            )]
            let index = value.round() as i32;
            setter.begin_set_parameter(choice);
            setter.set_parameter(choice, index);
            setter.end_set_parameter(choice);
        }
    }
    preset.name().clone_into(
        &mut params
            .preset_name
            .write()
            .unwrap_or_else(PoisonError::into_inner),
    );
}

/// The presets: the list of factory presets with the current name, loading and saving files, the
/// randomizer, and what the window says of the last file.
fn presets(ui: &mut egui::Ui, setter: &ParamSetter, state: &mut State) {
    let params = state.params.clone();
    let lang = params.lang;
    if let Some(outcome) = state.dialog.take() {
        state.message = match outcome {
            Outcome::Loaded(text) => match Preset::from_json(&text) {
                Ok(preset) => {
                    apply(setter, &params, &preset);
                    None
                }
                Err(error) => Some(error.message()),
            },
            Outcome::Saved => Some(Message::Saved),
            Outcome::Failed(message) => Some(message),
        };
    }
    let name = params
        .preset_name
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    ui.horizontal(|ui| {
        ui.label(Text::Presets.get(lang));
        egui::ComboBox::from_id_salt("presets")
            .selected_text(&name)
            .width(PRESETS_WIDTH)
            .show_ui(ui, |ui| {
                for preset in Factory::ALL {
                    if ui.selectable_label(false, preset.name(lang)).clicked() {
                        apply(setter, &params, &factory::preset(preset, lang));
                        state.message = None;
                    }
                }
            });
        let idle = !state.dialog.is_open();
        if ui
            .add_enabled(idle, egui::Button::new(Text::LoadPreset.get(lang)))
            .clicked()
        {
            state.message = None;
            state.dialog.load(lang);
        }
        if ui
            .add_enabled(idle, egui::Button::new(Text::SavePreset.get(lang)))
            .clicked()
        {
            state.message = None;
            let preset = Preset::capture(&name, &|param| params.value(param));
            state.dialog.save(lang, preset.name(), preset.to_json());
        }
        if ui.button(Text::Randomize.get(lang)).clicked() {
            state.message = None;
            // The time is a seed good enough for dice.
            let seed = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(1, |since| since.subsec_nanos());
            let locks = params
                .locks
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let preset = random::randomize(
                Text::RandomName.get(lang),
                &|param| params.value(param),
                &locks,
                seed,
            );
            apply(setter, &params, &preset);
        }
        if let Some(message) = state.message {
            ui.weak(message.get(lang));
        }
    });
}

/// A row of a grid: the lock of a parameter that the randomizer sets, its name, and its slider or
/// switch.
fn row(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyReverbParams, param: Param) {
    let lang = params.lang;
    if random::range(param).is_some() {
        let mut locks = params.locks.write().unwrap_or_else(PoisonError::into_inner);
        let mut locked = locks.is_locked(param);
        if ui
            .checkbox(&mut locked, "")
            .on_hover_text(Text::LockHint.get(lang))
            .changed()
        {
            locks.set(param, locked);
        }
    } else {
        ui.label("");
    }
    ui.label(param.name(lang));
    if let Some(float) = params.float(param) {
        ui.add(widgets::ParamSlider::for_param(float, setter).with_width(SLIDER_WIDTH));
    } else if let Some(choice) = params.choice(param) {
        ui.add(widgets::ParamSlider::for_param(choice, setter).with_width(SLIDER_WIDTH));
    } else if let Some(on) = params.switch(param) {
        switch(ui, setter, on, &on.to_string());
    }
    ui.end_row();
}

/// A switch for a host parameter: a button that shows whether it is on, and turns it on or off as
/// one gesture.
fn switch(ui: &mut egui::Ui, setter: &ParamSetter, param: &BoolParam, label: &str) {
    let mut on = param.value();
    if ui.toggle_value(&mut on, label).changed() {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, on);
        setter.end_set_parameter(param);
    }
}

/// A grid of parameters.
fn grid(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &CodyReverbParams,
    id: &str,
    rows: &[Param],
) {
    egui::Grid::new(id)
        .num_columns(3)
        .spacing(Vec2::new(12.0, 6.0))
        .show(ui, |ui| {
            for param in rows {
                row(ui, setter, params, *param);
            }
        });
}

/// A card with a heading and a grid of parameters.
fn section(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &CodyReverbParams,
    heading: &str,
    rows: &[Param],
) {
    theme::card(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_min_width(390.0);
            ui.strong(heading);
            ui.add_space(4.0);
            grid(ui, setter, params, heading, rows);
        });
    });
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
            let settings = eq::Settings::from_params(place, &|param| params.value(param));
            theme::card(ui, |ui| {
                ui.vertical(|ui| {
                    ui.strong(rows[0].name(lang));
                    ui.add_space(4.0);
                    curve(ui, &settings);
                    ui.add_space(6.0);
                    grid(ui, setter, params, rows[0].name(lang), &rows);
                });
            });
        }
    });
}

/// The x of a frequency in a rect, on a logarithmic axis.
fn x_of(rect: Rect, frequency: f32) -> f32 {
    let (low, high) = (CURVE_HZ.0.ln(), CURVE_HZ.1.ln());
    rect.left() + rect.width() * (frequency.ln() - low) / (high - low)
}

/// The y of a level in dB in a rect.
fn y_of(rect: Rect, db: f32) -> f32 {
    rect.center().y - rect.height() / 2.0 * (db / CURVE_DB).clamp(-1.0, 1.0)
}

/// The response of an EQ, from 20 Hz to 20 kHz and from −24 to +24 dB, with a grid of octaves
/// and steps of 6 dB.
fn curve(ui: &mut egui::Ui, settings: &eq::Settings) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(390.0, 160.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, theme::DEEP);
    let grid = Stroke::new(1.0_f32, theme::GRID);
    for frequency in [
        31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
    ] {
        let x = x_of(rect, frequency);
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            grid,
        );
    }
    for db in [-18.0, -12.0, -6.0, 0.0, 6.0, 12.0, 18.0] {
        let y = y_of(rect, db);
        let stroke = if db == 0.0 {
            Stroke::new(1.0_f32, theme::WEAK)
        } else {
            grid
        };
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            stroke,
        );
    }
    let points: Vec<Pos2> = (0..=CURVE_POINTS)
        .map(|i| {
            let share = f32::from(i) / f32::from(CURVE_POINTS);
            let frequency = CURVE_HZ.0 * (CURVE_HZ.1 / CURVE_HZ.0).powf(share);
            #[expect(clippy::cast_possible_truncation, reason = "a level in dB to draw")]
            let db = eq::response_db(settings, f64::from(frequency), CURVE_RATE) as f32;
            Pos2::new(x_of(rect, frequency), y_of(rect, db))
        })
        .collect();
    let color = if settings.on {
        theme::ACCENT
    } else {
        theme::WEAK
    };
    painter.add(Shape::line(points, Stroke::new(2.0_f32, color)));
    painter.text(
        Pos2::new(rect.right() - 6.0, rect.top() + 4.0),
        egui::Align2::RIGHT_TOP,
        format!("\u{b1}{CURVE_DB:.0} dB"),
        egui::FontId::proportional(10.5),
        Color32::from_gray(140),
    );
}

/// The about window: the version, the license, the libraries and the research.
fn about(ctx: &egui::Context, lang: Lang, open: &mut bool) {
    let mut close = false;
    egui::Window::new(Text::AboutTitle.get(lang))
        .open(open)
        .collapsible(false)
        .resizable(false)
        .default_width(560.0)
        .show(ctx, |ui| {
            ui.label(Text::Description.get(lang));
            ui.label(format!(
                "{} {}",
                Text::Version.get(lang),
                env!("CARGO_PKG_VERSION")
            ));
            ui.label(Text::License.get(lang));
            ui.hyperlink_to(
                Text::Repository.get(lang),
                "https://github.com/FionaPreroll/cody-reverb",
            );
            ui.add_space(8.0);
            ui.strong(Text::BuiltWith.get(lang));
            for library in LIBRARIES {
                ui.horizontal(|ui| {
                    ui.hyperlink_to(library.name, library.url);
                    ui.weak(library.license);
                });
            }
            ui.add_space(8.0);
            ui.strong(Text::BasedOn.get(lang));
            for source in SOURCES {
                ui.label(egui::RichText::new(source).small());
            }
            ui.add_space(8.0);
            if ui.button(Text::Close.get(lang)).clicked() {
                close = true;
            }
        });
    if close {
        *open = false;
    }
}
