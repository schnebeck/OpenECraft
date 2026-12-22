//! Fluid and process: hose properties of fluid wires, the hose defaults, the fluid
//! netlist, fluid device groups, the links to the electrical devices and the PCT
//! loops of the pre-planning with their engineering status.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::typed_text::{parse_tags, typed_text};
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::electrofluid::{self, DeviceGroup, GroupKind};
use openecraft_core::engine::{FieldValue, Op, Origin, TypedOp};
use openecraft_core::fluid::{self, Medium};
use openecraft_core::model::device_ref::DeviceText;
use openecraft_core::model::{Project, ReportId, ReportKind, Wire};
use openecraft_core::netlist::Net;
use openecraft_core::process::{self, PctLoop, Status};
use openecraft_core::symbols::Category;
use egui::Color32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Hoses,
    Groups,
    ElectroFluid,
    Loops,
}

#[derive(Default)]
pub struct ProcessUi {
    pub open: bool,
    pub tab: Tab,
    /// Result of the last synchronization.
    pub message: String,
}

pub fn medium_combo(ui: &mut egui::Ui, id: &str, value: &mut Option<Medium>, default: Medium) {
    let shown = value.map(|m| m.title().to_string()).unwrap_or_else(|| tr_fmt!("{} (default)", default.title()));
    egui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(value, None, tr_fmt!("{} (default)", default.title()));
        for m in Medium::ALL {
            ui.selectable_value(value, Some(m), m.title());
        }
    });
}

pub fn status_color(s: Status) -> Color32 {
    match s {
        Status::Planned => crate::style::neutral(),
        Status::InProgress => crate::style::warning(),
        Status::Engineered => crate::style::ok(),
    }
}

/// The text of a hose field as the wires hold it.
pub fn trimmed(text: &str) -> String {
    text.trim().to_string()
}

/// A list of device tags typed as one text: the tags that stay keep their device.
pub fn tags_edit(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, tags: &mut Vec<DeviceText>, hint: &str, width: f32) {
    if let (_, Some(text)) = typed_text(ui, salt, &tags.join(" "), |t| parse_tags(t).join(" "), hint, width) {
        openecraft_core::model::device_ref::set_texts(tags, parse_tags(&text));
    }
}

/// The values of the hose form that apply to every wire of the hose.
#[derive(Clone, Debug, PartialEq)]
pub struct HoseProps {
    pub medium: Option<Medium>,
    pub size: String,
    pub color: String,
    pub length: f32,
    pub hose: Option<fluid::HoseConfig>,
}

/// Sets the hose form's properties `props` (texts trimmed) on a wire.
pub fn set_hose(w: &mut Wire, p: &HoseProps) {
    (w.medium, w.cross_section, w.color, w.length) = (p.medium, p.size.trim().to_string(), p.color.trim().to_string(), p.length);
    w.hose = p.hose.clone();
}

/// Sets the hose form's values on the hose `net`: the properties `props` on each of its wires where
/// given, and the hose number `number` (trimmed) where given, fixed unless empty (`wirenum::set`).
pub fn edit_hose(prj: &mut Project, net: &Net, props: Option<&HoseProps>, number: Option<&str>) {
    for (pi, wid) in &net.wires {
        if let (Some(p), Some(w)) = (props, prj.pages.get_mut(*pi).and_then(|pg| pg.wires.iter_mut().find(|w| w.id == *wid))) {
            set_hose(w, p);
        }
    }
    if let Some(n) = number.map(str::trim) {
        openecraft_core::wirenum::set(prj, net, n, !n.is_empty());
    }
}

/// What the user did in the pane, done after drawing as one undo step each.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    AddGroup,
    /// Deletes the group (index).
    RemoveGroup(usize),
    Synchronize,
    AddLoop,
    /// Adds the loop of the P&ID to the pre-planning.
    DefineLoop(String),
    RemoveLoop(String),
}

