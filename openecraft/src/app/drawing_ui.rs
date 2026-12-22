use openecraft_core::ops::{self, ClipExt};
use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use super::App;
use crate::editor::Tool;
use openecraft_core::graphics::{self, DefaultLayers};
use crate::io::Loaded;
use openecraft_core::model::*;
use openecraft_core::netlist::{junctions, pin_designation, PinRef};
use openecraft_core::render;
use openecraft_core::engine::Object;
use openecraft_core::{cabledef, conndef, properties, props, references, structure};
use egui::RichText;
pub(crate) use openecraft_panes::app::drawing_ui::*;
mod steps;
use steps::{drawing_step, same, Done, Step};

impl App {
    /// Runs the steps a frame of a drawing property collected, in order; the first one that fails is shown and ends the run
    /// (what it asked stays as drawn). Gives what the steps made.
    fn drawing_steps(&mut self, ctx: &egui::Context, steps: Vec<Step>) -> Vec<Done> {
        let mut made = Vec::new();
        for step in steps {
            match drawing_step(&mut self.session, &self.plugins, step) {
                Ok(Done::Assigned(text, true)) => self.notify_warning(ctx, text),
                Ok(Done::Assigned(text, false)) => self.notify(ctx, text),
                Ok(done) => made.push(done),
                Err(e) => {
                    self.notify_error(ctx, e);
                    break;
                }
            }
        }
        made
    }

    /// The object `after` (drawn from `before`) as an edit that stays open, when it differs.
    fn open_object(&mut self, ctx: &egui::Context, page: usize, before: Object, after: Object) {
        if !same(&before, &after) {
            self.drawing_steps(ctx, vec![Step::OpenObject { page, before, after }]);
        }
    }

    /// The free text `after` (drawn from `before`): with a suggestion of the dictionaries chosen under it a step of its
    /// own, otherwise an edit that stays open.
    fn text_object(&mut self, ctx: &egui::Context, page: usize, before: TextItem, after: TextItem, chosen: Option<openecraft_core::translation::Suggestion>) {
        let (before, after) = (Object::Text(Box::new(before)), Object::Text(Box::new(after)));
        match chosen {
            Some(chosen) => _ = self.drawing_steps(ctx, vec![Step::Suggestion { page, before, after, chosen }]),
            None => self.open_object(ctx, page, before, after),
        }
    }

    /// Structure box: the identifiers it sets (empty aspects are inherited), its
    /// label and outline, its size and the devices in it.
    fn structure_box_properties(&mut self, ui: &mut egui::Ui, pi: usize, id: u64) {
        use structure::{Aspect, BoxCorner, BoxLine};
        let prj = &self.session.prj;
        let pg = &prj.pages[pi];
        let Some(b) = pg.structure_boxes.iter().find(|b| b.id == id) else { return };
        // What the box inherits: the structure around it without the box itself.
        let inherited = structure::around_box(pg, b);
        let symbols = prj.symbol_table();
        let devices: Vec<String> = pg
            .symbols
            .iter()
            .filter(|s| !s.tag.is_empty() && b.contains(s.pos) && matches!(symbols.get(&s.sym).map(|d| s.func(&d)), Some(openecraft_core::symbols::Func::Main { .. })))
            .filter(|s| structure::listed_under(pg, s.pos) == Some(structure::Giver::Box(id)))
            .map(|s| prj.structures.notation.show(&structure::relative_at(pg, s.pos, &s.tag)))
            .collect();
        let used = prj.structures.page_aspects();
        let aspects: Vec<Aspect> = Aspect::ALL.into_iter().filter(|a| used.contains(a) || !b.structure.get(*a).is_empty()).collect();
        let effective = structure::box_scope(pg, b).structure();
        let before = b.clone();
        let mut drawn = before.clone();
        let b = &mut drawn;
        ui.label(RichText::new(tr("Structure box")).strong());
        ui.add(egui::Label::new(RichText::new(tr("Devices whose main function lies in the box take the identifiers set here; empty aspects are inherited from the page or an enclosing box.")).weak()).wrap());
        egui::Grid::new("sbprops").num_columns(2).show(ui, |ui| {
            for a in aspects {
                ui.label(format!("{} ({})", a.title(), a.prefix()));
                let around = inherited.get(a);
                let hint = if around.is_empty() { tr("inherited").to_string() } else { tr_fmt!("inherited: {}", a.format(around)) };
                let value = b.structure.get_mut(a);
                if ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(120.0).font(egui::TextStyle::Monospace)).changed() {
                    *value = structure::clean_aspect(value);
                }
                ui.end_row();
            }
            ui.label(tr("Description"));
            ui.add(openecraft_ui::ui_kit::text_field(ui, &mut b.description, 160.0));
            ui.end_row();
            ui.label(tr("Structure in the box"));
            ui.label(RichText::new(if effective.is_empty() { "–".to_string() } else { effective.clone() }).monospace());
            ui.end_row();
            ui.label(tr("Identifiers"));
            egui::ComboBox::from_id_salt("sbcorner").selected_text(corner_title(b.label)).show_ui(ui, |ui| {
                for c in [BoxCorner::TopLeft, BoxCorner::TopRight, BoxCorner::BottomLeft, BoxCorner::BottomRight] {
                    ui.selectable_value(&mut b.label, c, corner_title(c));
                }
            });
            ui.end_row();
            ui.label(tr("Text offset"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut b.label_offset.x).speed(0.5).prefix("x ").suffix(" mm"));
                ui.add(egui::DragValue::new(&mut b.label_offset.y).speed(0.5).prefix("y ").suffix(" mm"));
            });
            ui.end_row();
            ui.label(tr("Outline"));
            egui::ComboBox::from_id_salt("sbline").selected_text(box_line_title(b.line)).show_ui(ui, |ui| {
                for l in [BoxLine::DashDot, BoxLine::Dashed, BoxLine::Solid] {
                    ui.selectable_value(&mut b.line, l, box_line_title(l));
                }
            });
            ui.end_row();
            let (mut w, mut h) = (b.b.x - b.a.x, b.b.y - b.a.y);
            ui.label(tr("Width"));
            if ui.add(egui::DragValue::new(&mut w).range(4.0..=2000.0).clamp_existing_to_range(false).speed(1.0).suffix(" mm")).changed() {
                b.b.x = b.a.x + w;
            }
            ui.end_row();
            ui.label(tr("Height"));
            if ui.add(egui::DragValue::new(&mut h).range(4.0..=2000.0).clamp_existing_to_range(false).speed(1.0).suffix(" mm")).changed() {
                b.b.y = b.a.y + h;
            }
            ui.end_row();
        });
        color_field(ui, &mut b.color);
        ui.separator();
        if devices.is_empty() {
            ui.weak(tr("No device has its main function in the box."));
        } else {
            ui.label(tr_fmt!("Devices in the box: {}", devices.join(", ")));
        }
        let ctx = ui.ctx().clone();
        self.open_object(&ctx, pi, Object::StructureBox(Box::new(before)), Object::StructureBox(Box::new(drawn)));
    }

    /// Region: its name, type and the identifiers it gives (empty aspects are inherited) as an
    /// open edit like a structure box; the values of the properties that take region values,
    /// each through `update_region` when its field is left; its outline and the devices in it.
    fn region_properties(&mut self, ui: &mut egui::Ui, pi: usize, id: u64) {
        use structure::{Aspect, Giver};
        let prj = &self.session.prj;
        let pg = &prj.pages[pi];
        let Some(r) = pg.regions.iter().find(|r| r.id == id) else { return };
        let symbols = prj.symbol_table();
        let devices: Vec<String> = pg
            .symbols
            .iter()
            .filter(|s| !s.tag.is_empty() && r.contains(s.pos) && matches!(symbols.get(&s.sym).map(|d| s.func(&d)), Some(openecraft_core::symbols::Func::Main { .. })))
            .filter(|s| structure::listed_under(pg, s.pos) == Some(Giver::Region(id)))
            .map(|s| prj.structures.notation.show(&structure::relative_at(pg, s.pos, &s.tag)))
            .collect();
        let used = prj.structures.page_aspects();
        let aspects: Vec<Aspect> = Aspect::ALL.into_iter().filter(|a| used.contains(a) || !r.assigns.get(*a).is_empty()).collect();
        let effective = structure::region_scope(pg, r).structure();
        let defs: Vec<(String, String, bool)> = properties::all_defs(prj)
            .filter(|d| d.inherit_from_region && properties::inherits_from_regions(d) && d.indices == 0)
            .map(|d| (d.key.clone(), d.title(), d.locked()))
            .collect();
        let before = r.clone();
        let mut drawn = before.clone();
        let mut values: Vec<Step> = Vec::new();
        let r = &mut drawn;
        ui.label(RichText::new(tr("Region")).strong());
        ui.add(egui::Label::new(RichText::new(tr("Devices whose main function lies in the region take the identifiers set here; empty aspects are inherited from the page or an enclosing region or box.")).weak()).wrap());
        egui::Grid::new("regprops").num_columns(2).show(ui, |ui| {
            ui.label(tr("Name"));
            ui.add(openecraft_ui::ui_kit::text_field(ui, &mut r.name, 160.0));
            ui.end_row();
            ui.label(tr("Type"));
            let mut kinds: Vec<&str> = REGION_KINDS.iter().map(|(k, _)| *k).collect();
            if !kinds.contains(&r.kind()) {
                kinds.push(r.kind());
            }
            let kinds: Vec<String> = kinds.into_iter().map(str::to_string).collect();
            let mut kind = r.kind().to_string();
            egui::ComboBox::from_id_salt("regkind").selected_text(region_kind_title(&kind)).show_ui(ui, |ui| {
                for k in &kinds {
                    ui.selectable_value(&mut kind, k.clone(), region_kind_title(k));
                }
            });
            r.kind = if kind == openecraft_core::model::region::STRUCTURE_BOX { String::new() } else { kind };
            ui.end_row();
            for a in aspects {
                ui.label(format!("{} ({})", a.title(), a.prefix()));
                let value = r.assigns.get_mut(a);
                if ui.add(egui::TextEdit::singleline(value).hint_text(tr("inherited")).desired_width(120.0).font(egui::TextStyle::Monospace)).changed() {
                    *value = structure::clean_aspect(value);
                }
                ui.end_row();
            }
            ui.label(tr("Structure in the region"));
            ui.label(RichText::new(if effective.is_empty() { "–".to_string() } else { effective.clone() }).monospace());
            ui.end_row();
            for (key, title, locked) in &defs {
                ui.label(title);
                let stored = r.values.get(key).cloned().unwrap_or_default();
                // Typed into a copy kept only while the field has the focus, like the tag of a
                // device: a focus lost in a frame without the panel leaves no stale copy.
                let typed = region_value_id(id, key);
                let mut text = ui.data(|m| m.get_temp::<String>(typed)).unwrap_or_else(|| stored.clone());
                let resp = ui.add_enabled(!locked, egui::TextEdit::singleline(&mut text).hint_text(tr("none")).desired_width(120.0));
                if resp.lost_focus() && text.trim() != stored {
                    values.push(Step::RegionValue { page: pi, id, key: key.clone(), value: text.trim().to_string() });
                }
                if resp.has_focus() {
                    ui.data_mut(|m| m.insert_temp(typed, text));
                } else {
                    ui.data_mut(|m| m.remove::<String>(typed));
                }
                ui.end_row();
            }
            ui.label(tr("Corners"));
            ui.label(r.polygon.len().to_string());
            ui.end_row();
        });
        if defs.is_empty() {
            ui.weak(tr("Properties defined with inherit_from_region (command define_property) take their values here."));
        }
        ui.separator();
        if devices.is_empty() {
            ui.weak(tr("No device takes its identifiers from the region."));
        } else {
            ui.label(tr_fmt!("Devices in the region: {}", devices.join(", ")));
        }
        let ctx = ui.ctx().clone();
        self.open_object(&ctx, pi, Object::Region(Box::new(before)), Object::Region(Box::new(drawn)));
        if !values.is_empty() {
            self.drawing_steps(&ctx, values);
        }
    }
}

