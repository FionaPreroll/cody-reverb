//! The about window: what the plugin is, its version, the license, the link to its source code,
//! the libraries it is built with and the research it rests on.

use cody_model::about::Library;
use cody_model::i18n::{Lang, Named, Window};
use nih_plug_egui::egui;

/// The width of the about window, in logical pixels.
const WIDTH: f32 = 560.0;

/// What a plugin's about window says, besides the texts all plugins share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct About {
    /// What the plugin is, in the language of the window.
    pub description: &'static str,
    /// The plugin's version.
    pub version: &'static str,
    /// Where its source code and its issues are.
    pub repository: &'static str,
    /// The libraries it is built with, the larger ones.
    pub libraries: &'static [Library],
    /// The research its signal processing rests on.
    pub sources: &'static [&'static str],
}

/// Shows the about window of a plugin, until it is closed.
pub fn show(ctx: &egui::Context, lang: Lang, plugin: &str, about: &About, open: &mut bool) {
    let mut close = false;
    egui::Window::new(Named::AboutTitle.get(lang, plugin))
        .open(open)
        .collapsible(false)
        .resizable(false)
        .default_width(WIDTH)
        .show(ctx, |ui| {
            ui.label(about.description);
            ui.label(format!("{} {}", Window::Version.get(lang), about.version));
            ui.label(Window::License.get(lang));
            ui.hyperlink_to(Window::Repository.get(lang), about.repository);
            ui.add_space(8.0);
            ui.strong(Window::BuiltWith.get(lang));
            for library in about.libraries {
                ui.horizontal(|ui| {
                    ui.hyperlink_to(library.name, library.url);
                    ui.weak(library.license);
                });
            }
            ui.add_space(8.0);
            ui.strong(Window::BasedOn.get(lang));
            for source in about.sources {
                ui.label(egui::RichText::new(*source).small());
            }
            ui.add_space(8.0);
            if ui.button(Window::Close.get(lang)).clicked() {
                close = true;
            }
        });
    if close {
        *open = false;
    }
}
