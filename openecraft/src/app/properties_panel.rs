use super::*;
use openecraft_core::device_boxes;
use openecraft_core::model::{ConnectionEnd, PinLabel};
use openecraft_core::placements;
use openecraft_core::symbols::Anchor;
use openecraft_ui::ui_kit;
pub(crate) use openecraft_panes::app::properties_panel::*;
use openecraft_panes::app::properties_panel::steps::{self, BoxEdit, Edits, Open, PageRef, Step, SymbolFields, WireFields};

impl App {
    /// F2 and a double click: the Properties pane when it is shown in the workspace
    /// (with a frame until the next click), otherwise a window beside the pointer.
    pub(super) fn open_properties(&mut self, ctx: &egui::Context) {
        if crate::dock::visible(&self.dock).contains(&Pane::Properties) || self.floating.contains(&Pane::Properties) {
            self.focus_pane = Some(Pane::Properties);
            return;
        }
        if self.shell.hidden.contains(Pane::Properties) {
            self.show_pane(Pane::Properties);
            return;
        }
        if !self.props_window {
            let screen = ctx.content_rect();
            let size = egui::vec2(380.0, 520.0);
            self.props_at = match ctx.pointer_latest_pos().filter(|p| screen.contains(*p)) {
                // Beside the pointer (the double-clicked symbol), inside the window.
                Some(p) => egui::pos2((p.x + 32.0).min(screen.right() - size.x - 8.0).max(screen.left()), (p.y - 40.0).min(screen.bottom() - size.y - 8.0).max(screen.top() + 40.0)),
                None => screen.center() - size / 2.0,
            };
        }
        self.props_window = true;
    }

    /// The Properties pane with the routing of the next connection symbol, shown again
    /// when it was closed, without taking the keyboard from the page.
    pub(super) fn show_symbol_tool_properties(&mut self) {
        // Hidden to an edge it stays there: the user shows it from its tab.
        if crate::dock::visible(&self.dock).contains(&Pane::Properties) || self.floating.contains(&Pane::Properties) || self.shell.hidden.contains(Pane::Properties) {
            return;
        }
        let active = self.active_pane;
        self.show_pane(Pane::Properties);
        self.active_pane = active;
    }

