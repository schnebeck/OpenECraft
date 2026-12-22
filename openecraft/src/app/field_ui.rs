use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::App;
use crate::editor::{EguiDraw, Palette};
use openecraft_core::field::{self, AccessoryKind, BondKind, Field, SegmentKind};
use openecraft_core::geom::{p, P};
use openecraft_canvas::text_host::Screen;
use openecraft_core::grips::polygon;
use crate::handles::{Handle, Handles, Turn};
use openecraft_core::model::ReportKind;
use egui::{pos2, vec2, Color32, Pos2, RichText};
pub(crate) use openecraft_panes::app::field_ui::*;

/// `add` in a place where it needs the plugin of field wiring (`on`) and `also`: disabled otherwise, telling why when
/// the plugin is off.
fn gated(ui: &mut egui::Ui, on: bool, also: bool, add: impl FnOnce(&mut egui::Ui) -> egui::Response) -> egui::Response {
    let r = ui.add_enabled_ui(on && also, add).inner;
    if on { r } else { r.on_disabled_hover_text(plugin_off()) }
}

/// What the pane keeps of a step that was done: the node added is selected, the tag placed is cleared, the outline
/// drawn is finished. Nothing of it when the step failed.
fn settle(fu: &mut FieldUi, step: &Step, done: &Done) {
    match (step, done) {
        (Step::AddNode(..), Done::Added(id)) => fu.node = Some(*id),
        (Step::AddSegment(_, b, _), _) => fu.start = Some(*b),
        (Step::AddOutline(_), _) => fu.outline.clear(),
        (Step::Place(..), _) => fu.tag.clear(),
        (Step::RemoveNode(id), _) if fu.node == Some(*id) => fu.node = None,
        _ => {}
    }
}

