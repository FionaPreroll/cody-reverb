//! An editor for curves of segments (`cody_dsp::curve`), e.g. the pitch of a kick drum: it draws
//! the curve from host parameters and drags them. A circle at each point moves it, its time to the
//! side and its value up and down; a diamond halfway along each segment bends the way to it; a
//! double click resets either to its defaults. Each drag is one automation gesture of the
//! parameters it moves.
//!
//! Time runs on a square-root axis, so the first milliseconds, where a drum's pitch falls fastest,
//! get room. While a point is dragged, the axis stays as it was.

use cody_dsp::curve::{self, Point};
use nih_plug::prelude::ParamSetter;
use nih_plug_egui::egui::{
    self, Align2, Color32, CursorIcon, FontId, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke, Vec2,
};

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

/// A curve the editor drags, by the indices of its parameters in the plugin's model.
pub struct Editable<'a> {
    /// The value at the start.
    pub start: usize,
    /// For each point: its time from the point before, in milliseconds, its value, and the bend
    /// of the way to it, from −1 to 1.
    pub points: &'a [[usize; 3]],
    /// The step of the lines across, in the units of the values, e.g. 12 semitones.
    pub step: f32,
}

/// What a drag holds from where it started: the span of time, which stays while it lasts, where
/// the pointer started, and the value of the first parameter it moves.
#[derive(Clone, Copy)]
struct Held {
    span: f32,
    origin: Pos2,
    from: f32,
}

/// A curve drawn behind the edited one, from 0 at the bottom to 1 at the top, e.g. the level.
pub struct Shade<'a> {
    /// The value at the start.
    pub start: f32,
    /// Its points, with times in seconds.
    pub points: &'a [Point],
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

/// Sets a parameter of the model to a value in its units, as part of a gesture.
fn set(setter: &ParamSetter, host: &dyn Host, index: usize, value: f32) {
    if let Some(param) = host.float(index) {
        let value = host
            .model()
            .spec(index)
            .map_or(value, |spec| spec.clamp(value));
        setter.set_parameter(param, value);
    }
}

/// Starts or ends the gestures of parameters.
fn gesture(setter: &ParamSetter, host: &dyn Host, indices: &[usize], start: bool) {
    for index in indices {
        if let Some(param) = host.float(*index) {
            if start {
                setter.begin_set_parameter(param);
            } else {
                setter.end_set_parameter(param);
            }
        }
    }
}

/// Resets parameters to their defaults, as one gesture.
fn reset(setter: &ParamSetter, host: &dyn Host, indices: &[usize]) {
    gesture(setter, host, indices, true);
    for index in indices {
        if let Some(spec) = host.model().spec(*index) {
            set(setter, host, *index, spec.default);
        }
    }
    gesture(setter, host, indices, false);
}

/// Shows the editor of a curve, with a shade behind it, and the hint on hovering it.
pub fn show(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    host: &dyn Host,
    id: &str,
    curve: &Editable,
    shade: Option<&Shade>,
    hint: &str,
) {
    let id = Id::new(id);
    let model = host.model();
    let start = host.value(curve.start);
    let points: Vec<Point> = curve
        .points
        .iter()
        .map(|[time, value, bend]| Point {
            seconds: host.value(*time) / 1_000.0,
            value: host.value(*value),
            bend: host.value(*bend),
        })
        .collect();
    // The range of values: those of the start and of the points.
    let (low, high) = core::iter::once(curve.start)
        .chain(curve.points.iter().map(|[_, value, _]| *value))
        .filter_map(|index| model.spec(index))
        .fold((f32::MAX, f32::MIN), |(low, high), spec| {
            (low.min(spec.min), high.max(spec.max))
        });
    let length = curve::length(&points).max(shade.map_or(0.0, |shade| curve::length(shade.points)));
    // While a point is dragged, the span of time stays.
    let held: Option<Held> = ui.data(|data| data.get_temp(id));
    let span = held.map_or_else(|| span(length), |held| held.span);

    let (outer, response) = ui.allocate_exact_size(SIZE, Sense::hover());
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, 4.0, theme::DEEP);
    let axes = Axes {
        rect: Rect::from_min_max(outer.min + MARGIN, outer.max - Vec2::new(12.0, MARGIN.y)),
        span,
        low,
        high,
    };
    grid(&painter, &axes, curve.step);
    if let Some(shade) = shade {
        draw_shade(&painter, &axes, shade);
    }
    painter.add(Shape::line(
        line(&axes, start, &points, &|value| axes.y(value)),
        Stroke::new(2.0_f32, theme::ACCENT),
    ));
    let handles = handles(ui, setter, host, (id, &axes), curve, start, &points);
    draw_handles(&painter, &handles);
    response.on_hover_text(hint);
}

