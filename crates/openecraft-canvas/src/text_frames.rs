//! What text mode looks like and how it is worked in every flat view: the dashed frames of
//! the text fields with the names of the empty ones, the turning handle and the side grips
//! of the field with a handle, the format bar below the fields with a handle, the line from
//! a dragged field to what it belongs to, and the keys (Tab steps through the fields, the
//! arrow keys move them onto the grid). The fields themselves and their changes are those of
//! `openecraft_core::text_fields`.

use crate::editor::Palette;
use egui::{pos2, vec2, Align2, FontId, Key, Painter, Pos2, Rect, Shape, Stroke};
use openecraft_core::geom::{p, P};
use openecraft_core::symbols::Anchor;
use openecraft_core::text_fields::{Format, TextField};
use openecraft_i18n::{tr, tr_fmt};

/// Length of the stem of the turning handle, screen pixels.
pub const TURN_HANDLE: f32 = 24.0;
/// How near the pointer takes the knob of the turning handle, screen pixels.
pub const TURN_HANDLE_HIT: f32 = 8.0;

/// A field as a frame is drawn for it: its corners on the screen (top left, top right, bottom
/// right, bottom left as it reads), its name, whether it is empty, has a handle or is under
/// the pointer.
pub struct Frame<'a> {
    pub corners: [Pos2; 4],
    pub name: &'a str,
    pub empty: bool,
    pub active: bool,
    pub hover: bool,
}

/// Draws the frame of a field: dashed, solid with a handle; an empty field, a field with a
/// handle and one under the pointer show their name above it.
pub fn draw_frame(painter: &Painter, pal: &Palette, f: &Frame) {
    let c = f.corners;
    let color = if f.active { pal.selected } else if f.hover { pal.selected.gamma_multiply(0.7) } else { pal.frame };
    if f.active {
        painter.add(Shape::closed_line(c.to_vec(), Stroke::new(1.5, color)));
    } else {
        painter.extend(Shape::dashed_line(&[c[0], c[1], c[2], c[3], c[0]], Stroke::new(1.0, color), 4.0, 3.0));
    }
    // The name above the frame (empty fields always, others with a handle or under the
    // pointer), small and grey, so that it never runs over the frame or its neighbours.
    if f.empty || f.active || f.hover {
        let up = (c[0] - c[3]).normalized();
        let at = if up.y < -0.5 { c[0] } else { pos2(c[0].x.min(c[3].x), c[0].y.min(c[1].y).min(c[2].y).min(c[3].y)) };
        painter.text(at + vec2(0.0, -2.0), Align2::LEFT_BOTTOM, f.name, FontId::proportional(10.0), pal.frame);
    }
}

/// The turning handle of a field with the screen corners `c`: its foot in the middle of the
/// top edge and its knob above it.
pub fn turn_handle(c: [Pos2; 4]) -> (Pos2, Pos2) {
    let foot = c[0] + (c[1] - c[0]) / 2.0;
    let up = (c[0] - c[3]).normalized();
    let up = if up.is_finite() && up != egui::Vec2::ZERO { up } else { vec2(0.0, -1.0) };
    (foot, foot + up * TURN_HANDLE)
}

/// The side grips of a field with the screen corners `c`: at the start and at the end of the
/// text (true).
pub fn side_grips(c: [Pos2; 4]) -> Vec<(Pos2, bool)> {
    vec![(c[0] + (c[3] - c[0]) / 2.0, false), (c[1] + (c[2] - c[1]) / 2.0, true)]
}

/// Air between the texts of a group and the frame around them, screen pixels.
pub const GROUP_AIR: f32 = 8.0;

/// A text of a turning: the angle it had when the turning began (None: it keeps none and stays
/// upright), the point that goes round then ([`turning_point`]) and its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Turned<K, O> {
    pub key: K,
    pub angle: Option<f32>,
    pub at: P,
    pub origin: O,
}

/// The middle of the frame with the corners `c`.
pub fn middle(c: &[P; 4]) -> P {
    (c[0] + c[1] + c[2] + c[3]) * 0.25
}