/// Where the typed copy of a region's property value is kept while its field has the focus.
fn region_value_id(region: u64, key: &str) -> egui::Id {
    egui::Id::unique(("region_value", region, key))
}

/// The region types the properties offer (`kind`, as the help of the region commands lists them).
const REGION_KINDS: [(&str, &str); 4] = [
    (openecraft_core::model::region::STRUCTURE_BOX, tr_const!("Structure box")),
    ("device_box", tr_const!("Device box")),
    ("macro_box", tr_const!("Macro box")),
    ("mounting_panel", tr_const!("Mounting panel")),
];

/// The title of a region type; a key of a company's own is shown as it is.
fn region_kind_title(kind: &str) -> String {
    REGION_KINDS.iter().find(|(k, _)| *k == kind).map_or_else(|| kind.to_string(), |(_, t)| tr(t).to_string())
}

impl App {
    /// An image file was picked: it is inserted at the next click.
    pub(super) fn load_image(&mut self, ctx: &egui::Context, loaded: &Loaded) {
        let name = crate::io::short_name(&loaded.name).to_string();
        let Some(px) = graphics::image_pixels(&loaded.bytes) else {
            self.notify(ctx, tr_fmt!("{} is not a PNG or JPEG image", name));
            return;
        };
        let size = graphics::image_size(px, 60.0);
        let img = ImageItem {
            a: openecraft_core::geom::p(0.0, 0.0),
            b: size,
            file: openecraft_core::document::Document::new(&name, &loaded.bytes),
            px,
            layer: graphics::new_item_layer(&self.session.prj, &self.editor.active_layer, graphics::GraphicKind::Image),
            ..Default::default()
        };
        self.editor.set_tool(Tool::Insert);
        let mut clip = ops::Clip::new();
        clip.images.push(img);
        self.editor.insert = Some(clip);
        self.editor.insert_macro = None;
        self.notify(ctx, tr("Click into the page to place the image"));
    }

