//! The format dialog: the format of a block property as text or as the list of its
//! elements (`format_lang::Elements`), checked with its estimated steps as it changes.

use egui::RichText;
use openecraft_core::block_format::{self, Checked, SetSizes};
use openecraft_core::format_lang::{functions, print, ElementKind, Elements, Form, Kind, List};
use openecraft_core::model::Project;
use openecraft_core::properties::{ObjectClass, PropDef};
use openecraft_i18n::{lang, tr, tr_fmt, Lang};
use openecraft_ui::icons::{self, Icon};

/// What the dialog saves to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A definition of the project, by key.
    Definition(String),
    /// The definition being edited in the property database (saved with it), by the
    /// generation of that draft.
    PropertyDraft(u64),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Text,
    Elements,
}

/// What a check depends on: the text, the committed state of the project, the class and
/// kinds of the definition and the language of its messages.
pub type CheckedFor = (String, u64, ObjectClass, Vec<ObjectClass>, Lang);

pub struct Draft {
    pub target: Target,
    /// The project of the definition (`App::current` when the dialog was opened).
    pub project: u32,
    /// The text of the format when the dialog was opened.
    pub opened: String,
    pub text: String,
    pub tab: Tab,
    /// The check of a text, made again only when what it depends on changes.
    pub checked: Option<(CheckedFor, Checked)>,
    /// The sizes of the sets for the estimate, by the committed state they were taken at:
    /// they scan the whole project.
    pub sizes: Option<(u64, SetSizes)>,
    /// The element whose fields are being typed: list, place, name and text.
    pub editing: Option<(List, usize, String, String)>,
    pub error: Option<String>,
}

impl Draft {
    pub fn new(target: Target, project: u32, text: &str) -> Draft {
        Draft { target, project, opened: text.into(), text: text.into(), tab: Tab::default(), checked: None, sizes: None, editing: None, error: None }
    }

    pub fn checked(&mut self, prj: &Project, state: u64, def: &PropDef) -> &Checked {
        let key = (self.text.clone(), state, def.class, def.kinds.clone(), lang());
        if self.checked.as_ref().is_none_or(|(k, _)| *k != key) {
            if self.sizes.is_none_or(|(at, _)| at != state) {
                self.sizes = Some((state, SetSizes::of(prj)));
            }
            let sizes = self.sizes.map(|(_, s)| s).unwrap_or_default();
            self.checked = Some((key, block_format::check_def_with(prj, def, &self.text, &sizes)));
        }
        &self.checked.as_ref().expect("checked above").1
    }

    /// Whether closing the dialog would lose something typed.
    pub fn unsaved(&self) -> bool {
        self.text != self.opened || self.editing.is_some()
    }

    /// Takes the format as it is stored now (after an undo, a command, another user): with
    /// nothing typed the dialog follows it; else gives whether it is no longer the one the
    /// dialog was opened with, which a save refuses.
    pub fn follow(&mut self, stored: &str) -> bool {
        if stored == self.opened {
            return false;
        }
        if self.unsaved() {
            return true;
        }
        (self.opened, self.text) = (stored.into(), stored.into());
        false
    }
}

/// An edit of the Elements tab.
pub enum RowEdit {
    /// The typed name and text of a row.
    Set(List, usize, String, String),
    /// A property picked for a row.
    Pick(usize, String),
    Move(List, usize, usize),
    Remove(List, usize),
    /// A new row at the end: its list, name (of a variable) and text.
    Insert(List, String, String),
    /// A property picked as a new part at the end.
    AddProperty(String),
}

/// Applies the edits of a frame of the Elements tab in turn: a typed text first (it moves
/// no row), the rest only if it is taken.
pub fn apply_all(draft: &mut Draft, mut edits: Vec<RowEdit>) {
    edits.sort_by_key(|e| !matches!(e, RowEdit::Set(..)));
    for edit in edits {
        if !apply(draft, edit) {
            break;
        }
    }
}

