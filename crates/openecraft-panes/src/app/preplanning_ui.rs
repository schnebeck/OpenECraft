//! Pre-planning window: the segment tree with the planned power, the selected
//! segment with its structure and planned devices (state against the schematic),
//! templates, page generation from page macros and the CSV / Excel exchange.

use openecraft_ui::icons::{self, Icon};
use super::typed_text::typed_text;
use crate::session::Session;
use egui::{Color32, RichText};
use openecraft_api::Plugins;
use openecraft_core::engine::{self, FieldValue, Op, Origin, TypedOp};
use openecraft_core::index::Index;
use openecraft_core::macros::{MacroKind, MacroLibrary};
use openecraft_core::model::Project;
use openecraft_core::preplanning::{self as pp, Preplanning, State};
use openecraft_i18n::{tr, tr_fmt};
use serde_json::{json, Value};

#[derive(Default)]
pub struct PreplanningUi {
    pub open: bool,
    pub selected: Option<u64>,
    pub template: String,
    pub message: String,
}

pub fn state_color(s: State) -> Color32 {
    match s {
        State::Planned => crate::style::neutral(),
        State::Engineered => crate::style::ok(),
        State::PartDiffers => crate::style::warning(),
        State::Gone => crate::style::error(),
    }
}

/// What the pane asks of the app after drawing.
#[derive(Default)]
pub struct PreplanningOut {
    /// Ask for a CSV / Excel file to import.
    pub import: bool,
    /// File name, filter and content to save.
    pub export: Option<(String, (&'static str, &'static str), Vec<u8>)>,
}

/// What the user did in the pane, done after drawing as one undo step each.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Adds a segment below the segment (id; `None`: at the top level).
    AddSegment(Option<u64>),
    /// Removes the segment with everything below it.
    RemoveSegment(u64),
    /// Adds a planned device to the segment.
    AddDevice(u64),
    /// Removes the planned device (segment, row).
    RemoveDevice(u64, usize),
    /// Adds the devices of the template (name) to the segment.
    ApplyTemplate(u64, String),
    /// Saves the devices of the segment as the template (name).
    SaveTemplate(u64, String),
    /// Generates the pages of the segment and below (`None`: of all segments).
    Generate(Option<u64>),
}

/// Draws the pane; `macros` are the page macros generated pages come from.
pub fn preplanning_pane(session: &mut Session, plugins: &Plugins, st: &mut PreplanningUi, macros: &MacroLibrary, ui: &mut egui::Ui) -> PreplanningOut {
    let mut out = PreplanningOut::default();
    let mut export = None;
    let mut actions = Vec::new();
    let mut pre = session.prj.preplanning.clone();
    let mut edited = Edited::default();
    ui.scope(|ui| {
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Plus, tr("Segment")).on_hover_text(tr("At the top level")).clicked() {
                    actions.push(Action::AddSegment(None));
                }
                let sel = st.selected.filter(|id| pp::segment(&session.prj, *id).is_some());
                if ui.add_enabled_ui(sel.is_some(), |ui| icons::text_button(ui, Icon::Plus, tr("Sub-segment"))).inner.clicked() {
                    actions.extend(sel.map(|p| Action::AddSegment(Some(p))));
                }
                if ui.add_enabled_ui(sel.is_some(), |ui| icons::text_button(ui, Icon::Delete, tr("Remove segment"))).inner.on_hover_text(tr("With everything below it")).clicked() {
                    actions.extend(sel.map(Action::RemoveSegment));
                }
                ui.separator();
                out.import = ui.button(tr("Import CSV / Excel…")).clicked();
                if ui.button(tr("Export CSV…")).clicked() {
                    export = Some(false);
                }
                if ui.button(tr("Export Excel…")).clicked() {
                    export = Some(true);
                }
                if ui.button(tr("Generate pages")).on_hover_text(tr("A schematic page per planned device with a page macro that is not in the schematic yet (selected segment, otherwise all)")).clicked() {
                    actions.push(Action::Generate(sel));
                }
            });
            if !st.message.is_empty() {
                ui.weak(&st.message);
            }
        });
        egui::Panel::left("preplanning_tree").resizable(true).default_size(220.0).min_size(140.0).frame(egui::Frame::NONE.inner_margin(egui::Margin { right: 6, ..Default::default() })).show(ui, |ui| {
            openecraft_ui::ui_kit::card(ui, |ui| preplanning_tree(session, st, ui));
        });
        egui::CentralPanel::default().frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 6, ..Default::default() })).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("pp_detail").auto_shrink([false, false]).show(ui, |ui| {
                preplanning_segment(session, st, macros, &mut pre, &mut edited, &mut actions, ui);
            });
        });
    });
    match export {
        Some(true) => {
            let bytes = openecraft_core::xlsx::write(&[("Preplanning".into(), pp::sheet(&session.prj))]);
            out.export = Some(("preplanning.xlsx".into(), ("Excel", "xlsx"), bytes));
        }
        Some(false) => out.export = Some(("preplanning.csv".into(), ("CSV", "csv"), pp::csv(&session.prj).into_bytes())),
        None => {}
    }
    edited.apply(session, st, pre);
    for a in actions {
        preplanning_action(session, plugins, st, macros, a);
    }
    out
}