/// Draws the grid: lines down at the marks of time, lines across at the steps of the values, each
/// with its label.
fn grid(painter: &egui::Painter, axes: &Axes, step: f32) {
    let rect = axes.rect;
    let stroke = Stroke::new(1.0_f32, theme::GRID);
    let label = FontId::proportional(10.5);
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
            label.clone(),
            theme::WEAK,
        );
    }
    if step <= 0.0 {
        return;
    }
    let mut value = (axes.low / step).ceil() * step;
    while value <= axes.high {
        let y = axes.y(value);
        let (stroke, text) = if value == 0.0 {
            (Stroke::new(1.0_f32, theme::WEAK), "0".to_owned())
        } else {
            (stroke, format!("{value:+.0}"))
        };
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            stroke,
        );
        painter.text(
            Pos2::new(rect.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            text,
            label.clone(),
            theme::WEAK,
        );
        value += step;
    }
}

/// The points of a curve's line across the span of time, with a function for the y of a value.
fn line(axes: &Axes, start: f32, points: &[Point], y: &dyn Fn(f32) -> f32) -> Vec<Pos2> {
    (0..=STEPS)
        .map(|step| {
            let part = f32::from(step) / f32::from(STEPS);
            let seconds = part * part * axes.span;
            Pos2::new(axes.x(seconds), y(curve::value_at(start, points, seconds)))
        })
        .collect()
}

/// Draws the shade: the area under its curve, from 0 at the bottom to 1 at the top, and its line.
fn draw_shade(painter: &egui::Painter, axes: &Axes, shade: &Shade) {
    let rect = axes.rect;
    let level = |value: f32| rect.bottom() - rect.height() * value.clamp(0.0, 1.0);
    let outline = line(axes, shade.start, shade.points, &level);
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

/// The handles of a curve, which drag its parameters.
fn handles(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    host: &dyn Host,
    (id, axes): (Id, &Axes),
    curve: &Editable,
    start: f32,
    points: &[Point],
) -> Handles {
    let handle = |ui: &mut egui::Ui, center: Pos2, key: (usize, bool)| {
        let area = Rect::from_center_size(center, Vec2::splat(RADIUS * 3.0));
        ui.interact(area, id.with(key), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab)
    };
    let span = axes.span;
    // The start: a circle at time 0 that moves up and down.
    let center = Pos2::new(axes.x(0.0), axes.y(start));
    let grab = handle(ui, center, (0, false));
    drag(
        ui,
        setter,
        host,
        (id, span),
        &grab,
        &[curve.start],
        |pos, _| {
            set(setter, host, curve.start, axes.value(pos.y));
        },
    );
    let mut handles = Handles {
        circles: vec![(center, grab.hovered() || grab.dragged())],
        diamonds: Vec::new(),
    };
    let mut from = (0.0, start);
    for (index, (point, [time, value, bend])) in points.iter().zip(curve.points).enumerate() {
        let (before, before_value) = from;
        let at = before + point.seconds;
        // The diamond, halfway along the way, bends it.
        let middle = before + point.seconds / 2.0;
        let center = Pos2::new(
            axes.x(middle),
            axes.y(curve::value_at(start, points, middle)),
        );
        let grab = handle(ui, center, (index + 1, true));
        let direction = if point.value >= before_value {
            1.0
        } else {
            -1.0
        };
        let height = axes.rect.height();
        // Up bends the way up, down bends it down: half the height from −1 to 1.
        drag(
            ui,
            setter,
            host,
            (id, span),
            &grab,
            &[*bend],
            |pos, held| {
                let moved = (held.origin.y - pos.y) / (height / 4.0);
                set(setter, host, *bend, held.from + direction * moved);
            },
        );
        handles
            .diamonds
            .push((center, grab.hovered() || grab.dragged()));
        // The circle moves the point.
        let center = Pos2::new(axes.x(at), axes.y(point.value));
        let grab = handle(ui, center, (index + 1, false));
        drag(
            ui,
            setter,
            host,
            (id, span),
            &grab,
            &[*time, *value],
            |pos, _| {
                let seconds = axes.seconds(pos.x) - before;
                set(setter, host, *time, seconds * 1_000.0);
                set(setter, host, *value, axes.value(pos.y));
            },
        );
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

/// Handles the drag of a handle: when it starts, starts the gestures of its parameters and holds
/// the span of time, where it started and the first parameter's value; while it lasts, moves them
/// to where the pointer is; when it stops, ends the gestures. A double click resets them.
fn drag(
    ui: &egui::Ui,
    setter: &ParamSetter,
    host: &dyn Host,
    (id, span): (Id, f32),
    grab: &egui::Response,
    indices: &[usize],
    moved: impl FnOnce(Pos2, Held),
) {
    if grab.double_clicked() {
        reset(setter, host, indices);
        return;
    }
    if grab.drag_started() {
        gesture(setter, host, indices, true);
        let held = Held {
            span,
            origin: grab.interact_pointer_pos().unwrap_or_default(),
            from: indices.first().map_or(0.0, |index| host.value(*index)),
        };
        ui.data_mut(|data| data.insert_temp(id, held));
    }
    if grab.dragged()
        && let Some(pos) = grab.interact_pointer_pos()
        && let Some(held) = ui.data(|data| data.get_temp::<Held>(id))
    {
        moved(pos, held);
    }
    if grab.drag_stopped() {
        gesture(setter, host, indices, false);
        ui.data_mut(|data| data.remove::<Held>(id));
    }
}