    /// The properties of the selection in a window beside the page (F2, double click).
    pub(super) fn properties_float_window(&mut self, ctx: &egui::Context) {
        if !self.props_window {
            return;
        }
        let idx = std::mem::take(&mut self.session.index);
        let (window, esc) = self.dialogs.window(ctx, tr("Properties"), "properties", Some(self.props_at));
        let mut open = !esc;
        let frame = ui_kit::floating_frame(&ctx.global_style());
        window.frame(frame).open(&mut open).default_size([380.0, 560.0]).min_width(320.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().id_salt("props_window").auto_shrink([false, false]).show(ui, |ui| self.properties(ui, &idx));
        });
        self.session.index = idx;
        self.props_window = open;
    }

    /// The tab bar of a symbol's properties; returns the tab shown.
    fn props_tab_bar(&mut self, ui: &mut egui::Ui, device: bool, pins: bool, display: bool) -> PropTab {
        let tabs: Vec<PropTab> = [
            (PropTab::Device, true),
            (PropTab::Display, display),
            (PropTab::Parts, device),
            (PropTab::Properties, true),
            (PropTab::Connections, pins || device),
        ]
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(t, _)| t)
        .collect();
        if !tabs.contains(&self.props_tab) {
            self.props_tab = PropTab::Device;
        }
        if let Some(back) = self.tab_step(super::commands_ui::Tabbed::Properties) {
            self.props_tab = openecraft_ui::tabs::cycle(&tabs, self.props_tab, back);
        }
        let pairs: Vec<(PropTab, &str)> = tabs.iter().map(|&t| (t, t.title())).collect();
        ui_kit::segmented_tabs(ui, "prop_tabs", &pairs, &mut self.props_tab);
        ui.add_space(6.0);
        self.props_tab
    }

    /// The fields the selected symbols share: a value that differs shows "(several)".
    fn common_symbol_fields(&mut self, ui: &mut egui::Ui, pi: usize, out: &mut Edits) {
        let syms: Vec<usize> = self.session.prj.pages[pi].symbols.iter().enumerate().filter(|(_, s)| self.editor.selection.contains(&s.id)).map(|(i, _)| i).collect();
        if syms.len() < 2 {
            return;
        }
        ui.add_space(6.0);
        ui_kit::card(ui, |ui| {
            ui_kit::card_header(ui, &tr_fmt!("{} symbols", syms.len()));
            let page = &self.session.prj.pages[pi];
            let (page_id, ids): (PageRef, Vec<u64>) = (PageRef { index: pi, id: page.id }, syms.iter().map(|&i| page.symbols[i].id).collect());
            let text_of = |i: usize| &self.session.prj.function_of(&page.symbols[i]).function_text;
            let first = text_of(syms[0]).clone();
            let same = syms.iter().all(|&i| *text_of(i) == first);
            let key = ui.scope_id().with("common_function_text");
            let mut text: String = ui.data_mut(|d| d.get_temp(key)).unwrap_or_else(|| if same { first.clone() } else { String::new() });
            let mirror_all = syms.iter().all(|&i| page.symbols[i].mirror);
            let held = syms.iter().find_map(|&i| self.function_held(&page.symbols[i]));
            egui::Grid::new("common_props").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label(tr("Function text"));
                let field = egui::TextEdit::multiline(&mut text).desired_rows(2).desired_width(ui.available_width().max(140.0)).hint_text(if same { "" } else { tr("(several)") });
                let r = ui.add_enabled(held.is_none(), field).on_disabled_hover_text(held.unwrap_or_default());
                if r.changed() {
                    out.opens.push(Open::FunctionText { page: page_id, symbols: ids.clone(), text: text.clone() });
                }
                if let Some((chosen_text, chosen)) = super::languages_ui::suggestion_popup(&r, &self.session.prj, &text) {
                    text.clone_from(&chosen_text);
                    out.steps.push(Step::Suggestion { text: Open::FunctionText { page: page_id, symbols: ids.clone(), text: chosen_text }, chosen });
                }
                ui.end_row();
                ui.label(tr("Mirror"));
                let mut m = mirror_all;
                if ui.checkbox(&mut m, if mirror_all || syms.iter().all(|&i| !self.session.prj.pages[pi].symbols[i].mirror) { "" } else { tr("(several)") }).changed() {
                    out.opens.push(Open::Mirror { page: page_id, symbols: ids.clone(), mirror: m });
                }
                ui.end_row();
            });
            ui.data_mut(|d| d.insert_temp(key, text));
            let intr: Vec<usize> = syms.into_iter().filter(|&i| self.session.prj.symbol(&self.session.prj.pages[pi].symbols[i].sym).is_some_and(|d| d.func == Func::Interruption)).collect();
            if !intr.is_empty() {
                self.interruption_texts(ui, pi, &intr);
            }
        });
    }

    /// The properties of the selection: drawn without writing, then what the user did is written as
    /// open edits and named steps (`steps::apply`).
    pub(super) fn properties(&mut self, ui: &mut egui::Ui, idx: &Index) {
        let mut edits = Edits::default();
        self.properties_draw(ui, idx, &mut edits);
        let done = steps::apply(&mut self.session, &self.plugins, &self.parts_db, edits);
        let ctx = ui.ctx().clone();
        for notice in done.notices {
            self.notify(&ctx, notice);
        }
        // A refusal that stays while the user drags (a size) is told once, not at every frame.
        let told = ui.scope_id().with("properties_error_told");
        let last: Vec<String> = ctx.data(|d| d.get_temp(told)).unwrap_or_default();
        for error in done.errors.iter().filter(|e| !last.contains(e)) {
            self.notify_error(&ctx, error.clone());
        }
        ctx.data_mut(|d| d.insert_temp(told, done.errors));
    }

    #[allow(clippy::too_many_lines)]
    fn properties_draw(&mut self, ui: &mut egui::Ui, idx: &Index, out: &mut Edits) {
        // The pane's tab and the window are titled Properties already.
        let sel: Vec<u64> = self.editor.selection.iter().copied().collect();
        let pi = self.session.page;
        let read_only = if self.session.prj.pages[pi].locked {
            Some(tr("Released page – read only").to_string())
        } else {
            self.page_locked_by().map(|user| tr_fmt!("Locked by {} – read only", user))
        };
        if let Some(text) = read_only {
            ui.horizontal(|ui| {
                icons::show(ui, Icon::Lock, 14.0);
                ui.label(RichText::new(text).color(crate::style::lock()));
            });
            ui.disable();
        }
        if sel.is_empty() {
            let pg = &self.session.prj.pages[pi];
            let page_name = structure::page_full_name(pg);
            let page_kind = pg.kind.label();
            let mut description = pg.description.clone();
            let mut open_page_props = false;
            ui_kit::identity_header(ui, Icon::SchematicPage, &page_name, &page_kind, None, |_| {});
            ui.add_space(6.0);
            ui_kit::card(ui, |ui| {
                ui.label(tr("Description"));
                let r = ui.add(egui::TextEdit::singleline(&mut description).desired_width(ui.available_width()));
                if let Some((text, chosen)) = super::languages_ui::suggestion_popup(&r, &self.session.prj, &description) {
                    out.steps.push(Step::Suggestion { text: Open::PageDescription { page: PageRef { index: pi, id: pg.id }, text }, chosen });
                }
                if ui.link(tr("Structure (function / location)…")).on_hover_text(tr("Page properties")).clicked() {
                    open_page_props = true;
                }
            });
            if description != pg.description {
                out.opens.push(Open::PageDescription { page: PageRef { index: pi, id: pg.id }, text: description });
            }
            if open_page_props {
                self.page_props = Some(pi);
            }
            ui.add_space(6.0);
            if matches!(self.editor.tool, Tool::Junction(_)) {
                ui_kit::card(ui, |ui| self.junction_tool_properties(ui));
                ui.add_space(6.0);
            }
            ui.weak(self.editor.hint());
            return;
        }
        if sel.len() > 1 {
            ui_kit::card(ui, |ui| {
                ui_kit::card_header(ui, &tr_fmt!("{} objects selected", sel.len()));
                ui.horizontal_wrapped(|ui| {
                    for c in [Cmd::Rotate, Cmd::Mirror, Cmd::Delete, Cmd::Align, Cmd::Distribute] {
                        if crate::commands::def(c).kind == crate::commands::Kind::Menu {
                            let r = icons::button(ui, crate::commands::def(c).icon, tr(crate::commands::def(c).title));
                            egui::Popup::menu(&r).show(|ui| self.cmd_menu(ui, c));
                        } else {
                            self.icon_cmd(ui, c);
                        }
                    }
                });
            });
            self.common_symbol_fields(ui, pi, out);
            let page_id = PageRef::of(&self.session.prj, pi);
            let wires: Vec<u64> = self.session.prj.pages[pi].wires.iter().filter(|w| self.editor.selection.contains(&w.id)).map(|w| w.id).collect();
            if !wires.is_empty() {
                ui.add_space(6.0);
                ui_kit::card(ui, |ui| {
                    ui_kit::card_header(ui, &super::counted(wires.len(), tr("1 wire"), tr_fmt!("{} wires", wires.len())));
                    let first = self.session.prj.pages[pi].wires.iter().find(|w| w.id == wires[0]).cloned().unwrap_or_default();
                    let (mut color, mut cs) = (first.color.clone(), first.cross_section.clone());
                    let mut wire_type = first.wire_type.clone();
                    let mut class = first.class.clone();
                    let auto = potentials::props_of_wire(&self.session.prj, &self.session.analysis.netlist, &self.session.analysis.open, first.id);
                    egui::Grid::new("wprops").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        potentials_ui::wire_fields(ui, potentials::Palette::of(&self.session.prj), &mut color, &mut cs, &auto);
                        ui.label(tr("Wire type"));
                        ui.text_edit_singleline(&mut wire_type);
                        ui.end_row();
                        potentials_ui::class_field(ui, &mut class, &self.session.prj.connection_classes);
                    });
                    let changed = |now: String, was: &String| (now != *was).then_some(now);
                    let (color, cross_section, wire_type, class) = (changed(color, &first.color), changed(cs, &first.cross_section), changed(wire_type, &first.wire_type), changed(class, &first.class));
                    if color.is_some() || cross_section.is_some() || wire_type.is_some() || class.is_some() {
                        out.opens.push(Open::Wires { page: page_id, wires: wires.clone(), color, cross_section, wire_type, class });
                    }
                    let notation = self.session.prj.structures.notation.clone();
                    let cables: Vec<String> = self.session.prj.cables.iter().map(|c| c.tag.clone()).collect();
                    let mut assign = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.menu_button(tr("Assign to cable"), |ui| {
                            for c in &cables {
                                if ui.button(notation.show(c)).clicked() {
                                    assign = Some(c.clone());
                                }
                            }
                            if cables.is_empty() {
                                ui.weak(tr("No cables yet – Connections › Cables"));
                            }
                        })
                        .response
                        .on_hover_text(tr("The wires get the free cores of the cable in order (left to right)"));
                        if ui.button(tr("Remove from cable")).clicked() {
                            out.steps.push(Step::LeaveCable { page: page_id, wires: wires.clone() });
                        }
                    });
                    let harnesses: Vec<String> = self.session.prj.harnesses.iter().map(|h| h.tag.clone()).collect();
                    let mut to_harness = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.menu_button(tr("Assign to harness"), |ui| {
                            for h in &harnesses {
                                if ui.button(notation.show(h)).clicked() {
                                    to_harness = Some(h.clone());
                                }
                            }
                            if harnesses.is_empty() {
                                ui.weak(tr("No harnesses yet – Connections › Harnesses"));
                            }
                        })
                        .response
                        .on_hover_text(tr("Connections whose two ends are both on selected wires"));
                        if ui.button(tr("Remove from harness")).clicked() {
                            to_harness = Some(String::new());
                        }
                    });
                    if let Some(tag) = to_harness {
                        let sel: std::collections::BTreeSet<u64> = wires.iter().copied().collect();
                        let conns = openecraft_core::harness::connections_at(&self.session.prj, &self.session.analysis, pi, &sel);
                        let ends: Vec<(String, String)> = conns
                            .iter()
                            .map(|&i| {
                                let c = &self.session.analysis.connections[i];
                                (pin_designation(&self.session.prj, c.a), pin_designation(&self.session.prj, c.b))
                            })
                            .collect();
                        out.steps.push(Step::Harness { ends, tag });
                    }
                    if let Some(c) = assign {
                        out.steps.push(Step::AssignCores { page: page_id, wires: wires.clone(), cable: c });
                    }
                });
            }
            return;
        }
        let id = sel[0];
        let page = &self.session.prj.pages[pi];
        if let Some(si) = page.symbols.iter().position(|s| s.id == id) {
            self.symbol_properties(ui, idx, pi, si, out);
        } else if self.session.analysis.open.net_of_wire(id).is_some_and(|n| n.fluid && !n.mixed) && page.wires.iter().any(|w| w.id == id) {
            self.hose_properties(ui, id);
        } else if let Some(wi) = page.wires.iter().position(|w| w.id == id) {
            let nl = &self.session.analysis.netlist;
            if let Some(&n) = nl.wire_net.get(&id) {
                let net = &nl.nets[n];
                ui_kit::card(ui, |ui| {
                    ui_kit::card_header(ui, &tr_fmt!("Potential: {}", potentials::name_at(&self.session.prj, nl, n)));
                    ui.label(tr("Connected to:"));
                    let mut v: Vec<String> = net.pins.iter().map(|p| pin_designation(&self.session.prj, *p)).collect();
                    v.sort_by(|a, b| natural_cmp(a, b));
                    v.dedup();
                    ui.label(RichText::new(v.join(", ")).monospace());
                    ui.weak(tr("All wires of this potential are highlighted."));
                });
                ui.add_space(6.0);
            }
            let open_net = self.session.analysis.open.wire_net.get(&id).map(|&n| self.session.analysis.open.nets[n].clone());
            let numbered = wirenum::unit_of_wire(&self.session.prj, &self.session.analysis.open, id);
            let number_now = numbered.as_ref().map(|n| wirenum::number_of(&self.session.prj, n)).unwrap_or_default();
            let manual = numbered.as_ref().is_some_and(|n| wirenum::fixed_in(&self.session.prj, &openecraft_core::conndef::Index::new(&self.session.prj, n.wires.iter().map(|w| w.0)), n));
            let number_from = numbered.as_ref().and_then(|n| number_source(&self.session.prj, n));
            let given = open_net.as_ref().map(|n| point_values(&self.session.prj, n, id)).unwrap_or_default();
            let mut number = number_now.clone();
            let here = Dt::of_page(&self.session.prj.pages[pi]);
            let notation = self.session.prj.structures.notation.clone();
            let cables: Vec<(String, Vec<String>)> = self.session.prj.cables.iter().map(|c| (c.tag.clone(), c.core_list())).collect();
            // Cores of the wire's cable already used by other connections
            let own: Vec<u64> = open_net.as_ref().map(|n| n.wires.iter().map(|w| w.1).collect()).unwrap_or_default();
            let cable_now = self.session.prj.pages[pi].wires[wi].cable.clone();
            let cable_id = self.session.prj.cable(&cable_now).map(|c| c.id);
            let can_rename_cable = self.can_rename_cable();
            let mut rename_cable = None;
            let used: Vec<String> = self
                .session.prj
                .pages
                .iter()
                .flat_map(|pg| pg.wires.iter())
                .filter(|x| x.cable == cable_now && !cable_now.is_empty() && !own.contains(&x.id))
                .map(|x| x.core.clone())
                .collect();
            let harnesses: Vec<String> = self.session.prj.harnesses.iter().map(|h| h.tag.clone()).collect();
            // Connections of this wire's potential section, each with its own harness.
            let conns: Vec<(String, String, String)> = openecraft_core::harness::connections_of_wire(&self.session.analysis, id)
                .into_iter()
                .map(|i| {
                    let c = &self.session.analysis.connections[i];
                    (pin_designation(&self.session.prj, c.a), pin_designation(&self.session.prj, c.b), c.harness.clone())
                })
                .collect();
            let mut harness_change = None;
            let auto = potentials::props_of_wire(&self.session.prj, &self.session.analysis.netlist, &self.session.analysis.open, id);
            let page_id = PageRef::of(&self.session.prj, pi);
            // Drawn on a copy of the wire; what the fields changed is written after the frame.
            let mut w = self.session.prj.pages[pi].wires[wi].clone();
            let w_before = WireFields::of(&w);
            let w = &mut w;
            ui_kit::card(ui, |ui| {
                if let Some(cable) = cable_id {
                    if ui.add_enabled(can_rename_cable, egui::Button::new(tr("Rename cable…"))).clicked() {
                        rename_cable = Some(cable);
                    }
                }
                egui::Grid::new("wprops1").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(tr("Wire number"));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut number).hint_text(tr("not numbered")).desired_width(90.0))
                            .on_hover_text(tr("Applies to all wires of this connection; automatic numbering keeps manual numbers"));
                        if manual {
                            ui.weak(tr("manual"));
                        }
                        if let Some(from) = &number_from {
                            ui.weak(from.as_str());
                        }
                    });
                    ui.end_row();
                    ui.label(tr("Labels"));
                    ui.checkbox(&mut w.hide_labels, tr("Hide automatic wire and cable labels"));
                    ui.end_row();
                    ui.label(tr("Wire contacts"));
                    egui::ComboBox::from_id_salt("wire_junction_policy").selected_text(tr(match w.explicit_junctions {
                        None=>"From page",Some(true)=>"Explicit junctions",Some(false)=>"Implicit junctions",
                    })).show_ui(ui,|ui| {
                        ui.selectable_value(&mut w.explicit_junctions,None,tr("From page"));
                        ui.selectable_value(&mut w.explicit_junctions,Some(true),tr("Explicit junctions"));
                        ui.selectable_value(&mut w.explicit_junctions,Some(false),tr("Implicit junctions"));
                    });
                    ui.end_row();
                    ui.label(tr("Cable"));
                    let shown = if w.cable.is_empty() { "(none)".to_string() } else { notation.show(&here.relative(&w.cable)) };
                    egui::ComboBox::from_id_salt("wcable").selected_text(shown).show_ui(ui, |ui| {
                        if ui.selectable_label(w.cable.is_empty(), "(none)").clicked() {
                            w.set_cable("");
                            w.core.clear();
                            (w.core_offset, w.cable_offset) = (None, None);
                        }
                        for (tag, _) in &cables {
                            if ui.selectable_label(w.cable == *tag, notation.show(tag)).clicked() && w.cable != *tag {
                                w.set_cable(tag.clone());
                                w.core.clear();
                                (w.core_offset, w.cable_offset) = (None, None);
                            }
                        }
                    });
                    ui.end_row();
                    if let Some((_, cores)) = cables.iter().find(|(t, _)| *t == w.cable) {
                        ui.label(tr("Core"));
                        egui::ComboBox::from_id_salt("wcore").selected_text(w.core.clone()).show_ui(ui, |ui| {
                            for c in cores {
                                let text = if used.contains(c) { tr_fmt!("{}  (used)", c) } else { c.clone() };
                                ui.selectable_value(&mut w.core, c.clone(), text);
                            }
                        });
                        ui.end_row();
                    }
                    potentials_ui::wire_fields(ui, potentials::Palette::of(&self.session.prj), &mut w.color, &mut w.cross_section, &auto);
                    ui.label(tr("Wire type"));
                    ui.text_edit_singleline(&mut w.wire_type);
                    ui.end_row();
                    potentials_ui::class_field(ui, &mut w.class, &self.session.prj.connection_classes);
                    for (name, value) in [(openecraft_i18n::tr_const!("Colour"), &given.color), (openecraft_i18n::tr_const!("Cross-section"), &given.cross_section), (openecraft_i18n::tr_const!("Connection class"), &given.class), (openecraft_i18n::tr_const!("Cable"), &given.cable), (openecraft_i18n::tr_const!("Core"), &given.core)] {
                        if let Some(from) = open_net.as_ref().and_then(|n| point_source(&self.session.prj, n, value.source)) {
                            ui.label(tr(name));
                            ui.weak(from);
                            ui.end_row();
                        }
                    }
                    ui.label(tr("From"));
                    ui.label(format!("{:.0} / {:.0}", w.a.x, w.a.y));
                    ui.end_row();
                    ui.label(tr("To"));
                    ui.label(format!("{:.0} / {:.0}", w.b.x, w.b.y));
                    ui.end_row();
                });
                if !w.cable.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        if w.core_offset.is_some() || w.cable_offset.is_some() {
                            ui.weak(tr("Core labels placed by hand"));
                            if ui.small_button(tr("Reset")).clicked() {
                                out.steps.push(Step::ResetCoreLabels { page: page_id, wire: id });
                            }
                        } else {
                            ui.weak(tr("Drag a core designation or cable tag directly to move only the text; no prior wire selection is needed."));
                        }
                    });
                }
                wire_labels_ui(ui, &mut w.labels);
            });
            if let Some(cable) = rename_cable {
                self.open_cable_rename(cable);
            }
            let w_after = WireFields::of(w);
            if !w_after.same(&w_before) {
                out.opens.push(Open::Wire { page: page_id, wire: id, before: Box::new(w_before), after: Box::new(w_after) });
            }
            if number != number_now {
                if let Some(net) = &numbered {
                    let wires = net.wires.iter().filter_map(|&(page, wire)| self.session.prj.pages.get(page).map(|_| (PageRef::of(&self.session.prj, page), wire))).collect();
                    out.opens.push(Open::WireNumber { wires, number: number.trim().to_string() });
                }
            }
            if !conns.is_empty() {
                ui.add_space(6.0);
                ui_kit::card(ui, |ui| {
                    ui.label(RichText::new(tr("Connections / harness")).strong()).on_hover_text(tr("Each point-to-point connection can belong to a harness"));
                    egui::Grid::new("wharness").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        for (i, (a, b, h)) in conns.iter().enumerate() {
                            ui.label(RichText::new(format!("{a} – {b}")).monospace());
                            let shown = if h.is_empty() { "(none)".to_string() } else { notation.show(&here.relative(h)) };
                            egui::ComboBox::from_id_salt(("wharness", i)).selected_text(shown).show_ui(ui, |ui| {
                                if ui.selectable_label(h.is_empty(), "(none)").clicked() {
                                    harness_change = Some((a.clone(), b.clone(), String::new()));
                                }
                                for t in &harnesses {
                                    if ui.selectable_label(t == h, notation.show(t)).clicked() {
                                        harness_change = Some((a.clone(), b.clone(), t.clone()));
                                    }
                                }
                            });
                            ui.end_row();
                        }
                    });
                });
            }
            if let Some((a, b, tag)) = harness_change {
                out.opens.push(Open::ConnectionHarness { a, b, tag });
            }
        } else {
            self.graphic_properties(ui, idx, id);
        }
    }

    /// Outline of a device box; its connection points are placed with the tool.
    fn device_box_fields(&mut self, ui: &mut egui::Ui, pi: usize, s: &SymbolInst, points: usize, out: &mut Edits) {
        use openecraft_core::model::DeviceBoxRole as Role;
        let Some(r) = device_boxes::rect(&self.session.prj, s) else { return };
        let page = PageRef::of(&self.session.prj, pi);
        let (mut w, mut h) = (r.width(), r.height());
        let title = |role| match role {
            Role::Device => tr("Device"),
            Role::Extension => tr("Extension"),
            Role::View => tr("Pin view"),
        };
        let mut role = s.box_role;
        let mut device = None;
        let tags: Vec<String> = if role.is_device() { Vec::new() } else { self.session.prj.all_tags().into_iter().filter(|t| *t != s.tag).collect() };
        let here = openecraft_core::structure::scope(&self.session.prj.pages[pi], s.pos);
        let notation = self.session.prj.structures.notation.clone();
        ui_kit::hairline(ui);
        egui::Grid::new("devbox").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label(tr("Width"));
            ui.add(egui::DragValue::new(&mut w).speed(1.0).range(4.0..=2000.0).clamp_existing_to_range(false).suffix(" mm"));
            ui.end_row();
            ui.label(tr("Height"));
            ui.add(egui::DragValue::new(&mut h).speed(1.0).range(4.0..=2000.0).clamp_existing_to_range(false).suffix(" mm"));
            ui.end_row();
            ui.label(tr("Connection points"));
            ui.label(points.to_string());
            ui.end_row();
            ui.label(tr("Role")).on_hover_text(tr("Device: the box is the device. Extension: more connection points of a device placed elsewhere. Pin view: shows connection points the device already has; wires drawn here connect to them"));
            egui::ComboBox::from_id_salt(("devbox_role", s.id)).selected_text(title(role)).show_ui(ui, |ui| {
                for option in [Role::Device, Role::Extension, Role::View] {
                    ui.selectable_value(&mut role, option, title(option));
                }
            });
            ui.end_row();
            if !s.box_role.is_device() {
                ui.label(tr("Device"));
                egui::ComboBox::from_id_salt(("devbox_device", s.id)).selected_text(notation.show(&here.relative(&s.tag))).show_ui(ui, |ui| {
                    for tag in &tags {
                        if ui.selectable_label(false, notation.show(&here.relative(tag))).clicked() {
                            device = Some(tag.clone());
                        }
                    }
                });
                ui.end_row();
            }
        });
        if role != s.box_role {
            out.opens.push(Open::DeviceBox { page, id: s.id, edit: BoxEdit::Role(role) });
        }
        if let Some(tag) = device {
            out.opens.push(Open::DeviceBox { page, id: s.id, edit: BoxEdit::Tag(tag) });
        }
        if s.box_role == Role::View {
            let prj = &self.session.prj;
            let all = device_boxes::device_pins(prj, &s.tag);
            let shown = device_boxes::shown_pins(prj, &prj.pages[pi], s.id);
            let mut wanted = shown.clone();
            ui.label(tr("Connection points shown"));
            if all.is_empty() {
                ui.weak(tr("The device has no connection points to show"));
            }
            ui.horizontal_wrapped(|ui| {
                for pin in &all {
                    let mut on = shown.contains(pin);
                    if ui.checkbox(&mut on, pin).changed() {
                        wanted.retain(|d| d != pin);
                        if on {
                            wanted.push(pin.clone());
                        }
                    }
                }
            });
            if wanted != shown {
                out.opens.push(Open::DeviceBox { page, id: s.id, edit: BoxEdit::Pins(wanted) });
            }
        }
        if (w - r.width()).abs() > 0.01 || (h - r.height()).abs() > 0.01 {
            let to = openecraft_core::geom::R::from_points(r.min, r.min + openecraft_core::geom::p(w, h));
            out.opens.push(Open::DeviceBox { page, id: s.id, edit: BoxEdit::Resize(to) });
        }
        if icons::text_button(ui, Icon::DeviceConnection, tr("Place connection points"))
            .on_hover_text(tr("Click on the outline of the box: each point is a connection of its device, numbered on"))
            .clicked()
        {
            self.editor.set_tool(Tool::Place(openecraft_core::symbols::DEVICE_POINT));
        }
    }

    /// The device box a connection point belongs to and the place of its designation.
    fn device_point_fields(&mut self, ui: &mut egui::Ui, pi: usize, edited: &mut SymbolInst, out: &mut Edits) {
        let s = &edited.clone();
        let prj = &self.session.prj;
        let page = &prj.pages[pi];
        let boxes = device_boxes::boxes(page);
        let current = device_boxes::box_of(prj, page, s).or_else(|| boxes.iter().find(|b| !s.tag.is_empty() && b.1 == s.tag).map(|b| b.0));
        let here = Dt::of_page(page);
        let name = |tag: &str, text: &str| {
            let tag = prj.structures.notation.show(&here.relative(tag));
            match text.lines().next().filter(|t| !t.is_empty()) {
                Some(t) => format!("{tag}  {t}"),
                None => tag,
            }
        };
        let (auto_at, auto_anchor) = prj.symbol(&s.sym).map(|def| {
            let (q, a, _) = openecraft_core::render::pin_label_at(&def, &SymbolInst { pin_label: None, ..s.clone() }, 0);
            (q - s.pos, a)
        }).unwrap_or((openecraft_core::geom::P::default(), Anchor::Left));
        let mut chosen = None;
        let mut label = s.pin_label;
        ui_kit::hairline(ui);
        egui::Grid::new("devpoint").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label(tr("Device box")).on_hover_text(tr("The device box whose device this point is a connection of; placed on a box, the point takes its device"));
            let shown = current.and_then(|id| boxes.iter().find(|b| b.0 == id)).map(|b| name(&b.1, &b.2)).unwrap_or_else(|| tr("(none)").to_string());
            egui::ComboBox::from_id_salt(("devpoint_box", s.id)).selected_text(shown).show_ui(ui, |ui| {
                for (id, tag, text) in boxes.iter().filter(|b| !b.1.is_empty()) {
                    if ui.selectable_label(Some(*id) == current, name(tag, text)).clicked() {
                        chosen = Some(*id);
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Designation"));
            ui.horizontal(|ui| {
                let mut placed = label.is_some();
                if ui.checkbox(&mut placed, tr("Placed by hand")).on_hover_text(tr("Drag the designation of the selected point to place it")).changed() {
                    label = placed.then_some(PinLabel { offset: auto_at, anchor: auto_anchor });
                }
                if let Some(l) = &mut label {
                    for (a, text) in [(Anchor::Left, tr("Left")), (Anchor::Center, tr("Centre")), (Anchor::Right, tr("Right"))] {
                        ui.selectable_value(&mut l.anchor, a, text);
                    }
                }
            });
            ui.end_row();
        });
        if let Some(b) = chosen {
            out.opens.push(Open::PointBox { page: PageRef::of(&self.session.prj, pi), id: s.id, device_box: b });
        }
        // Written with the other fields of the symbol.
        edited.pin_label = label;
    }

    /// Why the label and the text of a further placement cannot be edited here: its function is
    /// not found, or its page is released or locked by another user.
    pub(super) fn function_held(&self, s: &SymbolInst) -> Option<String> {
        if !s.is_placement() {
            return None;
        }
        if let Err(refusal) = self.session.prj.editable_function(s.id) {
            return Some(refusal);
        }
        let (page, _) = self.session.prj.function_place(s)?;
        self.page_holder(page).map(|user| tr_fmt!("Locked by {} – read only", user))
    }

    /// Of a further placement: where its function is drawn, as a link to it.
    fn placement_of(&mut self, ui: &mut egui::Ui, s: &SymbolInst) {
        if !s.is_placement() {
            return;
        }
        let Some((page, function)) = self.session.prj.function_place(s).map(|(page, f)| (page, f.id)) else {
            match placements::link_fault(&self.session.prj, s) {
                // Nothing is wrong: the function is hidden with its option or left out with its page.
                Some(fault @ placements::Fault::Away) => ui.weak(fault.message(&s.tag)),
                Some(fault) => ui.colored_label(crate::style::warning(), fault.message(&s.tag)),
                None => return,
            };
            return;
        };
        let name = structure::page_full_name(&self.session.prj.pages[page]);
        if ui.link(tr_fmt!("Further placement of the function on page {}", name)).on_hover_text(tr("Its label, function text and properties are those of the function; editing them here changes the function.")).clicked() {
            self.goto(page, function);
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn symbol_properties(&mut self, ui: &mut egui::Ui, idx: &Index, pi: usize, si: usize, out: &mut Edits) {
        let s = self.session.prj.pages[pi].symbols[si].clone();
        let Some(def) = self.session.prj.symbol(&s.sym) else {
            ui.label(tr_fmt!("Unknown symbol {}", s.sym));
            return;
        };
        let page = &self.session.prj.pages[pi];
        let here = openecraft_core::structure::scope(page, s.pos);
        let sym_icon = if device_boxes::is_box(&s) {
            Icon::DeviceBox
        } else {
            match def.func {
                Func::Terminal => Icon::Terminal,
                Func::Plug(_) => Icon::Plug,
                Func::Plc => Icon::Plc,
                Func::Potential => Icon::Potential,
                Func::Interruption => Icon::Interruption,
                Func::Connection => Icon::DeviceConnection,
                _ => Icon::Symbol,
            }
        };
        let pos_text = tr_fmt!("{} / {} mm  (column {})", format!("{:.0}", s.pos.x), format!("{:.0}", s.pos.y), openecraft_core::frame::column_of(&self.session.prj, pi, s.pos));
        // The item id names the symbol in the commands of the plugins and on the command line.
        let pos_text = format!("{pos_text}\n{}", tr_fmt!("Id {}", s.id));
        let tag_chip = (!s.tag.is_empty()).then(|| self.session.prj.structures.notation.show(&here.relative(&s.tag)));
        let can_replace = !self.view_only() && self.page_editable() && self.plugins.command("update_symbol").is_some() && !super::replace_symbol::targets(&self.session.prj, pi, &[s.id].into()).is_empty();
        let replace = ui_kit::identity_header(ui, sym_icon, tr(def.name), &pos_text, tag_chip.as_deref(), |ui| {
            can_replace && icons::button(ui, Icon::ReplaceSymbol, tr("Replace symbol…")).clicked()
        });
        if replace {
            self.open_replace_symbol_of(&ui.ctx().clone(), pi, &[s.id].into());
        }
        // Which symbol it is: the key tells a copy in the project (`user:…`) from the built-in one of the same name.
        ui.weak(tr_fmt!("Symbol: {}", openecraft_core::symlib::scale_of(&s.sym).0));
        ui.add_space(6.0);
        let device = def.func.has_tag() && !s.tag.is_empty();
        let intr = def.func == Func::Interruption;
        let tab = self.props_tab_bar(ui, device, !def.pins.is_empty(), def.show_tag || intr);
        let page_id = PageRef::of(&self.session.prj, pi);
        let mut edited = s.clone();
        // The label and the text of a further placement are those of its function.
        let fields_before = SymbolFields::shown(&self.session.prj, &s);
        edited.label.clone_from(&fields_before.label);
        edited.function_text.clone_from(&fields_before.function_text);
        self.placement_of(ui, &s);
        // A further placement has the tag of its function; one whose link does not hold can be given it.
        let linked = self.session.prj.function_place(&s).is_some();
        let held = self.function_held(&s);
        let why = held.clone().unwrap_or_default();
        let mut scale = None;
        // Terminals: the level of the symbol (that of the strip where it has none).
        // Not for a terminal outside the schematic: it has no level.
        let level_now = (def.func == Func::Terminal)
            .then(|| openecraft_core::strips::terminals(&self.session.prj, &s.tag).into_iter().find(|t| t.id == s.id).map(|t| t.level))
            .flatten();
        let mut level_set: Option<u8> = None;
        let mut typed: Option<String> = None;
        // A number left typed for another symbol goes to it first, not lost.
        if let Some((id, text)) = super::engineering::pending_number(ui, egui::Id::unique("terminal_number"), |id| id == s.id) {
            let at = self.session.prj.pages.iter().enumerate().find_map(|(i, p)| p.symbols.iter().find(|x| x.id == id).map(|x| (i, x.tag.clone())));
            if let Some((i, tag)) = at {
                out.opens.push(Open::TerminalKey { page: PageRef::of(&self.session.prj, i), symbol: id, tag, key: text });
            }
        }
        // The structure in effect where the symbol is: the page's or a structure box's.
        let page = &self.session.prj.pages[pi];
        let sources: Vec<(String, String)> = openecraft_core::structure::sources(page, s.pos, &s.tag)
            .into_iter()
            .map(|(a, v, src)| {
                let from = match src {
                    openecraft_core::structure::Source::Page => tr("inherited from the page").to_string(),
                    openecraft_core::structure::Source::Box(id) => {
                        let ids = page.structure_boxes.iter().find(|b| b.id == id).map(|b| b.identifiers()).unwrap_or_default();
                        tr_fmt!("inherited from structure box {}", ids)
                    }
                    openecraft_core::structure::Source::Region(id) => {
                        let name = page.regions.iter().find(|r| r.id == id).map(|r| openecraft_core::structure_boxes::region_name(page, r)).unwrap_or_default();
                        tr_fmt!("inherited from region {}", name)
                    }
                    openecraft_core::structure::Source::Device => tr("set on the device").to_string(),
                };
                (a.format(&v), from)
            })
            .collect();
        let mut tag_note: Option<(String, bool)> = None;
        // A device box takes its connection points to another device.
        let box_points = if device_boxes::is_box(&s) { device_boxes::points_of(&self.session.prj, &self.session.prj.pages[pi], s.id) } else { Vec::new() };
        if tab == PropTab::Device {
            let can_assign = self.plugins.command("assign_function_definition").is_some();
            ui_kit::card(ui, |ui| {
                egui::Grid::new("sprops").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    if def.func.has_tag() {
                        let (label, tip) = match def.func {
                            Func::Terminal => (tr("Terminal strip"), ""),
                            Func::Plc => (tr("PLC card"), ""),
                            Func::Plug(_) => (tr("Plug"), ""),
                            _ => (tr("Belongs to device"), tr("The device this function belongs to. Another tag moves the function to that device (Enter applies, Esc restores); Rename device below renames the whole device.")),
                        };
                        let r = ui.label(label);
                        if !tip.is_empty() {
                            r.on_hover_text(tip);
                        }
                        ui.horizontal(|ui| {
                            // Shown relative to the page structure, stored complete; typed into a
                            // copy and applied when the field loses the focus (one undo step).
                            let key = ui.scope_id().with(("device_tag", s.id));
                            let notation = self.session.prj.structures.notation.clone();
                            let now = notation.show(&here.relative(&edited.tag));
                            let mut typed: String = ui.data_mut(|d| d.get_temp(key)).unwrap_or_else(|| now.clone());
                            ui.add_enabled_ui(!linked, |ui| {
                                let r = ui
                                    .add(egui::TextEdit::singleline(&mut typed).id(key.with("edit")).desired_width(90.0).font(egui::TextStyle::Monospace))
                                    .on_hover_text(tr_fmt!("Complete tag: {}\nAspects missing here are taken from the page (=function +location) or the structure box the symbol lies in.", notation.show(&edited.tag)));
                                if r.lost_focus() {
                                    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                                    if let TagEdit::Move(tag) = typed_tag_edit(&notation, &typed, &edited.tag, &here, esc) {
                                        edited.set_tag(tag);
                                    }
                                }
                                tag_note = if r.has_focus() { tag_note_of(&notation, &typed, &edited.tag, &here, idx) } else { None };
                                if r.has_focus() {
                                    ui.data_mut(|d| d.insert_temp(key, typed));
                                } else {
                                    ui.data_mut(|d| d.remove::<String>(key));
                                }
                                // Assign to an existing device (e.g. contact → coil)
                                egui::ComboBox::from_id_salt("assign").selected_text("…").width(30.0).show_ui(ui, |ui| {
                                    for tag in idx.sorted_tags() {
                                        let dev = &idx.devices[tag];
                                        let fits = match def.func {
                                            Func::Aux(_) => !dev.mains.is_empty(),
                                            Func::Terminal | Func::Plc | Func::Plug(_) => !dev.others.is_empty(),
                                            _ => true,
                                        };
                                        if fits && ui.selectable_label(*tag == edited.tag, notation.show(tag)).clicked() {
                                            edited.set_tag(tag.clone());
                                        }
                                    }
                                })
                                .response
                                .on_hover_text(tr("Assign to existing device"));
                            });
                        });
                        ui.end_row();
                        if let Some((text, error)) = tag_note.take() {
                            ui.label("");
                            if error {
                                ui.colored_label(crate::style::error(), text);
                            } else {
                                ui.weak(text);
                            }
                            ui.end_row();
                        }
                        if !sources.is_empty() {
                            ui.label(tr("Structure")).on_hover_text(tr("Where the structure of the device comes from: aspects equal to the structure around the symbol are inherited and follow when it moves into or out of a structure box; other aspects are the device's own and stay."));
                            ui.vertical(|ui| {
                                for (value, from) in &sources {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(RichText::new(value).monospace());
                                        ui.weak(from);
                                    });
                                }
                            });
                            ui.end_row();
                        }
                    }
                    let label_name = match def.func {
                        Func::Terminal => Some(tr("Terminal number")),
                        Func::Plug(_) => Some(tr("Pin")),
                        Func::Plc => Some(tr("Address")),
                        Func::Potential => Some(tr("Potential name")),
                        Func::Interruption => Some(tr("Name")),
                        _ => None,
                    };
                    if let Some(name) = label_name {
                        ui.label(name);
                        ui.add_enabled_ui(held.is_none(), |ui| {
                            if def.func == Func::Terminal {
                                // The key of the terminal (`3`, `3@2`); one with `@` waits for Enter.
                                typed = super::engineering::number_field(ui, egui::Id::unique("terminal_number"), s.id, &self.session.prj.terminal_key(self.session.prj.function_of(&s)), 120.0);
                            } else {
                                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut edited.label, 120.0)).on_disabled_hover_text(&why);
                            }
                        });
                        ui.end_row();
                    }
                    if let Some(now) = level_now {
                        ui.label(tr("Terminal level"));
                        level_set = super::engineering::level_field(ui, ui.make_persistent_id(("terminal_level", s.id)), now).1;
                        ui.end_row();
                    }
                    if def.func.has_tag() {
                        ui.label(tr("Function text"));
                        let written = &mut edited.function_text;
                        let field = egui::TextEdit::multiline(written).desired_rows(2).desired_width(ui.available_width().max(140.0));
                        let r = ui.add_enabled(held.is_none(), field).on_disabled_hover_text(&why);
                        if let Some((text, chosen)) = super::languages_ui::suggestion_popup(&r, &self.session.prj, written) {
                            out.steps.push(Step::Suggestion { text: Open::FunctionText { page: page_id, symbols: vec![s.id], text }, chosen });
                        }
                        ui.end_row();
                    }
                    ui.label(tr("Function definition"));
                    let picked = ui.add_enabled_ui(can_assign, |ui| properties_ui::function_def_combo(ui, &self.session.prj, s.id));
                    if !can_assign {
                        picked.response.on_disabled_hover_text(tr("The plugin Properties is switched off"));
                    }
                    if let Some(key) = picked.inner {
                        out.steps.push(Step::FunctionDefinition { symbol: s.id, key });
                    }
                    ui.end_row();
                    if def.show_pin_labels {
                        ui.label(tr("Connection points"));
                        // Fixed rows of four: a wrapping row in a grid cell would overlap the
                        // row below it. The fields grow with their designations, the same width
                        // down a column.
                        let font = egui::TextStyle::Body.resolve(ui.style());
                        let texts: Vec<f32> = edited
                            .pins
                            .iter()
                            .map(|pin| ui.painter().layout_no_wrap(pin.clone(), font.clone(), ui.visuals().text_color()).size().x)
                            .collect();
                        // Four fields side by side in the width there is.
                        let cap = (ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 4.0;
                        let widths = pin_column_widths(&texts, ui.spacing().button_padding.x, cap);
                        ui.vertical(|ui| {
                            for row in edited.pins.chunks_mut(4) {
                                ui.horizontal(|ui| {
                                    for (pin, width) in row.iter_mut().zip(&widths) {
                                        ui.add(egui::TextEdit::singleline(pin).desired_width(*width));
                                    }
                                });
                            }
                        });
                        ui.end_row();
                    }
                    if def.func.has_tag() && !edited.pins.is_empty() {
                        ui.label(tr("Source or target")).on_hover_text(tr("A connection point set as source or target is that end of each of its connections, whatever the project option says"));
                        ui.vertical(|ui| {
                            let custom = edited.pin_ends.len();
                            let badge = if custom == 0 { String::new() } else { format!("{custom}/{}", edited.pins.len()) };
                            let summary = if custom == 0 { tr("As set for the project") } else { tr("Source or target") };
                            if ui_kit::collapse_toggle(ui, ui.make_persistent_id(("pin_ends_open", s.id)), summary, &badge, custom > 0) {
                                ui.add_space(4.0);
                                pin_ends_field(ui, s.id, &edited.pins, &mut edited.pin_ends);
                            }
                        });
                        ui.end_row();
                    }
                    let (base, mut factor) = openecraft_core::symlib::scale_of(&s.sym);
                    if base.starts_with(openecraft_core::symlib::PREFIX) {
                        ui.label(tr("Scale"));
                        let (lo, hi) = openecraft_core::symlib::SCALE_RANGE;
                        let r = ui.add(egui::DragValue::new(&mut factor).range(lo..=hi).clamp_existing_to_range(false).speed(0.01).max_decimals(3).prefix("× "));
                        if r.on_hover_text(tr("Draws the symbol larger or smaller; its texts keep their size and connected wires follow")).changed() {
                            scale = Some(factor);
                        }
                        ui.end_row();
                    }
                });
                ui_kit::hairline(ui);
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Orientation"));
                    if icons::button(ui, Icon::Undo, tr("Rotate left")).clicked() {
                        edited.rot = (edited.rot + 3) % 4;
                    }
                    ui.label(format!("{}°", edited.rot as u32 * 90));
                    if icons::button(ui, Icon::Rotate, tr("Rotate right")).clicked() {
                        edited.rot = (edited.rot + 1) % 4;
                    }
                    ui.checkbox(&mut edited.mirror, tr("Mirror"));
                    if let Func::Aux(_) = def.func {
                        if def.auto_number && ui.button(tr("Renumber contact")).on_hover_text(tr("Next free contact numbers on this device")).clicked() {
                            out.steps.push(Step::RenumberContact { page: page_id, symbol: s.id });
                        }
                    }
                });
                if device_boxes::is_box(&edited) {
                    self.device_box_fields(ui, pi, &edited, box_points.len(), out);
                } else if def.func == Func::Connection {
                    self.device_point_fields(ui, pi, &mut edited, out);
                }
            });
        }
        // A terminal with a level of its own moves to another strip only where its level is
        // free there.
        if def.func == Func::Terminal && edited.tag != s.tag {
            if let Err(e) = openecraft_core::strips::check_strip_change(&self.session.prj, pi, si, &edited.tag) {
                edited.tag.clone_from(&s.tag);
                self.notify_error(&ui.ctx().clone(), e);
            }
        }
        // The key of a terminal as typed, with or without a level, goes through the checked
        // step: every change of it can change the blocks of the strip.
        if let Some(key) = typed {
            out.opens.push(Open::TerminalKey { page: page_id, symbol: s.id, tag: s.tag.clone(), key });
        }
        if let Some(level) = level_set {
            out.opens.push(Open::TerminalLevel { page: page_id, symbol: s.id, tag: s.tag.clone(), level });
        }
        if let Some(factor) = scale {
            out.opens.push(Open::Scale { page: page_id, symbol: s.id, factor });
        }
        // Turned and mirrored with its wires; the tag moves the function to another device.
        if edited.tag != s.tag {
            out.steps.push(Step::MoveToDevice { page: page_id, symbol: s.id, tag: edited.tag.clone() });
        }
        if edited.rot != s.rot {
            out.steps.push(Step::Rotate { page: page_id, symbol: s.id, rot: edited.rot });
        }
        if edited.mirror != s.mirror {
            out.opens.push(Open::Orient { page: page_id, symbol: s.id, mirror: edited.mirror });
        }
        let fields_after = SymbolFields::of(&edited);
        if !fields_before.same(&fields_after) {
            out.opens.push(Open::Symbol { page: page_id, symbol: s.id, before: Box::new(fields_before), after: Box::new(fields_after) });
        }

        // Device data
        if def.func.has_tag() && !edited.tag.is_empty() {
            let mut data = self.session.prj.devices.get(&edited.tag).cloned().unwrap_or_default();
            let before = data.clone();
            if tab == PropTab::Device {
                ui.add_space(6.0);
                let enc_name = openecraft_core::panel::locate(&self.session.prj, &edited.tag)
                    .map(|(ei, _)| self.session.prj.layout.enclosures[ei].name.clone());
                let mut focus_panel = false;
                let object = properties::Object::Device(edited.tag.clone());
                let own_xref = properties::stored(&self.session.prj, &object, openecraft_core::references::DEVICE_DISPLAY_PROPERTY).map(|v| v.into_owned()).unwrap_or_default();
                let rename_id = ui.scope_id().with(("rename", &edited.tag));
                let mut new_tag: String = ui.data_mut(|d| d.get_temp(rename_id)).unwrap_or_else(|| edited.tag.clone());
                let problem = ops::symbol_rename_problem(&self.session.prj, edited.id, new_tag.trim());
                let can_rename = self.plugins.command("rename_symbol_device").is_some();
                let cable_rename = edited.values.get("function.cable") == Some(&edited.tag) && self.session.prj.cable(&edited.tag).is_some();
                ui_kit::card(ui, |ui| {
                    ui_kit::card_header_with(ui, &tr_fmt!("Device {}", edited.tag), |ui| {
                        if let Some(enc) = &enc_name {
                            if icons::text_button(ui, Icon::Database, &tr_fmt!("Show in panel layout ({})", enc)).clicked() {
                                focus_panel = true;
                            }
                        }
                    });
                    egui::Grid::new("devprops").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        ui.label(tr("Description"));
                        ui.add(egui::TextEdit::singleline(&mut data.description).desired_width(ui.available_width().max(140.0)));
                        ui.end_row();
                        ui.label(tr("Distribution board overview"));
                        if let Some(value) = super::report_page_ui::board_overview_field(ui, &self.session.prj, &edited.tag) {
                            out.opens.push(Open::Property { object: properties::Object::Device(edited.tag.clone()), key: "device.board_overview".to_string(), value });
                        }
                        ui.end_row();
                        ui.label(tr("Cross references"));
                        if let Some(value) = super::xref_ui::display_field(ui, "devxref", &own_xref, tr("Not set")) {
                            out.opens.push(Open::Property { object: object.clone(), key: openecraft_core::references::DEVICE_DISPLAY_PROPERTY.to_string(), value });
                        }
                        ui.end_row();
                        let title = if cable_rename { tr("Rename cable") } else { tr("Rename device") };
                        let hint = if cable_rename { tr("Changes the cable tag and its references") } else { tr("Changes the tag of all functions of this device") };
                        ui.label("");
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut new_tag).desired_width(90.0).font(egui::TextStyle::Monospace));
                            let ok = problem.is_none() && new_tag.trim() != edited.tag;
                            let button = ui.add_enabled(ok && can_rename, egui::Button::new(title)).on_hover_text(hint);
                            let button = if can_rename { button } else { button.on_disabled_hover_text(tr("The plugin Devices is switched off")) };
                            if button.clicked() {
                                out.steps.push(Step::RenameDevice { symbol: edited.id, tag: new_tag.trim().to_string() });
                            }
                        });
                        ui.end_row();
                    });
                    if let Some(p) = problem {
                        ui.colored_label(crate::style::error(), p);
                    }
                });
                ui.data_mut(|d| d.insert_temp(rename_id, new_tag));
                if focus_panel {
                    self.focus_device(&edited.tag, false);
                }
            }
            // Part assignment (several parts per device, e.g. contactor + auxiliary block)
            if tab == PropTab::Parts {
                let mut remove = None;
                let mut replace = None;
                let mut show_part = None;
                let mut add_accessory: Option<String> = None;
                let mut select_part = false;
                let usage = parts::usage(&self.session.prj, None, &edited.tag);
                ui_kit::card(ui, |ui| {
                    ui_kit::card_header(ui, &tr_fmt!("Parts of {}", edited.tag));
                    egui::Grid::new("devparts").num_columns(2).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                        for (i, r) in data.parts.iter_mut().enumerate() {
                            let known = self.session.prj.parts.iter().find(|p| p.number == r.number);
                            // Accessories show the part they are attached to.
                            let on = known.filter(|p| p.accessory).map(|_| parts::attached_to(&self.session.prj, Some(&self.parts_db), &edited.tag, &r.number).map(|m| m.number.clone()));
                            let link = match &on {
                                Some(Some(main)) => ui.link(RichText::new(format!("{}  ({})", r.number, main)).monospace()),
                                Some(None) => ui.link(RichText::new(&r.number).monospace().color(crate::style::warning())),
                                None => ui.link(RichText::new(&r.number).monospace()),
                            };
                            let link = match (known, &on) {
                                (Some(p), Some(None)) => link.on_hover_text(format!("{}\n{}", p.description, tr("The accessory fits none of the device's parts"))),
                                (Some(p), Some(Some(main))) => link.on_hover_text(format!("{}\n{}", p.description, tr_fmt!("Fits {}", main))),
                                (Some(p), None) => link.on_hover_text(format!("{}\n{}", p.description, p.template_summary())),
                                (None, _) => link.on_hover_text(tr("Not in the project parts – synchronize in parts management")),
                            };
                            if link.clicked() {
                                show_part = Some(r.number.clone());
                            }
                            ui.horizontal(|ui| {
                                ui.add(egui::DragValue::new(&mut r.count).range(if r.total { 0..=999 } else { 1..=999 }).clamp_existing_to_range(false).prefix("× "));
                                ui.checkbox(&mut r.total, tr("Total quantity")).on_hover_text(tr("Count once for the whole device or terminal strip"));
                                if !r.total { r.count = r.count.max(1); }
                                if icons::button(ui, Icon::ReplaceSymbol, tr("Replace part…")).clicked() {
                                    replace = Some(r.number.clone());
                                }
                                if icons::button(ui, Icon::Delete, tr("Remove part")).clicked() {
                                    remove = Some(i);
                                }
                            });
                            ui.end_row();
                        }
                    });
                    ui_kit::hairline(ui);
                    ui.horizontal_wrapped(|ui| {
                        if icons::text_button(ui, Icon::Plus, tr("Add part…")).on_hover_text(tr("Part selection from the parts database")).clicked() {
                            select_part = true;
                        }
                        let choices = parts::accessory_choices(&self.session.prj, Some(&self.parts_db), &edited.tag);
                        if !choices.is_empty() {
                            egui::ComboBox::from_id_salt("devacc").selected_text(tr("➕ Add accessory")).width(200.0).show_ui(ui, |ui| {
                                for (acc, main) in &choices {
                                    let text = format!("{}  ({})", acc.number, acc.description);
                                    if ui.selectable_label(false, text).on_hover_text(tr_fmt!("Fits {}", main)).clicked() {
                                        add_accessory = Some(acc.number.clone());
                                    }
                                }
                            });
                        }
                        if !data.parts.is_empty()
                            && ui
                                .button(tr("Apply designations"))
                                .on_hover_text(tr("Takes the connection point designations of all functions of this device from the function templates of its parts"))
                                .clicked()
                        {
                            out.steps.push(Step::ApplyDesignations { tag: edited.tag.clone() });
                        }
                    });
                    if usage.values().any(|(_, a)| *a > 0) {
                        ui_kit::hairline(ui);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            for (kind, (placed, avail)) in &usage {
                                let txt = format!("{} {placed}/{avail}", tr(kind.title()));
                                let color = if placed > avail && !matches!(kind, parts::FnKind::Terminal | parts::FnKind::PlugPin) {
                                    crate::style::error()
                                } else if placed < avail {
                                    ui.visuals().weak_text_color()
                                } else {
                                    ui.visuals().text_color()
                                };
                                ui.label(RichText::new(txt).small().color(color)).on_hover_text(tr("placed / provided by the parts"));
                            }
                        });
                    }
                });
                if let Some(i) = remove {
                    out.steps.push(Step::RemovePart { tag: edited.tag.clone(), id: data.parts[i].id });
                }
                if let Some(n) = show_part {
                    self.parts_ui.show_part(&n, true);
                }
                if select_part {
                    self.parts_ui.select_for(&edited.tag);
                }
                if let Some(n) = replace {
                    self.parts_ui.replace_for(&edited.tag, &n);
                }
                if let Some(n) = add_accessory {
                    out.steps.push(Step::AddAccessory { tag: edited.tag.clone(), number: n });
                }
            }
            if data != before {
                out.opens.push(Open::DeviceData { tag: edited.tag.clone(), before: Box::new(before), after: Box::new(data) });
            }
            if tab == PropTab::Properties {
                ui_kit::card(ui, |ui| {
                    ui_kit::card_header(ui, tr("Device properties"));
                    let object = properties::Object::Device(edited.tag.clone());
                    let edits = properties_ui::property_grid_edits(ui, self.session.values(), &object, &mut self.properties_ui.device_grid, "devgrid");
                    out.opens.extend(grid_edits(&object, edits));
                });
                ui.add_space(6.0);
            }

            // Cross references
            if let (PropTab::Connections, Some(dev)) = (tab, idx.devices.get(&edited.tag)) {
                let mut jump = None;
                ui_kit::card(ui, |ui| {
                    ui_kit::card_header(ui, tr("Cross references"));
                    for (kind, locs) in [(tr("Main"), &dev.mains), (tr("Aux"), &dev.auxs), ("", &dev.others), ("", &dev.overviews)] {
                        for loc in locs {
                            let inst = self.session.prj.pages[loc.page].symbols.iter().find(|x| x.id == loc.sym_id);
                            let Some(inst) = inst else { continue };
                            let dname = self.session.prj.symbol(&inst.sym).map(|d| tr(d.name)).unwrap_or("?");
                            let extra = function_name(&self.session.prj, inst);
                            let me = if loc.sym_id == s.id { " ◀" } else { "" };
                            if ui.link(format!("{} {kind} {dname} {extra}{me}", loc.reference(&self.session.prj))).clicked() {
                                jump = Some((loc.page, loc.sym_id));
                            }
                        }
                    }
                });
                ui.add_space(6.0);
                if let Some((pg, id)) = jump {
                    self.goto(pg, id);
                }
            }
        }

        if tab == PropTab::Properties {
            ui_kit::card(ui, |ui| {
                ui_kit::card_header(ui, tr("Function properties"));
                let object = properties::Object::Function(s.id);
                let edits = properties_ui::property_grid_edits(ui, self.session.values(), &object, &mut self.properties_ui.function_grid, "fngrid");
                out.opens.extend(grid_edits(&object, edits));
            });
        }

        // Potentials at the connection points
        if tab == PropTab::Connections && !def.pins.is_empty() {
            ui_kit::card(ui, |ui| {
                ui_kit::card_header(ui, tr("Connections"));
                egui::Grid::new("pinnets").num_columns(2).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    for i in 0..def.pins.len() {
                        let pin = PinRef { page: pi, sym: si, pin: i };
                        ui.label(RichText::new(pin_designation(&self.session.prj, pin)).monospace());
                        let net = self.session.analysis.netlist.pin_net.get(&(s.id, i)).map(|&n| potentials::name_at(&self.session.prj, &self.session.analysis.netlist, n));
                        let unconnected = self.session.analysis.netlist.unconnected.iter().any(|&(_, id, p)| id == s.id && p == i);
                        if unconnected {
                            ui.label(RichText::new(tr("open")).color(crate::style::lock()));
                        } else {
                            ui.label(net.unwrap_or_default());
                        }
                        ui.end_row();
                    }
                });
            });
        }
        if tab == PropTab::Display && self.session.prj.pages[pi].symbols.get(si).is_some_and(|x| x.id == s.id) {
            ui_kit::card(ui, |ui| {
                if def.show_tag {
                    self.placement_properties(ui, pi, si);
                }
                if intr {
                    self.interruption_texts(ui, pi, &[si]);
                }
            });
        }
    }
}

