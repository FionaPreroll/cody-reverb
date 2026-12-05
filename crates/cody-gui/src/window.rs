//! The frame of a plugin's window: a header with the plugin's name, its tabs, the about button and
//! the bypass, with the presets below; the open tab, which the plugin draws; and the about window.

use std::time::Duration;

use cody_model::i18n::Window as Text;
use nice_plug::prelude::{Param as _, ParamSetter};

use crate::Host;
use crate::about::{self, About};
use crate::presets::{self, Presets};
use crate::widgets::switch;

/// The width of the tabs and of the about button, the same in both languages, so they stay where
/// utils/screenshots.sh clicks, in logical pixels.
pub const TAB_WIDTH: f32 = 96.0;

/// The height of the tabs and of the about button, in logical pixels.
const TAB_HEIGHT: f32 = 24.0;

/// How often the window looks whether the dialog is done, while it is open.
const POLL_FRAME: Duration = Duration::from_millis(100);

/// What the frame of the window keeps between frames.
#[derive(Default)]
pub struct Window {
    /// The open tab, by its index in the plugin's tabs.
    pub tab: usize,
    /// Whether the about window is open.
    about: bool,
    /// The presets, with the dialog for their files.
    presets: Presets,
}

/// Draws a frame of a plugin's window: the header with the plugin's name, the names of its tabs,
/// the about button and the bypass; the presets; the open tab, which `body` draws, given its
/// index; and the about window, while it is open.
pub fn draw(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    host: &dyn Host,
    window: &mut Window,
    tabs: &[&str],
    about: &About,
    body: impl FnOnce(&mut egui::Ui, usize),
) {
    let lang = host.lang();
    egui::Panel::top("header").show(ui, |ui| {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.heading(host.model().name());
            ui.add_space(16.0);
            for (index, name) in tabs.iter().enumerate() {
                let label = egui::Button::selectable(window.tab == index, *name);
                if ui.add_sized([TAB_WIDTH, TAB_HEIGHT], label).clicked() {
                    window.tab = index;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button = egui::Button::new(Text::About.get(lang));
                if ui.add_sized([TAB_WIDTH, TAB_HEIGHT], button).clicked() {
                    window.about = !window.about;
                }
                if let Some(bypass) = host.bypass() {
                    switch(ui, setter, bypass, bypass.name());
                }
            });
        });
        ui.add_space(2.0);
        presets::show(ui, setter, host, &mut window.presets);
        ui.add_space(4.0);
    });
    if window.presets.is_open() {
        ui.ctx().request_repaint_after(POLL_FRAME);
    }
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| body(ui, window.tab));
    });
    if window.about {
        about::show(
            ui.ctx(),
            lang,
            host.model().name(),
            about,
            &mut window.about,
        );
    }
}