/// The fluid settings `after` instead of the project's, as an edit that stays open while the user
/// types or drags: one undo step at the commit after the gesture.
pub fn open_fluid(session: &mut Session, after: fluid::FluidSettings) {
    if after != session.prj.fluid {
        // Made from the project's own field: the op fits.
        _ = session.apply_ops(vec![Op::Typed(TypedOp::set_field(FieldValue::fluid(session.prj.fluid.clone()), FieldValue::fluid(after)))]);
    }
}

/// The PCT loops `after` instead of the project's, as an open edit like [`open_fluid`].
pub fn open_loops(session: &mut Session, after: Vec<PctLoop>) {
    if after != session.prj.pct_loops {
        _ = session.apply_ops(vec![Op::Typed(TypedOp::set_field(FieldValue::pct_loops(session.prj.pct_loops.clone()), FieldValue::pct_loops(after)))]);
    }
}

/// Sets the field to `after` as one undo step named `command`; an edit still open is committed first.
pub fn step(session: &mut Session, command: &str, before: FieldValue, after: FieldValue) {
    if before == after {
        return;
    }
    // Made from the project's own field, which the commit's fixups do not change: the op fits.
    _ = session.edit_typed(Origin::Editor, command, |_| Ok(vec![TypedOp::set_field(before, after)]));
}

/// Does what the user asked for in the pane.
pub fn process_action(session: &mut Session, plugins: &Plugins, st: &mut ProcessUi, action: Action) {
    let prj = &session.prj;
    let (fluid_now, loops_now) = (prj.fluid.clone(), prj.pct_loops.clone());
    let (mut fluid, mut loops) = (fluid_now.clone(), loops_now.clone());
    match action {
        Action::AddGroup => {
            let used = |t: &str| prj.fluid.groups.iter().any(|g| g.tag == t) || prj.all_tags().iter().any(|x| x == t);
            let tag = (1..).map(|n| format!("-KH{n}")).find(|t| !used(t)).unwrap_or_default();
            fluid.groups.push(DeviceGroup { tag: tag.into(), ..Default::default() });
            step(session, "set_fluid_group", FieldValue::fluid(fluid_now), FieldValue::fluid(fluid));
        }
        Action::RemoveGroup(i) => {
            if i < fluid.groups.len() {
                fluid.groups.remove(i);
                step(session, "delete_fluid_group", FieldValue::fluid(fluid_now), FieldValue::fluid(fluid));
            }
        }
        Action::Synchronize => {
            // Links and function texts of the pages: the command of the plugin.
            let ran = match plugins.command("sync_electro_fluid") {
                Some(command) => session.run_command(plugins, command, Origin::Editor, &serde_json::Map::new()),
                None => Err(tr("The plugin of process engineering is switched off").to_string()),
            };
            st.message = match ran {
                Ok(v) => tr_fmt!("{} links created, {} function texts copied", v["linked"].as_array().map_or(0, Vec::len), v["texts_copied"].as_u64().unwrap_or(0)),
                Err(e) => e,
            };
        }
        Action::AddLoop => {
            let idx = openecraft_core::index::Index::build(prj);
            let shown = process::loops(prj, &idx);
            let next = (1..).map(|n| (100 + n).to_string()).find(|n| !shown.iter().any(|l| &l.name == n)).unwrap_or_default();
            loops.push(PctLoop { name: next, ..Default::default() });
            step(session, "set_pct_loop", FieldValue::pct_loops(loops_now), FieldValue::pct_loops(loops));
        }
        Action::DefineLoop(name) => {
            loops.push(PctLoop { name, ..Default::default() });
            step(session, "set_pct_loop", FieldValue::pct_loops(loops_now), FieldValue::pct_loops(loops));
        }
        Action::RemoveLoop(name) => {
            loops.retain(|l| l.name != name);
            step(session, "delete_pct_loop", FieldValue::pct_loops(loops_now), FieldValue::pct_loops(loops));
        }
    }
}

/// What the pane asks of the app after drawing.
#[derive(Default)]
pub struct ProcessOut {
    /// Show this report.
    pub report: Option<ReportId>,
    /// Select the page (index) and the element.
    pub jump: Option<(usize, u64)>,
}