/// Applies an edit of the Elements tab to the text of the draft, or gives its message;
/// whether it was taken. A typed row stays in its fields only until an edit succeeds: its
/// place may change.
pub fn apply(draft: &mut Draft, edit: RowEdit) -> bool {
    if let RowEdit::Pick(_, key) | RowEdit::AddProperty(key) = &edit {
        if !representable(key) {
            draft.error = Some(tr_fmt!("The key {} cannot be written in a format.", key));
            return false;
        }
    }
    let result = if draft.text.trim().is_empty() {
        match edit {
            RowEdit::Insert(List::Items, _, text) | RowEdit::AddProperty(text) => Ok(text),
            _ => return false,
        }
    } else {
        Elements::of(&draft.text).and_then(|mut els| {
            match edit {
                RowEdit::Set(List::Lets, i, name, text) => els.set_let(i, &name, &text),
                RowEdit::Set(List::Items, i, _, text) | RowEdit::Pick(i, text) => els.set(i, &text),
                RowEdit::Move(list, from, to) => els.move_to(list, from, to),
                RowEdit::Remove(list, i) => els.remove(list, i),
                RowEdit::Insert(List::Lets, name, text) => els.insert_let(els.lets().len(), &name, &text),
                RowEdit::Insert(List::Items, _, text) | RowEdit::AddProperty(text) => els.insert(els.items().len(), &text),
            }
            .map(|()| els.text())
        })
    };
    match result {
        Ok(text) => {
            (draft.text, draft.editing, draft.error) = (text, None, None);
            true
        }
        Err(e) => {
            draft.error = Some(e.message);
            false
        }
    }
}

/// Whether a picked key reads as itself in a format: a single path written as the key.
pub fn representable(key: &str) -> bool {
    block_format::parse(key).is_ok_and(|e| matches!(e.kind, Kind::Path(_)) && print(&e) == key)
}

/// The definitions a format can be given: the project's own with a single value.
pub fn formattable(prj: &Project) -> impl Iterator<Item = &PropDef> {
    prj.property_db.properties.iter().filter(|d| !d.builtin && d.indices == 0)
}

pub fn text_tab(ui: &mut egui::Ui, draft: &mut Draft) {
    let edit = egui::TextEdit::multiline(&mut draft.text).code_editor().desired_width(f32::INFINITY).desired_rows(10);
    if ui.add(edit).changed() {
        draft.error = None;
        draft.editing = None;
    }
}

pub fn kind_title(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::Variable => tr("Variable"),
        ElementKind::Path => tr("Property"),
        ElementKind::Text => tr("Text"),
        ElementKind::Function => tr("Function"),
        ElementKind::Condition => tr("Condition"),
        ElementKind::Separator => tr("Separator text"),
        ElementKind::Expression => tr("Expression"),
    }
}

