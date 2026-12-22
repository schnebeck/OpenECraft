//! Import preview (roadmap 3.22): what importing a file of another system into the open
//! project would change, row by row with a tick each (`openecraft_core::interchange`);
//! the ticked rows are applied as one undo step. The file is read once per value of the
//! parameters of the import; when the project changes only the matching is made again,
//! so the preview never shows an older state.

use super::edit_copy;
use crate::session::Session;
use egui::{Color32, RichText};
use openecraft_api::params::text;
use openecraft_api::{Args, Merger};
use openecraft_core::interchange::{self, Action, Incoming, Kind, Proposal, Row, Status};
use openecraft_core::model::integration::{ColumnMap, FieldMap, ImportScheme, Missing};
use openecraft_i18n::{tr, tr_fmt};
use openecraft_ui::icons::{self, Icon};
use std::collections::BTreeSet;

/// How a file is read.
pub enum Reader {
    /// An import of the registry: the records of the file, matched with the devices.
    Merger(Merger),
    /// The PLC hardware of an AutomationML file, imported as a whole (`openecraft_aml::aml`).
    AutomationMl,
}

/// The file being imported and the import that reads it.
pub struct Source {
    pub reader: Reader,
    pub name: String,
    pub bytes: Vec<u8>,
}

impl Source {
    fn params(&self) -> &[openecraft_api::params::Param] {
        match &self.reader {
            Reader::Merger(m) => &m.params,
            Reader::AutomationMl => &[],
        }
    }

    fn title(&self) -> String {
        match &self.reader {
            Reader::Merger(m) => text(&m.title).to_string(),
            Reader::AutomationMl => tr("AutomationML (PLC hardware)").to_string(),
        }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

#[derive(Default)]
pub struct ImportPreviewUi {
    pub open: bool,
    pub source: Option<Source>,
    /// The imports that read the file, to choose from when there are more than one.
    pub mergers: Vec<Merger>,
    /// The values typed for the parameters of the import, one per parameter.
    pub texts: Vec<String>,
    /// The records of the file as the import read them with `read_with`, or why it cannot.
    pub read: Option<Result<Incoming, String>>,
    /// The parameter texts the file was read with.
    pub read_with: Vec<String>,
    /// What the import would change, or why the file cannot be read.
    pub proposal: Option<Result<Proposal, String>>,
    /// History revision the proposal was made at.
    pub rev: u64,
    /// A parameter was committed (ticked, or its field left) since the file was read.
    pub dirty: bool,
    /// The proposal is the first of the file: its rows are ticked as proposed.
    pub fresh: bool,
    /// The rows ticked, by device tag: a tick follows its row when the proposal is made again.
    pub checked: BTreeSet<String>,
    /// Show the rows the import leaves as they are.
    pub show_unchanged: bool,
    /// Only the rows whose tag or ID contains this.
    pub filter: String,
    /// The import scheme of the project the file is read with; empty: none.
    pub scheme: String,
    /// The scheme being edited, shown below the parameters.
    pub draft: Option<ImportScheme>,
}

/// Whether a row can be ticked: it adds, changes or deletes something.
pub fn selectable(r: &Row) -> bool {
    matches!(r.action, Action::Add | Action::Change | Action::Delete) || (r.records_key && matches!(r.action, Action::Unchanged))
}

/// Whether a row is ticked when the file is shown: all that can be, but a deletion.
pub fn ticked_first(r: &Row) -> bool {
    selectable(r) && r.action != Action::Delete
}

pub fn action_title(a: Action) -> &'static str {
    match a {
        Action::Add => tr("New"),
        Action::Change => tr("Changed"),
        Action::Unchanged => tr("Unchanged"),
        Action::Ambiguous => tr("Ambiguous"),
        Action::Missing => tr("Not in the file"),
        Action::Delete => tr("Delete"),
    }
}

pub fn field_title(f: &str) -> &str {
    match f {
        "description" => tr("Description"),
        "part" => tr("Part"),
        "tag" => tr("Device tag"),
        "id" => tr("ID of the other system"),
        f => f,
    }
}

/// What a row of an import is about.
pub fn kind_title(k: Kind) -> &'static str {
    match k {
        Kind::Device => tr("Device"),
        Kind::Part => tr("Part"),
        Kind::Placement => tr("Placement"),
        Kind::Wire => tr("Wire"),
        Kind::Document => tr("Document"),
        Kind::Project => tr("Project"),
        Kind::PlcStation => tr("Station"),
        Kind::PlcNetwork => tr("Bus system"),
        Kind::PlcModule => tr("Module"),
    }
}