/// What the fields of the pane did in a frame: told by the widgets, not by comparing the
/// pre-planning (a power that is no number never equals itself).
#[derive(Default)]
pub struct Edited {
    /// A field changed its value.
    pub changed: bool,
    /// A field was left (another one took the focus, or a choice was made): the edit is done.
    pub done: bool,
}

impl Edited {
    /// Notes a text field of [`typed_text`]; gives its typed text when it changed.
    fn text(&mut self, (r, typed): (egui::Response, Option<String>)) -> Option<String> {
        self.changed |= typed.is_some();
        self.done |= r.lost_focus();
        typed
    }

    /// Notes another widget; `done`: its change is done at once.
    fn widget(&mut self, r: &egui::Response, done: bool) {
        self.changed |= r.changed();
        self.done |= r.lost_focus() || (done && r.changed());
    }

    /// Opens the edit `after` when a field changed and commits it when a field was left, so that
    /// tabbing from one field to the next makes one undo step per field.
    pub fn apply(self, session: &mut Session, st: &mut PreplanningUi, after: Preplanning) {
        if self.changed {
            open_edit(session, st, after);
        }
        if self.done && session.has_open_ops() {
            session.commit(true);
        }
    }
}

/// The pre-planning `after` instead of the project's, as an edit that stays open while the user
/// types or drags: one undo step at the commit after the gesture.
pub fn open_edit(session: &mut Session, st: &mut PreplanningUi, after: Preplanning) {
    if after != session.prj.preplanning {
        let op = TypedOp::set_field(FieldValue::preplanning(session.prj.preplanning.clone()), FieldValue::preplanning(after));
        if let Err(e) = session.apply_ops(vec![Op::Typed(op)]) {
            st.message = e.to_string();
        }
    }
}

/// Refuses a segment whose id another segment has too (an old file): what names it by id would reach the first.
fn exact(prj: &Project, id: u64) -> Result<(), String> {
    let n = prj.preplanning.segments.iter().filter(|s| s.id == id).count();
    if n == 0 {
        return Err(tr("Unknown segment").into());
    }
    if id == 0 || n > 1 {
        // By its name: the path of a segment whose id is repeated (or 0, the top level) follows the wrong parents.
        return Err(tr_fmt!("Segment {} shares its id with another segment and cannot be changed here", pp::segment(prj, id).map_or("", |s| s.name.as_str())));
    }
    Ok(())
}

/// The path the commands of the plugin name the segment by; refused when another segment has the same one.
fn path_of(prj: &Project, id: u64) -> Result<String, String> {
    exact(prj, id)?;
    let path = pp::path(prj, id);
    // The plugin trims the path it is given: a name with outer blanks may name another segment, or none.
    if openecraft_api::builtin::preplanning::find(prj, &path) != Ok(id) || prj.preplanning.segments.iter().filter(|s| pp::path(prj, s.id) == path).count() > 1 {
        return Err(tr_fmt!("There are several segments {}: rename one of them", path));
    }
    Ok(path)
}

/// Runs the command `name` of the pre-planning plugin as one undo step.
fn command(session: &mut Session, plugins: &Plugins, name: &str, args: Value) -> Result<Value, String> {
    if plugins.command(name).is_none() {
        return Err(tr("The pre-planning plugin is switched off").into());
    }
    super::plugins_ui::run_named(session, plugins, name, args)
}

