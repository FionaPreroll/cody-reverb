//! The window, drawn with egui, in two tabs: the cutting, with its pattern, rolls and levels; and
//! the effects of single cuts, the snapping to transients and the MIDI keys. Both show the plan of
//! the phrase that plays, with the playhead. The frame around them is the suite's
//! (`cody_gui::window`): the header with the tabs, the presets, the randomizer and the about
//! window.
//!
//! Only showing and setting parameters: the sliders are nih-plug's. The window plans the phrase
//! itself, with the core's planner, from the parameters and where the host's transport stands,
//! which the audio thread leaves in the playhead; the blocks it draws come from the core
//! (`cody_cut_core::view`).

use std::sync::Arc;

use cody_cut_core::about::{LIBRARIES, SOURCES};
use cody_cut_core::i18n::{Lang, Param, Text};
use cody_cut_core::plan::{Kind, Plan, Settings};
use cody_cut_core::view::{self, Block};
use cody_glue::Playhead;
use cody_gui::about::About;
use cody_gui::window::{self, Window};
use cody_gui::{theme, widgets};
use nih_plug::prelude::{Editor, ParamSetter, Plugin as _};
use nih_plug_egui::create_egui_editor;
use nih_plug_egui::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};

use crate::{CodyCut, CodyCutParams};

/// The size of the window, in logical pixels.
pub const SIZE: (u32, u32) = (900, 680);

/// The tabs of the window, by their names.
const TABS: [Text; 2] = [Text::Cuts, Text::Effects];

/// The size of the plan, in logical pixels.
const PLAN_SIZE: Vec2 = Vec2::new(820.0, 72.0);

/// The kinds of cuts, in the order of the legend.
const KINDS: [Kind; 4] = [Kind::Straight, Kind::Cut, Kind::Repeat, Kind::Roll];

/// What the window keeps between frames.
struct State {
    params: Arc<CodyCutParams>,
    playhead: Arc<Playhead>,
    /// The frame of the window, with the open tab.
    window: Window,
    /// The plan it shows, and the phrase and settings it was made for.
    plan: Plan,
    planned: Option<(i64, Settings)>,
}

/// The window of the plugin, for nih-plug.
#[must_use]
pub fn create(params: Arc<CodyCutParams>, playhead: Arc<Playhead>) -> Option<Box<dyn Editor>> {
    let egui_state = params.editor_state.clone();
    create_egui_editor(
        egui_state,
        State {
            params,
            playhead,
            window: Window::default(),
            plan: Plan::new(),
            planned: None,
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
        version: CodyCut::VERSION,
        repository: CodyCut::URL,
        libraries: &LIBRARIES,
        sources: &SOURCES,
    };
    let mut window = core::mem::take(&mut state.window);
    window::draw(
        ctx,
        setter,
        params.as_ref(),
        &mut window,
        &TABS.map(|tab| tab.get(lang)),
        &about,
        |ui, tab| {
            plan(ui, state);
            ui.add_space(8.0);
            match TABS.get(tab) {
                Some(Text::Effects) => effects(ui, setter, &params),
                _ => cuts(ui, setter, &params),
            }
        },
    );
    state.window = window;
}

/// The indices of parameters in the core's model, for the shared widgets.
fn indices(params: &[Param]) -> Vec<usize> {
    params.iter().map(|param| param.index()).collect()
}

/// A card with a heading and a grid of parameters.
fn section(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &CodyCutParams,
    heading: Text,
    rows: &[Param],
) {
    widgets::section(ui, setter, params, heading.get(params.lang), &indices(rows));
}

/// The color of a kind of cut, and of the text on it.
const fn colors(kind: Kind) -> (Color32, Color32) {
    match kind {
        Kind::Straight => (Color32::from_rgb(52, 59, 69), theme::WEAK),
        Kind::Cut => (theme::ACCENT, theme::DEEP),
        Kind::Repeat => (Color32::from_rgb(22, 120, 112), theme::TEXT),
        Kind::Roll => (Color32::from_rgb(232, 142, 62), theme::DEEP),
    }
}

/// The plan of the phrase that plays: its cuts as blocks, each with the step it plays from and the
/// marks of its effects, the grid of steps and bars, the playhead, and the legend.
fn plan(ui: &mut egui::Ui, state: &mut State) {
    let params = state.params.clone();
    let lang = params.lang;
    let (beats, bar_beats) = state.playhead.get();
    let settings = Settings::from_params(&|param| params.value(param), bar_beats);
    let position = beats.map(|beats| settings.position(beats, bar_beats));
    let phrase = position.map_or(0, |position| position.phrase);
    if state.planned != Some((phrase, settings)) {
        state.plan.make(&settings, phrase);
        state.planned = Some((phrase, settings));
    }
    let steps = settings.steps();
    let blocks = view::blocks(&state.plan, &settings, lang);
    theme::card(ui, |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.strong(Text::Plan.get(lang));
                ui.add_space(12.0);
                match position {
                    Some(position) => ui.label(format!(
                        "{} {}",
                        Text::Phrase.get(lang),
                        position.phrase.saturating_add(1)
                    )),
                    None => ui.weak(Text::Stopped.get(lang)),
                };
            });
            ui.add_space(4.0);
            let (rect, response) = ui.allocate_exact_size(PLAN_SIZE, egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 4.0, theme::DEEP);
            // The grid: a line per step, stronger per bar.
            for step in 0..=steps {
                #[expect(clippy::cast_precision_loss, reason = "a few hundred steps")]
                let x = rect.left() + rect.width() * step as f32 / steps.max(1) as f32;
                let bar = step % settings.steps_per_bar.max(1) == 0;
                let color = if bar { theme::WEAK } else { theme::GRID };
                painter.line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    Stroke::new(1.0_f32, color),
                );
            }
            for block in &blocks {
                draw_block(&painter, rect, block);
            }
            if let Some(position) = position {
                #[expect(clippy::cast_possible_truncation, reason = "a share of the phrase")]
                let share = (position.step / f64::from(steps.max(1))).clamp(0.0, 1.0) as f32;
                let x = rect.left() + rect.width() * share;
                painter.line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    Stroke::new(2.0_f32, theme::TEXT),
                );
                // While the host plays, the playhead moves: draw again soon.
                ui.ctx().request_repaint();
            }
            response.on_hover_text(Text::SourceHint.get(lang));
            ui.add_space(4.0);
            legend(ui, lang);
        });
    });
}

