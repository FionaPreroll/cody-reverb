//! The rows of parameters, each with its lock, name and slider or switch, the tables and cards
//! that group them, and the curves of EQs.

use cody_dsp::eq::{Settings, response_db};
use cody_model::i18n::Window;
use nih_plug::prelude::{BoolParam, ParamSetter};
use nih_plug_egui::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2};
use nih_plug_egui::widgets::ParamSlider;

use crate::{Host, theme};

/// The width of a slider, in logical pixels.
const SLIDER_WIDTH: f32 = 140.0;

/// The width of a card of parameters, at least, in logical pixels.
const SECTION_WIDTH: f32 = 390.0;

/// The sample rate the curves of the EQs are drawn at: the matched filters have nearly the same
/// response at every rate, see `cody_dsp::biquad`.
const CURVE_RATE: f64 = 48_000.0;
/// The range of the curves, in dB, and the frequencies they span, in Hz.
const CURVE_DB: f32 = 24.0;
const CURVE_HZ: (f32, f32) = (20.0, 20_000.0);
/// The number of points of a curve.
const CURVE_POINTS: u16 = 200;
/// The size of a curve, in logical pixels.
const CURVE_SIZE: Vec2 = Vec2::new(390.0, 160.0);

/// A switch for a host parameter: a button that shows whether it is on, and turns it on or off as
/// one gesture.
pub fn switch(ui: &mut egui::Ui, setter: &ParamSetter, param: &BoolParam, label: &str) {
    let mut on = param.value();
    if ui.toggle_value(&mut on, label).changed() {
        setter.begin_set_parameter(param);
        setter.set_parameter(param, on);
        setter.end_set_parameter(param);
    }
}

/// The lock of a parameter that the randomizer sets, or an empty cell for one it doesn't.
fn lock(ui: &mut egui::Ui, host: &dyn Host, index: usize) {
    if host.model().random_range(index).is_some() {
        let mut locked = host.is_locked(index);
        if ui
            .checkbox(&mut locked, "")
            .on_hover_text(Window::LockHint.get(host.lang()))
            .changed()
        {
            host.set_locked(index, locked);
        }
    } else {
        // As large as a lock, which egui's checkbox makes at least as large as a widget is high,
        // so the sliders of a table stay in line.
        let spacing = ui.spacing();
        let size = Vec2::splat(spacing.interact_size.y.max(spacing.icon_width));
        ui.allocate_exact_size(size, egui::Sense::hover());
    }
}

/// The slider or switch of the parameter at an index of the plugin's model.
fn control(ui: &mut egui::Ui, setter: &ParamSetter, host: &dyn Host, index: usize) {
    if let Some(float) = host.float(index) {
        ui.add(ParamSlider::for_param(float, setter).with_width(SLIDER_WIDTH));
    } else if let Some(choice) = host.choice(index) {
        ui.add(ParamSlider::for_param(choice, setter).with_width(SLIDER_WIDTH));
    } else if let Some(on) = host.switch(index) {
        switch(ui, setter, on, &on.to_string());
    }
}

/// A row of a grid: the lock of a parameter that the randomizer sets, its name, and its slider or
/// switch, for the parameter at an index of the plugin's model.
pub fn row(ui: &mut egui::Ui, setter: &ParamSetter, host: &dyn Host, index: usize) {
    lock(ui, host, index);
    ui.label(host.name(index));
    control(ui, setter, host, index);
    ui.end_row();
}

/// A grid of the parameters at indices of the plugin's model, one row each.
pub fn grid(ui: &mut egui::Ui, setter: &ParamSetter, host: &dyn Host, id: &str, rows: &[usize]) {
    egui::Grid::new(id)
        .num_columns(3)
        .spacing(Vec2::new(12.0, 6.0))
        .show(ui, |ui| {
            for index in rows {
                row(ui, setter, host, *index);
            }
        });
}

/// A table of parameters, e.g. the points of a curve: a row for each, with its name, and a column
/// for each of their parameters, with a heading; each cell holds the lock and the slider of the
/// parameter at an index of the plugin's model, whose name shows on hovering it, or nothing.
pub fn table(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    host: &dyn Host,
    id: &str,
    columns: &[&str],
    rows: &[(&str, &[Option<usize>])],
) {
    egui::Grid::new(id)
        .num_columns(columns.len().saturating_add(1))
        .spacing(Vec2::new(12.0, 6.0))
        .show(ui, |ui| {
            ui.label("");
            for column in columns {
                ui.weak(*column);
            }
            ui.end_row();
            for (name, cells) in rows {
                ui.label(*name);
                for cell in *cells {
                    match cell {
                        Some(index) => {
                            ui.horizontal(|ui| {
                                lock(ui, host, *index);
                                control(ui, setter, host, *index);
                            })
                            .response
                            .on_hover_text(host.name(*index));
                        }
                        None => {
                            ui.label("");
                        }
                    }
                }
                ui.end_row();
            }
        });
}

/// A card with a heading and a grid of the parameters at indices of the plugin's model.
pub fn section(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    host: &dyn Host,
    heading: &str,
    rows: &[usize],
) {
    section_with(ui, setter, host, heading, rows, |_| {});
}

/// A card with a heading, a grid of the parameters at indices of the plugin's model, and what a
/// plugin draws below it, e.g. a file it loads.
pub fn section_with(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    host: &dyn Host,
    heading: &str,
    rows: &[usize],
    below: impl FnOnce(&mut egui::Ui),
) {
    theme::card(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_min_width(SECTION_WIDTH);
            ui.strong(heading);
            ui.add_space(4.0);
            grid(ui, setter, host, heading, rows);
            below(ui);
        });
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
pub fn curve(ui: &mut egui::Ui, settings: &Settings) {
    let (rect, _) = ui.allocate_exact_size(CURVE_SIZE, egui::Sense::hover());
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
            let db = response_db(settings, f64::from(frequency), CURVE_RATE) as f32;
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
