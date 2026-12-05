//! A plugin's window for nice-plug's egui adapter: the look of the suite, set when the window
//! opens, and a function of the plugin that draws each frame with the parameters' setter.

use std::sync::Arc;

use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::ParamSetter;
use nice_plug_egui::baseview::HandlerError;
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier,
    create_egui_editor,
};

use crate::theme;

/// Draws a frame of a plugin's window, with what it keeps between frames.
pub type Draw<S> = fn(&mut egui::Ui, &ParamSetter, &mut S);

/// A plugin's window, with what it keeps between frames, which lasts while the window is closed.
pub struct App<S> {
    state: S,
    draw: Draw<S>,
    /// nice-plug's side of the window, while it is open.
    host: Option<GuiContext>,
}

/// The window of a plugin, for nice-plug.
pub type Editor<S> = EguiEditor<App<S>>;

/// Makes the window of a plugin, of the size in `state`, which keeps `kept` between frames and
/// draws them with `draw`. The title shows where the window stands on its own, as a standalone
/// program, and is how `utils/screenshots.sh` finds it.
#[must_use]
pub fn editor<S: Send + 'static>(
    title: &str,
    state: Arc<EguiEditorState>,
    kept: S,
    draw: Draw<S>,
) -> Option<Editor<S>> {
    let mut settings = EguiNiceSettings {
        title: title.to_owned(),
        ..EguiNiceSettings::default()
    };
    // egui draws in sRGB itself and turns the framebuffer's conversion off (egui_glow's painter),
    // so a framebuffer with sRGB gains nothing; where OpenGL offers none, e.g. Mesa's software
    // rendering on X11, asking for one would keep the window from opening at all.
    settings.graphics.gl_config.srgb = false;
    create_egui_editor(
        state,
        RepaintNotifier::new(),
        settings,
        App {
            state: kept,
            draw,
            host: None,
        },
    )
}

impl<S: Send + 'static> NiceEguiApp for App<S> {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), HandlerError> {
        theme::apply(&egui_ctx);
        self.host = Some(nice_gui_ctx);
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        if let Some(host) = &self.host {
            (self.draw)(ui, &host.param_setter(), &mut self.state);
        }
    }

    fn editor_closed(&mut self) {
        self.host = None;
    }
}