/// Changes a copy of the project by `f` and applies the difference as one undo step named `command`
/// (for what no command of the plugin does: it needs the page macros or a file).
fn edit<R>(session: &mut Session, command: &str, f: impl FnOnce(&mut Project) -> Result<R, String>) -> Result<R, String> {
    let mut answer = None;
    session.edit_typed(Origin::Editor, command, |prj| {
        let mut next = Project::clone(prj);
        answer = Some(f(&mut next)?);
        Ok(engine::diff(prj, &next))
    })?;
    Ok(answer.expect("a step that succeeded has run its build"))
}

/// Does what the user asked for in the pane and shows its message or why it was refused.
pub fn preplanning_action(session: &mut Session, plugins: &Plugins, st: &mut PreplanningUi, macros: &MacroLibrary, action: Action) {
    let done = match action {
        Action::AddSegment(parent) => add_segment(session, plugins, parent).map(|id| {
            st.selected = Some(id);
            String::new()
        }),
        Action::RemoveSegment(id) => path_of(&session.prj, id).and_then(|path| command(session, plugins, "remove_segment", json!({ "segment": path }))).map(|_| {
            st.selected = None;
            String::new()
        }),
        Action::AddDevice(id) => path_of(&session.prj, id).and_then(|path| {
            let devices = pp::segment(&session.prj, id).map(|s| s.devices.clone()).unwrap_or_default();
            let tag = (1..).map(|n| format!("-M{n}")).find(|t| !devices.iter().any(|d| &d.tag == t)).unwrap_or_default();
            command(session, plugins, "plan_device", json!({ "segment": path, "tag": tag })).map(|_| String::new())
        }),
        Action::RemoveDevice(id, row) => path_of(&session.prj, id).and_then(|path| {
            let devices = pp::segment(&session.prj, id).map(|s| s.devices.clone()).unwrap_or_default();
            let tag = devices.get(row).map(|d| d.tag.clone()).ok_or_else(|| tr_fmt!("No planned device {}", row + 1))?;
            if devices.iter().filter(|d| d.tag == tag).count() > 1 {
                return Err(tr_fmt!("There are several planned devices {} in the segment: change the tag of one of them", tag));
            }
            command(session, plugins, "remove_planned_device", json!({ "segment": path, "tag": tag })).map(|_| String::new())
        }),
        Action::ApplyTemplate(id, name) => path_of(&session.prj, id)
            .and_then(|path| command(session, plugins, "apply_segment_template", json!({ "segment": path, "template": name })))
            .map(|v| tr_fmt!("{} devices added", v["added"].as_u64().unwrap_or(0))),
        Action::SaveTemplate(id, name) => path_of(&session.prj, id).and_then(|path| command(session, plugins, "save_segment_template", json!({ "segment": path, "name": name }))).map(|_| String::new()),
        Action::Generate(root) => generate(session, macros, root),
    };
    st.message = done.unwrap_or_else(|e| e);
}

/// Adds a segment below `parent` (`None`: at the top level) with the first free name; gives its id.
fn add_segment(session: &mut Session, plugins: &Plugins, parent: Option<u64>) -> Result<u64, String> {
    let prj = &session.prj;
    let mut args = json!({});
    if let Some(p) = parent {
        args["parent"] = path_of(prj, p)?.into();
    }
    let parent = parent.unwrap_or(0);
    let taken = |n: &str| prj.preplanning.segments.iter().any(|s| s.parent == parent && s.name == n);
    let name = (1..).map(|n| tr_fmt!("Segment {}", n)).find(|n| !taken(n)).unwrap_or_default();
    args["name"] = name.clone().into();
    command(session, plugins, "add_segment", args)?;
    // The command refuses a name the parent has already: the new segment is the one of that name.
    session.prj.preplanning.segments.iter().find(|s| s.parent == parent && s.name == name).map(|s| s.id).ok_or_else(|| tr("Unknown segment").into())
}