/// The point of `f` that goes round when a group is turned: that of its baseline; the middle of
/// a text that keeps no angle (`turns` false) and stays upright.
pub fn turning_point(f: &TextField, turns: bool) -> P {
    if turns { f.baseline } else { middle(&f.corners) }
}

/// What a group is turned about: the grid point nearest to the middle of the `frame` around it,
/// so that a quarter turn takes baselines on the grid to the grid again.
pub fn group_pivot(frame: &[P; 4], grid: f32) -> P {
    let m = middle(frame);
    if grid > 0.0 { m.snap(grid) } else { m }
}

/// `q` turned about `pivot` by `deg` degrees, counter-clockwise on the page.
pub fn turned(q: P, pivot: P, deg: f32) -> P {
    pivot + openecraft_core::text::rotate(q - pivot, deg)
}

/// The upright frame around the frames of several texts, `air` wider on every side: they turn
/// together about its middle.
pub fn group_frame(corners: impl IntoIterator<Item = [P; 4]>, air: f32) -> [P; 4] {
    let mut r = openecraft_core::geom::R::nothing();
    corners.into_iter().flatten().for_each(|q| r.extend(q));
    let r = r.expand(air);
    [r.min, p(r.max.x, r.min.y), r.max, p(r.min.x, r.max.y)]
}

/// Draws the frame around a group of texts.
pub fn draw_group(painter: &Painter, pal: &Palette, c: [Pos2; 4]) {
    painter.add(egui::Shape::closed_line(c.to_vec(), Stroke::new(1.0, pal.selected.gamma_multiply(0.7))));
}

/// Draws the turning handle (`on`: under the pointer or turning; `degrees`: shown while it
/// turns) and the side grips.
pub fn draw_handles(painter: &Painter, pal: &Palette, turn: Option<(Pos2, Pos2)>, on: bool, degrees: Option<f32>, grips: &[(Pos2, bool)]) {
    if let Some((foot, knob)) = turn {
        painter.line_segment([foot, knob], Stroke::new(1.0, pal.selected));
        painter.circle(knob, if on { 6.5 } else { 5.0 }, if on { pal.selected } else { pal.canvas }, Stroke::new(1.5, pal.selected));
        if let Some(a) = degrees {
            let text = painter.layout_no_wrap(format!("{a:.0}°"), FontId::proportional(12.0), pal.selected);
            let at = knob + vec2(12.0, -18.0);
            painter.rect_filled(Rect::from_min_size(at, text.size()).expand(3.0), 3.0, pal.canvas.gamma_multiply(0.85));
            painter.galley(at, text, pal.selected);
        }
    }
    let grip = crate::env::grip_size();
    for (g, _) in grips {
        let r = Rect::from_center_size(*g, vec2(grip, grip));
        painter.rect_filled(r, 0.0, pal.canvas);
        painter.rect_stroke(r, 0.0, Stroke::new(1.5, pal.selected), egui::StrokeKind::Inside);
    }
}

/// What the format bar did this frame.
#[derive(Default)]
pub struct BarOut {
    /// Reset was pressed.
    pub reset: bool,
    /// Discard was pressed.
    pub discard: bool,
    /// Apply to selection was pressed.
    pub transfer: bool,
    /// The settings that were changed (the others None).
    pub changed: Option<Format>,
}