/// Draws the pane.
pub fn process_pane(session: &mut Session, plugins: &Plugins, st: &mut ProcessUi, ui: &mut egui::Ui) -> ProcessOut {
    let (mut jump, mut report, mut action) = (None, None, None);
    ui.scope(|ui| {
        openecraft_ui::ui_kit::segmented_tabs(
            ui,
            "process_tabs",
            &[
                (Tab::Hoses, tr("Hoses and pipes")),
                (Tab::Groups, tr("Device groups")),
                (Tab::ElectroFluid, tr("Electro-fluid")),
                (Tab::Loops, tr("PCT loops (pre-planning)")),
            ],
            &mut st.tab,
        );
        ui.add_space(6.0);
        match st.tab {
            Tab::Hoses => hoses_tab(session, ui, &mut jump, &mut report),
            Tab::Groups => groups_tab(session, ui, &mut report, &mut action),
            Tab::ElectroFluid => electro_fluid_tab(session, st, ui, &mut jump, &mut report, &mut action),
            Tab::Loops => loops_tab(session, ui, &mut jump, &mut report, &mut action),
        }
    });
    if let Some(a) = action {
        process_action(session, plugins, st, a);
    }
    ProcessOut { report, jump }
}

pub fn hoses_tab(session: &mut Session, ui: &mut egui::Ui, jump: &mut Option<(usize, u64)>, report: &mut Option<ReportId>) {
    let mut fluid = session.prj.fluid.clone();
    openecraft_ui::ui_kit::card(ui, |ui| {
        ui.weak(tr("Wires between the ports of fluid power and P&ID symbols are hoses / pipes: their own nets, numbered with the wire numbering, listed in the hose list."));
        let f = &mut fluid;
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Default medium"));
            let mut m = Some(f.medium);
            egui::ComboBox::from_id_salt("fmedium").selected_text(f.medium.title()).show_ui(ui, |ui| {
                for x in Medium::ALL {
                    ui.selectable_value(&mut m, Some(x), x.title());
                }
            });
            f.medium = m.unwrap_or_default();
            ui.label(tr("Nominal size"));
            ui.add(egui::TextEdit::singleline(&mut f.size).desired_width(70.0));
            ui.label(tr("Colour"));
            ui.add(egui::TextEdit::singleline(&mut f.color).desired_width(50.0));
            ui.label(tr("Number prefix"));
            ui.add(egui::TextEdit::singleline(&mut f.prefix).desired_width(40.0));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Operating pressure"));
            ui.add(egui::DragValue::new(&mut f.pressure).speed(0.5).range(0.0..=1000.0).clamp_existing_to_range(false).suffix(" bar")).on_hover_text(tr("Hoses rated below it are errors; 0 = not checked"));
            ui.label(tr("Cutting allowance per end"));
            ui.add(egui::DragValue::new(&mut f.allowance).speed(1.0).range(-500.0..=500.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Added to both ends of the length for the cut length (insertion depth)"));
        });
        ui.horizontal_wrapped(|ui| {
            for (k, label) in [
                (ReportKind::HoseList, tr("📊 Hose list")),
                (ReportKind::HoseConfiguration, tr("📊 Hose configuration")),
                (ReportKind::TubingList, tr("📊 Tubing / piping list")),
                (ReportKind::FluidNetlist, tr("📊 Fluid netlist")),
            ] {
                if ui.button(label).clicked() {
                    *report = Some(k.into());
                }
            }
        });
    });
    open_fluid(session, fluid);
    ui.add_space(6.0);
    openecraft_ui::ui_kit::card(ui, |ui| {
        openecraft_ui::ui_kit::card_header(ui, tr("Fluid netlist"));
        let nets = fluid::fluid_nets(&session.prj, &session.analysis.open);
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            openecraft_ui::ui_kit::table("fluidnets").num_columns(6).spacing([10.0, 4.0]).show(ui, |ui| {
                openecraft_ui::ui_kit::table_header(ui, &[tr("Net"), tr("Hose no."), tr("Line"), tr("Medium"), tr("Nominal size"), tr("Ports")]);
                for n in &nets {
                    ui.label(&n.net);
                    ui.label(&n.number);
                    ui.label(n.line.title());
                    ui.label(n.medium.title());
                    ui.label(&n.size);
                    let ports: Vec<String> = n.ports.iter().map(|p| format!("{} ({})", p.designation, p.kind.title())).collect();
                    if ui.link(ports.join(", ")).clicked() {
                        *jump = n.ports.first().map(|p| (p.pin.page, session.prj.pages[p.pin.page].symbols[p.pin.sym].id));
                    }
                    ui.end_row();
                }
            });
        });
    });
}