/// Generates the pages of the segment `root` (`None`: of all segments) as one undo step; gives the message.
fn generate(session: &mut Session, macros: &MacroLibrary, root: Option<u64>) -> Result<String, String> {
    if let Some(id) = root {
        exact(&session.prj, id)?;
    }
    let (pages, missing) = edit(session, "generate_preplanning_pages", |prj| {
        let mut roots: Vec<u64> = match root {
            Some(id) => vec![id],
            None => prj.preplanning.segments.iter().filter(|s| s.parent == 0).map(|s| s.id).collect(),
        };
        roots.sort_unstable();
        roots.dedup();
        let (mut pages, mut missing) = (Vec::new(), Vec::new());
        for r in roots {
            let (p, m) = pp::generate(prj, r, macros);
            pages.extend(p);
            missing.extend(m.into_iter().filter(|m| !missing.contains(m)).collect::<Vec<_>>());
        }
        Ok((pages, missing))
    })?;
    Ok(if missing.is_empty() {
        tr_fmt!("{} pages generated", pages.len())
    } else {
        tr_fmt!("{} pages generated; page macros not found: {}", pages.len(), missing.join(", "))
    })
}

pub fn preplanning_tree(session: &Session, st: &mut PreplanningUi, ui: &mut egui::Ui) {
    openecraft_ui::ui_kit::card_header(ui, tr("Segments"));
    egui::ScrollArea::vertical().id_salt("pp_tree").auto_shrink([false, false]).show(ui, |ui| {
        let rows: Vec<(usize, u64, String, f32, usize)> =
            pp::tree(&session.prj).into_iter().map(|(d, s)| (d, s.id, s.name.clone(), pp::power(&session.prj, s.id), s.devices.len())).collect();
        if rows.is_empty() {
            ui.weak(tr("No segments yet: add one, or import a CSV / Excel file."));
        }
        for (depth, id, name, power, n) in rows {
            ui.horizontal(|ui| {
                ui.add_space(16.0 * depth as f32);
                let text = if power > 0.0 { format!("{name}   ({n} · {power:.1} kW)") } else { format!("{name}   ({n})") };
                if ui.selectable_label(st.selected == Some(id), text).clicked() {
                    st.selected = Some(id);
                }
            });
        }
    });
}

/// A text as the project holds it: trimmed.
fn trimmed(t: &str) -> String {
    t.trim().to_string()
}

/// A function or location as the project holds it: trimmed, without its sign.
fn unsigned(t: &str) -> String {
    t.trim().trim_start_matches(['=', '+']).to_string()
}