/// Where the number of the connection `unit` comes from, when not from the points placed
/// for it: a definition point placed by hand (with its page) or a wire of an older file.
fn number_source(prj: &Project, unit: &openecraft_core::netlist::Net) -> Option<String> {
    let index = openecraft_core::conndef::Index::new(prj, unit.wires.iter().map(|w| w.0));
    match wirenum::number_value_in(prj, &index, unit).source {
        openecraft_core::conndef::Source::Wire => Some(tr("from the wire").to_string()),
        source => point_source(prj, unit, source),
    }
}

/// The values the definition points placed by hand give the connection `net`: the one
/// nearer the source where several give one; the cable and core of those on the wire `id`.
fn point_values(prj: &Project, net: &openecraft_core::netlist::Net, id: u64) -> openecraft_core::conndef::Values {
    let index = openecraft_core::conndef::Index::new(prj, net.wires.iter().map(|w| w.0));
    let points: Vec<&ConnDef> = wirenum::points_in(prj, &index, net).into_iter().filter(|c| !c.hidden).collect();
    let on_wire: Vec<&ConnDef> = points.iter().copied().filter(|c| c.line == id).collect();
    let wire = openecraft_core::conndef::values_of(&on_wire);
    openecraft_core::conndef::Values { cable: wire.cable, core: wire.core, ..openecraft_core::conndef::values_of(&points) }
}

