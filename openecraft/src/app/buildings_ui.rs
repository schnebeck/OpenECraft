use super::App;
use egui::RichText;
use openecraft_core::panel::{self, earthing, roofs, solar};
use openecraft_ui::ui_kit;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_ui::icons::{self, Icon};
pub(crate) use openecraft_panes::app::buildings_ui::*;

impl App {
    pub(super) fn buildings_pane(&mut self, ui: &mut egui::Ui) {
        let folder = self.ref_folder();
        let out = buildings_pane(&mut self.session, &self.plugins, &mut self.buildings_ui, ui, folder.as_deref());
        if let Some(a) = out.ref_action {
            self.ref_drawing_action(ui.ctx(), a);
        }
        if let Some(tool) = out.site_tool {
            self.panel_ui.choose_site_tool(tool);
        }
        if let Some(level) = out.open_plan {
            self.io.open(ui.ctx(), crate::io::Purpose::FloorPlan(level));
        }
    }

    /// Runs the clicks of a properties window, each one undo step; an error is shown in
    /// the layout's status. Gives what the steps that went through did.
    fn properties_steps(&mut self, steps: Vec<Step>) -> Vec<(&'static str, Done)> {
        let mut done = Vec::new();
        for step in steps {
            let command = step.command();
            match buildings_step(&mut self.session, &self.plugins, step) {
                Ok(d) => done.push((command, d)),
                Err(e) => self.panel_ui.status = e,
            }
        }
        done
    }
}

impl App {
    /// The properties of the PV array selected in the 3D view or the site plan in a
    /// window: everything about it, and below that the same settings as in the
    /// Buildings pane.
    pub(super) fn pv_properties(&mut self, ctx: &egui::Context) {
        let Some(id) = self.panel_ui.selected_array else { return };
        let layout = &self.session.prj.layout;
        let Some((at, mut array, array_at)) = solar::find(layout, id).and_then(|at| Some((at, solar::array(layout, at)?.clone(), ArrayAt::of(layout, at)?))) else {
            self.panel_ui.selected_array = None;
            return;
        };
        let view = PvView::of(&self.session.prj);
        let on = buildings_on(&self.plugins);
        let mut open = true;
        let mut asks = ArrayAsks::default();
        let mut add_listed = false;
        let title = if at.roof.is_some() { tr_fmt!("PV array {}", array.name) } else { tr_fmt!("Freestanding PV array {}", array.name) };
        egui::Window::new(title).id(egui::Id::unique("pv_properties")).open(&mut open).default_width(560.0).resizable(true).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.panel_ui.hide_pv_modules, tr("Hide PV modules")).on_hover_text(tr("Leave out the modules of the PV arrays in the 3D view: their rails, roof hooks, mounting bases, earthing and cabling are seen"));
                ui.checkbox(&mut self.panel_ui.see_through_pv, tr("See-through PV modules")).on_hover_text(tr("Show the modules of the PV arrays see-through in the 3D view: the wiring of the modules to each other under them is seen"));
            });
            ui.separator();
            if !on {
                ui.weak(plugin_off());
            }
            ui.add_enabled_ui(on, |ui| {
                egui::ScrollArea::vertical().max_height(560.0).auto_shrink([false, true]).show(ui, |ui| {
                    add_listed = pv_summary(ui, &self.session.prj, at);
                    ui.add_space(6.0);
                    egui::CollapsingHeader::new(RichText::new(tr("Change")).strong()).id_salt(("pvpropsedit", id)).show(ui, |ui| {
                        ui.push_id("pvpropsarray", |ui| asks = pv_array(ui, &mut array, at.roof.is_none(), &view));
                    });
                });
            });
        });
        // Without input nothing was typed or dragged.
        if ctx.input(|i| !i.events.is_empty()) {
            if let Err(e) = open_edit(&mut self.session, |l| {
                if let Some(a) = solar::array_mut(l, at) {
                    *a = array;
                }
            }) {
                self.panel_ui.status = e;
            }
        }
        asks.add_string |= add_listed;
        if self.properties_steps(asks.steps(array_at)).iter().any(|(c, _)| *c == "remove_pv_array") || !open {
            self.panel_ui.selected_array = None;
        }
    }

    /// The roof picked in the 3D view in the layout properties: its settings, its roof
    /// windows and PV arrays; a new roof window or PV array goes where it was clicked
    /// and the new array is selected. False when no roof is picked.
    pub(super) fn roof_properties(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(t) = self.panel_ui.selected_roof else { return false };
        let prj = &self.session.prj;
        let Some(k) = prj.layout.buildings.get(t.building).and_then(|b| b.roofs.iter().position(|r| r.id == t.roof)) else {
            self.panel_ui.selected_roof = None;
            return false;
        };
        let bi = t.building;
        let view = PvView::of(prj);
        let b = &prj.layout.buildings[bi];
        let roof_title = tr_fmt!("Roof {} of building {}", b.roofs[k].name, b.name);
        let clicked_info = tr_fmt!("Clicked at x {} mm, z {} mm in the floor plan of the building: a new roof window or PV array goes there.", format!("{:.0}", t.at[0]), format!("{:.0}", t.at[1]));
        let roof = RoofAt { building: At::new(bi, b.id), roof: At::new(k, b.roofs[k].id) };
        let was = b.roofs[k].clone();
        let mut r = was.clone();
        let on = buildings_on(&self.plugins);
        let asks = ui_kit::card(ui, |ui| {
            ui_kit::card_header(ui, &roof_title);
            ui.weak(&clicked_info);
            if !on {
                ui.weak(plugin_off());
            }
            ui.add_enabled_ui(on, |ui| ui.push_id("roofprops", |ui| roof_editor(ui, &mut r, k, &view, true)).inner).inner
        });
        checked_if_changed(&mut r, &was, roofs::checked_roof);
        // Without input nothing was typed or dragged.
        if ui.input(|i| !i.events.is_empty()) {
            if let Err(e) = open_edit(&mut self.session, |l| {
                if let Some(x) = l.buildings.get_mut(bi).and_then(|b| b.roofs.get_mut(k)) {
                    *x = r;
                }
            }) {
                self.panel_ui.status = e;
            }
        }
        for (command, done) in self.properties_steps(asks.steps(roof, Some(t.at))) {
            match command {
                "add_pv_array" => self.panel_ui.selected_array = done.added,
                "remove_roof" => self.panel_ui.selected_roof = None,
                _ => {}
            }
        }
        true
    }
}

