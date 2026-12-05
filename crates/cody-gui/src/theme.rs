//! The look of the windows of the suite: their colors, sizes and spacing, and the cards their
//! parts sit in, after AudioRef's, with an accent of their own.

use egui::{self, Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Vec2};

/// The background of the window.
pub const BACKGROUND: Color32 = Color32::from_rgb(19, 22, 26);
/// The background of a card.
pub const CARD: Color32 = Color32::from_rgb(28, 32, 38);
/// The edge of a card.
pub const CARD_EDGE: Color32 = Color32::from_rgb(42, 48, 57);
/// The background of fields and of the curves.
pub const DEEP: Color32 = Color32::from_rgb(14, 16, 20);
/// The color of what is on or chosen: switches, the curves, links. A teal, #2EC4B6.
pub const ACCENT: Color32 = Color32::from_rgb(46, 196, 182);
/// Text.
pub const TEXT: Color32 = Color32::from_rgb(220, 225, 230);
/// Text of less weight: notes, units, labels of the axes.
pub const WEAK: Color32 = Color32::from_rgb(136, 145, 156);
/// Lines of the grid of the curves.
pub const GRID: Color32 = Color32::from_rgb(40, 46, 54);

/// How round corners are, in logical pixels.
const RADIUS: u8 = 6;

/// Gives the window its look; called once, when it opens.
pub fn apply(ctx: &egui::Context) {
    let mut style = (*ctx.global_style()).clone();
    style.text_styles = [
        (
            TextStyle::Small,
            FontId::new(10.5, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Heading,
            FontId::new(19.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(11.5, FontFamily::Monospace),
        ),
    ]
    .into();
    let spacing = &mut style.spacing;
    spacing.item_spacing = Vec2::new(8.0, 6.0);
    spacing.button_padding = Vec2::new(10.0, 4.0);
    spacing.interact_size.y = 22.0;
    spacing.slider_width = 150.0;
    spacing.window_margin = Margin::same(14);

    let visuals = &mut style.visuals;
    visuals.dark_mode = true;
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = CARD;
    visuals.window_stroke = Stroke::new(1.0_f32, CARD_EDGE);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.extreme_bg_color = DEEP;
    visuals.faint_bg_color = CARD;
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = Color32::from_rgb(20, 92, 86);
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(200, 245, 240));
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(RADIUS);
    }
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(38, 43, 51);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(38, 43, 51);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 55, 65);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 55, 65);
    visuals.widgets.active.bg_fill = Color32::from_rgb(20, 92, 86);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(20, 92, 86);
    // The same look whether the system is dark or light.
    ctx.all_styles_mut(|each| each.clone_from(&style));
}

/// A card: a framed area of the window that holds one part of it, e.g. a section of controls.
pub fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, CARD_EDGE))
        .corner_radius(CornerRadius::same(RADIUS + 2))
        .inner_margin(Margin::same(10))
        .show(ui, add);
}