fn missing_title(m: Missing) -> &'static str {
    match m {
        Missing::Leave => tr("Leave it"),
        Missing::Mark => tr("List it"),
        Missing::Delete => tr("Propose to delete it"),
    }
}

/// The order of the groups of rows: what the import adds, changes, cannot match, leaves.
fn group(a: Action) -> u8 {
    match a {
        Action::Add => 0,
        Action::Change => 1,
        Action::Delete => 2,
        Action::Ambiguous => 3,
        Action::Missing => 4,
        Action::Unchanged => 5,
    }
}

fn action_color(a: Action) -> Color32 {
    match a {
        Action::Add => crate::style::ok(),
        Action::Change => crate::style::changed(),
        Action::Unchanged => crate::style::neutral(),
        Action::Ambiguous | Action::Missing => crate::style::warning(),
        Action::Delete => crate::style::error(),
    }
}

impl ImportPreviewUi {
    /// Shows the proposal of a file that finished loading.
    pub fn set_file(&mut self, merger: Merger, name: &str, bytes: Vec<u8>) {
        self.set_file_of(vec![merger], name, bytes);
    }

    /// Shows the proposal of a file read by the first of `mergers`; the others can be chosen
    /// instead ([`ImportPreviewUi::choose_merger`]).
    pub fn set_file_of(&mut self, mergers: Vec<Merger>, name: &str, bytes: Vec<u8>) {
        let Some(first) = mergers.first().cloned() else { return };
        self.set_source(Source { reader: Reader::Merger(first), name: name.to_string(), bytes });
        self.mergers = mergers;
    }

    /// Shows what importing an AutomationML file would change in the PLC hardware.
    pub fn set_automationml(&mut self, name: &str, bytes: Vec<u8>) {
        self.set_source(Source { reader: Reader::AutomationMl, name: name.to_string(), bytes });
    }

    /// Reads the file again with the import of the name among those that read it; the
    /// parameters start empty and the rows are ticked as proposed again.
    pub fn choose_merger(&mut self, name: &str) {
        let Some(merger) = self.mergers.iter().find(|m| m.name == name).cloned() else { return };
        let Some(src) = &mut self.source else { return };
        if matches!(&src.reader, Reader::Merger(m) if m.name == name) {
            return;
        }
        src.reader = Reader::Merger(merger);
        self.texts = src.params().iter().map(|_| String::new()).collect();
        self.draft = None;
        self.read = None;
        self.proposal = None;
        self.dirty = true;
        self.fresh = true;
        self.checked.clear();
    }

    /// The name of the import the file is read with, if it is one of the registry.
    pub fn merger_name(&self) -> Option<&str> {
        match &self.source.as_ref()?.reader {
            Reader::Merger(m) => Some(&m.name),
            Reader::AutomationMl => None,
        }
    }

    fn set_source(&mut self, src: Source) {
        self.texts = src.params().iter().map(|_| String::new()).collect();
        self.scheme.clear();
        self.draft = None;
        self.mergers.clear();
        self.source = Some(src);
        self.read = None;
        self.proposal = None;
        self.dirty = true;
        self.fresh = true;
        self.checked.clear();
        self.open = true;
    }

    /// Closes the preview without importing.
    pub fn discard(&mut self) {
        *self = ImportPreviewUi::default();
    }