/// The format bar at `at` (screen): the name of the first field with a handle (and how many
/// more have one), height, bold, italic, alignment, angle, layer (`layers`) and box width as
/// far as `before` has them, Discard (`changed`: a field with a handle was changed since text
/// mode began), with `resets` (the fields have an automatic place) Reset, and with a
/// `template` (the name of the object the others selected can take their settings from) Apply
/// to selection.
pub fn format_bar(ctx: &egui::Context, at: Pos2, name: &str, more: usize, before: &Format, layers: &[String], (changed, resets, template): (bool, bool, Option<&str>)) -> BarOut {
    let mut f = before.clone();
    let (mut reset, mut discard, mut transfer) = (false, false, false);
    egui::Area::new(egui::Id::unique("text_mode_format_bar")).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(name).weak());
                if more > 0 {
                    ui.label(egui::RichText::new(format!("+{more}")).weak());
                }
                if let Some(v) = &mut f.size {
                    ui.add(egui::DragValue::new(v).speed(0.05).range(0.5..=50.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Text height in mm"));
                }
                if let Some(b) = &mut f.bold {
                    ui.toggle_value(b, tr("Bold"));
                }
                if let Some(i) = &mut f.italic {
                    ui.toggle_value(i, tr("Italic"));
                }
                if let Some(a) = &mut f.anchor {
                    ui.selectable_value(a, Anchor::Left, tr("Left"));
                    ui.selectable_value(a, Anchor::Center, tr("Centre"));
                    ui.selectable_value(a, Anchor::Right, tr("Right"));
                }
                if let Some(v) = &mut f.angle {
                    ui.add(egui::DragValue::new(v).speed(1.0).range(-180.0..=180.0).clamp_existing_to_range(false).suffix("°")).on_hover_text(tr("Angle"));
                }
                if let Some(l) = &mut f.layer {
                    let shown = if l.is_empty() { tr("(default)").to_string() } else { l.clone() };
                    egui::ComboBox::from_id_salt("text_mode_layer").selected_text(shown).show_ui(ui, |ui| {
                        ui.selectable_value(l, String::new(), tr("(default)"));
                        for n in layers.iter().filter(|n| !n.is_empty()) {
                            ui.selectable_value(l, n.clone(), n);
                        }
                    });
                }
                if let Some(v) = &mut f.width {
                    ui.add(egui::DragValue::new(v).speed(0.2).range(0.0..=500.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Box width; the text wraps at it (0: as wide as the text)"));
                }
                discard = ui.add_enabled(changed, egui::Button::new(tr("Discard"))).on_hover_text(tr("Discard the changes made since text mode began")).on_disabled_hover_text(tr("Discard the changes made since text mode began")).clicked();
                reset = resets && ui.button(tr("Reset")).on_hover_text(tr("Back to the automatic place and settings")).clicked();
                if let Some(name) = template {
                    transfer = ui.button(tr("Apply to selection")).on_hover_text(tr_fmt!("Gives every selected object with the same symbol the places and settings of all texts of {}, the object selected first", name)).clicked();
                }
            });
        });
    });
    let changed = (f != *before).then(|| Format {
        size: f.size.filter(|_| f.size != before.size),
        bold: f.bold.filter(|_| f.bold != before.bold),
        italic: f.italic.filter(|_| f.italic != before.italic),
        anchor: f.anchor.filter(|_| f.anchor != before.anchor),
        angle: f.angle.filter(|_| f.angle != before.angle),
        layer: f.layer.clone().filter(|_| f.layer != before.layer),
        width: f.width.filter(|_| f.width != before.width),
    });
    BarOut { reset, discard, transfer, changed }
}

/// The settings of several fields as the format bar shows them: each one of the first field
/// that has it, so that a control is there while any field has the setting.
pub fn merged(formats: impl IntoIterator<Item = Format>) -> Format {
    let mut m = Format::default();
    for f in formats {
        m.size = m.size.or(f.size);
        m.bold = m.bold.or(f.bold);
        m.italic = m.italic.or(f.italic);
        m.anchor = m.anchor.or(f.anchor);
        m.angle = m.angle.or(f.angle);
        m.layer = m.layer.or(f.layer);
        m.width = m.width.or(f.width);
    }
    m
}

/// Where the format bar goes: below the screen corners `corners` of every field shown (so that
/// it covers none of them and stays clear of the turning handle above them), inside `rect`.
pub fn bar_place(corners: impl Iterator<Item = Pos2> + Clone, rect: Rect) -> Pos2 {
    let left = corners.clone().map(|q| q.x).fold(f32::MAX, f32::min);
    let bottom = corners.map(|q| q.y).fold(f32::MIN, f32::max);
    pos2(left.max(rect.left() + 4.0), (bottom + 12.0).min(rect.bottom() - 40.0))
}

