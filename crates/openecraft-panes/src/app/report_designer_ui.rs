//! Report designer (roadmap 3.20, PR 2): edits a report definition of the project – its kind of
//! object, filter, rows per element, groups, sorts and columns as formats – with a preview of its
//! first rows, which a job makes beside the window. Every project window has a draft of its own ([`Edit`]).
//! Saving stores the same item `define_report` stores, as one undo step.

use super::edit_copy;
use super::electrical_ui::table_grid;
use crate::jobs::{Ctx, Job};
use crate::session::Session;
use openecraft_analysis::report_def::{self, DerivedRows};
use openecraft_api::builtin::reports;
use openecraft_api::Plugins;
use openecraft_core::analysis::Analysis;
use openecraft_core::ext::ReportSteps;
use openecraft_core::forms::{Aggregate, ReportColumn, ReportDef, ReportRoot, ReportSort};
use openecraft_core::model::Project;
use openecraft_core::table::Table;
use openecraft_i18n::{lang, tr, tr_const, tr_fmt, with_lang, Lang};
use openecraft_ui::icons::{self, Icon};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

/// The rows the preview shows at most, the total row apart.
pub const PREVIEW_ROWS: usize = 50;

/// The seconds without a change after which the preview is made again: typing a format makes no report per key.
const PAUSE: f64 = 0.4;

/// The state of the pane: the definition edited in each project window.
#[derive(Default)]
pub struct ReportDesignerUi {
    edits: HashMap<u32, Edit>,
}

impl ReportDesignerUi {
    /// What is edited in the window `project`, which shows `prj`: its first definition to begin with, else a new one.
    pub fn edit_of(&mut self, project: u32, prj: &Project) -> &mut Edit {
        self.edits.entry(project).or_insert_with(|| {
            let mut edit = Edit::default();
            edit.load(prj, prj.forms.report_defs.first().map(|d| d.name.as_str()).unwrap_or_default());
            edit
        })
    }

    /// Drops the draft of a window that was closed or shows another project now.
    pub fn forget_project(&mut self, project: u32) {
        self.edits.remove(&project);
    }
}

/// A definition being edited.
#[derive(Default)]
pub struct Edit {
    pub draft: ReportDef,
    /// The name of the stored definition the draft replaces; empty for a new one.
    pub from: String,
    /// What the draft began as: without a change it follows the project.
    base: ReportDef,
    /// The stored definition was changed elsewhere since, while the draft has changes of its own.
    outside: bool,
    /// The definition asked for while the draft has changes; empty: a new one.
    ask: Option<String>,
    pub error: Option<String>,
    /// The last preview and what it was made of.
    table: Option<(MadeOf, Result<Preview, String>)>,
    #[allow(clippy::type_complexity)]
    job: Option<(MadeOf, Job<Result<Preview, String>, Arc<DerivedRows>>)>,
    /// The rows of the analysis the last previews read, for a draft with the same root: the analysis is made once for a
    /// state of the project, not for every change of a format.
    derived: Option<(RowsOf, Arc<DerivedRows>)>,
    /// What a preview is wanted of, and since when (the time of the window, seconds).
    wanted: Option<(MadeOf, f64)>,
}

/// What a preview was made of: the draft, the state of the project (`Prj::generation`), the language and whether a
/// plugin had its code step.
#[derive(Clone, PartialEq)]
struct MadeOf {
    draft: ReportDef,
    generation: u64,
    lang: Lang,
    step: bool,
}

/// What the rows of an analysis were made of: the state of the project, the language and the root.
type RowsOf = (u64, Lang, ReportRoot);

impl MadeOf {
    fn rows(&self) -> RowsOf {
        (self.generation, self.lang, self.draft.root.clone())
    }
}

/// The table of a draft cut to [`PREVIEW_ROWS`] and its total row, with the number of rows it has.
struct Preview {
    table: Table,
    rows: usize,
}

impl Edit {
    /// Edits the stored definition `name`, or a new one when there is none.
    pub fn load(&mut self, prj: &Project, name: &str) {
        if let Some((_, job)) = &self.job {
            job.cancel();
        }
        let stored = prj.forms.report_defs.iter().find(|d| !name.is_empty() && d.name == name).cloned();
        let from = stored.as_ref().map(|d| d.name.clone()).unwrap_or_default();
        let draft = stored.unwrap_or_else(|| new_definition(prj));
        // The job stays until it ends, so that only one runs at a time.
        *self = Edit { base: draft.clone(), draft, from, job: self.job.take(), derived: self.derived.take(), ..Edit::default() };
    }