    /// Reads the file again when a parameter was committed with another value (a plugin's
    /// import may ask its process), and makes the proposal again when the project changed.
    pub fn refresh(&mut self, session: &Session) {
        let Some(src) = &self.source else { return };
        if self.read.is_none() || (self.dirty && self.texts != self.read_with) {
            self.read = Some(match &src.reader {
                Reader::Merger(m) => super::plugins_ui::form_args(&m.params, &self.texts).and_then(|args| (m.run)(&src.bytes, &Args(&args))),
                Reader::AutomationMl => Ok(Incoming::default()),
            });
            self.read_with = self.texts.clone();
            self.proposal = None;
        }
        self.dirty = false;
        if self.rev == session.history.rev && self.proposal.is_some() {
            return;
        }
        let proposal = match &self.read {
            Some(Ok(_)) if matches!(src.reader, Reader::AutomationMl) => openecraft_aml::aml::propose(&session.prj, &src.text()),
            Some(Ok(incoming)) if self.scheme.is_empty() => interchange::propose(&session.prj, incoming),
            Some(Ok(incoming)) => interchange::scheme(&session.prj, &self.scheme).and_then(|s| interchange::propose_with(&session.prj, incoming, Some(s))),
            Some(Err(e)) => Err(e.clone()),
            None => return,
        };
        if let Ok(p) = &proposal {
            if p.whole {
                self.checked = p.rows.iter().filter(|r| selectable(r)).map(|r| r.key.clone()).collect();
            } else if self.fresh {
                self.checked = p.rows.iter().filter(|r| ticked_first(r)).map(|r| r.key.clone()).collect();
            } else {
                let ticks: BTreeSet<&String> = p.rows.iter().filter(|r| selectable(r)).map(|r| &r.key).collect();
                self.checked.retain(|k| ticks.contains(k));
            }
            self.fresh = false;
        }
        self.proposal = Some(proposal);
        self.rev = session.history.rev;
    }

    /// Reads the file with the import scheme of the name (empty: none); the rows are ticked
    /// as proposed again.
    pub fn choose_scheme(&mut self, name: &str) {
        self.scheme = name.to_string();
        self.proposal = None;
        self.fresh = true;
    }

    /// Saves the scheme being edited in the project as one undo step named
    /// `set_import_scheme` and reads the file with it.
    pub fn save_draft(&mut self, session: &mut Session) -> Result<String, String> {
        let Some(draft) = self.draft.clone() else { return Err(tr("There is nothing to save").to_string()) };
        let mut s = draft;
        s.name = s.name.trim().to_string();
        s.fields.retain(|f| !f.from.is_empty());
        let name = s.name.clone();
        edit_copy(session, "set_import_scheme", |prj| interchange::put_scheme(prj, s))?;
        self.choose_scheme(&name);
        Ok(tr_fmt!("Import scheme {} saved", name))
    }

    /// Removes the scheme of the name from the project as one undo step named `remove_import_scheme`.
    pub fn remove_scheme(&mut self, session: &mut Session, name: &str) -> Result<String, String> {
        edit_copy(session, "remove_import_scheme", |prj| if interchange::remove_scheme(prj, name) { Ok(()) } else { Err(tr_fmt!("No import scheme named {}", name)) })?;
        if self.scheme == name {
            self.choose_scheme("");
        }
        self.draft = None;
        Ok(tr_fmt!("Import scheme {} removed", name))
    }

    /// Starts editing the chosen scheme, or a new one with the columns of the file.
    pub fn edit_scheme(&mut self, session: &Session) {
        let found = interchange::scheme(&session.prj, &self.scheme).ok().cloned();
        let new = || {
            let fields = interchange::DEVICE_FIELDS.iter().map(|f| FieldMap { field: f.to_string(), from: ColumnMap::default() }).collect();
            ImportScheme { name: tr("New scheme").to_string(), fields, ..Default::default() }
        };
        let mut s = found.unwrap_or_else(new);
        for f in interchange::DEVICE_FIELDS {
            if !s.fields.iter().any(|m| m.field == f) {
                s.fields.push(FieldMap { field: f.to_string(), from: ColumnMap::default() });
            }
        }
        self.draft = Some(s);
    }

