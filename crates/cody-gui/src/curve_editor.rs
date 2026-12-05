//! An editor for a plugin's curves (`cody_model::curve`), e.g. the pitch or the level of a kick
//! drum: it draws a curve of the model and edits it point by point. A circle at each point moves
//! it, its time to the side and its value up and down; a diamond halfway along each segment bends
//! the way to it, and a double click straightens it. A double click on the curve's area adds a
//! point there, a double click on a point removes it, and the area's menu resets the curve. Where
//! the curve's spec fixes the start or the end, those stay.
//!
//! The curves are no host parameters: each change goes to the plugin's store, which hands it to
//! the audio thread, and tells the host that the project changed once it is done.
//!
//! Time runs on a square-root axis, so the first milliseconds, where a drum's pitch falls fastest,
//! get room. While a point is dragged, the axis stays as it was.
//!
//! [`table`] shows the same curve as numbers, a row for the start and one for each point, which
//! are dragged or typed like a parameter's.

use cody_dsp::curve::Curve;
use cody_model::curve::CurveSpec;
use cody_model::i18n::Window;
use cody_model::spec::{Scale, Spec, Unit};
use egui::{
    self, Align2, Color32, CursorIcon, FontId, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke, Vec2,
};
use nice_plug::prelude::ParamSetter;

use crate::{Host, theme};

/// The size of the editor, in logical pixels.
const SIZE: Vec2 = Vec2::new(820.0, 180.0);

/// The margin inside the editor, for the labels of the axes, in logical pixels.
const MARGIN: Vec2 = Vec2::new(44.0, 18.0);

/// The radius of a point's circle, in logical pixels.
const RADIUS: f32 = 5.0;

/// The lengths the time axis can span, in seconds: the shortest that holds the curves.
const SPANS: [f32; 10] = [0.02, 0.05, 0.1, 0.2, 0.3, 0.5, 1.0, 2.0, 5.0, 10.0];

/// The times the axis marks, in seconds.
const MARKS: [f32; 13] = [
    0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0,
];

/// The least room between two labels of time, in logical pixels: closer ones are left out.
const LABEL_ROOM: f32 = 38.0;

/// The number of lines a curve is drawn with.
const STEPS: u16 = 300;

/// What a drag holds from where it started: the span of time, which stays while it lasts, where
/// the pointer started, and the bend it started from.
#[derive(Clone, Copy)]
struct Held {
    span: f32,
    origin: Pos2,
    from: f32,
}

/// A curve drawn behind the edited one, its range from the bottom to the top, e.g. the other
/// curve of a kick.
pub struct Shade<'a> {
    /// The curve.
    pub curve: &'a Curve,
    /// The value at the bottom.
    pub low: f32,
    /// The value at the top.
    pub high: f32,
}

/// Where the curve lies in the editor: its rect, the span of time and the range of values.
#[derive(Clone, Copy)]
struct Axes {
    rect: Rect,
    span: f32,
    low: f32,
    high: f32,
}

impl Axes {
    fn x(&self, seconds: f32) -> f32 {
        let share = (seconds / self.span).clamp(0.0, 1.0).sqrt();
        self.rect.left() + self.rect.width() * share
    }

    fn seconds(&self, x: f32) -> f32 {
        let share = ((x - self.rect.left()) / self.rect.width()).clamp(0.0, 1.0);
        share * share * self.span
    }

    fn y(&self, value: f32) -> f32 {
        let share = (value - self.low) / (self.high - self.low).max(f32::EPSILON);
        self.rect.bottom() - self.rect.height() * share.clamp(0.0, 1.0)
    }

    fn value(&self, y: f32) -> f32 {
        let share = ((self.rect.bottom() - y) / self.rect.height()).clamp(0.0, 1.0);
        self.low + share * (self.high - self.low)
    }
}