    /// Whether the draft has changes that are not stored.
    pub fn changed(&self) -> bool {
        self.draft != self.base
    }

    /// Edits the definition `name` (empty: a new one), after a question when the draft has changes.
    fn open(&mut self, prj: &Project, name: &str) {
        if self.changed() {
            self.ask = Some(name.to_string());
        } else {
            self.load(prj, name);
        }
    }

    /// Follows the project: undo, another user or an agent may have changed the stored definition. A draft without
    /// changes shows it as it is now, one with changes is kept.
    pub fn follow(&mut self, prj: &Project) {
        let defs = &prj.forms.report_defs;
        if !self.draft.name.is_empty() && (self.from.is_empty() || self.from == self.draft.name) && defs.contains(&self.draft) {
            (self.from, self.base, self.outside) = (self.draft.name.clone(), self.draft.clone(), false);
        } else if self.from.is_empty() {
            self.outside = false;
        } else if let Some(stored) = defs.iter().find(|d| d.name == self.from) {
            if self.changed() {
                self.outside = *stored != self.base;
            } else {
                (self.draft, self.base) = (stored.clone(), stored.clone());
            }
        } else {
            // Gone (undo of its first save, deleted elsewhere): the draft is kept as a new one that is not stored.
            self.from.clear();
            (self.base, self.outside) = (ReportDef::default(), false);
        }
    }

    /// Takes the preview a job has made and has it made again when the draft or the project changed, once neither
    /// did for [`PAUSE`]; one job at a time, the one before is cancelled. `now` is the time of the window. Answers
    /// whether the preview is the one of the draft.
    fn refresh(&mut self, prj: &Project, generation: u64, plugins: &Plugins, ctx: &egui::Context, now: f64) -> bool {
        let step = plugins.report_steps().any(|s| s.name == self.draft.code);
        let of = MadeOf { draft: self.draft.clone(), generation, lang: lang(), step };
        if self.wanted.as_ref().is_none_or(|(wanted, _)| *wanted != of) {
            self.wanted = Some((of.clone(), now));
            if let Some((_, job)) = &self.job {
                job.cancel();
            }
        }
        let done = self.job.as_ref().and_then(|(_, job)| job.take());
        // Also those of a job that was cancelled after it had them.
        if let Some((made_of, job)) = &self.job {
            if let Some(rows) = job.take_partials().pop() {
                self.derived = Some((made_of.rows(), rows));
            }
        }
        if let Some(done) = done {
            if let Some((made_of, _)) = self.job.take().filter(|(_, job)| !job.is_cancelled()) {
                self.table = Some((made_of, done.unwrap_or_else(Err)));
            }
        }
        if self.table.as_ref().is_some_and(|(made_of, _)| *made_of == of) {
            return true;
        }
        if self.job.is_some() {
            return false;
        }
        let wait = self.wanted.as_ref().map_or(0.0, |(_, since)| since + PAUSE - now);
        if self.table.is_some() && wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return false;
        }
        let (prj, def, steps, lang) = (prj.clone(), of.draft.clone(), plugins.report_step_map(), of.lang);
        let known = self.derived.take_if(|(rows_of, _)| *rows_of == of.rows()).map(|(_, rows)| rows);
        self.derived = known.clone().map(|rows| (of.rows(), rows));
        let work = move |c: &Ctx<Arc<DerivedRows>>| with_lang(lang, || preview(&prj, &def, &steps, known, &|rows| c.partial(rows), &|| c.cancelled()));
        self.job = Some((of, Job::start_with(tr("Preview").to_string(), ctx, work)));
        false
    }
}