/// "from the definition point on page …" for a value of the connection `net` given by a
/// point placed by hand.
fn point_source(prj: &Project, net: &openecraft_core::netlist::Net, source: openecraft_core::conndef::Source) -> Option<String> {
    let openecraft_core::conndef::Source::Point(id) = source else { return None };
    net.wires.iter().map(|w| &prj.pages[w.0]).find(|pg| pg.conn_defs.iter().any(|c| c.id == id && !c.hidden)).map(|pg| tr_fmt!("from the definition point on page {}", pg.name))
}

/// The open edits for what the user did in a property grid.
fn grid_edits(object: &properties::Object, edits: Vec<properties_ui::GridEdit>) -> Vec<Open> {
    edits
        .into_iter()
        .map(|edit| match edit {
            properties_ui::GridEdit::Set(key, value) => Open::Property { object: object.clone(), key, value },
            properties_ui::GridEdit::Freeze(key) => Open::Freeze { object: object.clone(), key },
            properties_ui::GridEdit::Project(key, value) => Open::ProjectValue { key, value },
        })
        .collect()
}

/// The end each connection point of `pins` presets.
fn pin_ends_field(ui: &mut egui::Ui, id: u64, pins: &[String], ends: &mut std::collections::BTreeMap<usize, ConnectionEnd>) {
    let title = |end: Option<ConnectionEnd>| match end {
        None => tr("As set for the project"),
        Some(ConnectionEnd::Source) => tr("Source"),
        Some(ConnectionEnd::Target) => tr("Target"),
    };
    ui.vertical(|ui| {
        for (i, pin) in pins.iter().enumerate() {
            let mut end = ends.get(&i).copied();
            ui.horizontal(|ui| {
                ui.label(if pin.is_empty() { (i + 1).to_string() } else { pin.clone() });
                egui::ComboBox::from_id_salt(("pin_end", id, i)).selected_text(title(end)).show_ui(ui, |ui| {
                    for v in [None, Some(ConnectionEnd::Source), Some(ConnectionEnd::Target)] {
                        ui.selectable_value(&mut end, v, title(v));
                    }
                });
            });
            match end {
                Some(e) => ends.insert(i, e),
                None => ends.remove(&i),
            };
        }
    });
}

/// What names a function in the list of its device: its label (of a further placement the one of its function), else
/// its connection points (of a further placement those it shows, else those of its function).
fn function_name(prj: &Project, s: &SymbolInst) -> String {
    let f = prj.function_of(s);
    let pins = if s.pins.iter().all(String::is_empty) { &f.pins } else { &s.pins };
    if f.label.is_empty() { pins.join("-") } else { f.label.clone() }
}

#[cfg(test)]
mod tests;