/// The shortest span that holds a length in seconds, with room after it.
fn span(length: f32) -> f32 {
    SPANS
        .into_iter()
        .find(|span| *span >= length * 1.15)
        .unwrap_or(10.0)
}

/// Sets the curve at an index of the model; tells the host that the project changed, unless a
/// drag goes on.
fn store(setter: &ParamSetter, host: &dyn Host, index: usize, curve: &Curve, done: bool) {
    host.set_curve(index, curve);
    if done {
        setter.mark_state_dirty();
    }
}

/// A value on the axis of a curve's unit, e.g. "+12" semitones or "25%".
fn label(unit: Unit, value: f32) -> String {
    match unit {
        Unit::Percent => format!("{:.0}%", value * 100.0),
        _ if value == 0.0 => "0".to_owned(),
        _ => format!("{value:+.0}"),
    }
}

/// Shows the editor of the curve at an index of the plugin's model, with a shade behind it, and
/// the hint on hovering it. Nothing for an index past the model's curves.
pub fn show(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    host: &dyn Host,
    (id, index): (&str, usize),
    shade: Option<&Shade>,
    hint: &str,
) {
    let Some(spec) = host.model().curves().get(index).copied() else {
        return;
    };
    let id = Id::unique(id);
    let curve = host.curve(index);
    let length = curve
        .length()
        .max(shade.map_or(0.0, |shade| shade.curve.length()));
    // While a point is dragged, the span of time stays.
    let held = ui.data(|data| data.get_temp::<Option<Held>>(id)).flatten();
    let span = held.map_or_else(|| span(length), |held| held.span);

    let (outer, response) = ui.allocate_exact_size(SIZE, Sense::click());
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, 4.0, theme::DEEP);
    let axes = Axes {
        rect: Rect::from_min_max(outer.min + MARGIN, outer.max - Vec2::new(12.0, MARGIN.y)),
        span,
        low: spec.min,
        high: spec.max,
    };
    grid(&painter, &axes, &spec);
    if let Some(shade) = shade {
        draw_shade(&painter, &axes, shade);
    }
    painter.add(Shape::line(
        line(&axes, &curve, &|value| axes.y(value)),
        Stroke::new(2.0_f32, theme::ACCENT),
    ));
    let handles = handles(ui, setter, host, (id, index, &axes), &spec, &curve);
    draw_handles(&painter, &handles);
    // A double click on the area adds a point where it is, if the curve has room.
    if response.double_clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let mut changed = curve;
        if let Some(added) = changed.insert(axes.seconds(pos.x))
            && let Some(point) = changed.points_mut().get_mut(added)
        {
            point.value = axes.value(pos.y);
            store(setter, host, index, &changed, true);
        }
    }
    response.on_hover_text(hint).context_menu(|ui| {
        if ui.button(Window::ResetCurve.get(host.lang())).clicked() {
            store(setter, host, index, &spec.default_curve(), true);
            ui.close();
        }
    });
}

/// The headings of a curve's [`table`], in the plugin's language.
pub struct Headings<'a> {
    /// The row of the start.
    pub start: &'a str,
    /// The word before the number of a point.
    pub point: &'a str,
    /// The column of the times from one point to the next.
    pub time: &'a str,
    /// The column of the values.
    pub value: &'a str,
    /// The column of the bends.
    pub bend: &'a str,
}