/// The elements as rows; gives the edits made, in order, applied by [`apply_all`]. The fields
/// of a row being typed are kept in the draft.
pub fn elements_tab(ui: &mut egui::Ui, prj: &Project, classes: &[ObjectClass], draft: &mut Draft) -> Vec<RowEdit> {
    if draft.text.trim().is_empty() {
        ui.weak(tr("The format is empty: add its first part."));
        return add_row(ui, prj, classes, None).into_iter().collect();
    }
    let Ok(els) = Elements::of(&draft.text) else {
        ui.weak(tr("The text has an error: correct it on the Text tab to edit its elements."));
        return Vec::new();
    };
    let mut edits = Vec::new();
    for list in [List::Lets, List::Items] {
        let rows = if list == List::Lets { els.lets() } else { els.items() };
        if rows.is_empty() {
            continue;
        }
        ui.label(RichText::new(if list == List::Lets { tr("Variables") } else { tr("Result") }).strong());
        // In `join` the separator stays first.
        let first = usize::from(list == List::Items && els.form() == Form::Join);
        for (i, el) in rows.iter().enumerate() {
            ui.push_id((list == List::Lets, i), |ui| {
                ui.horizontal(|ui| {
                    ui.add_sized([80.0, 18.0], egui::Label::new(kind_title(el.kind)).truncate());
                    let typed = draft.editing.as_ref().filter(|(l, at, ..)| *l == list && *at == i);
                    let (mut name, mut text) = typed.map_or_else(|| (el.name.clone(), el.text.clone()), |(_, _, n, t)| (n.clone(), t.clone()));
                    let (mut changed, mut done) = (false, false);
                    if list == List::Lets {
                        let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(90.0).font(egui::TextStyle::Monospace));
                        (changed, done) = (r.changed(), r.lost_focus());
                        ui.label("=");
                    }
                    let r = ui.add(openecraft_ui::ui_kit::text_field(ui, &mut text, 320.0).font(egui::TextStyle::Monospace));
                    changed |= r.changed();
                    done |= r.lost_focus();
                    if changed {
                        draft.editing = Some((list, i, name.clone(), text.clone()));
                    }
                    // A refused text stays in its field with the message.
                    if done && draft.editing.as_ref().is_some_and(|(l, at, ..)| *l == list && *at == i) {
                        edits.push(RowEdit::Set(list, i, name, text));
                    }
                    if el.kind == ElementKind::Path {
                        if let Some(key) = super::properties_ui::key_picker(ui, prj, classes, false, tr("Property")) {
                            edits.push(RowEdit::Pick(i, key));
                        }
                    }
                    if ui.add_enabled_ui(i > first, |ui| icons::button(ui, Icon::ChevronUp, tr("Move up"))).inner.clicked() {
                        edits.push(RowEdit::Move(list, i, i - 1));
                    }
                    if ui.add_enabled_ui(i >= first && i + 1 < rows.len(), |ui| icons::button(ui, Icon::ChevronDown, tr("Move down"))).inner.clicked() {
                        edits.push(RowEdit::Move(list, i, i + 1));
                    }
                    let removable = list == List::Lets || (i >= first && rows.len() > 1);
                    if ui.add_enabled_ui(removable, |ui| icons::button(ui, Icon::Delete, tr("Delete"))).inner.clicked() {
                        edits.push(RowEdit::Remove(list, i));
                    }
                });
            });
        }
    }
    ui.add_space(4.0);
    edits.extend(add_row(ui, prj, classes, Some(&els)));
    edits
}

/// The menus that add an element at the end.
pub fn add_row(ui: &mut egui::Ui, prj: &Project, classes: &[ObjectClass], els: Option<&Elements>) -> Option<RowEdit> {
    let mut added = None;
    let empty = "\"\"";
    ui.horizontal(|ui| {
        if let Some(key) = super::properties_ui::key_picker(ui, prj, classes, false, tr("Add property")) {
            added = Some(RowEdit::AddProperty(key));
        }
        ui.menu_button(tr("Add"), |ui| {
            let mut add = |list: List, name: String, text: String| added = Some(RowEdit::Insert(list, name, text));
            if ui.button(tr("Text")).clicked() {
                add(List::Items, String::new(), empty.into());
            }
            ui.menu_button(tr("Function"), |ui| {
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    for f in functions() {
                        if ui.button(f.name).clicked() {
                            add(List::Items, String::new(), format!("{}({})", f.name, vec![empty; f.least].join(", ")));
                        }
                    }
                });
            });
            if ui.button(tr("Condition")).clicked() {
                add(List::Items, String::new(), format!("if true {{ {empty} }} else {{ {empty} }}"));
            }
            if ui.add_enabled(els.is_some_and(|e| e.form() == Form::Join), egui::Button::new(tr("Separator text"))).on_disabled_hover_text(tr("Only a join has separators")).clicked() {
                add(List::Items, String::new(), "sep(\" \")".into());
            }
            if let Some(els) = els {
                if ui.button(tr("Variable")).clicked() {
                    let name = (1..).map(|n| format!("v{n}")).find(|n| !els.lets().iter().any(|l| l.name == *n)).unwrap_or_default();
                    add(List::Lets, name, empty.into());
                }
            }
        });
    });
    added
}