impl App {
    /// The properties of the earth electrode, the lightning protection or the
    /// air-termination rod selected in the 3D view or the site plan, in a window: what it
    /// is and its material, and all its settings.
    #[allow(clippy::too_many_lines)]
    pub(super) fn earthing_properties(&mut self, ctx: &egui::Context) {
        use panel::lightning::{self as lps, Owner};
        let Some((bi, owner)) = self.panel_ui.selected_earthing else { return };
        let prj = &self.session.prj;
        let Some(b) = prj.layout.buildings.get(bi) else {
            self.panel_ui.selected_earthing = None;
            return;
        };
        let exists = match owner {
            Owner::Electrode(id) => b.electrodes.iter().any(|e| e.id == id),
            Owner::Lightning => b.lightning.is_some(),
            Owner::AirRod(id) => b.lightning.as_ref().is_some_and(|lp| lp.rods.iter().any(|r| r.id == id)),
        };
        if !exists {
            self.panel_ui.selected_earthing = None;
            return;
        }
        let poses = panel::site_poses(prj);
        let busbars = solar::cabling::earthing_busbars(prj);
        let title = match owner {
            Owner::Electrode(id) => b.electrodes.iter().find(|e| e.id == id).map_or_else(String::new, |e| format!("{} {}  ·  {}", tr(e.kind.title()), e.name, b.name)),
            Owner::Lightning => tr_fmt!("Lightning protection of building {}", b.name),
            Owner::AirRod(id) => b.lightning.as_ref().and_then(|lp| lp.rods.iter().find(|r| r.id == id)).map_or_else(String::new, |r| format!("{} {}  ·  {}", tr("Air-termination rod"), r.name, b.name)),
        };
        // What the window shows besides the settings, worked out before they change.
        let material: Vec<(String, f32)> = match owner {
            Owner::Electrode(id) => {
                let mut one = openecraft_core::model::Project::clone(prj);
                one.layout.buildings[bi].electrodes.retain(|e| e.id == id);
                one.layout.buildings[bi].lightning = None;
                earthing::material(&one, &poses, bi)
            }
            _ => lps::material(prj, &poses, bi),
        };
        let material: Vec<(String, f32, String)> = material
            .into_iter()
            .map(|(n, q)| {
                let d = prj.parts.iter().chain(openecraft_core::parts::catalog()).find(|p| p.number == n).map_or_else(String::new, |p| p.description.clone());
                (n, q, d)
            })
            .collect();
        let electrode_parts = |kind: panel::ElectrodeKind| parts_of(prj, kind.subgroup(), None);
        let (rod_parts, wire_parts) = (electrode_parts(panel::ElectrodeKind::Rod), electrode_parts(panel::ElectrodeKind::Ring));
        let (conductor_parts, roof_holders, wall_holders, air_rods) = (
            parts_of(prj, "Lightning protection conductor", None),
            parts_of(prj, "Conductor holder", Some("roof")),
            parts_of(prj, "Conductor holder", Some("wall")),
            parts_of(prj, "Air-termination rod", None),
        );
        let geometry = lps::geometry(prj, &poses, bi);
        let unprotected = lps::unprotected_arrays(prj, &poses, bi);
        let lengths: Vec<(u64, f32)> = b.electrodes.iter().map(|e| (e.id, earthing::length(&earthing::paths(prj, &poses, bi, e)))).collect();
        let auto_parts: Vec<(u64, String)> = b.electrodes.iter().map(|e| (e.id, earthing::part_of(prj, &panel::Electrode { part: String::new(), ..e.clone() }))).collect();
        let auto_conductor = b.lightning.as_ref().map(|lp| lps::conductor(prj, &panel::Lightning { part: String::new(), ..lp.clone() })).unwrap_or_default();
        let auto_rods: Vec<(u64, String)> = b.lightning.as_ref().map(|lp| lp.rods.iter().map(|r| (r.id, lps::rod_part(prj, &panel::AirRod { part: String::new(), ..r.clone() }))).collect()).unwrap_or_default();
        let building = At::new(bi, b.id);
        let was = b.clone();
        let mut b = b.clone();
        let on = buildings_on(&self.plugins);
        let mut open = true;
        let mut remove = None;
        egui::Window::new(title).id(egui::Id::unique("earthing_properties")).open(&mut open).default_width(520.0).resizable(true).show(ctx, |ui| {
            if !on {
                ui.weak(plugin_off());
            }
            ui.add_enabled_ui(on, |ui| {
                egui::ScrollArea::vertical().max_height(560.0).auto_shrink([false, true]).show(ui, |ui| {
                    let row = |ui: &mut egui::Ui, name: String| {
                        ui.label(RichText::new(name).weak());
                    };
                    match owner {
                        Owner::Electrode(id) => {
                            let Some(k) = b.electrodes.iter().position(|e| e.id == id) else { return };
                            let e = &mut b.electrodes[k];
                            egui::Grid::new(("earthprops", id)).num_columns(2).striped(true).spacing([12.0, 5.0]).show(ui, |ui| {
                                row(ui, tr("Name").into());
                                ui.text_edit_singleline(&mut e.name);
                                ui.end_row();
                                row(ui, tr("Material").into());
                                let current = earthing::material_of(e);
                                material_combo(ui, ("earthmat", id), &mut e.material, current);
                                ui.end_row();
                                row(ui, tr("Diameter").into());
                                let rod = e.kind == panel::ElectrodeKind::Rod;
                                ui.add(egui::DragValue::new(&mut e.diameter).speed(0.5).range(if rod { 10.0..=40.0 } else { 0.0..=20.0 }).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(if rod { tr("Diameter of the rod") } else { tr("Diameter of a round wire; 0: a flat strip 30 x 3.5 mm") });
                                ui.end_row();
                                match e.kind {
                                    panel::ElectrodeKind::Rod => {
                                        row(ui, tr("Length of the rod").into());
                                        ui.add(egui::DragValue::new(&mut e.length).speed(10.0).range(500.0..=30_000.0).clamp_existing_to_range(false).suffix(" mm"));
                                        ui.end_row();
                                        row(ui, tr("Depth of its top below the ground").into());
                                        ui.add(egui::DragValue::new(&mut e.depth).speed(10.0).range(0.0..=5000.0).clamp_existing_to_range(false).suffix(" mm"));
                                        ui.end_row();
                                        row(ui, tr("Place").into());
                                        ui.horizontal(|ui| {
                                            ui.add(egui::DragValue::new(&mut e.x).speed(10.0).prefix("x ").suffix(" mm"));
                                            ui.add(egui::DragValue::new(&mut e.z).speed(10.0).prefix("z ").suffix(" mm"));
                                        });
                                        ui.end_row();
                                    }
                                    panel::ElectrodeKind::Ring => {
                                        row(ui, tr("How far outside the outer walls").into());
                                        ui.add(egui::DragValue::new(&mut e.distance).speed(10.0).range(0.0..=10_000.0).clamp_existing_to_range(false).suffix(" mm"));
                                        ui.end_row();
                                        row(ui, tr("Depth below the ground").into());
                                        ui.add(egui::DragValue::new(&mut e.depth).speed(10.0).range(0.0..=5000.0).clamp_existing_to_range(false).suffix(" mm"));
                                        ui.end_row();
                                    }
                                    panel::ElectrodeKind::Foundation => {
                                        row(ui, tr("How far inside the outer walls").into());
                                        ui.add(egui::DragValue::new(&mut e.distance).speed(10.0).range(0.0..=10_000.0).clamp_existing_to_range(false).suffix(" mm"));
                                        ui.end_row();
                                        row(ui, tr("Largest mesh").into());
                                        ui.add(egui::DragValue::new(&mut e.mesh).speed(100.0).range(2000.0..=50_000.0).clamp_existing_to_range(false).suffix(" mm"));
                                        ui.end_row();
                                    }
                                }
                                row(ui, tr("Part").into());
                                let auto = auto_parts.iter().find(|a| a.0 == id).map_or("", |a| a.1.as_str());
                                part_combo(ui, ("earthpart", id), &mut e.part, auto, if rod { &rod_parts } else { &wire_parts });
                                ui.end_row();
                                row(ui, tr("Main earthing busbar").into());
                                let shown = if e.busbar.is_empty() { tr("No busbar").to_string() } else { e.busbar.to_string() };
                                egui::ComboBox::from_id_salt(("earthbus", id)).selected_text(shown).width(230.0).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut e.busbar, Default::default(), tr("No busbar"));
                                    for t in &busbars {
                                        ui.selectable_value(&mut e.busbar, t.as_str().into(), t.as_str());
                                    }
                                });
                                ui.end_row();
                                if !rod {
                                    row(ui, tr("Length").into());
                                    ui.label(format!("{:.1} m", lengths.iter().find(|l| l.0 == id).map_or(0.0, |l| l.1) / 1000.0));
                                    ui.end_row();
                                }
                            });
                            checked_if_changed(e, &was.electrodes[k], earthing::checked);
                            ui.add_space(6.0);
                            material_rows(ui, ("earthmatrows", id), &material);
                            ui.add_space(4.0);
                            if icons::text_button(ui, Icon::Delete, tr("Delete earth electrode")).clicked() {
                                remove = Some(Step::RemoveElectrode(building, At::new(k, id)));
                            }
                        }
                        Owner::Lightning => {
                            let (Some(lp), Some(was)) = (b.lightning.as_mut(), &was.lightning) else { return };
                            egui::Grid::new(("lpsprops", bi)).num_columns(2).striped(true).spacing([12.0, 5.0]).show(ui, |ui| {
                                row(ui, tr("Class").into());
                                egui::ComboBox::from_id_salt(("lpsclass", bi)).selected_text(tr_fmt!("Class {}", lps::class_name(lp.class))).show_ui(ui, |ui| {
                                    for c in 1..=4u8 {
                                        ui.selectable_value(&mut lp.class, c, tr_fmt!("Class {}", lps::class_name(c)));
                                    }
                                });
                                ui.end_row();
                                row(ui, tr("Down conductors").into());
                                ui.add(egui::DragValue::new(&mut lp.down_conductors).range(0..=200).clamp_existing_to_range(false)).on_hover_text(tr("Number of down conductors (0: as many as the class needs for the walls)"));
                                ui.end_row();
                                row(ui, tr("Material").into());
                                let current = lps::material_of(lp);
                                material_combo(ui, ("lpsmat", bi), &mut lp.material, current);
                                ui.end_row();
                                row(ui, tr("Diameter").into());
                                ui.add(egui::DragValue::new(&mut lp.diameter).speed(0.5).range(5.0..=20.0).clamp_existing_to_range(false).suffix(" mm"));
                                ui.end_row();
                                row(ui, tr("Conductor").into());
                                part_combo(ui, ("lpspart", bi), &mut lp.part, &auto_conductor, &conductor_parts);
                                ui.end_row();
                                row(ui, tr("Holders on the roof").into());
                                part_combo(ui, ("lpsroofh", bi), &mut lp.roof_holder, "GEN.LP-HOLDER-ROOF", &roof_holders);
                                ui.end_row();
                                row(ui, tr("Holders on the walls").into());
                                part_combo(ui, ("lpswallh", bi), &mut lp.wall_holder, "GEN.LP-HOLDER-WALL", &wall_holders);
                                ui.end_row();
                                row(ui, tr("Holder distance").into());
                                ui.add(egui::DragValue::new(&mut lp.holder_spacing).speed(10.0).range(300.0..=3000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Greatest distance of the conductor holders on the roof and on the walls"));
                                ui.end_row();
                                row(ui, tr("Test joints").into());
                                ui.add(egui::DragValue::new(&mut lp.test_joint).speed(10.0).range(300.0..=2000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Height of the test joints above the ground"));
                                ui.end_row();
                                if let Some(g) = &geometry {
                                    row(ui, tr("Down conductors").into());
                                    ui.label(tr_fmt!("{} down conductors with test joints, {} m of conductors", g.count(lps::LpsKind::Down), format!("{:.1}", (g.length(lps::LpsKind::AirTermination) + g.length(lps::LpsKind::Roof) + g.length(lps::LpsKind::Down)) / 1000.0)));
                                    ui.end_row();
                                }
                            });
                            checked_if_changed(lp, was, lps::checked);
                            for a in &unprotected {
                                ui.colored_label(crate::style::warning(), tr_fmt!("PV array {} lies outside the protection of the air-termination system", a));
                            }
                            ui.add_space(6.0);
                            material_rows(ui, ("lpsmatrows", bi), &material);
                            ui.add_space(4.0);
                            if icons::text_button(ui, Icon::Delete, tr("Remove the lightning protection system")).clicked() {
                                remove = Some(Step::Lightning(building, false));
                            }
                        }
                        Owner::AirRod(id) => {
                            let (Some(lp), Some(was)) = (b.lightning.as_mut(), &was.lightning) else { return };
                            let Some(k) = lp.rods.iter().position(|r| r.id == id) else { return };
                            let r = &mut lp.rods[k];
                            egui::Grid::new(("rodprops", id)).num_columns(2).striped(true).spacing([12.0, 5.0]).show(ui, |ui| {
                                row(ui, tr("Name").into());
                                ui.text_edit_singleline(&mut r.name);
                                ui.end_row();
                                row(ui, tr("Place").into());
                                ui.horizontal(|ui| {
                                    ui.add(egui::DragValue::new(&mut r.x).speed(10.0).prefix("x ").suffix(" mm"));
                                    ui.add(egui::DragValue::new(&mut r.z).speed(10.0).prefix("z ").suffix(" mm"));
                                });
                                ui.end_row();
                                row(ui, tr("Height of the rod above the covering").into());
                                ui.add(egui::DragValue::new(&mut r.height).speed(10.0).range(100.0..=20_000.0).clamp_existing_to_range(false).suffix(" mm"));
                                ui.end_row();
                                row(ui, tr("Material").into());
                                let current = lps::rod_material(r);
                                material_combo(ui, ("rodmat", id), &mut r.material, current);
                                ui.end_row();
                                row(ui, tr("Diameter").into());
                                ui.add(egui::DragValue::new(&mut r.diameter).speed(0.5).range(8.0..=40.0).clamp_existing_to_range(false).suffix(" mm"));
                                ui.end_row();
                                row(ui, tr("Mounting").into());
                                ui.horizontal(|ui| {
                                    ui.selectable_value(&mut r.base, panel::RodBase::Holder, tr("Rod holder"));
                                    ui.selectable_value(&mut r.base, panel::RodBase::ConcreteBase, tr("Concrete base"));
                                });
                                ui.end_row();
                                row(ui, tr("Part").into());
                                let auto = auto_rods.iter().find(|a| a.0 == id).map_or("", |a| a.1.as_str());
                                part_combo(ui, ("rodpart", id), &mut r.part, auto, &air_rods);
                                ui.end_row();
                            });
                            ui.add_space(4.0);
                            if icons::text_button(ui, Icon::Delete, tr("Delete air-termination rod")).clicked() {
                                remove = Some(Step::RemoveAirRod(building, At::new(k, id)));
                            }
                            checked_if_changed(lp, was, lps::checked);
                        }
                    }
                });
            });
        });
        // Without input nothing was typed or dragged.
        if ctx.input(|i| !i.events.is_empty()) {
            if let Err(e) = open_edit(&mut self.session, |l| {
                if let Some(x) = l.buildings.get_mut(bi) {
                    *x = b;
                }
            }) {
                self.panel_ui.status = e;
            }
        }
        if !self.properties_steps(remove.into_iter().collect()).is_empty() || !open {
            self.panel_ui.selected_earthing = None;
        }
    }
}

#[cfg(test)]
mod tests;