/// A field of the table: a value of a spec, which the mouse drags and the keys type, shown and
/// read as the spec's. Whether it changed, and whether the change is done.
fn field(ui: &mut egui::Ui, value: &mut f32, spec: Spec, host: &dyn Host) -> (bool, bool) {
    let lang = host.lang();
    let mut number = f64::from(*value);
    let speed = match spec.scale {
        // Even ratios: a pixel moves a share of the value.
        Scale::Logarithmic => number.abs() * 0.01,
        Scale::Linear => f64::from(spec.max - spec.min) / 400.0,
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "values of f32 shown as f64"
    )]
    let response = ui.add(
        egui::DragValue::new(&mut number)
            .range(spec.min..=spec.max)
            .speed(speed)
            .custom_formatter(|number, _| spec.format(number as f32, lang))
            .custom_parser(|text| spec.parse(text).map(f64::from)),
    );
    #[expect(
        clippy::cast_possible_truncation,
        reason = "within the spec's range of f32"
    )]
    let number = number as f32;
    let changed = response.changed() && number.to_bits() != value.to_bits();
    *value = number;
    let done = response.drag_stopped()
        || response.lost_focus()
        || (changed && !response.dragged() && !response.has_focus());
    (changed, done)
}

/// Shows the curve at an index of the plugin's model as a table: its start and each point, with
/// the time from the point before, the value and the bend of the way to it. A value the spec
/// fixes shows, but doesn't change. Nothing for an index past the model's curves.
pub fn table(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    host: &dyn Host,
    (id, index): (&str, usize),
    headings: &Headings,
) {
    let Some(spec) = host.model().curves().get(index).copied() else {
        return;
    };
    let lang = host.lang();
    let (values, times, bends) = (spec.values(), spec.milliseconds(), spec.bends());
    let mut curve = host.curve(index);
    let (mut changed, mut done) = (false, false);
    let mut note = |(change, finish): (bool, bool)| {
        changed |= change;
        done |= finish;
    };
    egui::Grid::new(id)
        .num_columns(4)
        .spacing(Vec2::new(16.0, 6.0))
        .show(ui, |ui| {
            ui.label("");
            for heading in [headings.time, headings.value, headings.bend] {
                ui.weak(heading);
            }
            ui.end_row();
            ui.label(headings.start);
            ui.label("");
            match spec.fixed_start {
                Some(fixed) => {
                    ui.weak(values.format(fixed, lang));
                }
                None => note(field(ui, &mut curve.start, values, host)),
            }
            ui.end_row();
            let last = curve.points().len().saturating_sub(1);
            for (number, point) in curve.points_mut().iter_mut().enumerate() {
                ui.label(format!("{} {}", headings.point, number + 1));
                let mut ms = point.seconds * 1_000.0;
                let time = field(ui, &mut ms, times, host);
                point.seconds = ms / 1_000.0;
                note(time);
                match spec.fixed_end.filter(|_| number == last) {
                    Some(fixed) => {
                        ui.weak(values.format(fixed, lang));
                    }
                    None => note(field(ui, &mut point.value, values, host)),
                }
                note(field(ui, &mut point.bend, bends, host));
                ui.end_row();
            }
        });
    if changed {
        store(setter, host, index, &curve, done);
    } else if done {
        setter.mark_state_dirty();
    }
}

/// Draws the grid: lines down at the marks of time, lines across at the steps of the values, each
/// with its label.
fn grid(painter: &egui::Painter, axes: &Axes, spec: &CurveSpec) {
    let rect = axes.rect;
    let stroke = Stroke::new(1.0_f32, theme::GRID);
    let font = FontId::proportional(10.5);
    let mut labeled = f32::MIN;
    for mark in MARKS.into_iter().filter(|mark| *mark <= axes.span) {
        let x = axes.x(mark);
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            stroke,
        );
        // The first milliseconds lie close together: only labels with room between them.
        if x - labeled < LABEL_ROOM {
            continue;
        }
        labeled = x;
        let text = if mark < 1.0 {
            format!("{:.0} ms", mark * 1_000.0)
        } else {
            format!("{mark:.0} s")
        };
        painter.text(
            Pos2::new(x, rect.bottom() + 3.0),
            Align2::CENTER_TOP,
            text,
            font.clone(),
            theme::WEAK,
        );
    }
    if spec.step <= 0.0 {
        return;
    }
    let mut value = (axes.low / spec.step).ceil() * spec.step;
    while value <= axes.high + spec.step * 1e-3 {
        let y = axes.y(value);
        let stroke = if value == 0.0 {
            Stroke::new(1.0_f32, theme::WEAK)
        } else {
            stroke
        };
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            stroke,
        );
        painter.text(
            Pos2::new(rect.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            label(spec.unit, value),
            font.clone(),
            theme::WEAK,
        );
        value += spec.step;
    }
}