pub fn groups_tab(session: &mut Session, ui: &mut egui::Ui, report: &mut Option<ReportId>, action: &mut Option<Action>) {
    openecraft_ui::ui_kit::toolbar(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if icons::text_button(ui, Icon::Plus, tr("Group")).clicked() {
                *action = Some(Action::AddGroup);
            }
            if icons::text_button(ui, Icon::Report, tr("Fluid device groups")).clicked() {
                *report = Some(ReportKind::FluidDeviceGroups.into());
            }
            ui.weak(tr("Valve terminals, service units and manifolds: their fluid devices in slot order, separated by blanks."));
        });
    });
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        openecraft_ui::ui_kit::table("fluidgroups").num_columns(7).spacing([10.0, 4.0]).show(ui, |ui| {
            openecraft_ui::ui_kit::table_header(ui, &[tr("Group"), tr("Kind"), tr("Description"), tr("Places"), tr("Devices"), tr("Part"), ""]);
            let mut fluid = session.prj.fluid.clone();
            for (i, g) in fluid.groups.iter_mut().enumerate() {
                let mut tag = g.tag.to_string();
                if ui.add(egui::TextEdit::singleline(&mut tag).desired_width(60.0)).changed() {
                    g.tag.set(tag);
                }
                egui::ComboBox::from_id_salt(("gkind", i)).selected_text(g.kind.title()).show_ui(ui, |ui| {
                    for k in GroupKind::ALL {
                        ui.selectable_value(&mut g.kind, k, k.title());
                    }
                });
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut g.description, 160.0));
                ui.add(egui::DragValue::new(&mut g.slots).range(0..=128).clamp_existing_to_range(false)).on_hover_text(tr("0 = not limited"));
                tags_edit(ui, ("gmembers", i), &mut g.members, "-QM1 -QM2", 200.0);
                ui.add(egui::TextEdit::singleline(&mut g.part).desired_width(100.0));
                if icons::button(ui, Icon::Delete, tr("Delete group")).clicked() {
                    *action = Some(Action::RemoveGroup(i));
                }
                ui.end_row();
            }
            open_fluid(session, fluid);
        });
    });
}

pub fn electro_fluid_tab(session: &mut Session, st: &mut ProcessUi, ui: &mut egui::Ui, jump: &mut Option<(usize, u64)>, report: &mut Option<ReportId>, action: &mut Option<Action>) {
    openecraft_ui::ui_kit::toolbar(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if icons::text_button(ui, Icon::Rotate, tr("Synchronize")).on_hover_text(tr("Links solenoid valves with the coil of the same number (-QM3 › -MB3) and copies function texts")).clicked() {
                *action = Some(Action::Synchronize);
            }
            if icons::text_button(ui, Icon::Report, tr("Electro-fluid cross reference")).clicked() {
                *report = Some(ReportKind::ElectroFluid.into());
            }
            if !st.message.is_empty() {
                ui.weak(&st.message);
            }
        });
        ui.weak(tr("Electrical devices that actuate or monitor a fluid device (solenoid coils, position and pressure switches); both schematics show cross references to each other."));
    });
    let idx = openecraft_core::index::Index::build(&session.prj);
    let rows: Vec<(String, String, usize, (usize, u64))> = idx
        .sorted_tags()
        .into_iter()
        .filter_map(|t| {
            let (def, _, loc) = electrofluid::main_of(&session.prj, &idx, t).filter(|(d, _, _)| d.category == Category::Fluid)?;
            Some((t.clone(), tr(def.name).to_string(), electrofluid::solenoids(&def), (loc.page, loc.sym_id)))
        })
        .collect();
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        openecraft_ui::ui_kit::table("electrofluid").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
            openecraft_ui::ui_kit::table_header(ui, &[tr("Fluid device"), tr("Function"), tr("Electrical devices"), tr("Status")]);
            let mut fluid = session.prj.fluid.clone();
            for (tag, function, solenoids, target) in rows {
                if ui.link(&tag).clicked() {
                    *jump = Some(target);
                }
                ui.label(function);
                let mut els = fluid.links.get(tag.as_str()).cloned().unwrap_or_default();
                let before = els.clone();
                tags_edit(ui, ("links", &tag), &mut els, "-MB1", 160.0);
                if els != before {
                    if els.is_empty() {
                        fluid.links.remove(tag.as_str());
                    } else {
                        fluid.links.insert(tag.as_str().into(), els.clone());
                    }
                }
                let missing: Vec<&str> = els.iter().map(|e| e.as_str()).filter(|e| !idx.devices.contains_key(*e)).collect();
                if solenoids > 0 && els.is_empty() {
                    ui.colored_label(crate::style::warning(), tr("Solenoid not linked"));
                } else if !missing.is_empty() {
                    ui.colored_label(crate::style::warning(), tr("Not in the schematic"));
                } else if !els.is_empty() {
                    ui.colored_label(crate::style::ok(), tr("Linked"));
                } else {
                    ui.label("");
                }
                ui.end_row();
            }
            open_fluid(session, fluid);
        });
    });
}