    /// The columns of the file read, for the choices of the scheme editor.
    pub fn file_columns(&self) -> Vec<String> {
        match &self.read {
            Some(Ok(incoming)) if !self.whole() => interchange::file_columns(incoming),
            _ => Vec::new(),
        }
    }

    /// The file is imported as a whole (no ticks, no import scheme).
    pub fn whole(&self) -> bool {
        self.source.as_ref().is_some_and(|s| matches!(s.reader, Reader::AutomationMl))
    }

    /// Applies the ticked rows as one undo step named `import_into` (a file imported as a
    /// whole: all of it as one step named after its import); gives the message.
    pub fn apply(&mut self, session: &mut Session) -> Result<String, String> {
        let (Some(src), Some(Ok(p))) = (&self.source, &self.proposal) else { return Err(tr("There is nothing to import").to_string()) };
        if self.dirty || self.texts != self.read_with || self.rev != session.history.rev {
            return Err(tr("The project changed meanwhile; check the preview again").to_string());
        }
        if p.whole {
            if !p.changes_anything() {
                return Err(tr("The file changes nothing").to_string());
            }
            let text = src.text();
            let name = src.name.clone();
            edit_copy(session, "import_automationml", |prj| openecraft_aml::aml::import(prj, &text).map(|_| ()))?;
            self.checked.clear();
            return Ok(tr_fmt!("PLC hardware of {} imported", name));
        }
        let chosen = p.only(&self.checked);
        if !chosen.changes_anything() {
            return Err(tr("Tick the rows to import").to_string());
        }
        edit_copy(session, "import_into", |prj| {
            interchange::apply(prj, &chosen);
            Ok(())
        })?;
        let msg = tr_fmt!("{} of {} records of {} imported", chosen.rows.len(), p.rows.len(), src.name);
        self.checked.clear();
        Ok(msg)
    }
}

/// What the pane asks of the app after drawing.
#[derive(Default, Debug, PartialEq)]
pub struct ImportPreviewOut {
    pub notice: Option<String>,
    /// Ask for a file to import.
    pub open_file: bool,
    pub errors: Vec<String>,
}

