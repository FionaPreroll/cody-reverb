//! The parts of the window that the plugins of the suite share, drawn with egui through
//! nice-plug's adapter: the window itself, which sets the look when it opens (`app`); the look
//! (`theme`); the frame of the window with the header, the tabs, the
//! presets and the about window (`window`); the presets with the dialog for their files
//! (`presets`, `browse`); the about window (`about`); the rows and tables of parameters with their
//! locks and the curves of EQs (`widgets`); and an editor that drags the points of curves
//! (`curve_editor`).
//!
//! A plugin hands its parameters over through the trait [`Host`] of `cody-glue`, by their indices
//! in its model (`cody_model::model::Model`), and draws its tabs itself. The crate knows no
//! plugin's core: of the workspace it depends only on the shared crates, `make lint` checks it.
//!
//! Like the plugins, it only shows and sets parameters: the sliders are nice-plug's, which tell the
//! host where an automation gesture starts and ends, reset on a double click, and take typed values
//! in the language of the window. Its tests can't build nice-plug's `ParamSetter` without a host,
//! so coverage leaves the crate out; what can be tested without one lives in `cody-model`.

pub use cody_glue::Host;

pub mod about;
pub mod app;
pub mod browse;
pub mod curve_editor;
pub mod presets;
pub mod theme;
pub mod widgets;
pub mod window;