/// The first rows of the report of `def`, after its code step, as a report page shows it. `known` are the rows of the
/// analysis an earlier preview made for its root; new ones are given to `keep`.
fn preview(prj: &Project, def: &ReportDef, steps: &ReportSteps, known: Option<Arc<DerivedRows>>, keep: &dyn Fn(Arc<DerivedRows>), cancelled: &dyn Fn() -> bool) -> Result<Preview, String> {
    report_def::check(prj, def)?;
    openecraft_core::frame::with_column_offsets(prj, || {
        let needed = known.is_none() && def.root.analysed();
        let an = needed.then(|| openecraft_analysis::builtin_analysis(prj));
        let made = an.as_ref().and_then(|an| DerivedRows::of(prj, an, &def.root)).map(Arc::new);
        if let Some(rows) = &made {
            keep(rows.clone());
        }
        let derived = known.or(made);
        let mut table = report_def::run_until(prj, derived.as_deref(), def, cancelled)?;
        if !def.code.is_empty() && !cancelled() {
            // Without the step the table says so, whatever the analysis.
            let has_step = steps.contains_key(&def.code);
            let an = an.unwrap_or_else(|| if has_step { openecraft_analysis::builtin_analysis(prj) } else { Analysis::default() });
            table = report_def::after_step(prj, &an, def, table, steps)?;
        }
        let rows = table.rows.len().saturating_sub(table.sum_rows);
        if rows > PREVIEW_ROWS {
            table.rows.drain(PREVIEW_ROWS..rows);
            table.targets.drain(PREVIEW_ROWS..rows);
        }
        Ok(Preview { table, rows })
    })
}

/// A new definition: a free name, a list of the pages with their names.
pub fn new_definition(prj: &Project) -> ReportDef {
    let name = (1..).map(|i| format!("report_{i}")).find(|n| !prj.forms.report_defs.iter().any(|d| &d.name == n)).unwrap_or_default();
    ReportDef { name, columns: vec![ReportColumn { header: Cow::Owned(tr("Page").to_string()), format: "page.name".into(), ..ReportColumn::default() }], ..ReportDef::default() }
}

/// Stores the draft in the place of the definition it was loaded from, as `define_report` does.
pub fn save(prj: &mut Project, st: &Edit) -> Result<(), String> {
    reports::check_item(prj, &st.draft)?;
    reports::store_definition(prj, &st.from, st.draft.clone())
}

/// Draws the pane for the window `project`; `view_only`: its project is only viewed here. Gives the page and item of
/// a preview row the user jumps to.
pub fn report_designer_pane(session: &mut Session, st: &mut ReportDesignerUi, plugins: &Plugins, project: u32, view_only: bool, ui: &mut egui::Ui) -> Option<(usize, u64)> {
    let st = st.edit_of(project, &session.prj);
    st.follow(&session.prj);
    let names: Vec<String> = session.prj.forms.report_defs.iter().map(|d| d.name.clone()).filter(|n| !n.is_empty()).collect();
    ui.horizontal_wrapped(|ui| {
        let shown = if st.from.is_empty() { tr("New report definition").to_string() } else { st.from.clone() };
        egui::ComboBox::from_id_salt("report_designer_pick").selected_text(shown).show_ui(ui, |ui| {
            for n in &names {
                if ui.selectable_label(*n == st.from, n.as_str()).clicked() && *n != st.from {
                    st.open(&session.prj, n);
                }
            }
        });
        if icons::text_button(ui, Icon::Plus, tr("New")).clicked() {
            st.open(&session.prj, "");
        }
        let why = |r: egui::Response| if view_only { r.on_disabled_hover_text(tr("Read only")) } else { r };
        let can_save = !view_only && (st.from.is_empty() || st.changed());
        let save_button = ui.add_enabled_ui(can_save, |ui| icons::text_button(ui, Icon::Check, tr("Save"))).inner;
        if why(save_button).on_hover_text(tr("Stores the definition in the project: a report of its name beside the built-in ones")).clicked() {
            st.error = edit_copy(session, "define_report", |prj| save(prj, st)).err();
            if st.error.is_none() {
                (st.from, st.base, st.outside, st.ask) = (st.draft.name.clone(), st.draft.clone(), false, None);
            }
        }
        let can_delete = !view_only && !st.from.is_empty();
        if why(ui.add_enabled_ui(can_delete, |ui| icons::button(ui, Icon::Delete, tr("Delete report definition"))).inner).clicked() {
            match edit_copy(session, "delete_report", |prj| reports::delete_definition(prj, &st.from)) {
                Ok(()) => st.load(&session.prj, ""),
                Err(e) => st.error = Some(e),
            }
        }
    });
    if let Some(name) = st.ask.clone() {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(ui.visuals().warn_fg_color, tr_fmt!("Discard the unsaved changes of {}?", st.draft.name));
            if ui.button(tr("Discard")).clicked() {
                st.load(&session.prj, &name);
            }
            if ui.button(tr("Cancel")).clicked() {
                st.ask = None;
            }
        });
    }
    if st.outside {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(ui.visuals().warn_fg_color, tr("The definition was changed meanwhile: Save replaces that version"));
            if ui.button(tr("Reload")).clicked() {
                let from = st.from.clone();
                st.load(&session.prj, &from);
            }
        });
    }
    if let Some(e) = &st.error {
        ui.colored_label(ui.visuals().error_fg_color, e.as_str());
    }
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("report_designer_scroll")
        .show(ui, |ui| {
            definition_ui(ui, &mut st.draft, plugins);
            ui.separator();
            let now = ui.input(|i| i.time);
            let current = st.refresh(&session.prj, session.prj.generation(), plugins, ui.ctx(), now);
            ui.horizontal(|ui| {
                ui.strong(tr("Preview"));
                if !current {
                    ui.spinner();
                }
            });
            let mut jump = None;
            match st.table.as_ref().map(|(_, made)| made) {
                Some(Ok(p)) => {
                    if p.rows > PREVIEW_ROWS {
                        ui.weak(tr_fmt!("The first {} of {} rows", PREVIEW_ROWS, p.rows));
                    }
                    table_grid(ui, "report_designer_preview", &p.table, &mut jump);
                }
                Some(Err(e)) => {
                    ui.colored_label(ui.visuals().error_fg_color, e.as_str());
                }
                None => {}
            }
            // The table may be of the project before its last change.
            jump.filter(|(page, _)| *page < session.prj.pages.len())
        })
        .inner
}