/// Draws the pane.
#[allow(clippy::too_many_lines)]
pub fn import_preview_pane(session: &mut Session, st: &mut ImportPreviewUi, ui: &mut egui::Ui) -> ImportPreviewOut {
    st.refresh(session);
    let mut out = ImportPreviewOut::default();
    let mut apply = false;
    let mut discard = false;
    let mut chosen = None;
    openecraft_ui::ui_kit::toolbar(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if icons::text_button(ui, Icon::FolderOpen, tr("File…")).clicked() {
                out.open_file = true;
            }
            if let Some(src) = &st.source {
                ui.label(RichText::new(&src.name).strong());
                if st.mergers.len() > 1 {
                    chosen = merger_choice(ui, &st.mergers, st.merger_name(), src.title());
                } else {
                    ui.weak(src.title());
                }
            }
        });
    });
    if let Some(name) = chosen {
        st.choose_merger(&name);
        st.refresh(session);
    }
    let Some(src) = &st.source else {
        ui.weak(tr("Choose a file of another system, e.g. a device list, to see what importing it into the open project would change."));
        return out;
    };
    let file_name = src.name.clone();
    let whole = st.whole();
    let params = src.params().to_vec();
    if !params.is_empty() || !whole {
        openecraft_ui::ui_kit::card(ui, |ui| {
            for (p, t) in params.iter().zip(st.texts.iter_mut()) {
                if super::plugins_ui::param_row(ui, p, t) {
                    st.dirty = true;
                }
            }
            if !whole {
                scheme_bar(session, st, ui, &mut out);
            }
        });
        ui.add_space(6.0);
    }
    egui::Panel::bottom("import_preview_footer").frame(egui::Frame::NONE).show(ui, |ui| {
        ui.add_space(4.0);
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let n = st.checked.len();
                apply = if whole {
                    ui.add_enabled(n > 0, egui::Button::new(tr_fmt!("Import all ({})", n))).on_hover_text(tr("Imports the file into the open project as one step that can be undone")).clicked()
                } else {
                    ui.add_enabled(n > 0, egui::Button::new(tr_fmt!("Import selected ({})", n)))
                        .on_hover_text(tr("Imports the ticked rows into the open project as one step that can be undone"))
                        .clicked()
                };
                discard = ui.button(tr("Discard")).clicked();
            });
        });
    });
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| match &st.proposal {
        None => {}
        Some(Err(e)) => {
            ui.colored_label(crate::style::error(), tr_fmt!("{} cannot be read: {}", file_name, e));
        }
        Some(Ok(p)) => {
            openecraft_ui::ui_kit::card(ui, |ui| {
                ui.label(tr_fmt!(
                    "System {}: {} new, {} changed, {} unchanged, {} ambiguous",
                    p.system,
                    p.count(Action::Add),
                    p.count(Action::Change),
                    p.count(Action::Unchanged),
                    p.count(Action::Ambiguous)
                ));
                if !p.columns.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for c in p.columns.iter().filter(|c| c.status != Status::Ignored) {
                            let (color, hover) = match c.status {
                                Status::Found => (crate::style::ok(), tr("Found in the file").to_string()),
                                Status::Invalid => (crate::style::error(), tr_fmt!("The conversion cannot be applied, the column is not imported: {}", c.error)),
                                _ => (crate::style::warning(), tr("The file has no column of this name").to_string()),
                            };
                            ui.label(RichText::new(tr_fmt!("{} from {}", field_title(&c.field), c.column)).color(color)).on_hover_text(hover);
                        }
                    });
                    let ignored: Vec<&str> = p.columns.iter().filter(|c| c.status == Status::Ignored).map(|c| c.column.as_str()).collect();
                    if !ignored.is_empty() {
                        ui.weak(tr_fmt!("Columns not imported: {}", ignored.join(", ")));
                    }
                }
                if p.count(Action::Missing) + p.count(Action::Delete) > 0 {
                    ui.label(tr_fmt!("{} devices of the system are no longer in the file", p.count(Action::Missing) + p.count(Action::Delete)));
                }
                if !p.ignored.is_empty() {
                    ui.weak(tr_fmt!("Columns not imported: {}", p.ignored.iter().cloned().collect::<Vec<_>>().join(", ")));
                }
                for note in &p.left_out {
                    ui.weak(tr_fmt!("Not imported: {}", note));
                }
                for note in &p.notes {
                    ui.weak(note);
                }
                if p.whole {
                    ui.weak(tr("The file is imported as a whole: the rows show what changes."));
                }
                ui.horizontal_wrapped(|ui| {
                    if !p.whole && ui.small_button(tr("All")).clicked() {
                        st.checked = p.rows.iter().filter(|r| selectable(r)).map(|r| r.key.clone()).collect();
                    }
                    if !p.whole && ui.small_button(tr("None")).clicked() {
                        st.checked.clear();
                    }
                    ui.checkbox(&mut st.show_unchanged, tr("Show unchanged"));
                    ui.add(egui::TextEdit::singleline(&mut st.filter).hint_text(tr("Filter")).desired_width(160.0));
                });
                let filter = st.filter.trim().to_lowercase();
                let mut rows: Vec<&Row> = p
                    .rows
                    .iter()
                    .filter(|r| st.show_unchanged || r.action != Action::Unchanged || r.records_key)
                    .filter(|r| filter.is_empty() || r.key.to_lowercase().contains(&filter) || r.foreign.to_lowercase().contains(&filter))
                    .collect();
                // Grouped by what happens to them, in the order of the file within a group.
                rows.sort_by_key(|r| group(r.action));
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    egui::Grid::new("import_preview_rows").striped(true).num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                        for h in ["", tr("Status"), tr("Object"), tr("Changes")] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for r in rows {
                            let mut on = st.checked.contains(&r.key);
                            if ui.add_enabled(selectable(r) && !p.whole, egui::Checkbox::without_text(&mut on)).changed() {
                                if on {
                                    st.checked.insert(r.key.clone());
                                } else {
                                    st.checked.remove(&r.key);
                                }
                            }
                            ui.label(RichText::new(action_title(r.action)).color(action_color(r.action)));
                            let key = if p.whole { format!("{} {}", kind_title(r.kind), r.key) } else { r.key.clone() };
                            ui.label(key).on_hover_text(if r.foreign.is_empty() { String::new() } else { tr_fmt!("ID {}", r.foreign) });
                            ui.vertical(|ui| {
                                for c in &r.changes {
                                    let old = if c.old.is_empty() { "-" } else { c.old.as_str() };
                                    ui.label(tr_fmt!("{}: {} becomes {}", field_title(&c.field), old, c.new));
                                }
                                if !r.reason.is_empty() {
                                    ui.weak(&r.reason);
                                } else if r.records_key {
                                    ui.weak(tr_fmt!("Remembers the ID {}", r.foreign));
                                }
                            });
                            ui.end_row();
                        }
                    });
                });
            });
        }
    });
    if apply {
        match st.apply(session) {
            Ok(msg) => out.notice = Some(msg),
            Err(e) => out.errors.push(e),
        }
    }
    if discard {
        st.discard();
    }
    out
}

