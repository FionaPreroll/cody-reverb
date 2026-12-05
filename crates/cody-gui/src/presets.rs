//! The presets above the tabs: the list of factory presets with the current name, loading and
//! saving files, the randomizer, which leaves the locked parameters alone, and what the window
//! says of the last file.

use std::sync::PoisonError;
use std::time::{SystemTime, UNIX_EPOCH};

use cody_model::i18n::{Message, Window};
use cody_model::preset::Preset;
use cody_model::random::randomize_with_curves;
use nice_plug::prelude::ParamSetter;

use crate::Host;
use crate::browse::{Dialog, Outcome};

/// The width of the list of presets, in logical pixels.
const LIST_WIDTH: f32 = 240.0;

/// What the presets keep between frames.
#[derive(Default)]
pub struct Presets {
    /// The dialog that loads or saves a preset file.
    dialog: Dialog,
    /// What the window says of the last preset file, if anything.
    message: Option<Message>,
}

impl Presets {
    /// Whether the dialog for preset files is open: then the window looks whether it is done in
    /// each of its frames.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.dialog.is_open()
    }
}

/// Sets the parameters to a preset's values, each as one gesture, and the curves to its curves,
/// and shows its name.
pub fn apply(setter: &ParamSetter, host: &dyn Host, preset: &Preset) {
    for (index, value) in preset.values(host.model()) {
        if let Some(float) = host.float(index) {
            setter.begin_set_parameter(float);
            setter.set_parameter(float, value);
            setter.end_set_parameter(float);
        } else if let Some(on) = host.switch(index) {
            setter.begin_set_parameter(on);
            setter.set_parameter(on, value >= 0.5);
            setter.end_set_parameter(on);
        } else if let Some(choice) = host.choice(index) {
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
    for (index, curve) in preset.curves().iter().enumerate() {
        host.set_curve(index, curve);
    }
    preset.name().clone_into(
        &mut host
            .preset_name()
            .write()
            .unwrap_or_else(PoisonError::into_inner),
    );
    // The name and the curves are no parameters: the host learns of them so.
    setter.mark_state_dirty();
}

/// Shows the presets in a row.
pub fn show(ui: &mut egui::Ui, setter: &ParamSetter, host: &dyn Host, presets: &mut Presets) {
    let lang = host.lang();
    let model = host.model();
    if let Some(outcome) = presets.dialog.take() {
        presets.message = match outcome {
            Outcome::Loaded(text) => match Preset::from_json(model, &text) {
                Ok(preset) => {
                    apply(setter, host, &preset);
                    None
                }
                Err(error) => Some(error.message()),
            },
            Outcome::Saved => Some(Message::Saved),
            Outcome::Failed(message) => Some(message),
        };
    }
    let name = host
        .preset_name()
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    ui.horizontal(|ui| {
        ui.label(Window::Presets.get(lang));
        egui::ComboBox::from_id_salt("presets")
            .selected_text(&name)
            .width(LIST_WIDTH)
            .show_ui(ui, |ui| {
                for preset in model.factory(lang) {
                    if ui.selectable_label(false, preset.name()).clicked() {
                        apply(setter, host, &preset);
                        presets.message = None;
                    }
                }
            });
        let idle = !presets.dialog.is_open();
        if ui
            .add_enabled(idle, egui::Button::new(Window::LoadPreset.get(lang)))
            .clicked()
        {
            presets.message = None;
            presets.dialog.load(lang, model.name());
        }
        if ui
            .add_enabled(idle, egui::Button::new(Window::SavePreset.get(lang)))
            .clicked()
        {
            presets.message = None;
            let preset = Preset::capture(model, &name, &|index| host.value(index))
                .with_curves(model, &|index| host.curve(index));
            presets
                .dialog
                .save(lang, model.name(), preset.name(), preset.to_json(model));
        }
        if ui.button(Window::Randomize.get(lang)).clicked() {
            presets.message = None;
            // The time is a seed good enough for dice.
            let seed = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(1, |since| since.subsec_nanos());
            let preset = randomize_with_curves(
                model,
                Window::RandomName.get(lang),
                &|index| host.value(index),
                &|index| host.curve(index),
                &host.locks(),
                seed,
            );
            apply(setter, host, &preset);
        }
        if let Some(message) = presets.message {
            ui.weak(message.get(lang, model.name()));
        }
    });
}