/// A text field as wide as the pane allows.
fn field(ui: &mut egui::Ui, text: &mut String) -> egui::Response {
    let width = (ui.available_width() - 40.0).clamp(120.0, 320.0);
    ui.add(egui::TextEdit::singleline(text).desired_width(width))
}

fn definition_ui(ui: &mut egui::Ui, d: &mut ReportDef, plugins: &Plugins) {
    egui::Grid::new("report_designer_def").num_columns(2).show(ui, |ui| {
        ui.label(tr("Name"));
        field(ui, &mut d.name);
        ui.end_row();
        ui.label(tr("Title"));
        field(ui, &mut d.title);
        ui.end_row();
        ui.label(tr("A row for"));
        let shown = d.root.title().to_string();
        let combo = egui::ComboBox::from_id_salt("report_designer_root").selected_text(shown).show_ui(ui, |ui| {
            for r in ReportRoot::ALL {
                ui.selectable_value(&mut d.root, r.clone(), r.title());
            }
        });
        // The rows of the analysis have names that no list of the properties shows.
        if let Some(kind) = d.root.derived() {
            combo.response.on_hover_text(kind.names().join(", "));
        }
        ui.end_row();
        ui.label(tr("Filter"));
        field(ui, &mut d.filter).on_hover_text(tr("A format that gives true for the objects listed; empty: all of them"));
        ui.end_row();
        ui.label(tr("A row per element of"));
        field(ui, &mut d.each).on_hover_text(tr("A set of each object, such as connection_points or device_parts; empty: a row per object"));
        ui.end_row();
        ui.label(tr("Total row"));
        ui.checkbox(&mut d.total, "");
        ui.end_row();
        ui.label(tr("Code step"));
        let steps: Vec<(&str, String)> = plugins.report_steps().map(|s| (s.name.as_str(), openecraft_api::params::text(&s.title).to_string())).collect();
        let shown = match steps.iter().find(|(name, _)| *name == d.code) {
            Some((_, title)) => title.clone(),
            None if d.code.is_empty() => tr("(none)").to_string(),
            None => d.code.clone(),
        };
        let combo = egui::ComboBox::from_id_salt("report_designer_code").selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut d.code, String::new(), tr("(none)"));
            for (name, title) in &steps {
                ui.selectable_value(&mut d.code, name.to_string(), title.as_str());
            }
        });
        combo.response.on_hover_text(tr("A step of a plugin that changes the table (list_report_steps); empty: none"));
        ui.end_row();
    });
    ui.separator();
    ui.strong(tr("Groups")).on_hover_text(tr("One format per line: objects equal in all of them share a row"));
    let mut remove = None;
    egui::Grid::new("report_designer_groups").num_columns(2).show(ui, |ui| {
        for (i, g) in d.groups.iter_mut().enumerate() {
            field(ui, g);
            if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        d.groups.remove(i);
    }
    if icons::text_button(ui, Icon::Plus, tr("Group")).clicked() {
        d.groups.push(String::new());
    }
    ui.separator();
    ui.strong(tr("Sort by"));
    let mut remove = None;
    egui::ScrollArea::horizontal().id_salt("report_designer_sorts_scroll").show(ui, |ui| {
        egui::Grid::new("report_designer_sorts").num_columns(3).show(ui, |ui| {
            for (i, s) in d.sorts.iter_mut().enumerate() {
                ui.add(openecraft_ui::ui_kit::text_field(ui, &mut s.format, 220.0));
                ui.checkbox(&mut s.descending, tr("Descending"));
                if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    });
    if let Some(i) = remove {
        d.sorts.remove(i);
    }
    if icons::text_button(ui, Icon::Plus, tr("Sort")).clicked() {
        d.sorts.push(ReportSort::default());
    }
    ui.separator();
    ui.strong(tr("Columns"));
    columns_ui(ui, &mut d.columns);
}

/// The name of an aggregate of a column; none: the first value.
fn aggregate_title(a: Option<&Aggregate>) -> &str {
    a.map_or_else(|| tr("First value"), Aggregate::title)
}

fn columns_ui(ui: &mut egui::Ui, columns: &mut Vec<ReportColumn>) {
    let (mut remove, mut up) = (None, None);
    let grid = |ui: &mut egui::Ui| {
        for h in [tr_const!("Header"), tr_const!("Format"), tr_const!("Width"), tr_const!("Aggregate"), tr_const!("Optional"), tr_const!("Device tags"), tr_const!("Device links")] {
            ui.strong(tr(h));
        }
        ui.label("");
        ui.label("");
        ui.end_row();
        for (i, c) in columns.iter_mut().enumerate() {
            let mut header = c.header.to_string();
            if ui.add(openecraft_ui::ui_kit::text_field(ui, &mut header, 140.0)).changed() {
                c.header = Cow::Owned(header);
            }
            ui.add(egui::TextEdit::singleline(&mut c.format).code_editor().desired_width(220.0));
            ui.add(egui::DragValue::new(&mut c.width).range(0.0..=20.0).clamp_existing_to_range(false).speed(0.1));
            let shown = aggregate_title(c.aggregate.as_ref()).to_string();
            egui::ComboBox::from_id_salt(("report_designer_aggregate", i)).selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut c.aggregate, None, aggregate_title(None));
                for a in Aggregate::ALL {
                    ui.selectable_value(&mut c.aggregate, Some(a.clone()), a.title());
                }
            });
            ui.checkbox(&mut c.optional, "").on_hover_text(tr("Left out when it is empty in every row"));
            ui.checkbox(&mut c.tags, "").on_hover_text(tr("The column holds device tags"));
            ui.checkbox(&mut c.device_links, "").on_hover_text(tr("Each device tag of the column links to its device on a report page"));
            if ui.add_enabled_ui(i > 0, |ui| icons::button(ui, Icon::Previous, tr("Move up"))).inner.clicked() {
                up = Some(i);
            }
            if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    };
    // Wider than a pane at the side of the window.
    egui::ScrollArea::horizontal().id_salt("report_designer_columns_scroll").show(ui, |ui| egui::Grid::new("report_designer_columns").num_columns(9).striped(true).show(ui, grid));
    if let Some(i) = up {
        columns.swap(i - 1, i);
    }
    if let Some(i) = remove {
        columns.remove(i);
    }
    if icons::text_button(ui, Icon::Plus, tr("Column")).clicked() {
        columns.push(ReportColumn::default());
    }
}

#[cfg(test)]
mod tests;
