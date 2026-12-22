use openecraft_core::plc_hw::HardwareExt;
use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::App;
use crate::dock::{Pane, ToolPane};
use crate::io::Purpose;
use openecraft_core::engine::{FieldValue, Op, Origin, TypedOp};
use openecraft_core::model::{ByDevice, PlcCard};
use openecraft_core::plc_hw::{self, BusKind, BusSystem, Hardware, PortRef, Scheme, Station, StationKind};
use openecraft_core::plc;
use openecraft_aml::aml;
use egui::{pos2, vec2, Align2, Color32, RichText, Stroke};
use serde_json::json;
pub(crate) use openecraft_panes::app::plc_ui::*;

impl App {
    pub(super) fn plc_hw_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let mut actions = Vec::new();
        ui.scope(|ui| {
            openecraft_ui::ui_kit::toolbar(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if icons::text_button(ui, Icon::Settings, tr("Automatic configuration")).on_hover_text(tr("Stations for CPUs and bus couplers, bus systems, slots, start addresses, point addresses, IP addresses and a line topology")).clicked() {
                        actions.push(Action::Auto);
                    }
                    let mut cables = !self.plc_ui.no_cables;
                    ui.checkbox(&mut cables, tr("with bus cables"));
                    self.plc_ui.no_cables = !cables;
                    ui.separator();
                    if icons::text_button(ui, Icon::Download, tr("Export AutomationML…")).on_hover_text(tr("Hardware configuration and PLC tags for TIA Portal and other PLC tools")).clicked() {
                        actions.push(Action::ExportAml);
                    }
                    if icons::text_button(ui, Icon::Upload, tr("Import AutomationML…")).on_hover_text(tr("Stations, modules, addresses, subnets and tag comments from a PLC tool")).clicked() {
                        actions.push(Action::ImportAml);
                    }
                    if icons::text_button(ui, Icon::Download, tr("Export IEC 61131-3 variables…")).on_hover_text(tr("Global variable list with direct addresses for CODESYS, TwinCAT and others")).clicked() {
                        actions.push(Action::ExportIec);
                    }
                });
            });
            openecraft_ui::ui_kit::segmented_tabs(
                ui,
                "plc_hw_tabs",
                &[
                    (Tab::Stations, tr("Stations and racks")),
                    (Tab::Bus, tr("Bus topology")),
                    (Tab::Descriptions, tr("Device descriptions")),
                ],
                &mut self.plc_ui.tab,
            );
            ui.add_space(6.0);
            let problems = plc_hw::problems(&self.session.prj);
            if !problems.is_empty() {
                let max_h = (22.0 * problems.len().min(4) as f32).max(28.0);
                egui::Panel::bottom("plc_problems_footer").frame(egui::Frame::NONE).show(ui, |ui| {
                    ui.add_space(4.0);
                    openecraft_ui::ui_kit::card(ui, |ui| {
                        egui::ScrollArea::vertical().id_salt("plcproblems").max_height(max_h).show(ui, |ui| {
                            let warn = ui.visuals().warn_fg_color;
                            for p in &problems {
                                ui.horizontal(|ui| {
                                    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                                    icons::paint(ui.painter(), rect, Icon::Warning, warn);
                                    ui.colored_label(warn, p.message());
                                });
                            }
                        });
                    });
                });
            }
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("plc_hw_body").auto_shrink([false, false]).show(ui, |ui| match self.plc_ui.tab {
                    Tab::Stations => self.plc_stations(ui, &mut actions),
                    Tab::Bus => self.plc_bus(ui, &mut actions),
                    Tab::Descriptions => self.plc_descriptions(ui, &mut actions),
                });
            });
        });
        for a in actions {
            self.plc_action(ctx, a);
        }
    }

    #[allow(clippy::too_many_lines)]
    fn plc_stations(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let names: Vec<String> = self.session.prj.plc.stations.iter().map(|s| s.name.clone()).collect();
        if !names.contains(&self.plc_ui.station) {
            self.plc_ui.station = names.first().cloned().unwrap_or_default();
            self.plc_ui.rename = self.plc_ui.station.clone();
        }
        let unassigned: Vec<String> = plc::cards(&self.session.prj).into_iter().filter(|c| plc_hw::station_of(&self.session.prj, c).is_none()).collect();
        openecraft_ui::ui_kit::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Station"));
                for n in &names {
                    if ui.selectable_label(*n == self.plc_ui.station, n).clicked() {
                        self.plc_ui.station = n.clone();
                        self.plc_ui.rename = n.clone();
                    }
                }
                if icons::text_button(ui, Icon::Plus, tr("Station")).clicked() {
                    actions.push(Action::AddStation);
                }
            });
            if !unassigned.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(tr_fmt!("Cards without station: {}", unassigned.join(", ")));
                });
            }
            let Some(si) = self.session.prj.plc.stations.iter().position(|s| s.name == self.plc_ui.station) else {
                ui.weak(tr("No stations: add one or use the automatic configuration."));
                return;
            };
            let descs = plc_hw::descriptions(&self.session.prj);
            let heads: Vec<String> = descs.iter().filter(|d| d.kind.head()).map(|d| d.id.clone()).collect();
            let networks: Vec<String> = self.session.prj.plc.networks.iter().map(|n| n.name.clone()).collect();
            let controllers: Vec<String> = self.session.prj.plc.stations.iter().filter(|s| s.kind == StationKind::Controller).map(|s| s.name.clone()).collect();
            let mut st = self.session.prj.plc.stations[si].clone();
            let old_scheme = st.scheme;
            openecraft_ui::ui_kit::hairline(ui);
            egui::ScrollArea::horizontal().id_salt("plcstation_scroll").auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("plcstation").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label(tr("Name"));
                    ui.horizontal(|ui| {
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut self.plc_ui.rename, 120.0));
                        let new = self.plc_ui.rename.trim().to_string();
                        if ui.add_enabled(!new.is_empty() && new != st.name && !names.contains(&new), egui::Button::new(tr("Rename"))).clicked() {
                            actions.push(Action::Rename(st.name.clone(), new));
                        }
                    });
                    ui.label(tr("Type"));
                    egui::ComboBox::from_id_salt("plckind").selected_text(st.kind.title()).show_ui(ui, |ui| {
                        for k in StationKind::ALL {
                            ui.selectable_value(&mut st.kind, k, k.title());
                        }
                    });
                    ui.end_row();
                    ui.label(tr("Device tag"));
                    let mut tag = st.tag.to_string();
                    if ui.add(openecraft_ui::ui_kit::text_field(ui, &mut tag, 120.0)).changed() {
                        st.tag.set(tag);
                    }
                    ui.label(tr("Head (CPU / coupler)"));
                    combo(ui, "plchead", &mut st.device, &heads, 200.0);
                    ui.end_row();
                    ui.label(tr("Address scheme"));
                    egui::ComboBox::from_id_salt("plcscheme").selected_text(st.scheme.title()).show_ui(ui, |ui| {
                        for k in Scheme::ALL {
                            ui.selectable_value(&mut st.scheme, k, k.title());
                        }
                    });
                    ui.label(tr("Bus system"));
                    let mut net = self.session.prj.plc.bus_name(st.bus).to_string();
                    combo(ui, "plcnet", &mut net, &networks, 140.0);
                    if net != self.session.prj.plc.bus_name(st.bus) {
                        st.bus = self.session.prj.plc.bus_id(&net);
                        st.network_name.clear();
                    }
                    ui.end_row();
                    ui.label(tr("IP / bus address"));
                    ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.address, 120.0));
                    ui.label(tr("Device number"));
                    ui.add(egui::DragValue::new(&mut st.device_number).range(0..=9999).clamp_existing_to_range(false));
                    ui.end_row();
                    if st.kind != StationKind::Controller {
                        ui.label(tr("Controller"));
                        let mut ctrl = self.session.prj.plc.controller_name(&st).to_string();
                        combo(ui, "plcctrl", &mut ctrl, &controllers, 120.0);
                        if ctrl != self.session.prj.plc.controller_name(&st) {
                            st.controller = self.session.prj.plc.station_id(&ctrl);
                            st.controller_name.clear();
                        }
                    } else {
                        ui.label("");
                        ui.label("");
                    }
                    ui.label(tr("Comment"));
                    ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.comment, 200.0));
                    ui.end_row();
                });
            });
            if let Some(d) = plc_hw::station_description(&self.session.prj, &st) {
                ui.weak(tr_fmt!("{}: {} slots, ports {}", d.title(), d.slots, d.ports.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")));
            }
            openecraft_ui::ui_kit::hairline(ui);
            egui::Grid::new("plcracks").striped(true).num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                for h in [tr("Rack"), tr("Slots"), tr("Part number"), ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for r in &mut st.racks {
                    ui.label(&r.number);
                    ui.add(egui::DragValue::new(&mut r.slots).range(0..=999).clamp_existing_to_range(false)).on_hover_text(tr("Number of slots (0: no limit)"));
                    ui.add(openecraft_ui::ui_kit::text_field(ui, &mut r.part, 160.0));
                    if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                        actions.push(Action::RemoveRack(st.name.clone(), r.number.clone()));
                    }
                    ui.end_row();
                }
            });
            if icons::text_button(ui, Icon::Plus, tr("Rack")).clicked() {
                actions.push(Action::AddRack(st.name.clone()));
            }
            if st != self.session.prj.plc.stations[si] {
                if st.scheme != old_scheme {
                    actions.push(Action::Scheme(si, st.scheme));
                    st.scheme = old_scheme;
                }
                let mut hw = self.session.prj.plc.clone();
                hw.stations[si] = st.clone();
                self.plc_open_edit(hw);
            }
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Delete, tr("Remove station")).clicked() {
                    actions.push(Action::RemoveStation(st.name.clone()));
                }
                if !unassigned.is_empty() {
                    let mut add = String::new();
                    ui.label(tr("Plug in card"));
                    combo(ui, "plcaddcard", &mut add, &unassigned, 100.0);
                    if !add.is_empty() {
                        actions.push(Action::AddCard(add));
                    }
                }
            });
        });
        let Some(si) = self.session.prj.plc.stations.iter().position(|s| s.name == self.plc_ui.station) else {
            return;
        };
        let st = self.session.prj.plc.stations[si].clone();
        let station = st.id;
        let descs = plc_hw::descriptions(&self.session.prj);
        let modules_desc: Vec<String> = descs.iter().filter(|d| !d.kind.head()).map(|d| d.id.clone()).collect();
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            let modules = plc_hw::modules(&self.session.prj, station);
            if modules.is_empty() {
                ui.weak(tr("No modules: plug in PLC cards of the schematic."));
                return;
            }
            egui::ScrollArea::horizontal().id_salt("plcmodules_scroll").auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("plcmodules").striped(true).num_columns(9).spacing([10.0, 4.0]).show(ui, |ui| {
                    for h in [tr("Rack"), tr("Slot"), tr("Card"), tr("Device description"), tr("Inputs"), tr("Outputs"), tr("Input bytes"), tr("Output bytes"), ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for m in &modules {
                        let mut data = self.session.prj.plc_cards.get(&m.card).cloned().unwrap_or_default();
                        let before = data.clone();
                        let mut slot = m.slot;
                        rack_combo(ui, ("plcrack", &m.card), &mut data.rack, &st);
                        if data.rack != before.rack {
                            data.rack_number.clear();
                        }
                        ui.add(egui::DragValue::new(&mut slot).range(0..=999).clamp_existing_to_range(false));
                        data.slot = slot.to_string();
                        ui.label(RichText::new(&m.card).monospace());
                        let current = m.description.as_ref().map(|d| d.title()).unwrap_or_else(|| "–".into());
                        egui::ComboBox::from_id_salt(("plcmoddesc", &m.card)).width(220.0).selected_text(current).show_ui(ui, |ui| {
                            ui.selectable_value(&mut data.device, String::new(), tr("from the parts"));
                            for id in &modules_desc {
                                let title = descs.iter().find(|d| &d.id == id).map(|d| d.title()).unwrap_or_default();
                                ui.selectable_value(&mut data.device, id.clone(), title);
                            }
                        });
                        let cap = |used: u32, n: Option<u32>| match n {
                            Some(n) => format!("{used} / {n}"),
                            None => used.to_string(),
                        };
                        ui.label(cap(m.inputs_used, m.description.as_ref().map(|d| d.inputs)));
                        ui.label(cap(m.outputs_used, m.description.as_ref().map(|d| d.outputs)));
                        let range = |start: u32, bytes: u32| if bytes == 0 { "–".to_string() } else { format!("{start} … {}", start + bytes - 1) };
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut data.start_byte).range(0..=65535).clamp_existing_to_range(false));
                            ui.weak(range(m.input_start, m.input_bytes));
                        });
                        ui.horizontal(|ui| {
                            let mut out = data.output_byte.unwrap_or(data.start_byte);
                            ui.add(egui::DragValue::new(&mut out).range(0..=65535).clamp_existing_to_range(false));
                            data.output_byte = (out != data.start_byte).then_some(out);
                            ui.weak(range(m.output_start, m.output_bytes));
                        });
                        if icons::button(ui, Icon::Close, tr("Remove from the station")).clicked() {
                            self.session.prj.plc.leave_station(&mut data);
                        }
                        if data != before {
                            actions.push(Action::Card(m.card.clone(), data));
                        }
                        ui.end_row();
                    }
                });
            });
        });
    }

    fn plc_bus(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header_with(ui, tr("Bus systems"), |ui| {
                if icons::text_button(ui, Icon::Plus, tr("Bus system")).clicked() {
                    actions.push(Action::AddNetwork);
                }
            });
            let mut nets = self.session.prj.plc.networks.clone();
            egui::ScrollArea::horizontal().id_salt("plcnets_scroll").auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("plcnets").striped(true).num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                    for h in [tr("Bus system"), tr("Type"), tr("Subnet"), ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (i, n) in nets.iter_mut().enumerate() {
                        ui.label(&n.name);
                        egui::ComboBox::from_id_salt(("plcnetkind", i)).selected_text(n.kind.title()).show_ui(ui, |ui| {
                            for k in BusKind::ALL {
                                ui.selectable_value(&mut n.kind, k, k.title());
                            }
                        });
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut n.subnet, 120.0).hint_text(tr("Subnet")));
                        if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                            actions.push(Action::RemoveNetwork(n.name.clone()));
                        }
                        ui.end_row();
                    }
                });
            });
            if nets != self.session.prj.plc.networks {
                let hw = Hardware { networks: nets, ..self.session.prj.plc.clone() };
                self.plc_open_edit(hw);
            }
        });
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            let open = self.session.prj.plc.connections.iter().filter(|c| c.cable.is_empty()).count();
            openecraft_ui::ui_kit::card_header_with(ui, tr("Connections"), |ui| {
                if ui.add_enabled_ui(open > 0, |ui| icons::text_button(ui, Icon::Plus, tr("Create bus cables"))).inner.on_hover_text(tr("A cable of the bus type for every connection without cable")).clicked() {
                    actions.push(Action::CreateCables);
                }
            });
            let stations: Vec<String> = self.session.prj.plc.stations.iter().map(|s| s.name.clone()).collect();
            let cables: Vec<String> = self.session.prj.cables.iter().map(|c| c.tag.clone()).collect();
            let ports_of = |name: &str| -> Vec<String> {
                self.session.prj.plc.station(name).map(|st| plc_hw::ports(&self.session.prj, st).into_iter().map(|p| p.name).collect()).unwrap_or_default()
            };
            egui::ScrollArea::horizontal().id_salt("plcconns_scroll").auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("plcconns").striped(true).num_columns(6).spacing([10.0, 4.0]).show(ui, |ui| {
                    for h in [tr("Bus system"), tr("Port A"), tr("Port B"), tr("Cable"), tr("Type"), ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (i, c) in self.session.prj.plc.connections.iter().enumerate() {
                        ui.label(self.session.prj.plc.bus_name(c.bus));
                        ui.label(self.session.prj.plc.port_text(&c.a));
                        ui.label(self.session.prj.plc.port_text(&c.b));
                        ui.label(c.cable.as_str());
                        match self.session.prj.cable(&c.cable) {
                            Some(cable) => ui.label(&cable.cable_type),
                            None if c.cable.is_empty() => ui.label(""),
                            None => ui.colored_label(ui.visuals().warn_fg_color, tr("missing")),
                        };
                        if icons::button(ui, Icon::Close, tr("Remove")).clicked() {
                            actions.push(Action::Disconnect(i));
                        }
                        ui.end_row();
                    }
                    ui.label("");
                    // The new ports name their stations until they are connected.
                    let (pa, pb) = (ports_of(&self.plc_ui.new_a.station_name), ports_of(&self.plc_ui.new_b.station_name));
                    for (id, p, ports) in [("plcna", &mut self.plc_ui.new_a, &pa), ("plcnb", &mut self.plc_ui.new_b, &pb)] {
                        ui.horizontal(|ui| {
                            combo(ui, (id, 0), &mut p.station_name, &stations, 90.0);
                            combo(ui, (id, 1), &mut p.port, ports, 70.0);
                        });
                    }
                    combo(ui, "plcncable", &mut self.plc_ui.new_cable, &cables, 70.0);
                    ui.label("");
                    let ok = [&self.plc_ui.new_a, &self.plc_ui.new_b].iter().all(|p| !p.station_name.is_empty() && !p.port.is_empty());
                    if ui.add_enabled(ok, egui::Button::new(tr("Connect"))).clicked() {
                        actions.push(Action::Connect);
                    }
                    ui.end_row();
                });
            });
        });
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            egui::ScrollArea::horizontal().id_salt("plctopo_scroll").auto_shrink([false, true]).show(ui, |ui| {
                self.plc_topology(ui);
            });
        });
    }

    /// Stations of each bus system side by side with their ports and cables.
    fn plc_topology(&self, ui: &mut egui::Ui) {
        let hw = &self.session.prj.plc;
        let (box_w, box_h, gap, row_h) = (130.0, 54.0, 50.0, 110.0);
        let mut rows: Vec<(String, Vec<&Station>)> = hw.networks.iter().map(|n| (format!("{} ({})", n.name, n.kind.title()), hw.stations.iter().filter(|s| s.bus == n.id).collect())).collect();
        let loose: Vec<&Station> = hw.stations.iter().filter(|s| hw.bus(s.bus).is_none()).collect();
        if !loose.is_empty() {
            rows.push((tr("Without bus system").to_string(), loose));
        }
        if rows.is_empty() {
            ui.weak(tr("No bus systems."));
            return;
        }
        let width = rows.iter().map(|r| r.1.len()).max().unwrap_or(1).max(1) as f32 * (box_w + gap) + 20.0;
        let (resp, painter) = ui.allocate_painter(vec2(width.max(ui.available_width()), rows.len() as f32 * row_h + 10.0), egui::Sense::hover());
        let v = ui.visuals();
        let (fg, weak, accent) = (v.text_color(), v.weak_text_color(), v.selection.bg_fill);
        let font = egui::FontId::proportional(12.0);
        let small = egui::FontId::proportional(10.0);
        let mut port_pos: std::collections::HashMap<PortRef, egui::Pos2> = Default::default();
        for (r, (title, stations)) in rows.iter().enumerate() {
            let y0 = resp.rect.top() + r as f32 * row_h + 4.0;
            painter.text(pos2(resp.rect.left() + 4.0, y0), Align2::LEFT_TOP, title, font.clone(), weak);
            for (i, st) in stations.iter().enumerate() {
                let rect = egui::Rect::from_min_size(pos2(resp.rect.left() + 10.0 + i as f32 * (box_w + gap), y0 + 22.0), vec2(box_w, box_h));
                let fill = if st.kind == StationKind::Controller { accent.gamma_multiply(0.5) } else { Color32::TRANSPARENT };
                painter.rect(rect, 4.0, fill, Stroke::new(1.0, fg), egui::StrokeKind::Inside);
                painter.text(rect.center_top() + vec2(0.0, 4.0), Align2::CENTER_TOP, &st.name, font.clone(), fg);
                let sub = [st.tag.as_str(), st.address.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ");
                painter.text(rect.center_top() + vec2(0.0, 20.0), Align2::CENTER_TOP, sub, small.clone(), weak);
                let ports = plc_hw::ports(&self.session.prj, st);
                for (k, p) in ports.iter().enumerate() {
                    let x = rect.left() + (k as f32 + 0.5) * box_w / ports.len() as f32;
                    let pt = pos2(x, rect.bottom());
                    painter.circle_filled(pt, 3.0, fg);
                    painter.text(pt + vec2(0.0, -3.0), Align2::CENTER_BOTTOM, &p.name, small.clone(), weak);
                    port_pos.insert(PortRef::new(st.id, &p.name), pt);
                }
            }
        }
        for c in &hw.connections {
            let (Some(a), Some(b)) = (port_pos.get(&c.a), port_pos.get(&c.b)) else { continue };
            let dip = a.y.max(b.y) + 14.0;
            let pts = vec![*a, pos2(a.x, dip), pos2(b.x, dip), *b];
            painter.add(egui::Shape::line(pts, Stroke::new(2.0, accent)));
            if !c.cable.is_empty() {
                painter.text(pos2((a.x + b.x) / 2.0, dip + 2.0), Align2::CENTER_TOP, &c.cable, small.clone(), fg);
            }
        }
    }

    fn plc_descriptions(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        openecraft_ui::ui_kit::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Upload, tr("Import GSDML / ESI…")).on_hover_text(tr("Device descriptions of PROFINET (GSDML) and EtherCAT (ESI) devices")).clicked() {
                    actions.push(Action::ImportDescriptions);
                }
                ui.weak(tr("Parts of the product group PLC give descriptions as well (technical data: Inputs, Outputs, Slots, Bus, Ports)."));
            });
            egui::ScrollArea::horizontal().id_salt("plcdescs_scroll").auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("plcdescs").striped(true).num_columns(8).spacing([10.0, 4.0]).show(ui, |ui| {
                    for h in [tr("Name"), tr("Type"), tr("Order number"), tr("Inputs"), tr("Outputs"), tr("Slots"), tr("Ports"), tr("Source")] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for d in plc_hw::descriptions(&self.session.prj) {
                        ui.label(d.title());
                        ui.label(d.kind.title());
                        ui.label(&d.order_number);
                        ui.label(format!("{} ({} B)", d.inputs, d.input_bytes));
                        ui.label(format!("{} ({} B)", d.outputs, d.output_bytes));
                        ui.label(if d.slots > 0 { d.slots.to_string() } else { String::new() });
                        ui.label(d.ports.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "));
                        ui.label(if d.source.is_empty() { tr("built-in") } else { d.source.as_str() });
                        ui.end_row();
                    }
                });
            });
        });
    }

    /// The hardware `hw` instead of the project's, as an edit that stays open while the user types
    /// or drags: one undo step at the commit after the gesture.
    fn plc_open_edit(&mut self, mut hw: Hardware) {
        // A bus system named as a station or connection of an older file names it takes them.
        hw.resolve_own_names();
        if hw != self.session.prj.plc {
            // Made from the project's own hardware: the op fits.
            _ = self.session.apply_ops(vec![Op::Typed(plc_op(&self.session.prj.plc, hw))]);
        }
    }

    /// Runs the PLC command `name` as one undo step (for what changes more than the PLC hardware);
    /// an edit still open is committed first.
    fn plc_command(&mut self, name: &str, args: serde_json::Value) -> Result<serde_json::Value, String> {
        if self.plugins.command(name).is_none() {
            return Err(tr("The PLC plugin is switched off").to_string());
        }
        super::plugins_ui::run_named(&mut self.session, &self.plugins, name, args)
    }

    /// Runs `name` and shows its error.
    fn plc_run(&mut self, ctx: &egui::Context, name: &str, args: serde_json::Value) -> Option<serde_json::Value> {
        self.plc_command(name, args).map_err(|e| self.notify_error(ctx, e)).ok()
    }

    fn plc_action(&mut self, ctx: &egui::Context, a: Action) {
        let count = |v: &serde_json::Value, key: &str| v[key].as_u64().unwrap_or(0);
        match a {
            Action::Auto => {
                if let Some(v) = self.plc_run(ctx, "configure_plc_hardware", json!({ "cables": !self.plc_ui.no_cables })) {
                    let r = &v["created"];
                    self.notify(ctx, tr_fmt!("{} stations, {} bus systems, {} cards assigned, {} addresses changed, {} connections, {} cables", count(r, "stations"), count(r, "bus_systems"), count(r, "cards_assigned"), count(r, "addresses_changed"), count(r, "connections"), count(r, "cables")));
                }
            }
            Action::ExportAml => {
                self.session.analysis_now(&self.plugins);
                let text = aml::export(&self.session.prj, &self.session.analysis.netlist);
                self.export(ctx, format!("{}.aml", self.session.prj.info.name), ("AutomationML", "aml"), text);
            }
            Action::ImportAml => self.io.open(ctx, Purpose::Aml),
            Action::ExportIec => {
                self.session.analysis_now(&self.plugins);
                let text = plc::global_variables(&self.session.prj, &self.session.analysis.netlist);
                self.export(ctx, "plc_variables.st".into(), ("IEC 61131-3", "st"), text);
            }
            Action::ImportDescriptions => self.io.open(ctx, Purpose::DeviceDescription),
            Action::AddStation => {
                let name = (1..).map(|i| format!("PLC{i}")).find(|n| self.session.prj.plc.station(n).is_none()).unwrap();
                // The ID is taken in the same step, so that undo gives it back.
                _ = self.session.edit_typed(Origin::Editor, "set_station", |prj| {
                    let (id, next) = prj.peek_id();
                    let (mut hw, mut cards) = (prj.plc.clone(), prj.plc_cards.clone());
                    hw.stations.push(Station { id, name: name.clone(), device: "GEN.CPU-PN".into(), ..Default::default() });
                    hw.resolve_own_names();
                    hw.resolve_cards(&mut cards);
                    let mut ops = vec![TypedOp::set_field(FieldValue::next_id(prj.next_id), FieldValue::next_id(next)), plc_op(&prj.plc, hw)];
                    if cards != prj.plc_cards {
                        ops.push(TypedOp::set_field(FieldValue::plc_cards(prj.plc_cards.clone()), FieldValue::plc_cards(cards)));
                    }
                    Ok(ops)
                });
                self.plc_ui.station = name.clone();
                self.plc_ui.rename = name;
            }
            Action::RemoveStation(name) => self.plc_step("remove_station", |hw, cards| hw.remove_station(cards, &name)),
            Action::Rename(old, new) => {
                // Cards, remote I/O and connections refer to the ID: a rename changes only the name, and takes
                // those an older file put on a station of the new name.
                self.plc_step("set_station", |hw, cards| {
                    if let Some(st) = hw.stations.iter_mut().find(|s| s.name == old) {
                        st.name = new.clone();
                    }
                    hw.resolve_own_names();
                    hw.resolve_cards(cards);
                });
                self.plc_ui.station = new;
            }
            Action::Scheme(i, scheme) => {
                let Some(name) = self.session.prj.plc.stations.get(i).map(|s| s.name.clone()) else { return };
                if let Some(v) = self.plc_run(ctx, "set_station", json!({ "name": name, "scheme": scheme.key() })) {
                    self.notify(ctx, tr_fmt!("{} addresses changed", count(&v, "addresses_changed")));
                }
            }
            Action::AddCard(card) => {
                let station = self.plc_ui.station.clone();
                let slot = plc_hw::modules(&self.session.prj, self.session.prj.plc.station_id(&station)).iter().map(|m| m.slot + 1).max();
                let first = self.session.prj.plc.station(&station).map(|s| plc_hw::head_slot(s) + 1).unwrap_or(1);
                _ = self.plc_run(ctx, "set_plc_card", json!({ "card": card, "station": station, "rack": 0, "slot": slot.unwrap_or(first), "readdress": true }));
            }
            Action::AddRack(station) => {
                let racks = self.session.prj.plc.station(&station).map(|s| s.racks.clone()).unwrap_or_default();
                let number = (0..).find(|n: &u32| !racks.iter().any(|r| r.number == n.to_string())).unwrap_or(0);
                _ = self.plc_run(ctx, "set_rack", json!({ "station": station, "number": number.to_string() }));
            }
            Action::RemoveRack(station, number) => {
                _ = self.plc_run(ctx, "remove_rack", json!({ "station": station, "number": number }));
            }
            Action::Card(card, data) => {
                if let Err(e) = open_card(&mut self.session, &card, data) {
                    self.notify_error(ctx, e);
                }
            }
            Action::AddNetwork => {
                let name = (1..).map(|i| format!("BUS_{i}")).find(|n| self.session.prj.plc.network(n).is_none()).unwrap();
                // The ID is taken in the same step, so that undo gives it back.
                _ = self.session.edit_typed(Origin::Editor, "set_bus_system", |prj| {
                    let (id, next) = prj.peek_id();
                    let mut hw = prj.plc.clone();
                    hw.networks.push(BusSystem { id, name, kind: BusKind::Profinet, subnet: "192.168.0.0".into() });
                    hw.resolve_own_names();
                    Ok(vec![TypedOp::set_field(FieldValue::next_id(prj.next_id), FieldValue::next_id(next)), plc_op(&prj.plc, hw)])
                });
            }
            Action::RemoveNetwork(name) => self.plc_step("set_bus_system", |hw, _| hw.remove_network(&name)),
            Action::Connect => {
                let (a, b, cable) = (self.plc_ui.new_a.clone(), self.plc_ui.new_b.clone(), self.plc_ui.new_cable.clone());
                let mut connected = Ok(());
                self.plc_step("connect_ports", |hw, _| {
                    let by_id = |p: PortRef| PortRef::new(hw.station_id(&p.station_name), &p.port);
                    connected = hw.connect(by_id(a), by_id(b), &cable);
                });
                if let Err(e) = connected {
                    self.notify(ctx, e);
                }
            }
            Action::CreateCables => {
                if let Some(v) = self.plc_run(ctx, "create_bus_cables", json!({})) {
                    self.notify(ctx, tr_fmt!("{} bus cables created", count(&v, "created")));
                }
            }
            Action::Disconnect(i) => {
                if i < self.session.prj.plc.connections.len() {
                    self.plc_step("disconnect_port", |hw, _| _ = hw.connections.remove(i));
                }
            }
        }
    }

    /// Changes the PLC hardware and the card settings by `f` as one undo step named `command`, with
    /// no command of the plugin: the pane keeps working with the plugin switched off. An edit still
    /// open is committed first.
    fn plc_step(&mut self, command: &str, f: impl FnOnce(&mut Hardware, &mut ByDevice<PlcCard>)) {
        // Made from the project's own fields: the ops fit.
        _ = self.session.edit_typed(Origin::Editor, command, |prj| {
            let (mut hw, mut cards) = (prj.plc.clone(), prj.plc_cards.clone());
            f(&mut hw, &mut cards);
            let mut ops = Vec::new();
            if cards != prj.plc_cards {
                ops.push(TypedOp::set_field(FieldValue::plc_cards(prj.plc_cards.clone()), FieldValue::plc_cards(cards)));
            }
            if hw != prj.plc {
                ops.push(plc_op(&prj.plc, hw));
            }
            Ok(ops)
        });
    }

    /// Loaded AutomationML or device description file.
    pub(super) fn plc_file_loaded(&mut self, ctx: &egui::Context, purpose: Purpose, name: &str, text: &str) {
        match purpose {
            // What the file changes is shown first; the preview imports it as one step.
            Purpose::Aml if self.plugins.command("import_automationml").is_none() => self.notify_error(ctx, tr("The PLC plugin is switched off")),
            Purpose::Aml => {
                self.import_preview.set_automationml(crate::io::short_name(name), text.as_bytes().to_vec());
                self.show_pane(Pane::Tool(ToolPane::ImportPreview));
            }
            _ => match openecraft_core::devdesc::import(text, crate::io::short_name(name)) {
                Ok(list) => {
                    let n = list.len();
                    self.plc_step("import_plc_descriptions", |hw, _| _ = hw.add_descriptions(list));
                    self.notify(ctx, tr_fmt!("{} device descriptions imported", n));
                }
                Err(e) => self.notify_error(ctx, tr_fmt!("Import failed: {}", e)),
            },
        }
    }
}

#[cfg(test)]
mod tests;
