//! Table editing window: devices, connections and terminals in a table with a filter,
//! cells edited in place, fill / find and replace for the filtered rows and the CSV
//! round trip through a spreadsheet.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::edit_copy;
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::tables::{self, TableKind};
use egui::RichText;
use std::collections::HashMap;

pub struct TablesUi {
    pub open: bool,
    pub kind: TableKind,
    pub filter: String,
    /// Cells being edited: (row key, column) → text.
    pub buffer: HashMap<(String, usize), String>,
    pub column: usize,
    pub find: String,
    pub replace: String,
    /// Unit of the quantity columns of defined properties, by property key.
    pub units: tables::ViewUnits,
}

impl Default for TablesUi {
    fn default() -> Self {
        TablesUi { open: false, kind: TableKind::Devices, filter: String::new(), buffer: HashMap::new(), column: 0, find: String::new(), replace: String::new(), units: tables::ViewUnits::new() }
    }
}

pub enum Action {
    Export,
    ExportXlsx,
    Import,
    Jump(usize, u64),
}

/// A change of the pane, collected while drawing and run by [`tables_step`] after it: one undo step each.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// The cell of the row with the key and of the column gets the text (a line break written as `\n`).
    Set(String, usize, String),
    /// Finds the text in the column of the rows and replaces it; with no text to find the column is filled.
    Replace { rows: Vec<tables::Row>, column: usize, find: String, replace: String },
}

impl TablesUi {
    /// Shows a kind of rows (from a navigator), filtered.
    pub fn show(&mut self, kind: TableKind, filter: &str) {
        if self.kind != kind {
            self.buffer.clear();
        }
        self.kind = kind;
        self.filter = filter.to_string();
    }
}

/// What the pane asks of the app after drawing.
#[derive(Default, Debug, PartialEq)]
pub struct TablesOut {
    /// Messages about changed cells and problems.
    pub notices: Vec<String>,
    /// The table as CSV to save (file name, text).
    pub csv: Option<(String, String)>,
    /// The table as a workbook to save (file name, bytes).
    pub xlsx: Option<(String, Vec<u8>)>,
    /// Ask for a file to import into this table.
    pub import: Option<TableKind>,
    /// Select the item (page, id).
    pub jump: Option<(usize, u64)>,
}

pub fn tables_pane(session: &mut Session, st: &mut TablesUi, ui: &mut egui::Ui) -> TablesOut {
    let kind = st.kind;
    let all = {
        let values = session.values();
        tables::rows_with(&session.prj, &|o, k| values.get(o, k), &session.analysis.netlist, &session.analysis.open, kind, &st.units)
    };
    let (rows, filter_error) = tables::filter_rows(&session.prj, kind, &all, &st.filter).map_or_else(|e| (Vec::new(), Some(e)), |rows| (rows, None));
    let columns = kind.columns();
    let prop_columns = tables::property_columns(&session.prj, kind, &st.units);
    let total = columns.len() + prop_columns.len();
    let name_of = |c: usize| -> String { columns.get(c).map_or_else(|| prop_columns[c - columns.len()].name.clone(), |col| tr(col.name).to_string()) };
    let column_editable = |c: usize| columns.get(c).map_or_else(|| prop_columns.get(c - columns.len()).is_some_and(|p| p.editable), |col| col.editable);
    let editable: Vec<usize> = (0..total).filter(|&c| column_editable(c)).collect();
    if !editable.contains(&st.column) {
        st.column = editable[0];
    }
    let mut actions: Vec<Action> = Vec::new();
    let mut fill = None;
    let mut steps: Vec<Step> = Vec::new();
    ui.scope(|ui| {
        let tabs: Vec<(TableKind, &str)> = TableKind::ALL.iter().map(|&k| (k, k.title())).collect();
        let prev = st.kind;
        openecraft_ui::ui_kit::segmented_tabs(ui, "tables_tabs", &tabs, &mut st.kind);
        if st.kind != prev {
            st.buffer.clear();
        }
        ui.add_space(4.0);
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Filter"));
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.filter, 140.0));
                filter_error.iter().for_each(|e| drop(ui.colored_label(crate::style::error(), e)));
                ui.label(tr_fmt!("{} of {} rows", rows.len(), all.len()));
                ui.separator();
                if ui.button(tr("Export CSV…")).clicked() {
                    actions.push(Action::Export);
                }
                if ui.button(tr("Export Excel…")).clicked() {
                    actions.push(Action::ExportXlsx);
                }
                if ui.button(tr("Import CSV / Excel…")).on_hover_text(tr("Changed cells of a CSV or Excel file exported here (rows by their key)")).clicked() {
                    actions.push(Action::Import);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Column"));
                egui::ComboBox::from_id_salt("tblcol").selected_text(name_of(st.column)).show_ui(ui, |ui| {
                    for &c in &editable {
                        ui.selectable_value(&mut st.column, c, name_of(c));
                    }
                });
                ui.label(tr("Find"));
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.find, 110.0));
                ui.label(tr("Replace with"));
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut st.replace, 110.0));
                if ui.add_enabled(!st.find.is_empty(), egui::Button::new(tr("Replace"))).on_hover_text(tr("In the filtered rows")).clicked() {
                    fill = Some(false);
                }
                if ui.button(tr("Fill")).on_hover_text(tr("Sets the column of all filtered rows to the replacement")).clicked() {
                    fill = Some(true);
                }
            });
        });
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new(("tbl", kind.key())).striped(true).num_columns(total + 1).spacing([8.0, 3.0]).show(ui, |ui| {
                ui.label("");
                for c in columns {
                    ui.label(RichText::new(tr(c.name)).strong());
                }
                for c in &prop_columns {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&c.name).strong());
                        if c.units.len() > 1 {
                            egui::ComboBox::from_id_salt(("tbl_unit", &c.key)).selected_text(&c.unit).width(60.0).show_ui(ui, |ui| {
                                for u in &c.units {
                                    if ui.selectable_label(c.unit == *u, *u).clicked() {
                                        st.units.insert(c.key.clone(), u.to_string());
                                    }
                                }
                            });
                        }
                    });
                }
                ui.end_row();
                for r in &rows {
                    match r.target {
                        Some((page, id)) => {
                            if icons::button(ui, Icon::Next, tr("Show in the schematic")).clicked() {
                                actions.push(Action::Jump(page, id));
                            }
                        }
                        None => {
                            ui.label("");
                        }
                    }
                    for (c, cell) in r.cells.iter().enumerate() {
                        if !column_editable(c) || r.locked {
                            ui.label(cell.replace('\n', " "));
                            continue;
                        }
                        let id = (r.key.clone(), c);
                        let mut text = st.buffer.get(&id).cloned().unwrap_or_else(|| cell.replace('\n', "\\n"));
                        let width = if c == 0 { 90.0 } else { 130.0 };
                        let resp = ui.add(egui::TextEdit::singleline(&mut text).desired_width(width));
                        if resp.changed() {
                            st.buffer.insert(id.clone(), text.clone());
                        }
                        if resp.lost_focus() {
                            if let Some(t) = st.buffer.remove(&id) {
                                if t != cell.replace('\n', "\\n") {
                                    steps.push(Step::Set(r.key.clone(), c, t));
                                }
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        });
        ui.weak(tr("Rows on released pages cannot be changed. A line break in a text is written as \\n."));
    });
    let mut out = TablesOut::default();
    let mut problems: Vec<String> = Vec::new();
    if let Some(fill) = fill {
        let rows = rows.iter().map(|r| (*r).clone()).filter(|r| !r.locked).collect();
        steps.push(Step::Replace { rows, column: st.column, find: if fill { String::new() } else { st.find.clone() }, replace: st.replace.clone() });
    }
    run_steps(session, &st.units, kind, steps, &mut out, &mut problems);
    for a in actions {
        match a {
            Action::Export => out.csv = Some((format!("{}.csv", kind.key()), tables::to_csv(&session.prj, kind, &all))),
            Action::ExportXlsx => {
                let rows = openecraft_core::xlsx::rows_of_csv(&tables::to_csv(&session.prj, kind, &all));
                out.xlsx = Some((format!("{}.xlsx", kind.key()), openecraft_core::xlsx::write(&[(kind.title().to_string(), rows)])));
            }
            Action::Import => out.import = Some(kind),
            Action::Jump(page, id) => out.jump = Some((page, id)),
        }
    }
    if let Some(p) = problems.first() {
        out.notices.push(if problems.len() > 1 { tr_fmt!("{} (and {} more)", p, problems.len() - 1) } else { p.clone() });
    }
    out
}