/// The points of a curve's line across the span of time, with a function for the y of a value.
fn line(axes: &Axes, curve: &Curve, y: &dyn Fn(f32) -> f32) -> Vec<Pos2> {
    (0..=STEPS)
        .map(|step| {
            let part = f32::from(step) / f32::from(STEPS);
            let seconds = part * part * axes.span;
            Pos2::new(axes.x(seconds), y(curve.value_at(seconds)))
        })
        .collect()
}

/// Draws the shade: the area under its curve, its range from the bottom to the top, and its line.
fn draw_shade(painter: &egui::Painter, axes: &Axes, shade: &Shade) {
    let rect = axes.rect;
    let range = (shade.high - shade.low).max(f32::EPSILON);
    let level = |value: f32| {
        let part = ((value - shade.low) / range).clamp(0.0, 1.0);
        rect.bottom() - rect.height() * part
    };
    let outline = line(axes, shade.curve, &level);
    // The area as a strip of triangles down to the bottom: it needn't be convex.
    let fill = Color32::from_rgba_unmultiplied(136, 145, 156, 24);
    let mut mesh = Mesh::default();
    for (index, pos) in (0_u32..).zip(&outline) {
        mesh.colored_vertex(*pos, fill);
        mesh.colored_vertex(Pos2::new(pos.x, rect.bottom()), fill);
        if index > 0 {
            let top = index * 2;
            mesh.add_triangle(top - 2, top - 1, top);
            mesh.add_triangle(top - 1, top + 1, top);
        }
    }
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::line(outline, Stroke::new(1.0_f32, theme::WEAK)));
}

/// Where the handles are, and whether each is hovered or dragged: the circles at the start and
/// the points, the diamonds halfway along the ways to them.
struct Handles {
    circles: Vec<(Pos2, bool)>,
    diamonds: Vec<(Pos2, bool)>,
}