    /// Properties of texts, graphics, dimensions, images, definitions and structure
    /// boxes. Returns false if `id` is none of them.
    pub(super) fn graphic_properties(&mut self, ui: &mut egui::Ui, idx: &openecraft_core::index::Index, id: u64) -> bool {
        let pi = self.session.page;
        if self.session.prj.pages[pi].structure_boxes.iter().any(|b| b.id == id) {
            self.structure_box_properties(ui, pi, id);
            return true;
        }
        if self.session.prj.pages[pi].regions.iter().any(|r| r.id == id) {
            self.region_properties(ui, pi, id);
            return true;
        }
        let names = graphics::layer_names(&self.session.prj);
        let line_types = self.session.prj.line_types.clone();
        let cables: Vec<(String, Vec<String>)> = self.session.prj.cables.iter().map(|c| (c.tag.clone(), c.core_list())).collect();
        let scale = graphics::page_scale(&self.session.prj.pages[pi]);
        let origin = self.editor.coords.origin(self.session.prj.pages[pi].id);
        let ctx = ui.ctx().clone();
        let pg = &self.session.prj.pages[pi];
        if let Some(before) = pg.texts.iter().find(|t| t.id == id).cloned() {
            let mut t = before.clone();
            let chosen = text_properties(ui, &self.session.prj, &mut t, &names);
            self.text_object(&ctx, pi, before, t, chosen);
            return true;
        }
        if let Some(before) = pg.graphics_ready().and_then(|g| g.shapes().iter().find(|s| s.id == id).cloned()) {
            let mut drawn = before.clone();
            let s = &mut drawn;
            ui.label(RichText::new(shape_title(s)).strong());
            egui::Grid::new("shprops").num_columns(2).show(ui, |ui| {
                ui.label(tr("Line width"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut s.width).range(0.0..=5.0).clamp_existing_to_range(false).speed(0.05).suffix(" mm"));
                    if s.width == 0.0 {
                        ui.weak(tr("normal"));
                    }
                });
                ui.end_row();
                line_type_rows(ui, s, &line_types);
                spline_closed_row(ui, s);
                arrow_rows(ui, s);
                if graphics::shape_closed(s) {
                    ui.label(tr("Filled"));
                    ui.checkbox(&mut s.fill, "");
                    ui.end_row();
                }
                if s.kind == ShapeKind::Arc {
                    ui.label(tr("Angle"));
                    ui.add(egui::DragValue::new(&mut s.sweep).range(-360.0..=360.0).clamp_existing_to_range(false).suffix(" °"));
                    ui.end_row();
                    arc_angle_rows(ui, s);
                }
                shape_size_rows(ui, s, scale);
                ui.label(tr("Layer"));
                layer_combo(ui, "slayer", &mut s.layer, &names);
                ui.end_row();
            });
            color_field(ui, &mut s.color);
            if matches!(s.kind, ShapeKind::Polyline | ShapeKind::Polygon) {
                ui.weak(if s.spline { tr_fmt!("Runs through {} points", s.pts.len()) } else { tr_fmt!("{} corner points", s.pts.len()) });
            }
            if scale != 1.0 {
                ui.weak(tr_fmt!("Sizes at the scale of the page, {}", graphics::scale_text(scale)));
            }
            segment_table(ui, s, origin, scale);
            self.open_object(&ctx, pi, Object::Shape(Box::new(before)), Object::Shape(Box::new(drawn)));
            return true;
        }
        if let Some(before) = pg.graphics_ready().and_then(|g| g.dimensions().iter().find(|d| d.id == id).cloned()) {
            let mut drawn = before.clone();
            let d = &mut drawn;
            ui.label(RichText::new(tr("Dimension")).strong());
            egui::Grid::new("dimprops").num_columns(2).show(ui, |ui| {
                ui.label(tr("Direction"));
                egui::ComboBox::from_id_salt("dimkind").selected_text(dim_title(d.kind)).show_ui(ui, |ui| {
                    for k in [DimKind::Aligned, DimKind::Horizontal, DimKind::Vertical] {
                        ui.selectable_value(&mut d.kind, k, dim_title(k));
                    }
                });
                ui.end_row();
                ui.label(tr("Measured"));
                ui.label(format!("{:.2} mm", graphics::dim_length(d).abs()));
                ui.end_row();
                ui.label(tr("Scale"));
                ui.add(egui::DragValue::new(&mut d.scale).range(0.001..=10000.0).clamp_existing_to_range(false).speed(0.1).prefix("× ")).on_hover_text(tr("Real length per millimetre on the page, e.g. 10 for a 1:10 drawing"));
                ui.end_row();
                ui.label(tr("Decimals"));
                ui.add(egui::DragValue::new(&mut d.decimals).range(0..=4).clamp_existing_to_range(false));
                ui.end_row();
                ui.label(tr("Unit"));
                ui.add(egui::TextEdit::singleline(&mut d.unit).hint_text("mm").desired_width(60.0));
                ui.end_row();
                ui.label(tr("Text"));
                let measured = graphics::dim_text(&Dimension { text: String::new(), ..d.clone() });
                ui.add(egui::TextEdit::singleline(&mut d.text).hint_text(measured).desired_width(120.0))
                    .on_hover_text(tr("Shown instead of the measured value"));
                ui.end_row();
                ui.label(tr("Distance"));
                ui.add(egui::DragValue::new(&mut d.offset).speed(0.5).suffix(" mm"));
                ui.end_row();
                ui.label(tr("Layer"));
                layer_combo(ui, "dlayer", &mut d.layer, &names);
                ui.end_row();
            });
            self.open_object(&ctx, pi, Object::Dimension(Box::new(before)), Object::Dimension(Box::new(drawn)));
            return true;
        }
        if let Some(before) = pg.graphics_ready().and_then(|g| g.images().iter().find(|i| i.id == id).cloned()) {
            let mut drawn = before.clone();
            let img = &mut drawn;
            ui.label(RichText::new(tr("Image")).strong());
            ui.label(RichText::new(&img.file.name).monospace());
            ui.weak(tr_fmt!("{} × {} pixels, {}", img.px[0], img.px[1], openecraft_core::document::size_text(img.file.size())));
            let (mut w, mut h) = (img.b.x - img.a.x, img.b.y - img.a.y);
            egui::Grid::new("imgprops").num_columns(2).show(ui, |ui| {
                ui.label(tr("Width"));
                let cw = ui.add(egui::DragValue::new(&mut w).range(2.0..=1000.0).clamp_existing_to_range(false).speed(0.5).suffix(" mm")).changed();
                ui.end_row();
                ui.label(tr("Height"));
                let ch = ui.add(egui::DragValue::new(&mut h).range(2.0..=1000.0).clamp_existing_to_range(false).speed(0.5).suffix(" mm")).changed();
                ui.end_row();
                if cw {
                    h = graphics::image_size(img.px, w).y;
                } else if ch && img.px[1] > 0 {
                    w = h * img.px[0] as f32 / img.px[1] as f32;
                }
                if cw || ch {
                    let size = openecraft_core::geom::p(w, h);
                    let min = if img.angle == 0.0 { img.a } else { openecraft_core::geom::R::from_points(img.a, img.b).center() - size * 0.5 };
                    (img.a, img.b) = (min, min + size);
                }
                angle_row(ui, &mut img.angle);
                ui.label(tr("Layer"));
                layer_combo(ui, "ilayer", &mut img.layer, &names);
                ui.end_row();
            });
            ui.weak(tr("The aspect ratio is kept."));
            self.open_object(&ctx, pi, Object::Image(Box::new(before)), Object::Image(Box::new(drawn)));
            return true;
        }
        if pg.conn_defs.iter().any(|c| c.id == id) {
            self.conn_def_properties(ui, id, &cables);
            return true;
        }
        if pg.cable_defs.iter().any(|c| c.id == id) {
            self.cable_def_properties(ui, idx, id, &cables);
            return true;
        }
        if pg.junctions.iter().any(|j| j.id == id) {
            self.junction_properties(ui, id);
            return true;
        }
        false
    }

    /// The routing the connection symbol tool places next where the wires do not
    /// decide it, with a preview of each to pick from.
    pub(super) fn junction_tool_properties(&mut self, ui: &mut egui::Ui) {
        let mut j = self.editor.symbol_proto.clone();
        ui.label(RichText::new(junctions::kind_name(j.kind)).strong());
        if j.kind == JunctionKind::Tee {
            ui.horizontal(|ui| {
                ui.label(tr("Direction"));
                egui::ComboBox::from_id_salt("tjdir_tool").selected_text(junctions::side(j.dir)).show_ui(ui, |ui| {
                    for d in TeeDir::ALL {
                        ui.selectable_value(&mut j.dir, d, junctions::side(d));
                    }
                });
            });
        }
        ui.horizontal(|ui| {
            for c in junctions::choices(&j) {
                if junction_preview(ui, &c, c.links() == j.links()).on_hover_text(junctions::describe(&c)).clicked() {
                    j = c;
                }
            }
        });
        ui.weak(junctions::describe(&j));
        let keys = &self.editor.shortcuts;
        ui.weak(tr_fmt!(
            "The next symbol is placed with this routing; placed symbols keep theirs · {} next routing · {} turns it",
            keys.text(crate::shortcuts::Action::NextRouting.id()),
            keys.cmd_text(crate::commands::Cmd::Rotate)
        ));
        self.editor.symbol_proto = j;
    }

    /// Direction, variant (with a preview of each) and representation of a T-junction,
    /// the orientation of a corner, and the wires of their connection.
    fn junction_properties(&mut self, ui: &mut egui::Ui, id: u64) {
        let pi = self.session.page;
        let pg = &self.session.prj.pages[pi];
        let Some(before) = pg.junctions.iter().find(|j| j.id == id).cloned() else { return };
        ui.label(RichText::new(junctions::kind_name(before.kind)).strong());
        let fits = junctions::fits(&self.session.prj, pg, &before);
        let mut j = before.clone();
        let mut clicked = false;
        // The orientations of a corner, crossing or bridge as previews to pick from.
        let choices: Vec<Junction> = if j.kind == JunctionKind::Tee { Vec::new() } else { junctions::choices(&j) };
        if !choices.is_empty() {
            ui.label(if j.is_corner() { tr("Arms") } else { tr("Routing") });
            ui.horizontal(|ui| {
                for preview in choices {
                    let same = preview.links() == j.links();
                    if junction_preview(ui, &preview, same).on_hover_text(junctions::describe(&preview)).clicked() {
                        j = Junction { id: j.id, pos: j.pos, dot: j.dot, ..preview };
                        clicked = true;
                    }
                }
            });
            if j.connects() {
                ui.checkbox(&mut j.dot, tr("Dot")).on_hover_text(tr("Drawn as a connection dot; the routing stays"));
            }
            ui.weak(junctions::describe(&j));
            if !fits {
                ui.colored_label(
                    crate::style::warning(),
                    if j.is_corner() {
                        tr("Two wires must meet here at a right angle. With Auto-connect on, connection points facing its arms are wired to it.")
                    } else {
                        tr("Wires must leave here in all four directions. Until then the connection is chained in schematic order.")
                    },
                );
            }
        } else {
            egui::Grid::new("tjprops").num_columns(2).show(ui, |ui| {
                ui.label(tr("Direction"));
                egui::ComboBox::from_id_salt("tjdir").selected_text(junctions::side(j.dir)).show_ui(ui, |ui| {
                    for d in TeeDir::ALL {
                        ui.selectable_value(&mut j.dir, d, junctions::side(d));
                    }
                });
                ui.end_row();
                ui.label(tr("Representation"));
                ui.checkbox(&mut j.dot, tr("Dot")).on_hover_text(tr("Drawn as a connection dot; the routing stays"));
                ui.end_row();
            });
            ui.label(tr("Routing"));
            ui.horizontal(|ui| {
                for v in junctions::VARIANTS {
                    let preview = Junction { variant: v, ..j.clone() };
                    let r = junction_preview(ui, &preview, j.variant == v).on_hover_text(junctions::describe(&preview));
                    if r.clicked() {
                        j.variant = v;
                        clicked = true;
                    }
                }
            });
            ui.weak(junctions::describe(&j));
            if !fits {
                ui.colored_label(crate::style::warning(), tr("Three wires must meet here: one in its direction and two across. Until then the connection is chained in schematic order."));
            }
        }
        if !same(&j, &before) {
            let ctx = ui.ctx().clone();
            let (before, after) = (Object::Junction(Box::new(before.clone())), Object::Junction(Box::new(j)));
            let step = if clicked { Step::Replace { page: pi, name: "set_junction_routing", before, after } } else { Step::OpenObject { page: pi, before, after } };
            self.drawing_steps(&ctx, vec![step]);
        }
        let an = &self.session.analysis;
        let conns = junctions::connections_of(&self.session.prj, &an.open, &an.connections, pi, &before);
        if !conns.is_empty() {
            ui.separator();
            ui.label(tr("Wires of the connection"));
            for i in conns {
                let c = &an.connections[i];
                ui.label(RichText::new(format!("{} – {}", pin_designation(&self.session.prj, c.a), pin_designation(&self.session.prj, c.b))).monospace());
            }
        }
    }

    fn conn_def_properties(&mut self, ui: &mut egui::Ui, id: u64, cables: &[(String, Vec<String>)]) {
        let pi = self.session.page;
        ui.label(RichText::new(tr("Connection definition point")).strong());
        let pg = &self.session.prj.pages[pi];
        let Some(before) = pg.conn_defs.iter().find(|c| c.id == id).cloned() else { return };
        let on_wire = conndef::wire_of(pg, &before).map(|w| w.id);
        if let Some(net) = on_wire.and_then(|w| self.session.analysis.open.net_of_wire(w)) {
            let mut v: Vec<String> = net.pins.iter().map(|p| pin_designation(&self.session.prj, *p)).collect();
            v.sort_by(|a, b| natural_cmp(a, b));
            v.dedup();
            ui.label(tr("Connection:"));
            ui.label(RichText::new(v.join(" – ")).monospace());
        } else if let Some(ends) = planned_ends(&self.session.prj, &before) {
            ui.label(tr("Connection:"));
            ui.label(RichText::new(ends).monospace());
        } else {
            ui.colored_label(crate::style::lock(), tr("Not on a wire"));
        }
        let auto = on_wire.map(|w| openecraft_core::potentials::props_of_wire(&self.session.prj, &self.session.analysis.netlist, &self.session.analysis.open, w)).unwrap_or_default();
        let mut cd = before.clone();
        egui::Grid::new("cdprops").num_columns(2).show(ui, |ui| {
            ui.label(tr("Wire number"));
            ui.add(egui::TextEdit::singleline(&mut cd.number).hint_text(tr("not numbered")).desired_width(90.0));
            ui.end_row();
            super::potentials_ui::wire_fields(ui, openecraft_core::potentials::Palette::of(&self.session.prj), &mut cd.color, &mut cd.cross_section, &auto);
            super::potentials_ui::class_field(ui, &mut cd.class, &self.session.prj.connection_classes);
            ui.label(tr("Cable"));
            let shown = if cd.cable.is_empty() { "(none)".to_string() } else { cd.cable.clone() };
            egui::ComboBox::from_id_salt("cdcable").selected_text(shown).show_ui(ui, |ui| {
                if ui.selectable_label(cd.cable.is_empty(), "(none)").clicked() {
                    cd.set_cable("");
                    cd.core.clear();
                }
                for (tag, _) in cables {
                    if ui.selectable_label(cd.cable == *tag, tag).clicked() && cd.cable != *tag {
                        cd.set_cable(tag.clone());
                        cd.core.clear();
                    }
                }
            });
            ui.end_row();
            if let Some((_, cores)) = cables.iter().find(|(t, _)| *t == cd.cable) {
                ui.label(tr("Core"));
                egui::ComboBox::from_id_salt("cdcore").selected_text(cd.core.clone()).show_ui(ui, |ui| {
                    for c in cores {
                        ui.selectable_value(&mut cd.core, c.clone(), c);
                    }
                });
                ui.end_row();
            }
            ui.label(tr("Description"));
            ui.text_edit_singleline(&mut cd.description);
            ui.end_row();
        });
        let reapply = ui.button(tr("Apply to the connection")).on_hover_text(tr("The wires of the connection take these values again")).clicked();
        let mut steps = Vec::new();
        if !same(&cd, &before) {
            steps.push(Step::OpenConnDef { page: pi, before: Box::new(before), after: Box::new(cd) });
        }
        if reapply {
            steps.push(Step::ReapplyConnDef(pi, id));
        }
        let ctx = ui.ctx().clone();
        self.drawing_steps(&ctx, steps);
    }

    fn cable_def_properties(&mut self, ui: &mut egui::Ui, idx: &openecraft_core::index::Index, id: u64, cables: &[(String, Vec<String>)]) {
        let pi = self.session.page;
        ui.label(RichText::new(tr("Cable definition")).strong());
        let Some(before) = self.session.prj.pages[pi].cable_defs.iter().find(|c| c.id == id).cloned() else { return };
        let mut def = before.clone();
        let crossed = cabledef::crossed_wires(&self.session.prj.pages[pi], def.a, def.b);
        if let Some(cable) = self.session.prj.cable(&def.cable).map(|c| c.id) {
            if ui.add_enabled(self.can_rename_cable(), egui::Button::new(tr("Rename cable…"))).clicked() { self.open_cable_rename(cable); }
        }
        let (mut picked, mut number_cores, mut assign) = (None, false, false);
        // Picking a cable and numbering its cores assign the crossed wires too: they need the command.
        let switched_off = self.plugins.command("apply_cable_definition").is_none();
        let mut edits = Vec::new();
        egui::Grid::new("cbdprops").num_columns(2).show(ui, |ui| {
            ui.label(tr("Cable"));
            ui.add_enabled_ui(!switched_off, |ui| {
                egui::ComboBox::from_id_salt("cbdcable").selected_text(def.cable.clone()).show_ui(ui, |ui| {
                    for (tag, _) in cables {
                        if ui.selectable_label(def.cable == *tag, tag).clicked() && def.cable != *tag {
                            picked = Some(tag.clone());
                        }
                    }
                })
                .response
            })
            .inner
            .on_disabled_hover_text(tr("The plugin of this command is switched off"));
            ui.end_row();
            ui.label(tr("Shield"));
            ui.checkbox(&mut def.shield, "");
            ui.end_row();
            ui.label(tr("Crossed wires"));
            ui.label(crossed.len().to_string());
            ui.end_row();
        });
        if let Some(row) = self.session.prj.cables.iter().position(|c| c.tag == def.cable) {
            let was = self.session.prj.cables[row].clone();
            let mut drawn = was.clone();
            let c = &mut drawn;
            ui.separator();
            egui::Grid::new("cbdcable_data").num_columns(2).show(ui, |ui| {
                ui.label(tr("Type"));
                ui.text_edit_singleline(&mut c.cable_type);
                ui.end_row();
                ui.label(tr("Cores"));
                ui.text_edit_singleline(&mut c.cores).on_hover_text(tr("Core designations separated by blanks"));
                ui.end_row();
                ui.label(tr("Cross-section"));
                ui.text_edit_singleline(&mut c.cross_section);
                ui.end_row();
                ui.label(tr("Length"));
                ui.add(egui::DragValue::new(&mut c.length).range(0.0..=10000.0).clamp_existing_to_range(false).speed(0.1).suffix(" m"));
                ui.end_row();
            });
            ui.horizontal_wrapped(|ui| {
                let button = ui.add_enabled(!switched_off, egui::Button::new(tr("Number cores"))).on_hover_text(tr("Cores 1, 2, 3 … for the wires crossed, plus GNYE"));
                if command_hint(button, !switched_off).clicked() {
                    number_cores = true;
                }
            });
            if !drawn.same(&was) {
                let mut cables = self.session.prj.cables.clone();
                cables[row] = drawn;
                edits.push(Step::OpenCables(cables));
            }
        }
        let preview = cabledef::plan_with_uses(&self.session.prj, pi, def.a, def.b, &def.cable, idx.cable_cores.get(&def.cable).map_or(&[][..], Vec::as_slice));
        ui.label(preview.summary());
        if !preview.can_apply() && preview.unassigned() > 0 {
            ui.colored_label(crate::style::warning(), tr_fmt!("{} additional cores required; {} conflicting assignments. No wire assignments will be changed.", preview.missing.len(), preview.conflicts.len()));
            ui.label(tr("Edit the cable's core list or select another cable, then assign the crossed wires. Existing assignments must be changed explicitly in the wire properties."));
        }
        ui.collapsing(tr("Assignment order from line start"), |ui| {
            ui.label(tr("Order follows the line start. Existing assignments stay in place."));
            for (index, wid) in preview.crossed.iter().enumerate() {
                let Some(wire) = self.session.prj.pages[pi].wires.iter().find(|w| w.id == *wid) else { continue };
                let core = preview.assignments.iter().find(|(id, _)| id == wid).map(|(_, core)| core.as_str()).unwrap_or(&wire.core);
                ui.horizontal(|ui| {
                    ui.label(format!("{}. {}", index + 1, core));
                    if preview.conflicts.contains(wid) { ui.label(&wire.cable); }
                    if preview.missing.contains(wid) { ui.weak(tr("No free core")); }
                });
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.session.prj.cable(&def.cable).is_some() && preview.can_apply() && !switched_off, egui::Button::new(tr("Assign crossed wires")))
                .on_hover_text(tr("The crossed wires get free cores of the cable in order"))
                .on_disabled_hover_text(if switched_off { tr("The plugin of this command is switched off").to_string() } else { tr_fmt!("{} additional cores required; {} conflicting assignments. No wire assignments will be changed.", preview.missing.len(), preview.conflicts.len()) }).clicked() {
                assign = true;
            }
            if ui.button(tr("Draw another line for this cable")).clicked() {
                self.editor.cable_target = def.cable.clone();
                self.editor.set_tool(Tool::CableDef);
            }
        });
        if ui.button(tr("Align core labels…")).clicked() { self.start_core_label_alignment(); }
        if !same(&def, &before) {
            edits.insert(0, Step::OpenObject { page: pi, before: Object::CableDef(Box::new(before)), after: Object::CableDef(Box::new(def)) });
        }
        // The edits of the frame first, then the click.
        if let Some(tag) = picked {
            edits.push(Step::PickCable(pi, id, tag));
        }
        if number_cores {
            edits.push(Step::NumberCores(pi, id));
        }
        if assign {
            edits.push(Step::AssignCrossed(pi, id));
        }
        let ctx = ui.ctx().clone();
        self.drawing_steps(&ctx, edits);
    }

    /// Side of the name and cross reference of interruption points (`syms`: their
    /// indices on the page), and a reset of the texts placed by hand.
    pub(super) fn interruption_texts(&mut self, ui: &mut egui::Ui, pi: usize, syms: &[usize]) {
        // Only the texts of a vertical point can be turned along its conductor.
        let vertical = syms.iter().all(|&i| {
            let s = &self.session.prj.pages[pi].symbols[i];
            self.session.prj.symbol(&s.sym).is_some_and(|d| render::is_vertical_point(&d, s))
        });
        let page = &self.session.prj.pages[pi];
        let first = page.symbols[syms[0]].text_side;
        let same = syms.iter().all(|&i| page.symbols[i].text_side == first);
        let by_hand = syms.iter().any(|&i| page.symbols[i].label_place.is_some() || page.symbols[i].xref_place.is_some());
        let placed = syms.iter().any(|&i| page.symbols[i].texts_placed());
        let mut chosen = None;
        let mut reset = false;
        let mut turned = syms.iter().all(|&i| page.symbols[i].text_along);
        let mut turn = false;
        let directions: Vec<Option<bool>> = syms.iter().map(|&i| references::chain_direction(&self.session.prj, &page.symbols[i])).collect();
        let one_direction = directions.iter().all(|d| *d == directions[0]);
        let mut direction = None;
        let can = self.plugins.command("place_interruption_texts").is_some();
        ui.separator();
        ui.add_enabled_ui(can, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Name and cross reference"));
                egui::ComboBox::from_id_salt("intr_side").selected_text(if same { first.title() } else { tr("(several)") }).show_ui(ui, |ui| {
                    for side in TextSide::ALL {
                        if ui.selectable_label(same && side == first, side.title()).clicked() {
                            chosen = Some(side);
                        }
                    }
                });
                if placed && icons::button(ui, Icon::Undo, tr("Reset to automatic placement")).clicked() {
                    chosen = Some(TextSide::Auto);
                    reset = true;
                }
            });
            let can_turn = vertical || turned;
            if ui.add_enabled(can_turn, egui::Checkbox::new(&mut turned, tr("Turn along a vertical conductor"))).changed() {
                turn = true;
            }
        });
        if !can {
            ui.weak(tr("The plugin of this command is switched off"));
        }
        if by_hand {
            ui.weak(tr("Placed by hand; choosing a side places them anew."));
        } else if syms.len() == 1 {
            ui.weak(tr("Drag the name or the cross reference of the selected point to place it."));
        }
        ui.horizontal(|ui| {
            ui.label(tr("Direction in a chain")).on_hover_text(tr(
                "In a chain an incoming point refers to the previous page, an outgoing one to the next. From the arrow: to the right or down is outgoing.",
            ));
            let title = |d: Option<bool>| match d {
                None => tr("From the arrow"),
                Some(false) => tr("Incoming point"),
                Some(true) => tr("Outgoing point"),
            };
            egui::ComboBox::from_id_salt("intr_direction").selected_text(if one_direction { title(directions[0]) } else { tr("(several)") }).show_ui(ui, |ui| {
                for d in [None, Some(false), Some(true)] {
                    if ui.selectable_label(one_direction && directions[0] == d, title(d)).clicked() {
                        direction = Some(d);
                    }
                }
            });
        });
        let rows: Vec<(usize, u64)> = syms.iter().map(|&i| (i, page.symbols[i].id)).collect();
        let mut steps = Vec::new();
        if let Some(side) = chosen {
            steps.push(Step::InterruptionSide(pi, rows.clone(), side, reset));
        }
        if turn {
            steps.push(Step::InterruptionAlong(pi, rows.clone(), turned));
        }
        if let Some(d) = direction {
            let value = match d {
                None => "",
                Some(false) => "Incoming",
                Some(true) => "Outgoing",
            };
            steps.push(Step::InterruptionDirection(pi, rows, value.into()));
        }
        let ctx = ui.ctx().clone();
        self.drawing_steps(&ctx, steps);
    }

    /// Tag position, placed properties and placement scheme of a symbol.
    pub(super) fn placement_properties(&mut self, ui: &mut egui::Ui, pi: usize, si: usize) {
        let symbols = self.session.prj.symbol_table();
        let s = &self.session.prj.pages[pi].symbols[si];
        let values: Vec<String> = s.props.iter().map(|pp| props::text(&self.session.prj, pi, s, pp)).collect();
        let titles: Vec<String> = s.props.iter().map(|pp| properties::def(&self.session.prj, &pp.key).map(|d| d.title_of(&pp.key)).unwrap_or_else(|| pp.key.clone())).collect();
        let schemes = props::choices(&self.session.prj);
        // A symbol of an older file names its scheme: the ID it resolves to picks the row.
        let current = props::id_of(&self.session.prj, &s.scheme).unwrap_or_else(|| s.scheme.clone());
        let classes = properties::Object::Function(s.id).classes(&self.session.prj);
        let classes: Vec<properties::ObjectClass> =
            [properties::ObjectClass::Device, properties::ObjectClass::Part].into_iter().filter(|_| !s.tag.is_empty()).chain(classes).chain([properties::ObjectClass::Page, properties::ObjectClass::Project]).collect();
        let pins = symbols.get(&s.sym).filter(|d| d.show_pin_labels).map_or(0, |d| d.pins.len().min(s.pins.len()));
        let layer_names: Vec<String> = self.session.prj.layers.iter().map(|l| l.name.clone()).collect();
        let language_codes = self.session.prj.languages.all();
        let base_pins = symbols.get(&s.sym).map_or(0, |d| d.pins.len());
        // One row per designation place: the poles of a single-line symbol share one.
        let stacks = symbols.get(&s.sym).filter(|_| pins > 1).map_or_else(Vec::new, |d| render::pin_label_stacks(&d, s));
        let contact_image = symbols.get(&s.sym).is_some_and(|d| render::shows_contact_image(&self.session.prj, &d, s));
        let unused: Vec<String> = props::unused_schemes(&self.session.prj).into_iter().map(|x| x.name.clone()).collect();
        let open = !s.props.is_empty() || s.tag_offset.is_some() || !s.pin_placements.is_empty() || s.contact_image_offset.is_some() || s.contact_image_place.is_some() || s.own(&self.session.prj, openecraft_core::references::DISPLAY_PROPERTY).is_some();
        let before = s.clone();
        let mut drawn = before.clone();
        let (mut steps, mut click) = (Vec::new(), None);
        egui::CollapsingHeader::new(tr("Property placement")).id_salt("placement").default_open(open).show(ui, |ui| {
            let added = super::properties_ui::key_picker(ui, &self.session.prj, &classes, false, tr("➕ Place property"));
            let s = &mut drawn;
            ui.horizontal(|ui| {
                if s.tag_offset.is_some() {
                    ui.weak(tr("Tag placed by hand"));
                    if ui.small_button(tr("Reset")).clicked() {
                        s.tag_offset = None;
                        click = Some("reset_tag_position");
                    }
                } else {
                    ui.weak(tr("Drag the tag of the selected symbol to place it."));
                }
            });
            if contact_image {
                contact_image_placement(ui, s);
            }
            if !s.tag.is_empty() {
                use openecraft_core::references::DISPLAY_PROPERTY;
                let own = s.own(&self.session.prj, DISPLAY_PROPERTY).map(|v| v.into_owned()).unwrap_or_default();
                if let Some(value) = super::xref_ui::display_row(ui, "symxref", &own, tr("As set for the device")) {
                    steps.push(Step::SymbolValue(s.id, DISPLAY_PROPERTY.into(), value));
                }
            }
            // A single connection point is placed freely (device connection points).
            if pins > 1 {
                pin_label_placement(ui, s, &stacks);
            }
            let mut remove = None;
            egui::Grid::new("pprops").num_columns(4).show(ui, |ui| {
                for (i, pp) in s.props.iter_mut().enumerate() {
                    ui.label(&titles[i]).on_hover_text(&pp.key);
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut pp.size).range(1.0..=10.0).clamp_existing_to_range(false).speed(0.1).suffix(" mm"));
                        super::properties_ui::anchor_combo(ui, ("ppanchor", i), &mut pp.anchor);
                        ui.checkbox(&mut pp.name, "").on_hover_text(tr("Shown as \"Name: value\""));
                    });
                    let v = values.get(i).cloned().unwrap_or_default();
                    if v.is_empty() {
                        ui.weak(tr("(empty)"));
                    } else {
                        ui.add(egui::Label::new(v).truncate());
                    }
                    if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = remove {
                s.props.remove(i);
                click = Some("remove_placed_property");
            }
            let keys: Vec<String> = s.props.iter().map(|pp| pp.key.clone()).collect();
            let mut to_all = None;
            for (i, pp) in s.props.iter_mut().enumerate().filter(|_| remove.is_none()) {
                let others: Vec<String> = keys.iter().enumerate().filter(|(j, k)| *j != i && **k != pp.key).map(|(_, k)| k.clone()).collect();
                let cx = super::arrangement_ui::Context { others: &others, layers: &layer_names, languages: &language_codes, pins: base_pins };
                super::arrangement_ui::settings(ui, i, &titles[i], pp, &cx);
                if ui.small_button(tr_fmt!("Apply settings of {} to all schemes", titles[i])).on_hover_text(tr("Sets the text, format, box, value and unit settings of this property in every scheme of the project that places it and places the schemes again")).clicked() {
                    to_all = Some(pp.clone());
                }
            }
            if pins > 0 {
                super::arrangement_ui::arranged(ui, "pin_labels", tr("Connection point designations"), &mut s.pin_text, true, &layer_names);
            }
            if contact_image {
                super::arrangement_ui::arranged(ui, "contact_image", tr("Contact image"), &mut s.contact_text, false, &layer_names);
            }
            if let Some(k) = added {
                props::add(&symbols, s, &k);
                click = Some("add_placed_property");
            }
            let (apply_scheme, save_scheme) = scheme_row(ui, &self.plugins, s, &current, &schemes);
            let make_default = default_button(ui, &self.plugins, s);
            let mut drop_scheme = None;
            if !unused.is_empty() {
                egui::CollapsingHeader::new(tr_fmt!("Unused schemes: {}", unused.len())).id_salt("unused schemes").show(ui, |ui| {
                    for name in &unused {
                        ui.horizontal(|ui| {
                            ui.label(name);
                            if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                                drop_scheme = Some(name.clone());
                            }
                        });
                    }
                });
            }
            // The schemes come after the symbol: they take it as drawn.
            if make_default {
                steps.push(Step::DefaultScheme(s.library_key().to_string(), s.scheme.clone()));
            }
            if let Some(name) = drop_scheme {
                steps.push(Step::DropScheme(name));
            }
            if let Some(from) = to_all {
                steps.push(Step::TakeSettings(Box::new(from)));
            }
            if let Some(name) = apply_scheme {
                steps.push(Step::ApplyScheme(s.id, name));
            }
            if let Some(name) = save_scheme {
                steps.push(Step::SaveScheme(s.id, name));
            }
        });
        let ctx = ui.ctx().clone();
        if !same(&before, &drawn) {
            let (before, after) = (Object::Symbol(Box::new(before)), Object::Symbol(Box::new(drawn)));
            steps.insert(0, match click {
                Some(name) => Step::Replace { page: pi, name, before, after },
                None => Step::OpenObject { page: pi, before, after },
            });
        }
        self.drawing_steps(&ctx, steps);
    }

    // ------------------------------------------------------------------ navigators

    pub(super) fn layers_tab(&mut self, ui: &mut egui::Ui) {
        let mut clicks = Vec::new();
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Plus, tr("Layer")).clicked() {
                    clicks.push(Step::AddLayer);
                }
                if icons::text_button(ui, Icon::FolderOpen, tr("Import…")).on_hover_text(tr("Takes over the layers of a settings scheme, e.g. exported from another project")).clicked() {
                    self.io.open(ui.ctx(), crate::io::Purpose::SettingsScheme);
                }
                if ui.add_enabled_ui(!graphics::layer_rows(&self.session.prj).is_empty(), |ui| icons::text_button(ui, Icon::Save, tr("Export…"))).inner.on_hover_text(tr("Saves the layers with their settings as a settings scheme for other projects")).clicked() {
                    let mut shown = (*self.session.prj).clone();
                    shown.layers = graphics::layer_rows(&shown);
                    let json = openecraft_core::settings_scheme::export_layers(&shown);
                    self.export(&ui.ctx().clone(), "layers.json".into(), (tr("Settings scheme (JSON)"), "json"), json);
                }
            });
        });
        ui.add(egui::Label::new(RichText::new(tr("Layers of graphics, texts, dimensions and images")).weak()).wrap());
        // Layers only used by items are shown with a definition so they can be switched; it is kept when one is edited.
        let mut rows = graphics::layer_rows(&self.session.prj);
        let shown = rows.clone();
        let counts: Vec<usize> = rows.iter().map(|l| graphics::layer_count(&self.session.prj, &l.name)).collect();
        let default_count = graphics::layer_count(&self.session.prj, "");
        let names: Vec<String> = rows.iter().map(|l| l.name.clone()).collect();
        let error = crate::style::colors(self.dark).error;
        let mut rename: Option<(String, String)> = None;
        let mut refused: Option<&'static str> = None;
        let mut remove: Option<String> = None;
        let mut moved: Option<(usize, bool)> = None;
        let table = self.session.prj.line_types.clone();
        let type_names = graphics::line_type_names(&table);
        let mut type_edit = (None, Vec::new());
        let mut defaults = None;
        egui::ScrollArea::vertical().id_salt("layers_list").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            openecraft_ui::ui_kit::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.editor.active_layer, String::new(), "").on_hover_text(tr("New items go onto this layer"));
                    ui.label(RichText::new(tr("(default)")).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(default_count.to_string()).on_hover_text(tr("Items on the layer"));
                    });
                });
            });
            for (i, l) in rows.iter_mut().enumerate() {
                // Hidden or locked layers cannot take new items.
                let usable = l.visible && !l.locked;
                openecraft_ui::ui_kit::card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_enabled_ui(usable, |ui| ui.radio_value(&mut self.editor.active_layer, l.name.clone(), ""))
                            .inner
                            .on_hover_text(tr("New items go onto this layer"))
                            .on_disabled_hover_text(tr("A hidden or locked layer cannot take new items"));
                        if ui.add_enabled_ui(i > 0, |ui| icons::button(ui, Icon::ChevronUp, tr("Move up"))).inner.clicked() {
                            moved = Some((i, true));
                        }
                        if ui.add_enabled_ui(i + 1 < names.len(), |ui| icons::button(ui, Icon::ChevronDown, tr("Move down"))).inner.clicked() {
                            moved = Some((i, false));
                        }
                        // The name is edited in a scratch copy and renamed once on Enter or
                        // when the field is left.
                        let buffer = ui.make_persistent_id(("layer_name", &l.name));
                        let mut name = ui.data(|d| d.get_temp::<String>(buffer)).unwrap_or_else(|| l.name.clone());
                        let problem = graphics::layer_rename_problem(&names, &l.name, &name);
                        let mut edit = openecraft_ui::ui_kit::text_field(ui, &mut name, 110.0);
                        if problem.is_some() {
                            edit = edit.text_color(error);
                        }
                        let r = ui.add(edit);
                        let r = match problem {
                            Some(p) => r.on_hover_text(tr(p)),
                            None => r,
                        };
                        if r.lost_focus() {
                            ui.data_mut(|d| d.remove::<String>(buffer));
                            match problem {
                                None if name != l.name => rename = Some((l.name.clone(), name)),
                                None => {}
                                Some(p) => refused = Some(p),
                            }
                        } else if r.has_focus() {
                            ui.data_mut(|d| d.insert_temp(buffer, name));
                        }
                        ui.checkbox(&mut l.visible, tr("Visible"));
                        ui.checkbox(&mut l.locked, tr("Locked"));
                        ui.checkbox(&mut l.print, tr("Print"));
                        let mut c = l.color.is_some();
                        if ui.checkbox(&mut c, "").on_hover_text(tr("Colour of the items without their own")).changed() {
                            l.color = c.then_some([0, 120, 200]);
                        }
                        if let Some(col) = &mut l.color {
                            ui.color_edit_button_srgb(col);
                        }
                        ui.weak(counts[i].to_string()).on_hover_text(tr("Items on the layer"));
                        if icons::button(ui, Icon::Delete, tr("Delete the layer; its items move to the default layer")).clicked() {
                            remove = Some(l.name.clone());
                        }
                    });
                    openecraft_ui::ui_kit::hairline(ui);
                    ui.horizontal_wrapped(|ui| {
                        let key = l.line_type_key().to_string();
                        let mut chosen = key.clone();
                        egui::ComboBox::from_id_salt(("layer_line_type", i)).selected_text(line_type_title(&key)).width(80.0).show_ui(ui, |ui| {
                            for name in &type_names {
                                ui.selectable_value(&mut chosen, name.clone(), line_type_title(name));
                            }
                        }).response.on_hover_text(tr("Line type of the shapes and dimensions that are not dashed themselves"));
                        if chosen != key {
                            l.set_line_type(&chosen, &table);
                        }
                        ui.add(egui::DragValue::new(&mut l.weight).range(0.0..=2.0).clamp_existing_to_range(false).speed(0.05).suffix(" mm")).on_hover_text(tr("Line weight of the shapes without their own; 0 = the normal one"));
                        ui.add(egui::DragValue::new(&mut l.text_size).range(0.0..=50.0).clamp_existing_to_range(false).speed(0.1).suffix(" mm")).on_hover_text(tr("Height of the texts of the layer; 0 = the height of the text"));
                        ui.toggle_value(&mut l.text_bold, tr("Bold"));
                        ui.toggle_value(&mut l.text_italic, tr("Italic"));
                        ui.add(egui::DragValue::new(&mut l.transparency).range(0..=graphics::MAX_TRANSPARENCY).clamp_existing_to_range(false).suffix(" %")).on_hover_text(tr("Transparency: how much of the paper shows through"));
                        ui.add(egui::TextEdit::singleline(&mut l.plot_style).desired_width(70.0).hint_text(tr("Plot style"))).on_hover_text(tr("Name of the plot style of the layer"));
                    });
                });
            }
            openecraft_ui::ui_kit::card(ui, |ui| {
                defaults = default_layers(ui, &self.session.prj.default_layers, &names);
            });
            openecraft_ui::ui_kit::card(ui, |ui| {
                type_edit = line_type_table(ui, &table);
            });
        });
        let ctx = ui.ctx().clone();
        // The edits of the frame first, then the clicks.
        let mut steps = Vec::new();
        if !same(&rows, &shown) {
            steps.push(Step::OpenLayers(rows));
        }
        steps.extend(type_edit.0);
        steps.extend(defaults);
        steps.extend(clicks);
        self.drawing_steps(&ctx, steps);
        if let Some(p) = refused {
            self.notify_error(&ctx, tr(p));
        }
        for (name, args) in layer_commands(&names, rename, remove, moved) {
            if self.named_step(&ctx, name, args.clone()).is_none() {
                break;
            }
            let active = args["layer"] == self.editor.active_layer.as_str();
            match name {
                "rename_layer" if active => self.editor.active_layer = args["name"].as_str().unwrap_or_default().into(),
                "remove_layer" if active => self.editor.active_layer.clear(),
                _ => {}
            }
        }
        let _ = type_edit.1.into_iter().try_for_each(|(name, args)| self.named_step(&ctx, name, args).map(|_| ()));
        // Selected items on hidden or locked layers are deselected.
        let page = &self.session.prj.pages[self.session.page];
        let prj = &self.session.prj;
        self.editor.selection.retain(|id| graphics::item_layer(page, *id).is_none_or(|l| graphics::shown(prj, l, false) && !graphics::locked(prj, l)));
    }

    pub(super) fn connections_tab(&mut self, ui: &mut egui::Ui) {
        let can = self.plugins.command("add_connection_definition").is_some();
        let out = self.connections_pane.ui(ui, &self.session, can);
        if let Some((pg, id)) = out.jump {
            self.goto(pg, id);
        }
        if let Some(wires) = out.select {
            self.editor.selection = wires.iter().filter(|w| w.0 == self.session.page).map(|w| w.1).collect();
        }
        if let Some((pg, wid)) = out.define {
            let ctx = ui.ctx().clone();
            if let Some(Done::Id(id)) = self.drawing_steps(&ctx, vec![Step::NewConnDef(pg, wid)]).pop() {
                self.goto(pg, id);
            }
        }
    }

    pub(super) fn cables_tab(&mut self, ui: &mut egui::Ui, idx: &openecraft_core::index::Index) {
        let structure = structure::page_structure(&self.session.prj.pages[self.session.page]);
        let target = self.editor.cable_target.clone();
        let can = openecraft_panes::app::cables_pane::CablesCan { add: self.plugins.command("add_cable").is_some(), rename: self.can_rename_cable(), target: &target };
        let out = self.cables_pane.ui(ui, &self.session, idx, &can);
        if out.show_cables {
            self.show_cables = true;
        }
        if out.new_cable {
            let ctx = ui.ctx().clone();
            if let Some(Done::Tag(tag)) = self.drawing_steps(&ctx, vec![Step::NewCable(structure)]).pop() {
                self.editor.cable_target = tag;
            }
        }
        if let Some(tag) = out.draw {
            self.editor.cable_target = tag;
            self.editor.set_tool(Tool::CableDef);
        }
        if let Some(id) = out.rename { self.open_cable_rename(id); }
        let step = out.moved.and_then(|(tag, i, up)| Some((ops::core_step(&self.session.prj.cable(&tag)?.core_list(), i, up)?, tag)));
        if let Some(((core, before), cable)) = step {
            self.named_step(&ui.ctx().clone(), "move_cable_core", super::plugins_ui::move_args(serde_json::json!({ "cable": cable, "core": core }), before));
        }
        if let Some((pg, id)) = out.jump {
            self.goto(pg, id);
        }
    }

    pub(super) fn device_action(&mut self, tag: &str, action: DeviceAction) {
        match action {
            DeviceAction::Select => {
                self.editor.selection = self.session.prj.pages[self.session.page].symbols.iter().filter(|s| s.tag == tag).map(|s| s.id).collect();
            }
            DeviceAction::Place => self.editor.place_tag = Some(tag.to_string()),
            DeviceAction::StopPlacing => self.editor.place_tag = None,
            DeviceAction::Rename => self.rename_device = Some((tag.to_string(), tag.to_string())),
        }
    }

    /// Dialog to rename a device (all its functions).
    pub(super) fn rename_device_window(&mut self, ctx: &egui::Context) {
        let Some((old, mut new)) = self.rename_device.take() else { return };
        let (window, esc) = self.dialogs.window(ctx, tr("Rename device"), "rename_device", None);
        let mut open = !esc;
        let mut done = false;
        let mut asked = None;
        let mut renamed = None;
        let can_rename = self.plugins.command("rename_device").is_some();
        let may_start = self.remote.shared.is_none();
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            ui.label(tr_fmt!("New tag for {}", old));
            let r = ui.text_edit_singleline(&mut new);
            let (problem, released) = ops::rename_problem_split(&self.session.prj, &old, new.trim());
            let offered = released.can_start_revision() && may_start;
            let problem = problem.or_else(|| (!released.is_empty() && !offered).then(|| released.message()));
            if offered {
                ui.weak(tr_fmt!("The pages {} are released: renaming asks to start the next revision.", released.names.join(", ")));
            }
            if let Some(p) = &problem {
                ui.colored_label(crate::style::error(), p);
            }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let ok = problem.is_none() && can_rename;
            ui.horizontal(|ui| {
                let button = ui.add_enabled(ok, egui::Button::new(tr("Rename")));
                let button = if can_rename { button } else { button.on_disabled_hover_text(tr("The plugin of this command is switched off")) };
                if (button.clicked() || (enter && ok)) && new.trim() != old {
                    if released.is_empty() {
                        renamed = Some(new.trim().to_string());
                    } else {
                        asked = Some((old.clone(), new.trim().to_string(), released.clone()));
                        done = true;
                    }
                }
                if ui.button(tr("Cancel")).clicked() {
                    done = true;
                }
            });
        });
        // A rename that fails leaves the dialog open with what was typed.
        if let Some(text) = renamed {
            if !self.drawing_steps(ctx, vec![Step::RenameDevice(old.clone(), text)]).is_empty() {
                done = true;
            }
        }
        if let Some((old, new, released)) = asked {
            self.ask_next_revision("rename_device", released, move |prj| {
                ops::rename_device(prj, &old, &new);
                openecraft_core::netlist::ends::align_routes(prj);
                Ok(())
            });
        }
        if open && !done {
            self.rename_device = Some((old, new));
        }
    }
}