/// The point of the segment `a`–`b` nearest to `q`.
pub fn nearest_on(a: P, b: P, q: P) -> P {
    let ab = b - a;
    let l2 = ab.x * ab.x + ab.y * ab.y;
    let t = if l2 > 0.0 { (((q - a).x * ab.x + (q - a).y * ab.y) / l2).clamp(0.0, 1.0) } else { 0.0 };
    a + ab * t
}

/// The point of the outline `corners` nearest to `q`.
pub fn nearest_on_outline(corners: &[P; 4], q: P) -> P {
    (0..4).map(|i| nearest_on(corners[i], corners[(i + 1) % 4], q)).min_by(|a, b| a.dist(q).total_cmp(&b.dist(q))).unwrap_or(corners[0])
}

/// Tab (false) or Shift+Tab (true) pressed this frame, read from the events: egui moves its
/// focus by Tab as well.
pub fn tab_pressed(ui: &egui::Ui) -> Option<bool> {
    ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::Key { key: Key::Tab, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.ctrl && !modifiers.alt => Some(modifiers.shift),
            _ => None,
        })
    })
}

/// The next of `n` fields in reading order after `at` (`back`: before it).
pub fn tab_step(at: Option<usize>, n: usize, back: bool) -> usize {
    match (at, back) {
        (Some(k), false) => (k + 1) % n,
        (Some(k), true) => (k + n - 1) % n,
        (None, false) => 0,
        (None, true) => n - 1,
    }
}

/// The next grid line of `grid` after `v` in the direction `sign` (-1 or 1), never `v` itself.
pub fn next_line(v: f32, grid: f32, sign: f32) -> f32 {
    let k = v / grid;
    if sign < 0.0 { (k - 1e-3).floor() * grid } else { (k + 1e-3).ceil() * grid }
}

/// The turn of the grid of texts at `angle`, from -45° to 45°: a grid is the same every quarter
/// turn, so that upright texts and those at 90° have the grid of the page itself.
fn grid_turn(angle: f32) -> f32 {
    (angle + 45.0).rem_euclid(90.0) - 45.0
}

/// The point nearest to `q` of the grid of texts at `angle`: the grid of the page turned about
/// the origin of the page. All texts at one angle share it, whatever they belong to, so that
/// their baselines line up at any angle.
pub fn snap_turned(q: P, step: f32, angle: f32) -> P {
    let (o, a) = (P::default(), grid_turn(angle));
    if a == 0.0 { q.snap(step) } else { turned(turned(q, o, -a).snap(step), o, a) }
}

/// How far a text at `angle` with the point `base` of its first baseline goes when it is dragged
/// by `by`: onto the nearest point of its grid ([`snap_turned`]), wherever it stood before
/// (`step` 0: just `by`).
pub fn drag_delta((base, angle): (P, f32), by: P, step: f32) -> P {
    if step > 0.0 { snap_turned(base + by, step, angle) - base } else { by }
}

/// How far the arrow keys pressed this frame move fields with the point `at` of their first baseline:
/// each onto the next line of its grid in that direction, with Alt by 0.1 mm. The grid of a
/// text at `angle` is turned with it ([`snap_turned`]): the keys go along and across the baseline.
pub fn arrow_delta(ui: &egui::Ui, (at, angle): (P, f32), grid: f32) -> P {
    let pressed: Vec<(Key, bool)> = ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } if !modifiers.command && !modifiers.ctrl && !modifiers.shift && matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown) => Some((*key, modifiers.alt)),
                _ => None,
            })
            .collect()
    });
    let turn = grid_turn(angle);
    let mut at = turned(at, P::default(), -turn);
    let mut delta = P::default();
    for (key, alt) in pressed {
        let (axis_x, sign) = match key {
            Key::ArrowLeft => (true, -1.0),
            Key::ArrowRight => (true, 1.0),
            Key::ArrowUp => (false, -1.0),
            _ => (false, 1.0),
        };
        let v = if axis_x { at.x } else { at.y };
        let to = if alt { v + 0.1 * sign } else { next_line(v, grid, sign) };
        let step = if axis_x { p(to - v, 0.0) } else { p(0.0, to - v) };
        at = at + step;
        delta = delta + step;
    }
    turned(delta, P::default(), turn)
}