/// The choice among the imports that read the file; gives the name of the one chosen.
fn merger_choice(ui: &mut egui::Ui, mergers: &[Merger], current: Option<&str>, shown: String) -> Option<String> {
    let mut chosen = None;
    ui.label(tr("Read with"));
    egui::ComboBox::from_id_salt("import_merger").selected_text(shown).show_ui(ui, |ui| {
        for m in mergers {
            if ui.selectable_label(current == Some(m.name.as_str()), text(&m.title).to_string()).clicked() {
                chosen = Some(m.name.clone());
            }
        }
    })
    .response
    .on_hover_text(tr("More than one import reads files of this kind: choose the one that fits the file"));
    chosen
}

/// The choice of the import scheme and its editor; saves and removals go to `out`.
fn scheme_bar(session: &mut Session, st: &mut ImportPreviewUi, ui: &mut egui::Ui, out: &mut ImportPreviewOut) {
    let mut chosen = None;
    let mut edit = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Import scheme"));
        let shown = if st.scheme.is_empty() { tr("(none: columns tag, id, description, part)").to_string() } else { st.scheme.clone() };
        egui::ComboBox::from_id_salt("import_scheme").selected_text(shown).width(220.0).show_ui(ui, |ui| {
            if ui.selectable_label(st.scheme.is_empty(), tr("(none: columns tag, id, description, part)")).clicked() {
                chosen = Some(String::new());
            }
            for s in &session.prj.integration.import_schemes {
                if ui.selectable_label(st.scheme == s.name, &s.name).clicked() {
                    chosen = Some(s.name.clone());
                }
            }
        });
        let label = if st.scheme.is_empty() { tr("New scheme…") } else { tr("Edit scheme…") };
        edit = st.draft.is_none() && ui.button(label).on_hover_text(tr("Which columns of the file hold the device tag, the ID and the fields, and what happens to devices the file no longer names")).clicked();
    });
    let chose = chosen.is_some();
    if let Some(name) = chosen {
        st.choose_scheme(&name);
        st.draft = None;
    }
    if edit {
        st.edit_scheme(session);
    }
    let columns = st.file_columns();
    let mut save = false;
    let mut remove = None;
    if let Some(draft) = &mut st.draft {
        match scheme_editor(ui, draft, &columns, session.prj.integration.import_schemes.iter().any(|s| s.name == draft.name)) {
            Some(SchemeClick::Save) => save = true,
            Some(SchemeClick::Remove) => remove = Some(draft.name.clone()),
            Some(SchemeClick::Close) => st.draft = None,
            None => {}
        }
    }
    if save {
        match st.save_draft(session) {
            Ok(msg) => {
                st.draft = None;
                out.notice = Some(msg);
            }
            Err(e) => out.errors.push(e),
        }
    }
    let removed = remove.is_some();
    if let Some(name) = remove {
        match st.remove_scheme(session, &name) {
            Ok(msg) => out.notice = Some(msg),
            Err(e) => out.errors.push(e),
        }
    }
    if chose || save || removed {
        st.refresh(session);
    }
}

