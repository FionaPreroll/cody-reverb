//! A plugin's window for nice-plug's egui adapter: the look of the suite, set when the window
//! opens, and a function of the plugin that draws each frame with the parameters' setter.
//!
//! On macOS, baseview 0.4.2 drops every request to draw again at once that comes while a frame is
//! drawn: its display link stops after the frame unless the request went through the window's
//! context, and egui's goes through the waker (RustAudio/baseview#372, fixed on its master by #373
//! but not yet released). egui asks for its next frames from inside a frame, though, e.g. while a
//! menu fades in, so e.g. the preset list took about a second to open, until the next event. Until a
//! release has the fix, the window passes those requests on to the repaint notifier as well,
//! which egui-baseview looks at 64 times a second and which asks through the window's context.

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
    /// Asks egui-baseview to draw again, also for the requests that baseview drops on macOS.
    repaint: RepaintNotifier,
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
    let repaint = RepaintNotifier::new();
    create_egui_editor(
        state,
        repaint.clone(),
        settings,
        App {
            state: kept,
            draw,
            repaint,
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
        // Each request to draw again at once, also those that baseview drops on macOS, see above;
        // requests for later run outside the frame, where baseview keeps them.
        let repaint = self.repaint.clone();
        egui_ctx.set_repaint_observer(move |info| {
            if info.delay.is_zero() {
                repaint.request_repaint();
            }
        });
        self.host = Some(nice_gui_ctx);
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        // egui also draws a frame more after each request, which it asks for at the start of the
        // frame, without the observer seeing it.
        if ui.ctx().has_requested_repaint() {
            self.repaint.request_repaint();
        }
        if let Some(host) = &self.host {
            (self.draw)(ui, &host.param_setter(), &mut self.state);
        }
    }

    fn editor_closed(&mut self) {
        self.host = None;
    }
}