/// A control whose command lives in a plugin: greyed out saying why when the plugin is switched off.
fn command_hint(r: egui::Response, available: bool) -> egui::Response {
    if available { r } else { r.on_disabled_hover_text(tr("The plugin of this command is switched off")) }
}

/// The row of the scheme of a symbol (`current`: the ID of its scheme): the scheme picked (by ID) to be placed again at it, and the name typed to save the
/// properties placed at it under.
fn scheme_row(ui: &mut egui::Ui, plugins: &openecraft_api::Plugins, s: &SymbolInst, current: &str, schemes: &[(String, String)]) -> (Option<String>, Option<String>) {
    let can = |name: &str| plugins.command(name).is_some();
    let (can_apply, can_save) = (can("apply_property_scheme"), can("save_property_scheme"));
    let (mut apply, mut save) = (None, None);
    ui.horizontal(|ui| {
        ui.label(tr("Scheme"));
        let shown = schemes.iter().find(|x| x.0 == current).map(|x| x.1.clone()).unwrap_or_else(|| tr("(none)").into());
        ui.add_enabled_ui(can_apply, |ui| {
            egui::ComboBox::from_id_salt("ppscheme").selected_text(shown).show_ui(ui, |ui| {
                for (name, title) in schemes {
                    if ui.selectable_label(*name == current, title).clicked() {
                        apply = Some(name.clone());
                    }
                }
            })
            .response
        });
        let id = ui.scope_id().with("new_scheme");
        let mut name: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        ui.add(egui::TextEdit::singleline(&mut name).hint_text(tr("Scheme name")).desired_width(90.0));
        let button = ui
            .add_enabled((!s.props.is_empty() || s.pin_text.is_some() || s.contact_text.is_some()) && !name.trim().is_empty() && can_save, egui::Button::new(tr("Save as scheme")))
            .on_hover_text(tr("Saves the placed properties as a placement scheme of the project"));
        if command_hint(button, can_save).clicked() {
            save = Some(name.clone());
            name.clear();
        }
        ui.data_mut(|d| d.insert_temp(id, name));
    });
    (apply, save)
}