impl App {
    pub(super) fn field_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        // Drawn on a copy: what the controls change becomes one open edit, what they click a step, after drawing.
        let mut field = self.session.prj.field.clone();
        let mut steps = Vec::new();
        let on = commands_on(&self.plugins);
        ui.scope(|ui| {
            openecraft_ui::ui_kit::segmented_tabs(
                ui,
                "field_tabs",
                &[
                    (Tab::Plant, tr("Plant layout")),
                    (Tab::Network, tr("Route network")),
                    (Tab::Cables, tr("Field cables")),
                    (Tab::Bonding, tr("Equipotential bonding")),
                    (Tab::Accessories, tr("Cable accessories")),
                    (Tab::Rules, tr("Rules")),
                ],
                &mut self.field_ui.tab,
            );
            let problems = self.session.analysis.field.issues.len();
            if problems > 0 {
                ui.add_space(4.0);
                ui.colored_label(crate::style::lock(), tr_fmt!("{} field wiring problems (see Check)", problems));
            }
            ui.add_space(6.0);
            match self.field_ui.tab {
                Tab::Plant => self.field_plant(ui, ctx, &mut field, &mut steps, on),
                Tab::Network => self.field_network(ui, &mut field, &mut steps, on),
                Tab::Cables => self.field_cables(ui, &mut steps, on),
                Tab::Bonding => self.field_bonding(ui, &mut field, &mut steps, on),
                Tab::Accessories => self.field_accessories(ui, &mut field, &mut steps, on),
                Tab::Rules => Self::field_rules(ui, &mut field),
            }
        });
        self.write_field(ctx, field, steps);
    }

    /// Writes what the pane drew: the fields typed in as an edit that stays open, then the clicks, one step each. A step
    /// that fails tells why and leaves the pane as it was.
    fn write_field(&mut self, ctx: &egui::Context, field: Field, steps: Vec<Step>) {
        if let Err(e) = open_field(&mut self.session, field) {
            self.notify(ctx, e);
        }
        for step in steps {
            let shown = step.clone();
            match field_step(&mut self.session, &self.plugins, step) {
                Ok(done) => {
                    settle(&mut self.field_ui, &shown, &done);
                    if let Done::Count(n) = done {
                        self.notify(ctx, tr_fmt!("{} cable lengths taken over", n));
                    }
                }
                Err(e) => self.notify(ctx, e),
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn field_plant(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, field: &mut Field, steps: &mut Vec<Step>, on: bool) {
        // Without the plugin nothing can be drawn: the tool goes back to Select.
        if !on && self.field_ui.tool != CanvasTool::Select {
            self.field_ui.tool = CanvasTool::Select;
            self.field_ui.start = None;
            self.field_ui.outline.clear();
        }
        let mut fit = !self.field_ui.fitted;
        let mut svg = false;
        {
            let fu = &mut self.field_ui;
            openecraft_ui::ui_kit::toolbar(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (t, name, hint) in [
                        (CanvasTool::Select, tr("Select"), tr("Select and drag nodes and outlines, the corners of a selected outline and its round handle; drag the background to pan, scroll to zoom")),
                        (CanvasTool::Node, tr("Node"), tr("Click to add a node of the route network")),
                        (CanvasTool::Segment, tr("Segment"), tr("Click two nodes to connect them")),
                        (CanvasTool::Outline, tr("Outline"), tr("Click the corners of a machine or building, double-click to finish")),
                    ] {
                        let drawing = t != CanvasTool::Select;
                        if gated(ui, on || !drawing, true, |ui| ui.selectable_label(fu.tool == t && fu.texts.is_none(), name)).on_hover_text(hint).clicked() {
                            fu.tool = t;
                            fu.start = None;
                            fu.outline.clear();
                            fu.texts = None;
                        }
                    }
                    if ui.selectable_label(fu.texts.is_some(), tr("Text mode")).on_hover_text(tr("Shows the names of the plant layout to place, turn and format them (Shift+T); Esc ends")).clicked() {
                        fu.texts = if fu.texts.is_some() { None } else { Some(Default::default()) };
                        fu.tool = CanvasTool::Select;
                    }
                    egui::ComboBox::from_id_salt("fkind").selected_text(fu.kind.title()).show_ui(ui, |ui| {
                        for k in SegmentKind::ALL {
                            ui.selectable_value(&mut fu.kind, k, k.title());
                        }
                    });
                    ui.separator();
                    let shown = fu.cable.clone().unwrap_or_else(|| tr("(no cable highlighted)").to_string());
                    egui::ComboBox::from_id_salt("fcable").selected_text(shown).show_ui(ui, |ui| {
                        ui.selectable_value(&mut fu.cable, None, tr("(no cable highlighted)"));
                        for c in &self.session.analysis.field.cables {
                            ui.selectable_value(&mut fu.cable, Some(c.cable.clone()), &c.cable);
                        }
                    });
                    fit |= ui.button(tr("Fit")).clicked();
                    svg = icons::text_button(ui, Icon::Download, tr("Export SVG…")).clicked();
                });
            });
        }
        // Selected node: name, position, places, delete.
        if let Some(id) = self.field_ui.node.filter(|id| field.node(*id).is_some()) {
            let mut remove = false;
            let mut place = None;
            let here: Vec<String> = field.places.iter().filter(|p| p.node == id).map(|p| p.tag.clone()).collect();
            let n = field.nodes.iter_mut().find(|n| n.id == id).expect("checked");
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Name"));
                ui.add(egui::TextEdit::singleline(&mut n.name).desired_width(80.0).hint_text(format!("N{id}")));
                ui.add(egui::DragValue::new(&mut n.x).speed(0.1).prefix("x ").suffix(" m"));
                ui.add(egui::DragValue::new(&mut n.y).speed(0.1).prefix("y ").suffix(" m"));
                ui.add(egui::DragValue::new(&mut n.z).speed(0.1).prefix("z ").suffix(" m")).on_hover_text(tr("Height above the floor"));
                if !here.is_empty() {
                    ui.label(tr_fmt!("Placed here: {}", here.join(", ")));
                }
                ui.add(egui::TextEdit::singleline(&mut self.field_ui.tag).desired_width(100.0).hint_text(tr("+CAB1 / -M1")));
                if gated(ui, on, true, |ui| ui.button(tr("Place"))).on_hover_text(tr("Place an enclosure, device or machine location at this node")).clicked() && !self.field_ui.tag.trim().is_empty() {
                    place = Some(self.field_ui.tag.trim().to_string());
                }
                remove = gated(ui, on, true, |ui| icons::text_button(ui, Icon::Delete, tr("Delete node"))).clicked();
            });
            steps.extend(place.map(|tag| Step::Place(id, tag)));
            if remove {
                steps.push(Step::RemoveNode(id));
            }
        }
        let size = ui.available_size().max(vec2(200.0, 200.0));
        let (resp, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
        let rect = resp.rect;
        let pal = Palette::new(ui.visuals().dark_mode);
        painter.rect_filled(rect, 2.0, pal.paper);
        let fu = &mut self.field_ui;
        if fit {
            if let Some((min, max)) = field::draw::bounds(&self.session.prj) {
                let (w, h) = (((max.x - min.x) * UNITS).max(10.0), ((max.y - min.y) * UNITS).max(10.0));
                fu.zoom = ((rect.width() - 80.0) / w).min((rect.height() - 80.0) / h).clamp(0.05, 50.0);
                fu.pan = vec2(40.0 - min.x * UNITS * fu.zoom, 40.0 - min.y * UNITS * fu.zoom);
            }
            fu.fitted = true;
        }
        let (zoom, origin) = (fu.zoom, rect.min + fu.pan);
        let to_world = |q: Pos2| ((q.x - origin.x) / (zoom * UNITS), (q.y - origin.y) / (zoom * UNITS));
        let to_screen = |x: f32, y: f32| pos2(origin.x + x * UNITS * zoom, origin.y + y * UNITS * zoom);
        // Grid every metre (every 10 m when zoomed out).
        let step = if zoom * UNITS < 8.0 { 10.0 } else { 1.0 };
        let (x0, y0) = to_world(rect.min);
        let (x1, y1) = to_world(rect.max);
        let mut gx = (x0 / step).floor() * step;
        while gx <= x1 {
            painter.line_segment([to_screen(gx, y0), to_screen(gx, y1)], (1.0, pal.grid));
            gx += step;
        }
        let mut gy = (y0 / step).floor() * step;
        while gy <= y1 {
            painter.line_segment([to_screen(x0, gy), to_screen(x1, gy)], (1.0, pal.grid));
            gy += step;
        }
        let mut d = EguiDraw { painter: &painter, origin, zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
        field::draw::draw(&mut d, &self.session.prj, &self.session.analysis.field, p(0.0, 0.0), UNITS, fu.cable.as_deref());
        let hl = Color32::from_rgb(230, 120, 20);
        if let Some(n) = fu.node.and_then(|id| self.session.prj.field.node(id)) {
            painter.circle_stroke(to_screen(n.x, n.y), 7.0, (2.0, hl));
        }
        if let Some(n) = fu.start.and_then(|id| self.session.prj.field.node(id)) {
            painter.circle_filled(to_screen(n.x, n.y), 5.0, hl);
        }
        if fu.outline.len() > 1 {
            let pts: Vec<Pos2> = fu.outline.iter().map(|q| to_screen(q[0], q[1])).collect();
            painter.add(egui::Shape::line(pts, (1.5, hl)));
        }
        // The selected outline with its corners and turning handle.
        let selected = fu.outline_sel.and_then(|id| self.session.prj.field.outlines.iter().find(|o| o.id == id)).map(outline_points);
        let handles = match &selected {
            Some(pts) if fu.tool == CanvasTool::Select => {
                let mut turn = polygon::turn_handle(pts);
                if let (Some(OutlineDrag { kind: OutlineGesture::Turn(pivot, _), .. }), Some((_, base))) = (&fu.outline_drag, turn) {
                    turn = Some((*pivot, base));
                }
                Handles::new(polygon::grips(pts), turn, 0.0, |q| to_screen(q.x, q.y))
            }
            _ => Handles::default(),
        };
        if let Some(pts) = &selected {
            let mut ring: Vec<Pos2> = pts.iter().map(|q| to_screen(q.x, q.y)).collect();
            ring.extend(ring.first().copied());
            painter.add(egui::Shape::line(ring, (2.5, hl)));
        }

        // Interaction
        let nodes: Vec<(u64, Pos2)> = self.session.prj.field.nodes.iter().map(|n| (n.id, to_screen(n.x, n.y))).collect();
        let hit = |q: Pos2| nodes.iter().map(|(id, s)| (*id, s.distance(q))).filter(|(_, d)| *d < 9.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        let gesture = openecraft_ui::nav::read(ui, &resp);
        if let (true, Some(at)) = (gesture.zooms(), gesture.at) {
            let before = to_world(at);
            fu.zoom = (zoom * gesture.zoom).clamp(0.05, 50.0);
            fu.pan = at - rect.min - vec2(before.0, before.1) * UNITS * fu.zoom;
        }
        fu.pan += gesture.pan;
        // Fingers navigating leave a dragged node where it is.
        if gesture.touch {
            fu.dragging = None;
        }
        if let Some(h) = resp.hover_pos() {
            let (x, y) = to_world(h);
            painter.text(rect.left_bottom() + vec2(6.0, -6.0), egui::Align2::LEFT_BOTTOM, format!("x {x:.1} m  y {y:.1} m"), egui::FontId::monospace(11.0), pal.line);
        }
        let pointer = resp.interact_pointer_pos();
        let world = |s: Pos2| {
            let (x, y) = to_world(s);
            p(x, y)
        };
        // Pick distance of outlines: 9 px in metres.
        let tol = 9.0 / (zoom * UNITS);
        let dragging = match &fu.outline_drag {
            Some(OutlineDrag { kind: OutlineGesture::Corner(i), .. }) => Some(Handle::Grip(openecraft_core::grips::Grip::Point(*i))),
            Some(OutlineDrag { kind: OutlineGesture::Turn(..), .. }) => Some(Handle::Turn),
            _ => None,
        };
        let hover_handle = resp.hover_pos().filter(|_| dragging.is_none() && fu.dragging.is_none()).and_then(|s| handles.hit(s));
        if resp.hovered() && ui.input(|i| i.modifiers.shift_only() && i.key_pressed(egui::Key::T)) && !ui.ctx().egui_wants_keyboard_input() {
            fu.texts = if fu.texts.is_some() { None } else { Some(Default::default()) };
            fu.tool = CanvasTool::Select;
        }
        // Text mode: the names of the plant layout instead of its nodes and outlines.
        if let Some(t) = &mut fu.texts {
            let (to_screen, to_world) = (move |q: P| origin + vec2(q.x, q.y) * zoom, move |s: Pos2| p((s.x - origin.x) / zoom, (s.y - origin.y) / zoom));
            let screen = Screen { to_screen: &to_screen, to_world: &to_world };
            let mut host = PlantTexts { field, plan: &self.session.analysis.field };
            t.update(&host);
            let out = t.input(ui, &resp, rect, &screen, &mut host, resp.hovered() || resp.has_focus());
            t.draw(ui, &painter, &pal, rect, &screen, &mut host);
            if out.leave {
                fu.texts = None;
            }
        }
        if resp.drag_started() && fu.tool == CanvasTool::Select && !gesture.touch && fu.texts.is_none() {
            let press = ui.input(|i| i.pointer.press_origin()).or(pointer);
            let outlines = &self.session.prj.field.outlines;
            let on = |id: u64| outlines.iter().find(|o| o.id == id).map(outline_points);
            match (press.and_then(|s| handles.hit(s)), fu.outline_sel.and_then(on), press) {
                (Some(h), Some(from), Some(s)) => {
                    let start = world(s);
                    let kind = match h {
                        Handle::Grip(openecraft_core::grips::Grip::Point(i)) => OutlineGesture::Corner(i),
                        _ => {
                            let pivot = polygon::turn_handle(&from).map_or(start, |t| t.0);
                            OutlineGesture::Turn(pivot, Turn::new(pivot, start))
                        }
                    };
                    fu.outline_drag = fu.outline_sel.map(|id| OutlineDrag { id, from, start, kind });
                }
                _ => {
                    fu.dragging = press.and_then(hit);
                    if fu.dragging.is_some() {
                        fu.node = fu.dragging;
                        fu.outline_sel = None;
                    } else if let Some(id) = press.and_then(|s| outline_at(outlines, world(s), tol)) {
                        fu.outline_sel = Some(id);
                        fu.node = None;
                        fu.outline_drag = press.zip(on(id)).map(|(s, from)| OutlineDrag { id, from, start: world(s), kind: OutlineGesture::Move });
                    }
                }
            }
        }
        if resp.dragged() && !gesture.touch && fu.texts.is_none() {
            match (fu.dragging, &mut fu.outline_drag, pointer) {
                (Some(id), _, Some(q)) => {
                    let (x, y) = to_world(q);
                    if let Some(n) = field.nodes.iter_mut().find(|n| n.id == id) {
                        (n.x, n.y) = (snap(x), snap(y));
                    }
                }
                (None, Some(drag), Some(s)) => {
                    let q = world(s);
                    let pts = match &mut drag.kind {
                        OutlineGesture::Move => {
                            let d = p(snap(q.x - drag.start.x), snap(q.y - drag.start.y));
                            Some(drag.from.iter().map(|c| *c + d).collect())
                        }
                        OutlineGesture::Corner(i) => {
                            let mut v = drag.from.clone();
                            if let Some(c) = v.get_mut(*i) {
                                *c = p(snap(q.x), snap(q.y));
                            }
                            Some(v)
                        }
                        OutlineGesture::Turn(pivot, turn) => turn.to(ui.input(|i| i.modifiers.alt), *pivot, q).map(|deg| polygon::turned(&drag.from, *pivot, deg)),
                    };
                    if let (Some(pts), Some(o)) = (pts, field.outlines.iter_mut().find(|o| o.id == drag.id)) {
                        o.points = pts.iter().map(|c| [c.x, c.y]).collect();
                    }
                }
                _ => fu.pan += resp.drag_delta(),
            }
        }
        if resp.drag_stopped() {
            fu.dragging = None;
            fu.outline_drag = None;
        }
        handles.cursor(ui.ctx(), hover_handle, dragging);
        let turning = match (&fu.outline_drag, resp.hover_pos()) {
            (Some(OutlineDrag { kind: OutlineGesture::Turn(_, t), .. }), Some(s)) => Some((s, t.deg)),
            _ => None,
        };
        if fu.texts.is_none() {
            handles.draw(&painter, (hl, pal.paper), dragging.or(hover_handle), turning);
        }
        let gestures = crate::gestures::get(ui.ctx());
        let mods = ui.input(|i| i.modifiers);
        if gestures.double_clicked(crate::gestures::MouseAction::FinishByDoubleClick, &resp, mods) && fu.tool == CanvasTool::Outline && fu.outline.len() >= 3 {
            steps.push(Step::AddOutline(fu.outline.clone()));
        } else if resp.clicked() && fu.texts.is_none() {
            if let Some(q) = pointer {
                let (x, y) = to_world(q);
                match fu.tool {
                    CanvasTool::Select => {
                        fu.node = hit(q);
                        fu.outline_sel = if fu.node.is_some() { None } else { outline_at(&self.session.prj.field.outlines, p(x, y), tol) };
                    }
                    CanvasTool::Node => steps.push(Step::AddNode(snap(x), snap(y))),
                    CanvasTool::Segment => match (fu.start, hit(q)) {
                        (None, h) => fu.start = h,
                        (Some(a), Some(b)) if a != b => steps.push(Step::AddSegment(a, b, fu.kind)),
                        _ => fu.start = None,
                    },
                    CanvasTool::Outline => fu.outline.push([snap(x), snap(y)]),
                }
            }
        }
        if gestures.clicked(crate::gestures::MouseAction::CancelTool, &resp, mods) {
            fu.start = None;
            fu.outline.clear();
        }
        if svg {
            let s = field::draw::svg(&self.session.prj, &self.session.analysis.field, self.field_ui.cable.as_deref(), 400.0);
            self.export(ctx, self.suggested_name("svg"), (tr("SVG drawing"), "svg"), s);
        }
    }

    fn field_network(&mut self, ui: &mut egui::Ui, f: &mut Field, steps: &mut Vec<Step>, on: bool) {
        let names: Vec<(u64, String)> = f.nodes.iter().map(|n| (n.id, f.node_name(n.id))).collect();
        let node_combo = |ui: &mut egui::Ui, id_source: (&str, usize), v: &mut u64| {
            let shown = names.iter().find(|n| n.0 == *v).map(|n| n.1.clone()).unwrap_or_else(|| "?".into());
            egui::ComboBox::from_id_salt(id_source).width(70.0).selected_text(shown).show_ui(ui, |ui| {
                for (id, name) in &names {
                    ui.selectable_value(v, *id, name);
                }
            });
        };
        let fill = |id: u64| self.session.analysis.field.segment(id);
        egui::ScrollArea::vertical().id_salt("fnet").auto_shrink([false, false]).show(ui, |ui| {
            openecraft_ui::ui_kit::card(ui, |ui| {
                openecraft_ui::ui_kit::card_header(ui, tr("Segments"));
                let mut remove = None;
                let lengths: Vec<f32> = f.segments.iter().map(|s| f.segment_length(s)).collect();
                egui::ScrollArea::horizontal().id_salt("fsegs_scroll").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("fsegs").striped(true).spacing([6.0, 4.0]).show(ui, |ui| {
                        for h in [tr("Name"), tr("From"), tr("To"), tr("Kind"), tr("Width × height (mm)"), tr("Classes"), tr("Divider"), tr("Reserve"), tr("Length"), tr("Bend radius"), tr("Part"), tr("Fill"), ""] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for (i, s) in f.segments.iter_mut().enumerate() {
                            ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(50.0).hint_text(format!("S{}", s.id)));
                            node_combo(ui, ("fa", i), &mut s.a);
                            node_combo(ui, ("fb", i), &mut s.b);
                            egui::ComboBox::from_id_salt(("fk", i)).selected_text(s.kind.title()).show_ui(ui, |ui| {
                                for k in SegmentKind::ALL {
                                    ui.selectable_value(&mut s.kind, k, k.title());
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut s.width).speed(5.0).range(0.0..=2000.0).clamp_existing_to_range(false));
                                ui.add(egui::DragValue::new(&mut s.height).speed(5.0).range(0.0..=500.0).clamp_existing_to_range(false));
                            });
                            ui.menu_button(if s.classes == 0 { tr("all") } else { tr("some") }, |ui| classes_ui(ui, &mut s.classes));
                            ui.checkbox(&mut s.divider, "");
                            ui.add(egui::DragValue::new(&mut s.reserve).speed(1.0).range(0.0..=90.0).clamp_existing_to_range(false).suffix(" %"));
                            ui.add(egui::DragValue::new(&mut s.length).speed(0.1).range(0.0..=10000.0).clamp_existing_to_range(false).suffix(" m").custom_formatter(|v, _| if v == 0.0 { format!("{:.1} m", lengths[i]) } else { format!("{v:.1} m") }))
                                .on_hover_text(tr("0 = from the node positions"));
                            ui.add(egui::DragValue::new(&mut s.bend_radius).speed(5.0).range(0.0..=2000.0).clamp_existing_to_range(false).suffix(" mm"));
                            ui.add(egui::TextEdit::singleline(&mut s.part).desired_width(90.0).hint_text(tr("part number")));
                            match fill(s.id) {
                                Some(u) => ui.label(match u.fill(s) {
                                    Some(x) => tr_fmt!("{} cables, {} %", u.cables.len(), format!("{x:.0}")),
                                    None => tr_fmt!("{} cables", u.cables.len()),
                                }),
                                None => ui.weak("–"),
                            };
                            if gated(ui, on, true, |ui| icons::button(ui, Icon::Delete, tr("Remove"))).clicked() {
                                remove = Some((i, s.id));
                            }
                            ui.end_row();
                        }
                    });
                });
                steps.extend(remove.map(|(i, id)| Step::RemoveSegment(i, id)));
                if f.segments.is_empty() {
                    ui.weak(tr("No segments yet: draw them in the plant layout."));
                }
            });
            ui.add_space(6.0);
            openecraft_ui::ui_kit::card(ui, |ui| {
                ui.label(RichText::new(tr("Places")).strong()).on_hover_text(tr("Enclosures (+CAB1), devices (-M1) and machine locations (+M1) at the nodes"));
                let mut remove = None;
                egui::ScrollArea::horizontal().id_salt("fplaces_scroll").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("fplaces").striped(true).spacing([6.0, 4.0]).show(ui, |ui| {
                        for (i, pl) in f.places.iter_mut().enumerate() {
                            ui.add(openecraft_ui::ui_kit::text_field(ui, &mut pl.tag, 110.0).font(egui::TextStyle::Monospace));
                            node_combo(ui, ("fp", i), &mut pl.node);
                            ui.add(egui::DragValue::new(&mut pl.drop).speed(0.1).range(0.0..=100.0).clamp_existing_to_range(false).suffix(" m")).on_hover_text(tr("Length from the node to the device"));
                            if gated(ui, on, true, |ui| icons::button(ui, Icon::Delete, tr("Remove"))).clicked() {
                                remove = Some((i, pl.tag.clone()));
                            }
                            ui.end_row();
                        }
                    });
                });
                steps.extend(remove.map(|(i, tag)| Step::RemovePlace(i, tag)));
            });
            ui.add_space(6.0);
            openecraft_ui::ui_kit::card(ui, |ui| {
                openecraft_ui::ui_kit::card_header(ui, tr("Outlines"));
                let mut remove = None;
                for (i, o) in f.outlines.iter_mut().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        let selected = self.field_ui.outline_sel == Some(o.id);
                        if ui.selectable_label(selected, "⬉").on_hover_text(tr("Select")).clicked() {
                            self.field_ui.outline_sel = if selected { None } else { Some(o.id) };
                        }
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut o.name, 110.0));
                        ui.checkbox(&mut o.conductive, tr("Conductive frame")).on_hover_text(tr("Must be connected to the equipotential bonding"));
                        ui.weak(tr_fmt!("{} corners", o.points.len()));
                        if gated(ui, on, true, |ui| icons::button(ui, Icon::Delete, tr("Remove"))).clicked() {
                            remove = Some((i, o.id));
                        }
                    });
                }
                steps.extend(remove.map(|(i, id)| Step::RemoveOutline(i, id)));
            });
        });
    }

    fn field_cables(&mut self, ui: &mut egui::Ui, steps: &mut Vec<Step>, on: bool) {
        let plan = &self.session.analysis.field;
        let f = &self.session.prj.field;
        let mut apply = false;
        let mut report = false;
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                apply = gated(ui, on, plan.cables.iter().any(|c| c.routed()), |ui| ui.button(tr("Take over cut lengths"))).on_hover_text(tr("Set the cable lengths to the planned cut lengths")).clicked();
                report = icons::text_button(ui, Icon::Report, tr("Report")).clicked();
                ui.weak(tr_fmt!("{} parts of the network", plan.islands));
            });
        });
        let mut select = None;
        egui::ScrollArea::vertical().id_salt("fcab_pane").auto_shrink([false, false]).show(ui, |ui| {
            openecraft_ui::ui_kit::card(ui, |ui| {
                if plan.cables.is_empty() {
                    ui.weak(tr("No field cables: place the enclosures and field devices at nodes of the route network."));
                }
                egui::ScrollArea::horizontal().id_salt("fcab").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("fcables").striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
                        for h in [tr("Cable"), tr("From"), tr("To"), tr("Class"), tr("Route"), tr("Length"), tr("Cut length"), tr("Status")] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for c in &plan.cables {
                            if ui.selectable_label(self.field_ui.cable.as_deref() == Some(c.cable.as_str()), RichText::new(&c.cable).monospace()).clicked() {
                                select = Some(c.cable.clone());
                            }
                            ui.label(&c.ends[0]);
                            ui.label(&c.ends[1]);
                            ui.label(c.class.title());
                            ui.label(c.segments.iter().map(|&s| f.segment_name(s)).collect::<Vec<_>>().join(" › "));
                            ui.label(if c.routed() { format!("{:.1} m", c.length) } else { "–".into() });
                            ui.label(if c.routed() { format!("{:.1} m", c.cut) } else { "–".into() });
                            if c.routed() {
                                ui.label(c.status_text());
                            } else {
                                ui.colored_label(crate::style::error(), c.status_text());
                            }
                            ui.end_row();
                        }
                    });
                });
            });
            if let Some(c) = select.take() {
                self.field_ui.cable = Some(c);
            }
            // Route definition of the selected cable.
            if let Some(tag) = self.field_ui.cable.clone().filter(|t| self.session.prj.cable(t).is_some()) {
                ui.add_space(6.0);
                openecraft_ui::ui_kit::card(ui, |ui| {
                    openecraft_ui::ui_kit::card_header(ui, &tr_fmt!("Route definition of {}", tag));
                    let f = &self.session.prj.field;
                    let names: Vec<(u64, String)> = f.nodes.iter().map(|n| (n.id, f.node_name(n.id))).collect();
                    let segs: Vec<(u64, String)> = f.segments.iter().map(|s| (s.id, f.segment_name(s.id))).collect();
                    let def = f.routes.iter().find(|r| r.cable == tag).cloned().unwrap_or_default();
                    let (mut via, mut avoid) = (def.via.clone(), def.avoid.clone());
                    ui.add_enabled_ui(on, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(tr("Via:"));
                            let mut remove = None;
                            for (i, v) in via.iter().enumerate() {
                                let name = names.iter().find(|n| n.0 == *v).map(|n| n.1.as_str()).unwrap_or("?");
                                if ui.small_button(format!("{name} ✖")).on_hover_text(tr("Remove")).clicked() {
                                    remove = Some(i);
                                }
                            }
                            if let Some(i) = remove {
                                via.remove(i);
                            }
                            ui.menu_button(tr("Add node"), |ui| {
                                for (id, name) in &names {
                                    if ui.button(name).clicked() {
                                        via.push(*id);
                                        ui.close();
                                    }
                                }
                            });
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(tr("Avoid:"));
                            for (id, name) in &segs {
                                let mut set = avoid.contains(id);
                                if ui.checkbox(&mut set, name).changed() {
                                    if set {
                                        avoid.push(*id);
                                    } else {
                                        avoid.retain(|x| x != id);
                                    }
                                }
                            }
                        });
                    })
                    .response
                    .on_disabled_hover_text(plugin_off());
                    if (via.as_slice(), avoid.as_slice()) != (def.via.as_slice(), def.avoid.as_slice()) {
                        steps.push(Step::Route(tag, via, avoid));
                    }
                });
            }
        });
        if apply {
            steps.push(Step::TakeLengths);
        }
        if report {
            self.report_kind = ReportKind::FieldRouting.into();
            self.show_reports = true;
        }
    }

    fn field_bonding(&mut self, ui: &mut egui::Ui, field: &mut Field, steps: &mut Vec<Step>, on: bool) {
        let points = field::bonding::points(&self.session.prj);
        let names: Vec<String> = points.iter().map(|p| p.name.clone()).collect();
        let point_combo = |ui: &mut egui::Ui, id_source: (&str, usize), v: &mut String| {
            egui::ComboBox::from_id_salt(id_source).width(100.0).selected_text(v.clone()).show_ui(ui, |ui| {
                for n in &names {
                    ui.selectable_value(v, n.clone(), n);
                }
            });
        };
        let mut report = false;
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                // A bond needs a second bonding point beside the main earthing terminal.
                let second = names.iter().any(|n| *n != field.rules.main_earth);
                if gated(ui, on, second, |ui| icons::text_button(ui, Icon::Plus, tr("Bonding conductor"))).clicked() {
                    steps.push(Step::AddBond);
                }
                report = icons::text_button(ui, Icon::Report, tr("Report")).clicked();
            });
        });
        let mut remove = None;
        egui::ScrollArea::vertical().id_salt("fbond_pane").auto_shrink([false, false]).show(ui, |ui| {
            openecraft_ui::ui_kit::card(ui, |ui| {
                egui::ScrollArea::horizontal().id_salt("fbonds_scroll").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("fbonds").striped(true).spacing([6.0, 4.0]).show(ui, |ui| {
                        for h in [tr("From"), tr("To"), tr("Kind"), tr("Cross-section"), tr("Length"), tr("Part"), ""] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for (i, b) in field.bonds.iter_mut().enumerate() {
                            point_combo(ui, ("fba", i), &mut b.a);
                            point_combo(ui, ("fbb", i), &mut b.b);
                            egui::ComboBox::from_id_salt(("fbk", i)).selected_text(b.kind.title()).show_ui(ui, |ui| {
                                for k in BondKind::ALL {
                                    ui.selectable_value(&mut b.kind, k, k.title());
                                }
                            });
                            ui.add(egui::TextEdit::singleline(&mut b.cross_section).desired_width(40.0).hint_text("mm²"));
                            ui.add(egui::DragValue::new(&mut b.length).speed(0.1).range(0.0..=1000.0).clamp_existing_to_range(false).suffix(" m"));
                            ui.add(egui::TextEdit::singleline(&mut b.part).desired_width(90.0).hint_text(tr("part number")));
                            if gated(ui, on, true, |ui| icons::button(ui, Icon::Delete, tr("Remove"))).clicked() {
                                remove = Some((i, b.id));
                            }
                            ui.end_row();
                        }
                    });
                });
            });
            ui.add_space(6.0);
            openecraft_ui::ui_kit::card(ui, |ui| {
                openecraft_ui::ui_kit::card_header(ui, tr("Bonding points"));
                egui::Grid::new("fbpoints").striped(true).show(ui, |ui| {
                    for p in &points {
                        ui.monospace(&p.name);
                        ui.label(p.kind.title());
                        if p.bonded {
                            ui.colored_label(crate::style::ok(), tr("bonded"));
                        } else {
                            ui.colored_label(crate::style::lock(), tr("not bonded"));
                        }
                        ui.end_row();
                    }
                });
            });
        });
        steps.extend(remove.map(|(i, id)| Step::RemoveBond(i, id)));
        if report {
            self.report_kind = ReportKind::Bonding.into();
            self.show_reports = true;
        }
    }

    fn field_accessories(&mut self, ui: &mut egui::Ui, field: &mut Field, steps: &mut Vec<Step>, on: bool) {
        let cables: Vec<String> = self.session.prj.cables.iter().map(|c| c.tag.clone()).collect();
        let ends = |cable: &str| self.session.analysis.field.cable(cable).map(|c| c.ends.clone());
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            if gated(ui, on, !cables.is_empty(), |ui| icons::text_button(ui, Icon::Plus, tr("Accessory"))).clicked() {
                let cable = self.field_ui.cable.clone().filter(|c| cables.contains(c)).unwrap_or_else(|| cables[0].clone());
                steps.push(Step::AddAccessory(cable));
            }
        });
        let mut remove = None;
        openecraft_ui::ui_kit::card(ui, |ui| {
            egui::ScrollArea::both().id_salt("facc").auto_shrink([false, false]).show(ui, |ui| {
                egui::Grid::new("faccs").striped(true).spacing([6.0, 4.0]).show(ui, |ui| {
                    for h in [tr("Cable"), tr("End"), tr("Kind"), tr("Part"), tr("Quantity"), ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (i, a) in field.accessories.iter_mut().enumerate() {
                        egui::ComboBox::from_id_salt(("fac", i)).width(80.0).selected_text(a.cable.as_str()).show_ui(ui, |ui| {
                            for c in &cables {
                                if ui.selectable_label(a.cable == *c, c).clicked() {
                                    a.cable.set(c.clone());
                                }
                            }
                        });
                        let shown = if a.at.is_empty() { tr("both ends").to_string() } else { a.at.clone() };
                        let mut at = a.at.clone();
                        egui::ComboBox::from_id_salt(("fae", i)).width(90.0).selected_text(shown).show_ui(ui, |ui| {
                            ui.selectable_value(&mut at, String::new(), tr("both ends"));
                            for e in ends(&a.cable).into_iter().flatten() {
                                ui.selectable_value(&mut at, e.clone(), e);
                            }
                        });
                        if at != a.at {
                            a.set_at(at);
                        }
                        egui::ComboBox::from_id_salt(("fak", i)).selected_text(a.kind.title()).show_ui(ui, |ui| {
                            for k in AccessoryKind::ALL {
                                ui.selectable_value(&mut a.kind, k, k.title());
                            }
                        });
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut a.part, 110.0).hint_text(tr("part number")));
                        ui.add(egui::DragValue::new(&mut a.count).range(1..=999).clamp_existing_to_range(false));
                        if gated(ui, on, true, |ui| icons::button(ui, Icon::Delete, tr("Remove"))).clicked() {
                            remove = Some((i, a.id));
                        }
                        ui.end_row();
                    }
                });
                if self.session.prj.field.accessories.is_empty() {
                    ui.weak(tr("No accessories: glands, connectors, shield clamps … go into the bill of materials and are checked against the cable."));
                }
            });
        });
        steps.extend(remove.map(|(i, id)| Step::RemoveAccessory(i, id)));
    }

    fn field_rules(ui: &mut egui::Ui, field: &mut Field) {
        let r = &mut field.rules;
        egui::ScrollArea::vertical().id_salt("frules_scroll").auto_shrink([false, false]).show(ui, |ui| {
            openecraft_ui::ui_kit::card(ui, |ui| {
                egui::Grid::new("frules").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label(tr("Reserve per cable end"));
                    ui.add(egui::DragValue::new(&mut r.reserve).speed(0.1).range(0.0..=20.0).clamp_existing_to_range(false).suffix(" m"));
                    ui.end_row();
                    ui.label(tr("Length inside an enclosure"));
                    ui.add(egui::DragValue::new(&mut r.cabinet).speed(0.1).range(0.0..=20.0).clamp_existing_to_range(false).suffix(" m"));
                    ui.end_row();
                    ui.label(tr("Cut length step"));
                    ui.add(egui::DragValue::new(&mut r.cut).speed(0.1).range(0.0..=50.0).clamp_existing_to_range(false).suffix(" m"));
                    ui.end_row();
                    ui.label(tr("Maximum fill of a carrier"));
                    ui.add(egui::DragValue::new(&mut r.fill).speed(1.0).range(1.0..=100.0).clamp_existing_to_range(false).suffix(" %"));
                    ui.end_row();
                    ui.label(tr("Bend radius in drag chains"));
                    ui.add(egui::DragValue::new(&mut r.bend_factor).speed(0.5).range(1.0..=30.0).clamp_existing_to_range(false).suffix(" × Ø"));
                    ui.end_row();
                    ui.label(tr("Main earthing terminal"));
                    ui.text_edit_singleline(&mut r.main_earth);
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut r.continuity, tr("Metal carriers meeting at a node are connected"));
                    ui.end_row();
                });
            });
        });
    }
}

#[cfg(test)]
mod tests;