/// Draws the selected segment into `pre`, the pre-planning as edited; buttons add to `actions`.
pub fn preplanning_segment(session: &Session, st: &mut PreplanningUi, macros: &MacroLibrary, pre: &mut Preplanning, edited: &mut Edited, actions: &mut Vec<Action>, ui: &mut egui::Ui) {
    let Some(id) = st.selected.filter(|id| pp::segment(&session.prj, *id).is_some()) else {
        ui.weak(tr("Select a segment."));
        return;
    };
    let prj = &session.prj;
    let idx = Index::build(prj);
    let page_macros: Vec<String> = macros.macros.iter().filter(|m| m.kind == MacroKind::Page).map(|m| m.name.clone()).collect();
    let tags: Vec<(String, State)> = pp::segment(prj, id)
        .map(|s| {
            s.devices
                .iter()
                .map(|d| {
                    let t = pp::full_tag(prj, id, d);
                    let st = pp::state(prj, &idx, &t, d);
                    (t, st)
                })
                .collect()
        })
        .unwrap_or_default();
    let (inh_f, inh_l) = pp::structure(prj, id);
    let templates: Vec<String> = prj.preplanning.templates.iter().map(|t| t.name.clone()).collect();
    let editable = exact(prj, id);
    // Outside of what is greyed out, so the reason stays legible.
    if let Err(e) = &editable {
        ui.colored_label(crate::style::warning(), e);
    }
    let Some(s) = pre.segments.iter_mut().find(|s| s.id == id) else { return };
    ui.add_enabled_ui(editable.is_ok(), |ui| {
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header(ui, &pp::path(prj, id));
            egui::Grid::new("pp_seg").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tr("Name"));
                if let Some(t) = edited.text(typed_text(ui, ("pp_name", id), &s.name, trimmed, "", 200.0)) {
                    let t = trimmed(&t);
                    if !t.is_empty() && !t.contains(pp::PATH_SEP) {
                        s.name = t;
                    }
                }
                ui.end_row();
                ui.label(tr("Description"));
                if let Some(t) = edited.text(typed_text(ui, ("pp_description", id), &s.description, trimmed, "", 200.0)) {
                    s.description = trimmed(&t);
                }
                ui.end_row();
                ui.label(tr("Function (=)"));
                if let Some(t) = edited.text(typed_text(ui, ("pp_function", id), &s.function, unsigned, &inh_f, 200.0)) {
                    s.function = unsigned(&t);
                }
                ui.end_row();
                ui.label(tr("Location (+)"));
                if let Some(t) = edited.text(typed_text(ui, ("pp_location", id), &s.location, unsigned, &inh_l, 200.0)) {
                    s.location = unsigned(&t);
                }
                ui.end_row();
                ui.label(tr("Level of detail"));
                ui.label(s.level.to_string());
                ui.end_row();
            });
        });
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            egui::ScrollArea::horizontal().id_salt("pp_devices").auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("pp_dev").striped(true).num_columns(11).spacing([6.0, 3.0]).show(ui, |ui| {
                    for h in [tr("Planning object"), tr("Level of detail"), tr("Tag"), tr("Kind"), tr("Description"), tr("kW"), tr("Voltage"), tr("Part"), tr("Page macro"), tr("State"), ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (i, d) in s.devices.iter_mut().enumerate() {
                        ui.label(pp::kind_title(d.object));
                        ui.label(d.level.to_string());
                        for (key, field, width) in [("tag", &mut d.tag, 60.0), ("kind", &mut d.kind, 70.0), ("description", &mut d.description, 120.0)] {
                            if let Some(t) = edited.text(typed_text(ui, ("pp_device", id, i, key), field, trimmed, "", width)) {
                                *field = trimmed(&t);
                            }
                        }
                        // A power that is no number shows as 0 and is kept until the user sets one.
                        let mut power = if d.power.is_finite() { d.power } else { 0.0 };
                        let r = ui.add(egui::DragValue::new(&mut power).speed(0.1).range(0.0..=100000.0).clamp_existing_to_range(false));
                        if r.changed() {
                            d.power = power;
                        }
                        edited.widget(&r, false);
                        for (key, field, width) in [("voltage", &mut d.voltage, 55.0), ("part", &mut d.part, 90.0)] {
                            if let Some(t) = edited.text(typed_text(ui, ("pp_device", id, i, key), field, trimmed, "", width)) {
                                *field = trimmed(&t);
                            }
                        }
                        egui::ComboBox::from_id_salt(("pp_macro", id, i)).width(110.0).selected_text(d.macro_name.as_str()).show_ui(ui, |ui| {
                            edited.widget(&ui.selectable_value(&mut d.macro_name, String::new(), "–"), true);
                            for m in &page_macros {
                                edited.widget(&ui.selectable_value(&mut d.macro_name, m.clone(), m), true);
                            }
                        });
                        match tags.get(i) {
                            Some((t, st)) => ui.label(RichText::new(st.title()).color(state_color(*st))).on_hover_text(t),
                            None => ui.label(""),
                        };
                        if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                            actions.push(Action::RemoveDevice(id, i));
                        }
                        ui.end_row();
                    }
                });
            });
            if icons::text_button(ui, Icon::Plus, tr("Device")).clicked() {
                actions.push(Action::AddDevice(id));
            }
        });
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Template"));
                egui::ComboBox::from_id_salt("pp_template").selected_text(st.template.as_str()).show_ui(ui, |ui| {
                    for t in &templates {
                        ui.selectable_value(&mut st.template, t.clone(), t);
                    }
                });
                if ui.add_enabled(templates.contains(&st.template), egui::Button::new(tr("Apply"))).clicked() {
                    actions.push(Action::ApplyTemplate(id, st.template.clone()));
                }
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.template, 120.0).hint_text(tr("name")));
                if ui.add_enabled(!st.template.trim().is_empty(), egui::Button::new(tr("Save as template"))).clicked() {
                    actions.push(Action::SaveTemplate(id, st.template.clone()));
                }
            });
        });
    });
}

/// Imports the rows of a CSV / Excel file as one undo step; gives the segments created, devices added and updated.
pub fn import(session: &mut Session, rows: &[Vec<String>]) -> Result<(usize, usize, usize), String> {
    edit(session, "import_preplanning", |prj| pp::import_rows(prj, rows))
}
