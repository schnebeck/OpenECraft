//! Cables window (cable list with type, cores, part and usage) and the wire
//! numbering window.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::edit_copy;
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::engine::{self, FieldValue, Op, TypedOp};
use openecraft_core::model::*;
use openecraft_core::{ops, parts::{self, PartsDb}, structure, wirenum};

/// Example format of the wire numbering (a format, not a text to translate).
pub const FORMAT_HINT: &str = "{page}.{column}.{n}";

pub fn cable_tag_input(ui:&mut egui::Ui,cable:&Cable)->Option<String> {
    let key=ui.make_persistent_id(("cable_tag",cable.id,cable.tag.as_str()));
    let mut text=ui.data(|data|data.get_temp::<String>(key)).unwrap_or_else(||cable.tag.clone());
    let response=ui.add_sized([240.,ui.spacing().interact_size.y],egui::TextEdit::singleline(&mut text).id(key).font(egui::TextStyle::Monospace))
        .on_hover_text(tr("Cable tag, e.g. -W20"));
    if (response.has_focus() || response.lost_focus()) && ui.input(|input|input.key_pressed(egui::Key::Escape)) {
        ui.data_mut(|data|data.remove_temp::<String>(key));response.surrender_focus();return None
    }
    if response.lost_focus() || response.has_focus() && ui.input(|input|input.key_pressed(egui::Key::Enter)) {
        ui.data_mut(|data|data.remove_temp::<String>(key));response.surrender_focus();
        return (text.trim()!=cable.tag).then(||text.trim().to_string())
    }
    if response.has_focus() {ui.data_mut(|data|data.insert_temp(key,text));}
    None
}

/// What the pane asks of the app after drawing.
#[derive(Default)]
pub struct CablesOut {
    /// Reason a cable could not be renamed.
    pub errors: Vec<String>,
    /// Show the cable overview report.
    pub overview: bool,
}

/// A click of the pane: one undo step each.
pub enum Step {
    /// A new cable in the structure given.
    Add(String),
    /// Removes the cable of the row and the id.
    Remove(usize, u64),
    /// Gives the cable of the id the tag.
    Rename(u64, String),
    /// Gives the cable of the row and the id the part (and its type, cores and cross-section).
    Pick(usize, u64, Box<Part>),
}

/// Draws the pane; `parts_db` offers the cable parts.
pub fn cables_pane(session: &mut Session, parts_db: &PartsDb, ui: &mut egui::Ui) -> CablesOut {
    let mut out = CablesOut::default();
    let mut steps = Vec::new();
    let mut used: std::collections::HashMap<String, std::collections::BTreeSet<String>> = Default::default();
    for w in session.prj.pages.iter().flat_map(|pg| pg.wires.iter()).filter(|w| !w.cable.is_empty()) {
        used.entry(w.cable.clone()).or_default().insert(w.core.clone());
    }
    let mut bus_links: std::collections::HashMap<String, usize> = Default::default();
    for l in session.prj.plc.connections.iter().filter(|l| !l.cable.is_empty()) {
        *bus_links.entry(l.cable.to_string()).or_default() += 1;
    }
    let structure = structure::page_structure(&session.prj.pages[session.page]);
    let mut cables = session.prj.cables.clone();
    ui.scope(|ui| {
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Plus, tr("New cable")).on_hover_text(tr("In the structure of the current page")).clicked() {
                    steps.push(Step::Add(structure.clone()));
                }
                if icons::text_button(ui, Icon::Report, tr("Cable overview")).clicked() {
                    out.overview = true;
                }
                ui.weak(tr("Assign wires: select them in the schematic › Assign to cable."));
            });
        });
        let prj = &session.prj;
        let cable_parts = parts::group_choices(&prj.parts, Some(parts_db), "Cables");
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            openecraft_ui::ui_kit::table("cables").num_columns(10).spacing([8.0, 4.0]).show(ui, |ui| {
                openecraft_ui::ui_kit::table_header(ui, &[tr("Cable"), tr("Type"), tr("Bus"), tr("Cores"), tr("Cross-section"), tr("Length"), tr("Part"), tr("Description"), tr("Used"), ""]);
                for (i, c) in cables.iter_mut().enumerate() {
                    if let Some(tag) = cable_tag_input(ui, c) {
                        steps.push(Step::Rename(c.id, tag));
                    }
                    ui.add_sized([120.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut c.cable_type));
                    egui::ComboBox::from_id_salt(("cablebus", i)).width(90.0).selected_text(c.bus.map(|b| b.title()).unwrap_or("–")).show_ui(ui, |ui| {
                        ui.selectable_value(&mut c.bus, None, "–").on_hover_text(tr("Ordinary cable"));
                        for b in openecraft_core::plc_hw::BusKind::ALL {
                            ui.selectable_value(&mut c.bus, Some(b), b.title());
                        }
                    });
                    ui.add_sized([140.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut c.cores)).on_hover_text(tr("Core designations separated by blanks"));
                    ui.add_sized([70.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut c.cross_section));
                    ui.add(egui::DragValue::new(&mut c.length).speed(0.5).range(0.0..=100000.0).clamp_existing_to_range(false).suffix(" m"));
                    ui.horizontal(|ui| {
                        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut c.part, 120.0));
                        ui.menu_button("…", |ui| {
                            for p in &cable_parts {
                                if ui.button(format!("{}  {}", p.number, p.description)).clicked() {
                                    steps.push(Step::Pick(i, c.id, Box::new(Part::clone(p))));
                                }
                            }
                            if cable_parts.is_empty() {
                                ui.weak(tr("No parts of the product group Cables in the parts database."));
                            }
                        });
                    });
                    ui.add_sized([160.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut c.description));
                    let links = bus_links.get(&c.tag).copied().unwrap_or(0);
                    if links > 0 {
                        ui.label(tr_fmt!("{} bus connections", links));
                    } else {
                        let n = used.get(&c.tag).map(|s| s.len()).unwrap_or(0);
                        ui.label(format!("{n}/{}", c.core_list().len()));
                    }
                    if icons::button(ui, Icon::Delete, tr("Delete cable (its wires are removed from it)")).clicked() {
                        steps.push(Step::Remove(i, c.id));
                    }
                    ui.end_row();
                }
            });
            if cables.is_empty() {
                ui.weak(tr("No cables defined."));
            }
        });
    });
    if let Err(error) = open_cables(session, cables) {
        out.errors.push(error);
    }
    for step in steps {
        if let Err(error) = cables_step(session, parts_db, step) {
            out.errors.push(error);
        }
    }
    out
}