/// The button that makes the scheme of a symbol the default of its kind; whether it was clicked.
fn default_button(ui: &mut egui::Ui, plugins: &openecraft_api::Plugins, s: &SymbolInst) -> bool {
    let can = plugins.command("set_default_property_scheme").is_some();
    ui.horizontal(|ui| {
        let button = ui.add_enabled(!s.scheme.is_empty() && can, egui::Button::new(tr("Default for this symbol kind"))).on_hover_text(tr("New symbols of this kind get the properties of this scheme"));
        command_hint(button, can).clicked()
    })
    .inner
}

/// The layers new items go onto, as drawn: the edit when one was made.
fn default_layers(ui: &mut egui::Ui, current: &DefaultLayers, names: &[String]) -> Option<Step> {
    ui.label(RichText::new(tr("New items go onto these layers")).strong());
    let mut defaults = current.clone();
    egui::Grid::new("default_layers").num_columns(2).show(ui, |ui| {
        let d = &mut defaults;
        for (label, layer) in [(tr("Shapes"), &mut d.shape), (tr("Texts"), &mut d.text), (tr("Dimensions"), &mut d.dimension), (tr("Images"), &mut d.image)] {
            ui.label(label);
            layer_combo(ui, &format!("default_layer_{label}"), layer, names);
            ui.end_row();
        }
    });
    (!same(&defaults, current)).then_some(Step::OpenDefaultLayers(defaults))
}