/// A cut as a block of the plan, with the step it plays from and the marks of its effects.
fn draw_block(painter: &egui::Painter, rect: Rect, block: &Block) {
    let (fill, text) = colors(block.kind);
    let left = rect.left() + rect.width() * block.from;
    let right = rect.left() + rect.width() * block.to;
    let area = Rect::from_min_max(
        Pos2::new(left + 1.0, rect.top() + 6.0),
        Pos2::new((right - 1.0).max(left + 2.0), rect.bottom() - 6.0),
    );
    painter.rect_filled(area, 3.0, fill);
    let room = area.width();
    if room >= 10.0 && !block.source.is_empty() {
        painter.text(
            Pos2::new(area.center().x, area.top() + 4.0),
            Align2::CENTER_TOP,
            &block.source,
            FontId::proportional(12.0),
            text,
        );
    }
    // The marks only where they fit, about 6 pixels a letter.
    #[expect(clippy::cast_precision_loss, reason = "a few letters")]
    let width = block.marks.chars().count() as f32 * 6.0;
    if !block.marks.is_empty() && width <= room {
        painter.text(
            Pos2::new(area.center().x, area.bottom() - 4.0),
            Align2::CENTER_BOTTOM,
            &block.marks,
            FontId::proportional(10.0),
            text,
        );
    }
}

/// The legend of the plan: the color of each kind of cut and its name.
fn legend(ui: &mut egui::Ui, lang: Lang) {
    ui.horizontal(|ui| {
        for kind in KINDS {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 2.0, colors(kind).0);
            ui.small(view::kind_name(kind, lang));
            ui.add_space(10.0);
        }
    });
}

/// The tab of the cutting: its pattern, its rolls, and the mix and levels.
fn cuts(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyCutParams) {
    ui.horizontal_top(|ui| {
        section(
            ui,
            setter,
            params,
            Text::Pattern,
            &[
                Param::Cutting,
                Param::Style,
                Param::Grid,
                Param::Phrase,
                Param::Density,
                Param::Repeats,
                Param::Chaos,
                Param::Seed,
            ],
        );
        ui.vertical(|ui| {
            section(
                ui,
                setter,
                params,
                Text::Rolls,
                &[
                    Param::RollChance,
                    Param::RollLength,
                    Param::RollSpeed,
                    Param::Accel,
                ],
            );
            ui.add_space(6.0);
            section(
                ui,
                setter,
                params,
                Text::Levels,
                &[Param::Mix, Param::Fade, Param::Output],
            );
        });
    });
}

/// The tab of the effects of single cuts, the snapping to transients and the MIDI keys.
fn effects(ui: &mut egui::Ui, setter: &ParamSetter, params: &CodyCutParams) {
    let lang = params.lang;
    ui.horizontal_top(|ui| {
        section(
            ui,
            setter,
            params,
            Text::Effects,
            &[
                Param::Reverse,
                Param::Pitch,
                Param::PitchRange,
                Param::TapeStop,
                Param::Gate,
                Param::GateLength,
                Param::Crush,
                Param::CrushBits,
                Param::CrushRate,
                Param::Filter,
            ],
        );
        ui.vertical(|ui| {
            section(
                ui,
                setter,
                params,
                Text::Transients,
                &[Param::Snap, Param::SnapRange, Param::Sensitivity],
            );
            ui.add_space(6.0);
            theme::card(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(390.0);
                    ui.strong(Text::Keys.get(lang));
                    ui.add_space(4.0);
                    ui.label(Text::KeysHint.get(lang));
                });
            });
        });
    });
}