/// Runs the steps collected while drawing; a refused one is a problem to show.
fn run_steps(session: &mut Session, units: &tables::ViewUnits, kind: TableKind, steps: Vec<Step>, out: &mut TablesOut, problems: &mut Vec<String>) {
    for step in steps {
        let replace = matches!(step, Step::Replace { .. });
        match tables_step(session, kind, units, step) {
            Ok((n, p)) => {
                problems.extend(p);
                if replace {
                    out.notices.push(tr_fmt!("{} cells changed", n));
                }
            }
            Err(e) => problems.push(e),
        }
    }
}

/// Runs the change `step` of the table `kind` (quantities in `units`) as one undo step, an edit still open committed
/// first. Gives the number of changed cells and the problems of single rows. A cell refused, or of a row that is not
/// there any more, changes nothing and makes no step; so does a replace that changes no cell.
pub fn tables_step(session: &mut Session, kind: TableKind, units: &tables::ViewUnits, step: Step) -> Result<(usize, Vec<String>), String> {
    let open = session.analysis.open.clone();
    let mut done = (0, Vec::new());
    match step {
        Step::Set(key, column, value) => edit_copy(session, "set_table_cell", |prj| {
            done.0 = usize::from(tables::set_cell(prj, &open, kind, &key, column, &value, units)?);
            Ok(())
        })?,
        Step::Replace { rows, column, find, replace } => edit_copy(session, "replace_in_table", |prj| {
            let (n, problems, _) = tables::replace(prj, &open, kind, &rows, column, &find, &replace, units);
            done = (n, problems);
            Ok(())
        })?,
    }
    Ok(done)
}

/// Applies the CSV file `text` to the table `kind` it was exported from (`tables::apply_csv`) as one undo step named
/// `import_table`, from the analysis as it is now. Gives the number of changed cells and the problems of single rows.
/// A file that is refused as a whole (empty, no key column) changes nothing and makes no step.
pub fn import_csv(session: &mut Session, plugins: &Plugins, kind: TableKind, text: &str) -> Result<(usize, Vec<String>), String> {
    session.analysis_now(plugins);
    let (netlist, open) = (session.analysis.netlist.clone(), session.analysis.open.clone());
    let mut done = (0, Vec::new());
    edit_copy(session, "import_table", |prj| {
        done = tables::apply_csv(prj, &netlist, &open, kind, text)?;
        Ok(())
    })?;
    Ok(done)
}