/// A click of the scheme editor.
#[derive(Clone, Copy, Debug, PartialEq)]
enum SchemeClick {
    Save,
    Remove,
    Close,
}

/// A column of the file chosen for `c`, and its conversion.
fn column_row(ui: &mut egui::Ui, id: &str, title: &str, c: &mut ColumnMap, columns: &[String]) {
    ui.label(title);
    let shown = if c.is_empty() { tr("(none)").to_string() } else { c.column.clone() };
    egui::ComboBox::from_id_salt(("scheme_column", id)).selected_text(shown).width(160.0).show_ui(ui, |ui| {
        if ui.selectable_label(c.is_empty(), tr("(none)")).clicked() {
            c.column.clear();
        }
        for col in columns {
            if ui.selectable_label(c.column == *col, col).clicked() {
                c.column = col.clone();
            }
        }
    });
    ui.add(egui::TextEdit::singleline(&mut c.convert).hint_text(tr("Conversion, e.g. upper(trim(value))")).desired_width(220.0).font(egui::TextStyle::Monospace))
        .on_hover_text(tr("An expression of the format language over value, the text of the column, e.g. \"-\" & upper(value); empty: the text as it is"));
    if let Err(e) = interchange::Conversion::parse(&c.convert) {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    ui.end_row();
}

/// The editor of an import scheme; `stored`: the project has a scheme of its name.
fn scheme_editor(ui: &mut egui::Ui, s: &mut ImportScheme, columns: &[String], stored: bool) -> Option<SchemeClick> {
    let mut click = None;
    openecraft_ui::ui_kit::hairline(ui);
    egui::ScrollArea::horizontal().id_salt("import_scheme_editor_scroll").auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new("import_scheme_editor").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
            ui.label(tr("Name"));
            ui.add(openecraft_ui::ui_kit::text_field(ui, &mut s.name, 160.0));
            ui.end_row();
            ui.label(tr("System"));
            ui.add(egui::TextEdit::singleline(&mut s.system).hint_text(tr("e.g. erp; empty: as the import says")).desired_width(160.0));
            ui.end_row();
            column_row(ui, "tag", field_title("tag"), &mut s.key, columns);
            column_row(ui, "id", field_title("id"), &mut s.id, columns);
            for f in &mut s.fields {
                let title = field_title(&f.field).to_string();
                column_row(ui, &f.field.clone(), &title, &mut f.from, columns);
            }
            ui.label(tr("Device of the system not in the file"));
            egui::ComboBox::from_id_salt("scheme_missing").selected_text(missing_title(s.missing)).show_ui(ui, |ui| {
                for m in [Missing::Leave, Missing::Mark, Missing::Delete] {
                    ui.selectable_value(&mut s.missing, m, missing_title(m));
                }
            });
            ui.end_row();
        });
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("Save scheme")).clicked() {
            click = Some(SchemeClick::Save);
        }
        if stored && ui.button(tr("Delete scheme")).clicked() {
            click = Some(SchemeClick::Remove);
        }
        if ui.button(tr("Close")).clicked() {
            click = Some(SchemeClick::Close);
        }
    });
    click
}

#[cfg(test)]
mod tests;