pub fn loops_tab(session: &mut Session, ui: &mut egui::Ui, jump: &mut Option<(usize, u64)>, report: &mut Option<ReportId>, action: &mut Option<Action>) {
    let idx = openecraft_core::index::Index::build(&session.prj);
    let loops = process::loops(&session.prj, &idx);
    openecraft_ui::ui_kit::toolbar(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if icons::text_button(ui, Icon::Plus, tr("Loop")).clicked() {
                *action = Some(Action::AddLoop);
            }
            if icons::text_button(ui, Icon::Report, tr("PCT loop overview")).clicked() {
                *report = Some(ReportKind::PctLoops.into());
            }
            ui.weak(tr("Instruments in the P&ID carry function letters and loop number in their label (TIC 101); their device tag links them with the schematic."));
        });
    });
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        openecraft_ui::ui_kit::table("pctloops").num_columns(8).spacing([10.0, 4.0]).show(ui, |ui| {
            openecraft_ui::ui_kit::table_header(ui, &[tr("PCT loop"), tr("Description"), tr("Range"), tr("Further devices"), tr("Functions"), tr("Devices"), tr("Status"), ""]);
            let mut defined = session.prj.pct_loops.clone();
            for l in &loops {
                match defined.iter().position(|d| d.name == l.name) {
                    Some(i) => {
                        let d = &mut defined[i];
                        ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(60.0));
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut d.description, 200.0));
                        ui.add(egui::TextEdit::singleline(&mut d.range).desired_width(100.0));
                        tags_edit(ui, ("ldevices", i), &mut d.devices, "-KF101", 120.0);
                    }
                    None => {
                        ui.label(&l.name);
                        if ui.button(tr("Add to the pre-planning")).clicked() {
                            *action = Some(Action::DefineLoop(l.name.clone()));
                        }
                        ui.label("");
                        ui.label("");
                    }
                }
                let funcs = l.functions.join(", ");
                if l.target.is_some() && ui.link(&funcs).clicked() {
                    *jump = l.target;
                } else if l.target.is_none() {
                    ui.weak(tr("not in the P&ID"));
                }
                let devices = l.devices.iter().map(|d| if l.missing.contains(d) { format!("{d}?") } else { d.clone() }).collect::<Vec<_>>().join(", ");
                ui.label(devices).on_hover_text(tr("? = not in the schematic yet"));
                ui.colored_label(status_color(l.status), l.status.title());
                if l.defined && icons::button(ui, Icon::Delete, tr("Delete loop")).clicked() {
                    *action = Some(Action::RemoveLoop(l.name.clone()));
                }
                ui.end_row();
            }
            open_loops(session, defined);
        });
    });
}