/// The commands the Layers pane runs after a frame (`names` the layers as drawn), in order:
/// the rename first, then the move and the delete with the names after it, as the click on
/// a row's button also ends the editing of a name in the same frame.
fn layer_commands(names: &[String], rename: Option<(String, String)>, remove: Option<String>, moved: Option<(usize, bool)>) -> Vec<(&'static str, serde_json::Value)> {
    let (mut names, mut remove, mut out) = (names.to_vec(), remove, Vec::new());
    if let Some((old, new)) = rename {
        names.iter_mut().filter(|n| **n == old).for_each(|n| n.clone_from(&new));
        remove = remove.map(|r| if r == old { new.clone() } else { r });
        out.push(("rename_layer", serde_json::json!({ "layer": old, "name": new })));
    }
    if let Some((layer, before)) = moved.and_then(|(i, up)| list_step(&names, i, up)) {
        out.push(("move_layer", super::plugins_ui::move_args(serde_json::json!({ "layer": layer }), before)));
    }
    if let Some(name) = remove {
        out.push(("remove_layer", serde_json::json!({ "layer": name })));
    }
    out
}

/// The row that closes a spline (a polygon) or opens it (a polyline); a closed curve
/// needs three points.
fn spline_closed_row(ui: &mut egui::Ui, s: &mut Shape) {
    if !graphics::is_spline(s) {
        return;
    }
    ui.label(tr("Closed curve"));
    let mut closed = s.kind == ShapeKind::Polygon;
    if ui.add_enabled(closed || s.pts.len() > 2, egui::Checkbox::without_text(&mut closed)).changed() {
        s.kind = if closed { ShapeKind::Polygon } else { ShapeKind::Polyline };
    }
    ui.end_row();
}