/// The handles of a curve, which edit it.
fn handles(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    host: &dyn Host,
    (id, index, axes): (Id, usize, &Axes),
    spec: &CurveSpec,
    curve: &Curve,
) -> Handles {
    let handle = |ui: &mut egui::Ui, center: Pos2, key: (usize, bool), movable: bool| {
        let area = Rect::from_center_size(center, Vec2::splat(RADIUS * 3.0));
        let sense = if movable {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let response = ui.interact(area, id.with(key), sense);
        if movable {
            response.on_hover_cursor(CursorIcon::Grab)
        } else {
            response
        }
    };
    let span = axes.span;
    let edit = |change: &dyn Fn(&mut Curve), done: bool| {
        let mut changed = host.curve(index);
        change(&mut changed);
        store(setter, host, index, &changed, done);
    };
    // The start: a circle at time 0 that moves up and down, unless the spec fixes it.
    let center = Pos2::new(axes.x(0.0), axes.y(curve.start));
    let grab = handle(ui, center, (0, false), spec.fixed_start.is_none());
    drag(ui, (id, span, 0.0), &grab, |pos, _, done| {
        edit(&|changed| changed.start = axes.value(pos.y), done);
    });
    let mut handles = Handles {
        circles: vec![(center, grab.hovered() || grab.dragged())],
        diamonds: Vec::new(),
    };
    let points = curve.points();
    let removable = points.len() > spec.min_points.max(1);
    let mut from = (0.0, curve.start);
    for (number, point) in points.iter().enumerate() {
        let (before, before_value) = from;
        let at = before + point.seconds;
        // The diamond, halfway along the way, bends it; a double click straightens it.
        let middle = before + point.seconds / 2.0;
        let center = Pos2::new(axes.x(middle), axes.y(curve.value_at(middle)));
        let grab = handle(ui, center, (number + 1, true), true);
        let direction = if point.value >= before_value {
            1.0
        } else {
            -1.0
        };
        let height = axes.rect.height();
        let bend = |changed: &mut Curve, bend: f32| {
            if let Some(point) = changed.points_mut().get_mut(number) {
                point.bend = bend;
            }
        };
        if grab.double_clicked() {
            edit(&|changed| bend(changed, 0.0), true);
        }
        // Up bends the way up, down bends it down: half the height from −1 to 1.
        drag(ui, (id, span, point.bend), &grab, |pos, held, done| {
            let moved = (held.origin.y - pos.y) / (height / 4.0);
            edit(
                &|changed| bend(changed, held.from + direction * moved),
                done,
            );
        });
        handles
            .diamonds
            .push((center, grab.hovered() || grab.dragged()));
        // The circle moves the point; a double click removes it, if the curve keeps enough.
        let center = Pos2::new(axes.x(at), axes.y(point.value));
        let grab = handle(ui, center, (number + 1, false), true);
        if grab.double_clicked() && removable {
            edit(
                &|changed| {
                    changed.remove(number);
                },
                true,
            );
        }
        drag(ui, (id, span, 0.0), &grab, |pos, _, done| {
            let seconds = axes.seconds(pos.x) - before;
            let value = axes.value(pos.y);
            edit(
                &|changed| {
                    if let Some(point) = changed.points_mut().get_mut(number) {
                        point.seconds = seconds;
                        point.value = value;
                    }
                },
                done,
            );
        });
        handles
            .circles
            .push((center, grab.hovered() || grab.dragged()));
        from = (at, point.value);
    }
    handles
}

/// Draws the handles, larger and lighter while hovered or dragged.
fn draw_handles(painter: &egui::Painter, handles: &Handles) {
    for (center, active) in &handles.diamonds {
        let size = if *active { RADIUS + 1.5 } else { RADIUS };
        let corners = [(0.0, -size), (size, 0.0), (0.0, size), (-size, 0.0)]
            .map(|(x, y)| *center + Vec2::new(x, y))
            .to_vec();
        let fill = if *active {
            theme::TEXT
        } else {
            theme::CARD_EDGE
        };
        painter.add(Shape::convex_polygon(
            corners,
            fill,
            Stroke::new(1.0_f32, theme::ACCENT),
        ));
    }
    for (center, active) in &handles.circles {
        let size = if *active { RADIUS + 1.5 } else { RADIUS };
        let fill = if *active { theme::TEXT } else { theme::ACCENT };
        painter.circle(*center, size, fill, Stroke::new(1.0_f32, theme::DEEP));
    }
}

/// Handles the drag of a handle: when it starts, holds the span of time, where it started and the
/// value it moves from; while it lasts, moves the curve to where the pointer is; when it stops,
/// moves it a last time, done, so the host learns of the change.
fn drag(
    ui: &egui::Ui,
    (id, span, from): (Id, f32, f32),
    grab: &egui::Response,
    moved: impl Fn(Pos2, Held, bool),
) {
    if grab.drag_started() {
        let held = Held {
            span,
            origin: grab.interact_pointer_pos().unwrap_or_default(),
            from,
        };
        ui.data_mut(|data| data.insert_temp(id, Some(held)));
    }
    let held = ui.data(|data| data.get_temp::<Option<Held>>(id)).flatten();
    if let (Some(pos), Some(held)) = (grab.interact_pointer_pos(), held) {
        if grab.dragged() {
            moved(pos, held, false);
        }
        if grab.drag_stopped() {
            moved(pos, held, true);
        }
    }
    if grab.drag_stopped() {
        ui.data_mut(|data| data.remove::<Option<Held>>(id));
    }
}