/// The cables `after` (the project's in the same order, edited) instead of the project's, as an edit that stays
/// open while the user types: one undo step at the commit after the gesture. A part typed in moves the function
/// references of the cable's old part along. Rows are paired by place: old files may repeat cable ids.
pub fn open_cables(session: &mut Session, after: Vec<Cable>) -> Result<(), String> {
    let prj: &Project = &session.prj;
    if Cable::same_list(&after, &prj.cables) {
        return Ok(());
    }
    let parts: Vec<(String, String, String)> = prj.cables.iter().zip(&after)
        .filter(|(c, now)| now.part != c.part)
        .map(|(c, now)| (c.tag.clone(), c.part.clone(), now.part.clone()))
        .collect();
    // Made from the project's own fields: the ops fit.
    let ops = if parts.is_empty() {
        vec![TypedOp::set_field(FieldValue::cables(prj.cables.clone()), FieldValue::cables(after))]
    } else {
        let mut next = prj.clone();
        next.cables = after;
        for (tag, old, new) in parts {
            ops::retarget_cable_part_references(&mut next, &tag, &old, &new);
        }
        engine::diff(prj, &next)
    };
    session.apply_ops(ops.into_iter().map(Op::Typed).collect()).map_err(|e| e.to_string())
}

/// Runs the click `step` as one undo step; a rename refused gives the reason and changes nothing.
pub fn cables_step(session: &mut Session, parts_db: &PartsDb, step: Step) -> Result<(), String> {
    // The row clicked, unless the cables changed since: then the cable of the id.
    let row = |prj: &Project, i: usize, id: u64| prj.cables.get(i).is_some_and(|c| c.id == id).then_some(i).or_else(|| prj.cables.iter().position(|c| c.id == id));
    match step {
        Step::Add(structure) => edit_copy(session, "add_cable", |prj| {
            ops::add_cable(prj, &structure);
            Ok(())
        }),
        Step::Remove(i, id) => edit_copy(session, "remove_cable", |prj| {
            if let Some(i) = row(prj, i, id) {
                ops::remove_cable(prj, i);
            }
            Ok(())
        }),
        Step::Rename(id, tag) => edit_copy(session, "rename_cable", |prj| ops::rename_project_cable(prj, id, &tag).map(|_| ())),
        Step::Pick(i, id, part) => edit_copy(session, "apply_cable_part", |prj| {
            if let Some(i) = row(prj, i, id) {
                ops::apply_project_cable_part(prj, i, &part);
                parts::ensure_in_project(prj, parts_db, &part.number);
            }
            Ok(())
        }),
    }
}

/// The numbering settings `after` instead of the project's, as an edit that stays open while the user types or
/// drags: one undo step at the commit after the gesture.
pub fn open_numbering(session: &mut Session, after: WireNumbering) -> Result<(), String> {
    if after == session.prj.wire_numbering {
        return Ok(());
    }
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::wire_numbering(session.prj.wire_numbering.clone()), FieldValue::wire_numbering(after));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// Numbers the wires by the command `renumber_wires` of the wiring plugin, as one undo step after an edit still
/// open. Gives how many connections or wires were numbered.
pub fn number_wires(session: &mut Session, plugins: &Plugins, overwrite: bool) -> Result<usize, String> {
    let answer = super::plugins_ui::run_named(session, plugins, "renumber_wires", serde_json::json!({ "overwrite_fixed": overwrite }))?;
    Ok(answer["renumbered"].as_u64().unwrap_or(0) as usize)
}

/// Removes the wire numbers (with `include_fixed` those set by hand too) as one undo step. Gives how many wires lost
/// theirs. No command of the plugin removes them: like the settings, a step of the pane.
pub fn remove_numbers(session: &mut Session, include_fixed: bool) -> Result<usize, String> {
    let mut n = 0;
    edit_copy(session, "remove_wire_numbers", |prj| {
        n = wirenum::clear(prj, include_fixed);
        Ok(())
    })?;
    Ok(n)
}