/// The line-type table of the project: the edit of its rows as a step, and the commands of
/// its buttons (a new line type, one removed).
fn line_type_table(ui: &mut egui::Ui, table: &[graphics::LineTypeDef]) -> (Option<Step>, Vec<(&'static str, serde_json::Value)>) {
    let mut out = Vec::new();
    let mut rows = table.to_vec();
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Line types")).strong());
        if icons::text_button(ui, Icon::Plus, tr("Line type")).on_hover_text(tr("Adds a line type to the line-type table of the project")).clicked() {
            let names = graphics::line_type_names(table);
            let name = (1..).map(|n| tr_fmt!("Line type {}", n)).find(|n| !names.contains(n)).unwrap_or_default();
            out.push(("set_line_type", serde_json::json!({ "name": name, "pattern": "3 -1.5" })));
        }
    });
    if rows.is_empty() {
        ui.weak(tr("Solid, dashed, dash-dot, dotted and dash-dot-dot are built in"));
        return (None, out);
    }
    egui::Grid::new("line_types").num_columns(6).striped(true).show(ui, |ui| {
        for h in [tr("Name"), tr("Pattern"), tr("Pattern length"), tr("Colour index"), tr("Projection"), ""] {
            ui.label(RichText::new(h).strong());
        }
        ui.end_row();
        for (i, t) in rows.iter_mut().enumerate() {
            ui.label(&t.name);
            // The pattern is edited as text and taken while it reads as numbers.
            let buffer = ui.make_persistent_id(("line_type_pattern", i));
            let mut text = ui.data(|d| d.get_temp::<String>(buffer)).unwrap_or_else(|| graphics::pattern_text(&t.pattern));
            let parsed = graphics::parse_pattern(&text);
            let mut edit = openecraft_ui::ui_kit::text_field(ui, &mut text, 110.0);
            if parsed.is_none() {
                edit = edit.text_color(ui.visuals().error_fg_color);
            }
            let r = ui.add(edit).on_hover_text(tr("One pattern in mm: above 0 a stroke, below 0 a gap, 0 a dot"));
            if r.changed() {
                if let Some(p) = graphics::parse_pattern(&text) {
                    t.pattern = p;
                }
            }
            if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(buffer, text));
            } else {
                ui.data_mut(|d| d.remove::<String>(buffer));
            }
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut t.length).range(0.0..=graphics::MAX_PATTERN).clamp_existing_to_range(false).speed(0.1).suffix(" mm"));
                if t.length == 0.0 {
                    ui.weak(tr_fmt!("{} mm", t.own_length()));
                }
            });
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut t.color_index).range(0..=255).clamp_existing_to_range(false)).on_hover_text(tr("AutoCAD colour index of the lines without a colour of their own; 0 = none"));
                if t.color_index > 0 {
                    let [r, g, b] = graphics::aci_rgb(t.color_index);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 2.0, egui::Color32::from_rgb(r, g, b));
                }
            });
            egui::ComboBox::from_id_salt(("line_type_projection", i)).selected_text(projection_title(t.projection)).show_ui(ui, |ui| {
                for p in graphics::Projection::ALL {
                    ui.selectable_value(&mut t.projection, p, projection_title(p));
                }
            });
            if icons::button(ui, Icon::Delete, tr("Delete the line type; its shapes and layers keep the look older versions draw")).clicked() {
                out.push(("remove_line_type", serde_json::json!({ "name": t.name })));
            }
            ui.end_row();
        }
    });
    let edited = !same(&rows.as_slice(), &table);
    (edited.then_some(Step::OpenLineTypes(rows)), out)
}

/// The line type of a shape (or the one of its layer) and the length of its pattern.
fn line_type_rows(ui: &mut egui::Ui, s: &mut Shape, table: &[graphics::LineTypeDef]) {
    ui.label(tr("Line type"));
    let key = graphics::shape_line_type_key(s).to_string();
    let title = |name: &str| if name.is_empty() { tr("From the layer").to_string() } else { line_type_title(name) };
    let mut chosen = key.clone();
    egui::ComboBox::from_id_salt("sline_type").selected_text(title(&key)).show_ui(ui, |ui| {
        for name in std::iter::once(String::new()).chain(graphics::line_type_names(table)) {
            let label = title(&name);
            ui.selectable_value(&mut chosen, name, label);
        }
    });
    if chosen != key {
        graphics::set_shape_line_type(s, &chosen, table);
    }
    ui.end_row();
    ui.label(tr("Pattern length"));
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut s.pattern_length).range(0.0..=graphics::MAX_PATTERN).clamp_existing_to_range(false).speed(0.1).suffix(" mm"));
        if s.pattern_length == 0.0 {
            ui.weak(tr("of the line type"));
        }
    });
    ui.end_row();
}

/// The arrow heads at the start and the end of a line, an arc, a polyline or an open
/// spline.
fn arrow_rows(ui: &mut egui::Ui, s: &mut Shape) {
    if !graphics::takes_arrows(s) {
        return;
    }
    for (label, salt, end) in [(tr("Arrow at the start"), "sarrow_start", &mut s.start_arrow), (tr("Arrow at the end"), "sarrow_end", &mut s.end_arrow)] {
        ui.label(label);
        egui::ComboBox::from_id_salt(salt).selected_text(arrow_title(*end)).show_ui(ui, |ui| {
            for e in LineEnd::KNOWN {
                ui.selectable_value(end, e, arrow_title(e));
            }
        });
        ui.end_row();
    }
}

/// The two connection points a pre-planned definition point connects, by their designations;
/// one that is gone by its key.
fn planned_ends(prj: &Project, cd: &ConnDef) -> Option<String> {
    let (a, b) = cd.planned()?;
    let name = |e: conndef::PinKey| conndef::locate(prj, e).map_or_else(|| e.to_string(), |(page, sym)| pin_designation(prj, PinRef { page, sym, pin: e.1 }));
    Some(format!("{} – {}", name(a), name(b)))
}

#[cfg(test)]
mod tests;
