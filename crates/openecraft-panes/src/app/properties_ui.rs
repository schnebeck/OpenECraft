//! Property database window (definitions, function definitions, placement schemes,
//! values of any object) and the property grid shown in the property editor.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::edit_copy;
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::block_format::{self, queries::Reader};
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::functions::{self, FnCategory, FunctionDef};
use openecraft_core::letter_codes;
use openecraft_core::model::*;
use openecraft_core::parts::FnKind;
use openecraft_core::properties::{self, DataType, FormatDef, Group, Library, Object, ObjectClass, Origin, OverrideLevel, PropDef, Protection};
use openecraft_core::props::{self, Scheme};
use openecraft_core::symbols::{self, Anchor};
use openecraft_core::units::UnitGroup;
use egui::RichText;
use openecraft_ui::ui_kit::{card, card_header, row_from_right, toolbar};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Definitions,
    Functions,
    Schemes,
    Values,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    Project,
    Page,
    Device,
    Cable,
}

/// Filter and edit state of one property grid.
#[derive(Default)]
pub struct GridState {
    pub filter: String,
    /// Also groups that do not fit the function definition.
    pub all: bool,
    pub filled: bool,
    /// Value key and text being edited (taken over when the field loses focus).
    pub editing: Option<(String, String)>,
    pub error: Option<String>,
    /// Unit symbol the value of a quantity property is shown and typed in, by value key.
    pub units: std::collections::HashMap<String, String>,
}

#[derive(Default)]
pub struct PropertiesUi {
    pub open: bool,
    pub tab: Tab,
    pub filter: String,
    pub class: Option<ObjectClass>,
    pub group: Option<Group>,
    /// User defined property being edited (new or existing).
    pub draft: Option<Draft>,
    /// Counts the drafts: the format dialog of a draft saves only into the same one.
    pub draft_gen: u64,
    /// The project the pane shows (`App::current` while it is drawn) and the one of the draft.
    pub project: u32,
    pub draft_project: u32,
    pub function: String,
    pub function_filter: String,
    pub scheme: String,
    pub new_scheme: String,
    pub target: Target,
    pub target_key: String,
    pub device_grid: GridState,
    pub function_grid: GridState,
    pub values_grid: GridState,
}

impl PropertiesUi {
    /// Opens a definition in the draft editor.
    pub fn edit(&mut self, mut d: PropDef) {
        open_kinds(&mut d);
        if d.ty == DataType::Quantity {
            d.default = d.format(&d.default);
        }
        self.set_draft(Some(Draft { choices: d.choices.join(", "), bounds: d.bounds.map(|b| b.text()).unwrap_or_default(), def: d }));
    }

    pub fn set_draft(&mut self, draft: Option<Draft>) {
        self.draft = draft;
        self.draft_gen += 1;
        self.draft_project = self.project;
    }

    /// The definition being edited for `project`, for the format dialog.
    pub fn draft_def(&self, project: u32) -> Option<&PropDef> {
        self.draft.as_ref().filter(|_| self.draft_project == project).map(|d| &d.def)
    }

    /// The generation of the draft being edited.
    pub fn draft_gen(&self) -> u64 {
        self.draft_gen
    }

    /// Gives the draft of generation `generation` the text of a format, if its format is still
    /// `opened`.
    pub fn set_draft_format(&mut self, generation: u64, opened: &str, text: &str) -> Result<(), String> {
        let same = generation == self.draft_gen;
        let Some(d) = self.draft.as_mut().map(|d| &mut d.def).filter(|d| same && d.format.text == opened) else {
            return Err(tr("The format changed while this dialog was open. Reopen it to edit the format.").into());
        };
        // A changed text brings no bindings: those of the old text would fall on other names.
        if d.format.text != text {
            d.format = FormatDef { text: text.into(), ..Default::default() };
        }
        Ok(())
    }
}

/// A definition being edited with the fields that are typed as text.
#[derive(Clone, Default)]
pub struct Draft {
    pub def: PropDef,
    /// Values of a selection list separated by commas.
    pub choices: String,
    /// `min..max`, either side may be empty.
    pub bounds: String,
}

/// What the pane asks of the app besides the steps.
pub enum Action {
    Import,
    Export,
    /// Open the format dialog for a definition.
    EditFormat(String),
    /// Open the format dialog for the definition being edited.
    FormatDraft,
}

/// A click of the pane: one undo step each. Entries are addressed by their key or name, with the row or the id
/// they were shown at: a step refuses when that changed.
pub enum Step {
    /// Saves the draft as a user defined property.
    Define(Box<Draft>),
    /// Removes the user defined property of the key and the id, with its values.
    Undefine(String, properties::PropId),
    /// A project function definition based on the one of the key, which is selected.
    DeriveFunction(String),
    /// Removes the project function definition of the key.
    DeleteFunction(String),
    /// Gives the function definition of the key a default value of the property of the second key.
    AddDefault(String, String),
    /// Removes the default value of the property of the second key from the function definition of the key.
    RemoveDefault(String, String),
    /// A new, empty placement scheme of the name, which is selected.
    NewScheme(String),
    /// A project scheme based on the built-in one of the name, which is selected.
    DuplicateScheme(String),
    /// Removes the project placement scheme of the name.
    DeleteScheme(String),
    /// Places the property of the key at the end of the scheme of the name.
    AddEntry(String, String),
    /// Removes the property of the row and the key from the scheme of the name.
    RemoveEntry(String, usize, String),
    /// Places the scheme of the name again at all symbols using it.
    Reapply(String),
    /// Sets the value of the key of the object (empty: removes it).
    Set(Object, String, String),
    /// Turns the value its format computes into the object's own value.
    Freeze(Object, String),
    /// Sets the value of the key for the whole project (empty: removes it).
    Project(String, String),
    /// Adds what a property library holds.
    Import(Box<Library>),
}

/// An edit of the function definition or placement scheme being typed into: it stays open while the user types or
/// drags, one undo step after the gesture.
pub enum Edit {
    Function(FunctionDef),
    Scheme(Scheme),
}

/// What a tab asks of the app after drawing.
#[derive(Default)]
pub struct Out {
    pub action: Option<Action>,
    pub steps: Vec<Step>,
    pub edit: Option<Edit>,
}

/// Whether `a` and `b` differ, a number that is not one too (`!=` never finds such a value equal to itself): compared
/// as printed, where NaN equals NaN and differs from infinity.
pub fn differ<T: PartialEq + std::fmt::Debug>(a: &T, b: &T) -> bool {
    a != b && format!("{a:?}") != format!("{b:?}")
}

// ------------------------------------------------------------------ definitions

/// Draws the property definitions; `commands`: the commands of the properties plugin are there.
pub fn definitions_tab(ui: &mut egui::Ui, prj: &Project, st: &mut PropertiesUi, out: &mut Out, commands: bool) {
    toolbar(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut st.filter).hint_text(tr("Filter")).desired_width(160.0));
            egui::ComboBox::from_id_salt("pdb_class").selected_text(st.class.map(|c| c.title()).unwrap_or(tr("All objects"))).show_ui(ui, |ui| {
                ui.selectable_value(&mut st.class, None, tr("All objects"));
                for c in ObjectClass::ALL {
                    ui.selectable_value(&mut st.class, Some(c), c.title());
                }
            });
            egui::ComboBox::from_id_salt("pdb_group").selected_text(st.group.map(|g| g.title()).unwrap_or(tr("All groups"))).show_ui(ui, |ui| {
                ui.selectable_value(&mut st.group, None, tr("All groups"));
                for g in Group::ALL {
                    ui.selectable_value(&mut st.group, Some(g), g.title());
                }
            });
            if icons::text_button(ui, Icon::Plus, tr("User defined property")).clicked() {
                let class = st.class.filter(|c| *c != ObjectClass::Part).unwrap_or_default();
                st.set_draft(Some(Draft { def: PropDef { key: "user.".into(), class, group: Group::User, kinds: vec![class], ..Default::default() }, ..Default::default() }));
            }
        });
    });
    ui.add_space(4.0);
    let total: usize = properties::all_defs(prj).count();
    let values: usize = properties::all_defs(prj).map(|d| d.value_keys().len()).sum();
    ui.weak(tr_fmt!("{} property definitions with {} values including the indexed ones", total, values));
    if let Some(draft) = &mut st.draft {
        ui.add_space(4.0);
        let format_clicked = card(ui, |ui| draft_editor(ui, prj, draft));
        if format_clicked {
            out.action = Some(Action::FormatDraft);
        }
        let draft = st.draft.clone().unwrap_or_default();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button(tr("Save")).clicked() {
                out.steps.push(Step::Define(Box::new(draft)));
            }
            if ui.button(tr("Cancel")).clicked() {
                st.set_draft(None);
            }
        });
    }
    ui.add_space(6.0);
    let f = st.filter.to_lowercase();
    let rows: Vec<PropDef> = properties::all_defs(prj)
        .filter(|d| st.class.is_none_or(|c| d.class == c) && st.group.is_none_or(|g| d.group == g))
        .filter(|d| f.is_empty() || d.title().to_lowercase().contains(&f) || d.key.contains(&f) || d.unit.to_lowercase() == f)
        .cloned()
        .collect();
    let mut edit = None;
    let mut remove = None;
    card(ui, |ui| {
        egui::ScrollArea::both().id_salt("pdb_defs_scroll").auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("pdb_defs").num_columns(7).striped(true).show(ui, |ui| {
                for h in [tr("Name"), tr("Key"), tr("Object"), tr("Group"), tr("Type"), tr("Unit"), ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for d in &rows {
                    let name = if d.indices > 0 { format!("{} [1…{}]", d.title(), d.indices) } else { d.title() };
                    ui.label(name);
                    ui.label(RichText::new(&d.key).monospace().small());
                    ui.label(d.class.title());
                    ui.label(d.group.title());
                    let ty = if d.ty == DataType::Choice && !d.choices.is_empty() { format!("{}: {}", d.ty.title(), d.choices.join(", ")) } else { d.ty.title().into() };
                    ui.add(egui::Label::new(ty).truncate());
                    ui.label(&d.unit);
                    ui.horizontal(|ui| {
                        if d.builtin {
                            let kind = if d.read_only { tr("computed") } else if d.field { tr("model") } else { tr("built-in") };
                            ui.weak(kind);
                        } else {
                            if icons::button(ui, Icon::Markup, tr("Edit")).clicked() {
                                edit = Some(d.clone());
                            }
                            if d.indices == 0 && ui.small_button(tr("Format…")).on_hover_text(tr("Edits the format of a block property as text or as a list of elements")).clicked() {
                                out.action = Some(Action::EditFormat(d.key.clone()));
                            }
                            if ui.add_enabled_ui(commands, |ui| icons::button(ui, Icon::Delete, tr("Delete the property and all its values"))).inner.on_disabled_hover_text(tr("The plugin of properties is switched off")).clicked() {
                                remove = Some((d.key.clone(), d.id));
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
    });
    if let Some(d) = edit {
        st.edit(d);
    }
    if let Some((key, id)) = remove {
        out.steps.push(Step::Undefine(key, id));
    }
}

/// The definition a draft stands for: the typed fields parsed, a single kind left out.
pub fn draft_definition(draft: Draft) -> Result<PropDef, String> {
    let Draft { mut def, choices, bounds } = draft;
    def.choices = choices.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
    def.bounds = properties::parse_bounds(&bounds)?;
    // A default typed as a bare number is in the unit of the definition, as in the value fields (#1211).
    if def.ty == DataType::Quantity {
        def.default = def.entry_text(&def.default, &def.unit);
    }
    if def.kinds == [def.class] {
        def.kinds.clear();
    }
    Ok(def)
}

/// A new object class takes the place of the old one among the kinds the property applies to.
pub fn change_class(d: &mut PropDef, old: ObjectClass) {
    if d.class != old {
        if let Some(at) = d.kinds.iter().position(|k| *k == old) {
            d.kinds.remove(at);
            if !d.kinds.contains(&d.class) {
                d.kinds.insert(at, d.class);
            }
        }
    }
}

/// A draft shows the kinds as the checkboxes: an empty list means the class alone.
pub fn open_kinds(d: &mut PropDef) {
    if d.kinds.is_empty() {
        d.kinds.push(d.class);
    }
}

/// Who may change the values of a property (roadmap 2.36).
fn protection_picker(ui: &mut egui::Ui, protection: &mut Protection) {
    let title = |p: Protection| match p {
        Protection::ReadOnly => tr("Read only"),
        Protection::Locked | Protection::Unknown => tr("Locked"),
        Protection::None => tr("None"),
    };
    egui::ComboBox::from_id_salt("pdb_protection").selected_text(title(*protection)).show_ui(ui, |ui| {
        for p in [Protection::None, Protection::ReadOnly, Protection::Locked] {
            ui.selectable_value(protection, p, title(p));
        }
    })
    .response
    .on_hover_text(tr("Read only: only imports, scripts and plugins change the values; locked: nothing changes them"));
}

/// Shows a draft; gives whether its format is to be edited.
pub fn draft_editor(ui: &mut egui::Ui, prj: &Project, draft: &mut Draft) -> bool {
    let Draft { def: d, choices, bounds } = draft;
    let mut format = false;
    let exists = prj.property_db.properties.iter().any(|x| x.key == d.key);
    let class_before = d.class;
    egui::Grid::new("pdb_draft").num_columns(4).show(ui, |ui| {
        ui.label(tr("Key"));
        ui.add_enabled(!exists, openecraft_ui::ui_kit::text_field(ui, &mut d.key, 160.0).font(egui::TextStyle::Monospace));
        ui.label(tr("Name"));
        ui.text_edit_singleline(&mut d.name);
        ui.end_row();
        ui.label(tr("Object"));
        egui::ComboBox::from_id_salt("draft_class").selected_text(d.class.title()).show_ui(ui, |ui| {
            for c in ObjectClass::ALL.into_iter().filter(|c| *c != ObjectClass::Part) {
                ui.selectable_value(&mut d.class, c, c.title());
            }
        });
        change_class(d, class_before);
        ui.label(tr("Group"));
        egui::ComboBox::from_id_salt("draft_group").selected_text(d.group.title()).show_ui(ui, |ui| {
            for g in Group::ALL {
                ui.selectable_value(&mut d.group, g, g.title());
            }
        });
        ui.end_row();
        ui.label(tr("Applies to"));
        ui.horizontal_wrapped(|ui| {
            for c in ObjectClass::ALL.into_iter().filter(|c| *c != ObjectClass::Part) {
                let mut on = d.kinds.contains(&c);
                if ui.checkbox(&mut on, c.title()).changed() {
                    if on {
                        d.kinds.push(c);
                    } else {
                        d.kinds.retain(|k| *k != c);
                    }
                }
            }
        });
        ui.end_row();
        ui.label(tr("Type"));
        egui::ComboBox::from_id_salt("draft_type").selected_text(d.ty.title()).show_ui(ui, |ui| {
            for t in DataType::ALL.into_iter().chain([DataType::Quantity]) {
                ui.selectable_value(&mut d.ty, t, t.title());
            }
        });
        if d.ty == DataType::Quantity {
            let group = d.unit_group();
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("draft_unit_group").selected_text(group.map_or("–", |g| g.name())).show_ui(ui, |ui| {
                    for g in UnitGroup::ALL {
                        if ui.selectable_label(group == Some(*g), g.name()).clicked() && group != Some(*g) {
                            d.unit_group = g.key().to_string();
                            d.unit = g.base().symbol.to_string();
                        }
                    }
                });
                if let Some(g) = group {
                    egui::ComboBox::from_id_salt("draft_unit")
                        .selected_text(d.unit.as_str())
                        .width(60.0)
                        .show_ui(ui, |ui| {
                            for u in g.units() {
                                ui.selectable_value(&mut d.unit, u.symbol.to_string(), u.symbol);
                            }
                        })
                        .response
                        .on_hover_text(tr("Display unit; values are stored in SI"));
                }
            });
        } else {
            ui.label(tr("Unit"));
            ui.add(egui::TextEdit::singleline(&mut d.unit).desired_width(60.0));
        }
        ui.end_row();
        ui.label(tr("Indices"));
        ui.add(egui::DragValue::new(&mut d.indices).range(0..=500).clamp_existing_to_range(false)).on_hover_text(tr("0 = a single value; otherwise values [1] … [n]"));
        ui.label(tr("Default"));
        ui.text_edit_singleline(&mut d.default);
        ui.end_row();
        if d.ty == DataType::Choice {
            ui.label(tr("Choices"));
            ui.text_edit_singleline(choices).on_hover_text(tr("Values separated by commas"));
            ui.end_row();
        }
        if matches!(d.ty, DataType::Integer | DataType::Real | DataType::Quantity) {
            ui.label(tr("Bounds"));
            ui.add(egui::TextEdit::singleline(bounds).hint_text(tr("min..max")).desired_width(120.0)).on_hover_text(tr("Smallest and largest value as min..max, either side may be left out; a quantity in SI units (W, V, m, …)"));
            ui.end_row();
        }
        ui.label(tr("Pattern"));
        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut d.pattern, 160.0)).on_hover_text(tr("Regular expression a value has to match"));
        ui.end_row();
        ui.label(tr("Protection"));
        protection_picker(ui, &mut d.protection);
        ui.end_row();
        if matches!(d.ty, DataType::Text | DataType::MultiLine) {
            ui.label(tr("Translation"));
            ui.checkbox(&mut d.translate, tr("Translate the values")).on_hover_text(tr("The values are texts in the source language: the dictionary translates them and the missing words list them"));
            ui.end_row();
        }
        ui.label(tr("Description"));
        ui.text_edit_singleline(&mut d.description);
        ui.end_row();
        ui.label(tr("Values may be set for")).on_hover_text(tr("The levels at which a value may be set: for the project, in a function definition, for a single object"));
        ui.horizontal(|ui| {
            let mut levels: Vec<OverrideLevel> = OverrideLevel::ALL.into_iter().filter(|l| d.allows(*l)).collect();
            let before = levels.clone();
            for l in OverrideLevel::ALL {
                let mut on = levels.contains(&l);
                if ui.checkbox(&mut on, tr(l.title())).changed() {
                    levels.retain(|x| *x != l);
                    if on {
                        levels.push(l);
                    }
                }
            }
            if levels != before {
                d.override_levels = OverrideLevel::stored(levels.iter().map(|l| l.key().to_string()).collect());
            }
        });
        ui.end_row();
        // A block property keeps its format when it is saved here; the format dialog changes it.
        if d.indices == 0 {
            ui.label(tr("Format"));
            ui.horizontal(|ui| {
                format |= ui.button(tr("Format…")).on_hover_text(tr("Edits the format of a block property as text or as a list of elements")).clicked();
                ui.add(egui::Label::new(RichText::new(d.format.text.as_str()).monospace().weak()).truncate());
            });
            ui.end_row();
        }
        if !d.format.is_empty() {
            // The sizes of the sets scan the whole project: kept for a second, not per frame.
            let sizes = {
                let (now, id) = (ui.input(|i| i.time), egui::Id::unique("block_format_set_sizes"));
                match ui.data(|m| m.get_temp::<(f64, block_format::SetSizes)>(id)).filter(|(at, _)| now - at < 1.0) {
                    Some((_, sizes)) => sizes,
                    None => {
                        let sizes = block_format::SetSizes::of(prj);
                        ui.data_mut(|m| m.insert_temp(id, (now, sizes)));
                        sizes
                    }
                }
            };
            if let Some(steps) = block_format::cost_with(d, &sizes) {
                ui.label(tr("Estimated steps"));
                steps_label(ui, steps);
                ui.end_row();
            }
        }
    });
    format
}

/// The estimated steps of a format, in the warning colour above the limit of a slow one.
pub fn steps_label(ui: &mut egui::Ui, steps: u64) {
    let mut text = RichText::new(steps.to_string());
    if steps > block_format::EXPENSIVE_STEPS {
        text = text.color(ui.visuals().warn_fg_color);
    }
    let limits = (block_format::EXPENSIVE_STEPS, openecraft_core::format_lang::DEFAULT_BUDGET);
    ui.label(text).on_hover_text(tr_fmt!("A format of more than {} steps is slow; one may take at most {}", limits.0, limits.1));
}

// ------------------------------------------------------------- function definitions

pub fn functions_tab(ui: &mut egui::Ui, prj: &Project, st: &mut PropertiesUi, out: &mut Out, commands: bool) {
    let usage = functions::usage(prj);
    egui::Panel::left("fn_list_panel").resizable(true).default_size(260.0).size_range(160.0..=440.0).show(ui, |ui| {
        card(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut st.function_filter).hint_text(tr("Filter")).desired_width(f32::INFINITY));
            ui.add_space(4.0);
            let f = st.function_filter.to_lowercase();
            egui::ScrollArea::vertical().id_salt("fn_list").auto_shrink([false, false]).show(ui, |ui| {
                for c in FnCategory::ALL {
                    let defs: Vec<&FunctionDef> = functions::all(prj).filter(|d| d.category == c && (f.is_empty() || d.title().to_lowercase().contains(&f) || d.key.contains(&f))).collect();
                    if defs.is_empty() {
                        continue;
                    }
                    egui::CollapsingHeader::new(c.title()).id_salt(("fncat", c)).default_open(!f.is_empty()).show(ui, |ui| {
                        for d in defs {
                            let n = usage.get(&d.key).copied().unwrap_or(0);
                            let label = if n > 0 { format!("{} ({n})", d.title()) } else { d.title() };
                            let text = if d.builtin { RichText::new(label) } else { RichText::new(label).strong() };
                            if ui.selectable_label(st.function == d.key, text).clicked() {
                                st.function = d.key.clone();
                            }
                        }
                    });
                }
            });
        });
    });
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("fn_details_scroll").auto_shrink([false, false]).show(ui, |ui| {
            function_details(ui, prj, st, out, commands);
        });
    });
}

#[allow(clippy::too_many_lines)]
pub fn function_details(ui: &mut egui::Ui, prj: &Project, st: &mut PropertiesUi, out: &mut Out, commands: bool) {
    let Some(d) = functions::get(prj, &st.function).cloned() else {
        card(ui, |ui| {
            ui.weak(tr("Select a function definition. Project definitions (bold) can be changed and are kept in property libraries."));
        });
        return;
    };
    if d.builtin {
        card(ui, |ui| {
            card_header(ui, &d.title());
            ui.label(RichText::new(&d.key).monospace().small().weak());
            ui.add_space(4.0);
            egui::Grid::new("fn_builtin").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label(tr("Category"));
                ui.label(d.category.title());
                ui.end_row();
                ui.label(tr("Function template"));
                ui.label(tr(d.kind.title()));
                ui.end_row();
                ui.label(tr("Identifying letter"));
                ui.label(&d.letter);
                ui.end_row();
                ui.label(tr("Symbol"));
                ui.label(prj.symbol(&d.symbol).map(|s| tr(s.name)).unwrap_or(""));
                ui.end_row();
                if d.declares_pairs() {
                    ui.label(tr("Current passes through"));
                    through_label(ui, &d);
                    ui.end_row();
                }
                ui.label(tr("Potential continues through the poles"));
                ui.label(if d.passes_potential() { tr("Yes") } else { tr("No") }).on_hover_text(tr("The wires after its poles (1 to 2, 3 to 4, N to N') take the potential before them, with its colour and cross-section: the wire after a circuit breaker is still L1"));
                ui.end_row();
                if functions::may_release_residual(d.kind) {
                    ui.label(tr("Residual current release (RCBO)"));
                    ui.label(if functions::releases_residual(prj, &d, &d.symbol) { tr("Yes") } else { tr("No") });
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            card_header(ui, tr("Property groups"));
            ui.label(d.category.groups().iter().map(|g| g.title()).collect::<Vec<_>>().join(", "));
            ui.add_space(6.0);
            if icons::text_button(ui, Icon::Plus, tr("Derive project definition")).on_hover_text(tr("A project definition based on this one, with its own defaults and scheme")).clicked() {
                out.steps.push(Step::DeriveFunction(d.key.clone()));
            }
        });
        return;
    }
    let schemes = props::choices(prj);
    let pdefs: Vec<(String, Option<PropDef>)> = d.defaults.keys().map(|k| (k.clone(), properties::valid_key(prj, k).cloned())).collect();
    let classes = [ObjectClass::Device, ObjectClass::Function, ObjectClass::Terminal, ObjectClass::PlcPoint];
    let symbol_name = prj.symbol(&d.symbol).map(|s| tr(s.name)).unwrap_or("");
    // Drawn on a copy: what the user types is an edit that stays open.
    let mut def = d.clone();
    card(ui, |ui| {
        card_header(ui, &d.title());
        ui.label(RichText::new(&d.key).monospace().small().weak());
        ui.add_space(4.0);
        egui::Grid::new("fn_edit").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            ui.label(tr("Name"));
            ui.text_edit_singleline(&mut def.name);
            ui.end_row();
            ui.label(tr("Category"));
            egui::ComboBox::from_id_salt("fn_cat").selected_text(def.category.title()).show_ui(ui, |ui| {
                for c in FnCategory::ALL {
                    ui.selectable_value(&mut def.category, c, c.title());
                }
            });
            ui.end_row();
            ui.label(tr("Function template"));
            egui::ComboBox::from_id_salt("fn_kind").selected_text(tr(def.kind.title())).height(320.0).show_ui(ui, |ui| {
                for k in FnKind::ALL {
                    ui.selectable_value(&mut def.kind, k, tr(k.title()));
                }
            });
            ui.end_row();
            ui.label(tr("Identifying letter"));
            ui.add(egui::TextEdit::singleline(&mut def.letter).desired_width(50.0));
            ui.end_row();
            ui.label(tr("Symbol"));
            egui::ComboBox::from_id_salt("fn_sym").selected_text(symbol_name).height(320.0).show_ui(ui, |ui| {
                for s in symbols::library() {
                    ui.selectable_value(&mut def.symbol, s.key.to_string(), tr(s.name));
                }
            });
            ui.end_row();
            ui.label(tr("Connection points"));
            ui.text_edit_singleline(&mut def.pins).on_hover_text(tr("Designations separated by blanks; empty: those of the symbol"));
            ui.end_row();
            // Pairs of a definition that does not read them (`FunctionDef::declares_pairs`) stay
            // stored, unused, until its kind does again.
            if def.declares_pairs() {
                ui.label(tr("Current passes through"));
                let points = functions::through_points(prj, &def);
                ui.horizontal(|ui| through_field(ui, &mut def, &points));
                ui.end_row();
            }
            ui.label(tr("Potential continues through the poles"));
            let mut passes = def.passes_potential();
            if ui.checkbox(&mut passes, "").on_hover_text(tr("The wires after its poles (1 to 2, 3 to 4, N to N') take the potential before them, with its colour and cross-section: the wire after a circuit breaker is still L1")).changed() {
                def.pass_potential = Some(passes);
            }
            ui.end_row();
            if functions::may_release_residual(def.kind) {
                ui.label(tr("Residual current release (RCBO)"));
                let mut releases = functions::releases_residual(prj, &def, &def.symbol);
                if ui.checkbox(&mut releases, "").on_hover_text(tr("The circuit breaker is the residual current device of its own circuit")).changed() {
                    def.residual_release = Some(releases);
                }
                ui.end_row();
            }
            ui.label(tr("Placement scheme"));
            let shown = props::id_of(prj, &def.scheme).and_then(|id| schemes.iter().find(|s| s.0 == id)).map(|s| s.1.clone()).unwrap_or_else(|| tr("(none)").into());
            egui::ComboBox::from_id_salt("fn_scheme").selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut def.scheme, String::new(), tr("(none)"));
                for (name, title) in &schemes {
                    ui.selectable_value(&mut def.scheme, name.clone(), title);
                }
            });
            ui.end_row();
            ui.label(tr("Description"));
            ui.text_edit_singleline(&mut def.description);
            ui.end_row();
        });
    });
    ui.add_space(6.0);
    card(ui, |ui| {
        card_header(ui, tr("Default values"));
        egui::ScrollArea::horizontal().id_salt("fn_defaults_h").auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("fn_defaults").num_columns(3).striped(true).show(ui, |ui| {
                for (k, pd) in &pdefs {
                    ui.label(pd.as_ref().map(|d| d.title_of(k)).unwrap_or_else(|| k.clone())).on_hover_text(k);
                    if let Some(v) = def.defaults.get_mut(k) {
                        let r = ui.text_edit_singleline(v);
                        // A quantity is typed and kept in the unit of its property (#1211).
                        let checked = |d: &PropDef, v: &str| d.check(&d.entry_text(v, &d.unit)).map(|c| properties::to_map(d, &c));
                        if r.lost_focus() {
                            if let Some(norm) = pd.as_ref().and_then(|d| checked(d, v).ok()) {
                                *v = norm;
                            }
                        }
                        if let Some(Err(e)) = pd.as_ref().map(|d| checked(d, v)) {
                            r.on_hover_text(e);
                        } else if let Some(d) = pd.as_ref().filter(|d| !v.trim().is_empty() && !d.allows(OverrideLevel::Function)) {
                            r.on_hover_text(tr_fmt!("{} cannot be changed for a function definition", d.title()));
                        }
                    }
                    if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                        out.steps.push(Step::RemoveDefault(d.key.clone(), k.clone()));
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(k) = key_picker_at(ui, prj, &classes, true, Some(OverrideLevel::Function), tr("➕ Default value")) {
            out.steps.push(Step::AddDefault(d.key.clone(), k));
        }
    });
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("Duplicate")).clicked() {
            out.steps.push(Step::DeriveFunction(d.key.clone()));
        }
        if ui.add_enabled_ui(commands, |ui| icons::text_button(ui, Icon::Delete, tr("Delete"))).inner.on_hover_text(tr("Symbols using it go back to their built-in definition")).on_disabled_hover_text(tr("The plugin of properties is switched off")).clicked() {
            out.steps.push(Step::DeleteFunction(d.key.clone()));
        }
    });
    if differ(&def, &d) {
        out.edit = Some(Edit::Function(def));
    }
}

// ---------------------------------------------------------------------- schemes

pub fn schemes_tab(ui: &mut egui::Ui, prj: &Project, st: &mut PropertiesUi, out: &mut Out, commands: bool) {
    let users = prj.scheme_usage();
    egui::Panel::left("scheme_list_panel").resizable(true).default_size(240.0).size_range(160.0..=420.0).show(ui, |ui| {
        card(ui, |ui| {
            row_from_right(ui, |ui| {
                if icons::button(ui, Icon::Plus, tr("New, empty placement scheme")).clicked() {
                    out.steps.push(Step::NewScheme(st.new_scheme.trim().into()));
                }
                let w = ui.available_width().max(80.0);
                ui.add(egui::TextEdit::singleline(&mut st.new_scheme).hint_text(tr("New scheme")).desired_width(w));
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt("scheme_list").auto_shrink([false, false]).show(ui, |ui| {
                for s in props::all_schemes(prj) {
                    let n = users.get(&s.name).copied().unwrap_or(0);
                    let mut text = RichText::new(if n > 0 { format!("{} ({n})", s.title()) } else { s.title() });
                    if !s.builtin {
                        text = text.strong();
                    }
                    if ui.selectable_label(st.scheme == s.name, text).clicked() {
                        st.scheme = s.name.clone();
                    }
                }
            });
        });
    });
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("scheme_details_scroll").auto_shrink([false, false]).show(ui, |ui| {
            let Some(scheme) = props::scheme(prj, &st.scheme).cloned() else {
                card(ui, |ui| {
                    ui.weak(tr("Select a placement scheme. A scheme places properties beside symbols; symbols using it are updated when it changes."));
                });
                return;
            };
            let classes = ObjectClass::ALL;
            if scheme.builtin {
                card(ui, |ui| {
                    card_header(ui, &scheme.title());
                    for e in &scheme.entries {
                        ui.label(properties::def(prj, &e.key).map(|d| d.title_of(&e.key)).unwrap_or_else(|| e.key.clone()));
                    }
                    ui.add_space(6.0);
                    if ui.button(tr("Duplicate")).clicked() {
                        out.steps.push(Step::DuplicateScheme(scheme.name.clone()));
                    }
                });
                return;
            }
            let titles: Vec<String> = scheme.entries.iter().map(|e| properties::def(prj, &e.key).map(|d| d.title_of(&e.key)).unwrap_or_else(|| e.key.clone())).collect();
            let layer_names: Vec<String> = prj.layers.iter().map(|l| l.name.clone()).collect();
            // Drawn on a copy: what the user types or drags is an edit that stays open.
            let mut s = scheme.clone();
            card(ui, |ui| {
                card_header(ui, &scheme.title());
                ui.horizontal(|ui| {
                    ui.label(tr("Description"));
                    ui.text_edit_singleline(&mut s.description);
                });
                let added = key_picker(ui, prj, &classes, false, tr("➕ Property"));
                ui.add_space(4.0);
                egui::ScrollArea::horizontal().id_salt("scheme_entries_h").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("scheme_entries").num_columns(6).striped(true).show(ui, |ui| {
                        for (i, e) in s.entries.iter_mut().enumerate() {
                            ui.label(&titles[i]).on_hover_text(&e.key);
                            ui.add(egui::DragValue::new(&mut e.offset.x).speed(0.5).prefix("x ").suffix(" mm"));
                            ui.add(egui::DragValue::new(&mut e.offset.y).speed(0.5).prefix("y ").suffix(" mm"));
                            ui.add(egui::DragValue::new(&mut e.size).range(1.0..=10.0).clamp_existing_to_range(false).speed(0.1).suffix(" mm"));
                            ui.horizontal(|ui| {
                                anchor_combo(ui, ("scheme_anchor", i), &mut e.anchor);
                                ui.checkbox(&mut e.name, tr("Name")).on_hover_text(tr("Shown as \"Name: value\""));
                            });
                            if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                                out.steps.push(Step::RemoveEntry(scheme.name.clone(), i, e.key.clone()));
                            }
                            ui.end_row();
                        }
                    });
                });
                if let Some(k) = added {
                    out.steps.push(Step::AddEntry(scheme.name.clone(), k));
                }
            });
            ui.add_space(6.0);
            card(ui, |ui| {
                super::arrangement_ui::arranged(ui, "scheme_pin_labels", tr("Connection point designations"), &mut s.pin_labels, true, &layer_names);
                super::arrangement_ui::arranged(ui, "scheme_contact_image", tr("Contact image"), &mut s.contact_image, false, &layer_names);
                ui.weak(tr("Positions are relative to the lower right corner of the symbol."));
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled_ui(commands, |ui| ui.button(tr("Place again at all symbols using it"))).inner.on_disabled_hover_text(tr("The plugin of properties is switched off")).clicked() {
                    out.steps.push(Step::Reapply(scheme.name.clone()));
                }
                if icons::text_button(ui, Icon::Delete, tr("Delete")).on_hover_text(tr("Symbols using it keep their placed properties")).clicked() {
                    out.steps.push(Step::DeleteScheme(scheme.name.clone()));
                }
            });
            if differ(&s, &scheme) {
                out.edit = Some(Edit::Scheme(s));
            }
        });
    });
}

pub fn anchor_combo(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, a: &mut Anchor) {
    let title = |a: Anchor| match a {
        Anchor::Left => tr("Left"),
        Anchor::Center => tr("Centre"),
        Anchor::Right => tr("Right"),
    };
    egui::ComboBox::from_id_salt(id).selected_text(title(*a)).width(70.0).show_ui(ui, |ui| {
        for x in [Anchor::Left, Anchor::Center, Anchor::Right] {
            ui.selectable_value(a, x, title(x));
        }
    });
}

// ----------------------------------------------------------------------- values

pub fn values_tab(ui: &mut egui::Ui, values: Reader<'_>, st: &mut PropertiesUi, out: &mut Out) {
    let prj = values.prj;
    let stats = properties::statistics(prj);
    if !stats.is_empty() {
        ui.weak(stats.iter().map(|(c, n)| format!("{}: {n}", c.title())).collect::<Vec<_>>().join("   "));
        ui.add_space(4.0);
    }
    let mut obj = None;
    toolbar(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (t, name) in [(Target::Project, tr("Project")), (Target::Page, tr("Page")), (Target::Device, tr("Device")), (Target::Cable, tr("Cable"))] {
                if ui.selectable_value(&mut st.target, t, name).changed() {
                    st.target_key.clear();
                }
            }
            let items: Vec<(String, String)> = match st.target {
                Target::Project => Vec::new(),
                Target::Page => prj.pages.iter().map(|p| (p.id.to_string(), format!("{} {}", p.name, p.description))).collect(),
                Target::Device => prj.all_tags().into_iter().map(|t| (t.clone(), t)).collect(),
                Target::Cable => prj.cables.iter().map(|c| (c.tag.clone(), c.tag.clone())).collect(),
            };
            if st.target != Target::Project {
                if st.target_key.is_empty() {
                    if let Some(first) = items.first() {
                        st.target_key = first.0.clone();
                    }
                }
                let shown = items.iter().find(|i| i.0 == st.target_key).map(|i| i.1.clone()).unwrap_or_default();
                egui::ComboBox::from_id_salt("values_obj").selected_text(shown).height(360.0).show_ui(ui, |ui| {
                    for (k, t) in &items {
                        ui.selectable_value(&mut st.target_key, k.clone(), t);
                    }
                });
            }
            obj = match st.target {
                Target::Project => Some(Object::Project),
                Target::Page => st.target_key.parse().ok().map(Object::Page),
                Target::Device if !st.target_key.is_empty() => Some(Object::Device(st.target_key.clone())),
                Target::Cable if !st.target_key.is_empty() => Some(Object::Cable(st.target_key.clone())),
                _ => None,
            };
        });
    });
    ui.add_space(6.0);
    card(ui, |ui| match obj {
        Some(obj) if obj.exists(prj) => {
            egui::ScrollArea::vertical().id_salt("values_grid").auto_shrink([false, false]).show(ui, |ui| {
                out.steps.extend(property_grid_edits(ui, values, &obj, &mut st.values_grid, "values").into_iter().map(|e| e.step(&obj)));
            });
        }
        _ => {
            ui.weak(tr("Nothing to show"));
        }
    });
}

// ------------------------------------------------------------- property grid

/// What a row of the property grid asks for.
pub enum GridEdit {
    /// The value of the key, as text (empty: none of its own).
    Set(String, String),
    /// The value the format of the key computes becomes the value of its own.
    Freeze(String),
    /// The value of the key for the whole project, as text (empty: none).
    Project(String, String),
}

impl GridEdit {
    /// The step that makes the edit on `obj`.
    pub fn step(self, obj: &Object) -> Step {
        match self {
            GridEdit::Set(k, v) => Step::Set(obj.clone(), k, v),
            GridEdit::Freeze(k) => Step::Freeze(obj.clone(), k),
            GridEdit::Project(k, v) => Step::Project(k, v),
        }
    }
}

/// All properties of an object, grouped, with editors for the changeable ones; reads the project (block properties
/// through `values`) and gives what the user asked for.
pub fn property_grid_edits(ui: &mut egui::Ui, values: Reader<'_>, obj: &Object, st: &mut GridState, id_source: &str) -> Vec<GridEdit> {
    let prj = values.prj;
    let mut edits = Vec::new();
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::TextEdit::singleline(&mut st.filter).hint_text(tr("Filter")).desired_width(110.0));
        ui.checkbox(&mut st.filled, tr("With values only"));
        if properties::function_def(prj, obj).is_some() {
            ui.checkbox(&mut st.all, tr("All groups")).on_hover_text(tr("Also the groups that do not fit the function definition"));
        }
    });
    if let Some(e) = &st.error {
        ui.colored_label(crate::style::error(), e);
    }
    let f = st.filter.to_lowercase();
    let keys: Vec<(String, PropDef)> = properties::keys_of(prj, obj, !st.all, st.filled)
        .into_iter()
        .filter(|(k, d)| f.is_empty() || d.title_of(k).to_lowercase().contains(&f) || k.contains(&f))
        .map(|(k, d)| (k, d.clone()))
        .collect();
    for g in Group::ALL {
        let rows: Vec<&(String, PropDef)> = keys.iter().filter(|(_, d)| d.group == g).collect();
        if rows.is_empty() {
            continue;
        }
        let open = !f.is_empty() || st.filled || matches!(g, Group::General);
        egui::CollapsingHeader::new(format!("{} ({})", g.title(), rows.len())).id_salt((id_source, g)).open(if !f.is_empty() || st.filled { Some(true) } else { None }).default_open(open).show(ui, |ui| {
            egui::Grid::new((id_source, "grid", g)).num_columns(2).striped(true).show(ui, |ui| {
                for (k, d) in rows {
                    property_row(ui, values, obj, st, k, d, &mut edits);
                    ui.end_row();
                }
            });
        });
    }
    let other = properties::undefined_values(prj, obj);
    if !other.is_empty() {
        egui::CollapsingHeader::new(tr_fmt!("Other values ({})", other.len())).id_salt((id_source, "other")).show(ui, |ui| {
            ui.weak(tr("Values without a property definition (free project properties, removed definitions)"));
            for (k, v) in other {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&k).monospace());
                    ui.label(v);
                });
            }
        });
    }
    edits
}

/// Width of the value column of the property grid (egui shrinks grid columns otherwise).
pub const VALUE_WIDTH: f32 = 200.0;

pub fn property_row(ui: &mut egui::Ui, values: Reader<'_>, obj: &Object, st: &mut GridState, k: &str, d: &PropDef, edits: &mut Vec<GridEdit>) {
    let prj = values.prj;
    let name = d.title_of(k);
    let hover = format!("{k}\n{}{}", d.ty.title(), if d.unit.is_empty() { String::new() } else { format!(", {}", d.unit) });
    let title = ui.add(egui::Label::new(&name).sense(egui::Sense::click())).on_hover_text(&hover);
    let origin = properties::origin(prj, obj, k);
    // A block property whose format gives the value: shown, with why it failed if it did. So is
    // a property its definition allows no value of its own for; one kept from before is marked.
    let no_own = !d.field && !d.setting && !d.allows(OverrideLevel::Object);
    if d.read_only || d.class == ObjectClass::Part || !d.editable() || no_own {
        let v = values.display(obj, k);
        let failure = if d.format.is_empty() { None } else { openecraft_core::block_format::error(prj, obj, k) };
        let kept = properties::unapplied(prj, obj, k);
        ui.horizontal(|ui| {
            ui.set_min_width(VALUE_WIDTH);
            if v.is_empty() {
                ui.weak("–");
            } else {
                let shown = ui.add(egui::Label::new(v).truncate());
                if let Some(message) = failure {
                    shown.on_hover_text(message);
                }
            }
            if let Some(kept) = &kept {
                ui.label(RichText::new("!").color(ui.visuals().warn_fg_color)).on_hover_text(tr_fmt!("A value of its own ({}) is kept but does not apply: the definition allows no value per object", d.format(kept)));
                if !d.read_only && d.protection.is_none() && icons::button(ui, Icon::Delete, tr("Remove the value")).clicked() {
                    edits.push(GridEdit::Set(k.to_string(), String::new()));
                }
            }
        });
        return;
    }
    if !d.setting && properties::project_value_allowed(d, k) {
        project_menu(values, obj, &title, k, d, edits);
    }
    let own = if d.field {
        values.get(obj, k)
    } else if d.setting {
        openecraft_core::settings::project_value(prj, k).unwrap_or_default()
    } else {
        properties::stored(prj, obj, k).unwrap_or_default().to_string()
    };
    let inherited = if own.is_empty() && !d.field { values.display(obj, k) } else { String::new() };
    // A block property that may be overridden shows the failure of its format as the hint.
    let failure = if d.format.is_empty() || !own.is_empty() { None } else { openecraft_core::block_format::error(prj, obj, k) };
    let mut commit = None;
    let mut freeze = false;
    ui.horizontal(|ui| {
        ui.set_min_width(VALUE_WIDTH);
        // The letter-code class is text (plugins add classes) chosen from the project's classes.
        let classes = k == letter_codes::DEVICE_CLASS;
        match d.ty {
            _ if classes || matches!(d.ty, DataType::Bool | DataType::Choice) => {
                let mut v = own.clone();
                let options: Vec<(String, String)> = if d.ty == DataType::Bool {
                    vec![("true".into(), tr("Yes").into()), ("false".into(), tr("No").into())]
                } else if classes {
                    letter_codes::classes(prj)
                } else {
                    d.choices.iter().map(|c| (c.clone(), d.choice_title(c))).collect()
                };
                // The class of a device without its own: the one of its symbol or part.
                let inherited = match obj {
                    Object::Device(tag) if classes => letter_codes::class_of_device(prj, tag).map(|c| letter_codes::class_title_in(prj, &c.class)).unwrap_or_default(),
                    _ if d.ty == DataType::Choice => d.choice_title(&inherited),
                    _ => inherited.clone(),
                };
                let shown = if v.is_empty() { inherited } else { options.iter().find(|o| o.0 == v).map_or_else(|| d.format(&v), |o| o.1.clone()) };
                let shown = if v.is_empty() && !shown.is_empty() { RichText::new(shown).weak() } else { RichText::new(shown) };
                let combo = egui::ComboBox::from_id_salt(("pval", k)).selected_text(shown).width(150.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut v, String::new(), "–");
                    for (value, title) in &options {
                        ui.selectable_value(&mut v, value.clone(), title);
                    }
                });
                if let Some(hint) = origin_hint(origin) {
                    combo.response.on_hover_text(hint);
                }
                if v != own {
                    commit = Some(v);
                }
            }
            _ => {
                let group = if d.ty == DataType::Quantity { d.unit_group() } else { None };
                let unit = st.units.get(k).cloned().unwrap_or_default();
                // A quantity is stored in SI: the field holds its number in the unit of the chooser.
                let shown_own = if group.is_some() { d.edit_text(&own, &unit) } else { own.clone() };
                let mut text = match &st.editing {
                    Some((ek, t)) if ek == k => t.clone(),
                    _ => shown_own.clone(),
                };
                let hint = if inherited.is_empty() && group.is_none() { RichText::new(&d.unit) } else { RichText::new(&inherited) };
                let edit = if d.ty == DataType::MultiLine {
                    egui::TextEdit::multiline(&mut text).desired_rows(2)
                } else {
                    egui::TextEdit::singleline(&mut text)
                };
                let r = ui.add(edit.hint_text(hint).desired_width(150.0));
                let r = match origin_hint(origin) {
                    Some(hint) => r.on_hover_text(hint),
                    None => r,
                };
                let r = match &failure {
                    Some(message) => r.on_hover_text(message.as_str()),
                    None => r,
                };
                if r.changed() {
                    st.editing = Some((k.to_string(), text.clone()));
                }
                if r.lost_focus() {
                    if let Some((_, t)) = st.editing.take_if(|(ek, _)| ek == k) {
                        if t != shown_own {
                            commit = Some(d.entry_text(&t, &unit));
                        }
                    }
                }
                if let Some(g) = group {
                    let shown = d.view_unit(&unit).map_or("", |u| u.symbol);
                    egui::ComboBox::from_id_salt(("pvunit", k)).selected_text(shown).width(54.0).show_ui(ui, |ui| {
                        for u in g.units() {
                            if ui.selectable_label(u.symbol == shown, u.symbol).clicked() {
                                st.units.insert(k.to_string(), u.symbol.to_string());
                            }
                        }
                    });
                }
            }
        }
        if !d.unit.is_empty() && !matches!(d.ty, DataType::Bool | DataType::Choice) && d.unit_group().is_none() {
            ui.weak(&d.unit);
        }
        if origin == Origin::Stored && !d.field {
            if properties::overridden(prj, obj, k) {
                let (value, level) = properties::inherited_origin(prj, obj, k).unwrap_or((String::new(), Origin::None));
                let mut text = tr_fmt!("Overridden: inherited value is {}", d.format(&value));
                if let Some(level) = origin_hint(level) {
                    text = format!("{text}\n{level}");
                }
                ui.label(RichText::new("*").color(ui.visuals().warn_fg_color)).on_hover_text(text);
                if icons::button(ui, Icon::Undo, tr("Reset to inherited")).clicked() {
                    commit = Some(String::new());
                }
            } else if icons::button(ui, Icon::Delete, tr("Remove the value")).clicked() {
                commit = Some(String::new());
            }
        }
        if !d.format.is_empty() && origin == Origin::Model && failure.is_none() && d.editable() && icons::button(ui, Icon::Freeze, tr("Freeze the value of the format as a value of its own")).clicked() {
            freeze = true;
        }
    });
    if freeze {
        edits.push(GridEdit::Freeze(k.to_string()));
    }
    if let Some(v) = commit {
        edits.push(GridEdit::Set(k.to_string(), v));
    }
}

/// The menu of a row's name: the value shown set for the whole project, or the project value cleared (roadmap 2.14).
fn project_menu(values: Reader<'_>, obj: &Object, title: &egui::Response, k: &str, d: &PropDef, edits: &mut Vec<GridEdit>) {
    let prj = values.prj;
    let value = values.get(obj, k);
    let project = properties::project_default(prj, k);
    title.context_menu(|ui| {
        if ui.add_enabled(!value.is_empty() && properties::from_map(d, project) != value, egui::Button::new(tr("Set this value for the whole project"))).clicked() {
            edits.push(GridEdit::Project(k.to_string(), value.clone()));
        }
        if ui.add_enabled(!project.is_empty(), egui::Button::new(tr("Clear the value for the project"))).clicked() {
            edits.push(GridEdit::Project(k.to_string(), String::new()));
        }
    });
}

/// Where an inherited value comes from, as the hover text of its field.
fn origin_hint(origin: Origin) -> Option<String> {
    use openecraft_core::settings::SettingLevel;
    let level = |l: SettingLevel| tr_fmt!("From: {}", tr(l.title()));
    Some(match origin {
        Origin::FunctionDefinition => tr("From the function definition").into(),
        Origin::Part => tr("From the part data").into(),
        Origin::Region => tr("From a region that contains it").into(),
        Origin::Project => tr("Set for the project").into(),
        Origin::User => level(SettingLevel::User),
        Origin::Workstation => level(SettingLevel::Workstation),
        Origin::Company => level(SettingLevel::Company),
        Origin::Default => tr("Default of the definition").into(),
        _ => return None,
    })
}

/// Menu that offers the property keys of some object classes; returns the chosen key.
/// `editable`: only properties that can have values (function definition defaults).
pub fn key_picker(ui: &mut egui::Ui, prj: &Project, classes: &[ObjectClass], editable: bool, label: &str) -> Option<String> {
    key_picker_at(ui, prj, classes, editable, None, label)
}

/// [`key_picker`] that offers only the properties whose value may be set at `level`.
pub fn key_picker_at(ui: &mut egui::Ui, prj: &Project, classes: &[ObjectClass], editable: bool, level: Option<OverrideLevel>, label: &str) -> Option<String> {
    let mut picked = None;
    // Stays open while the filter and index fields are used.
    let config = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    egui::containers::menu::MenuButton::new(label).config(config).ui(ui, |ui| {
        let id = ui.scope_id().with("key_filter");
        let mut f: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        ui.add(egui::TextEdit::singleline(&mut f).hint_text(tr("Filter")).desired_width(200.0));
        let fl = f.to_lowercase();
        egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
            for c in classes {
                let defs: Vec<&PropDef> = properties::all_defs(prj).filter(|d| d.class == *c && (!editable || (!d.read_only && !d.field)) && !openecraft_core::settings::machine_only(&d.key) && level.is_none_or(|l| d.allows(l)) && (fl.is_empty() || d.title().to_lowercase().contains(&fl) || d.key.contains(&fl))).collect();
                if defs.is_empty() {
                    continue;
                }
                ui.label(RichText::new(c.title()).strong());
                for d in defs {
                    if d.indices == 0 {
                        if ui.button(d.title()).on_hover_text(&d.key).clicked() {
                            picked = Some(d.key.clone());
                        }
                        continue;
                    }
                    ui.horizontal(|ui| {
                        let iid = id.with(&d.key);
                        let mut i: u16 = ui.data_mut(|x| x.get_temp(iid)).unwrap_or(1);
                        ui.add(egui::DragValue::new(&mut i).range(1..=d.indices).clamp_existing_to_range(true));
                        if ui.button(d.title()).on_hover_text(&d.key).clicked() {
                            picked = Some(format!("{}[{i}]", d.key));
                        }
                        ui.data_mut(|x| x.insert_temp(iid, i));
                    });
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(id, f));
        if picked.is_some() {
            ui.close();
        }
    });
    picked
}

/// Function definition of a symbol, with the definitions it can take; gives the key of the one picked.
pub fn function_def_combo(ui: &mut egui::Ui, prj: &Project, symbol_id: u64) -> Option<String> {
    let (_, s) = properties::find_symbol(prj, symbol_id)?;
    let current = functions::of_symbol(prj, s).map(|d| (d.key.clone(), d.title())).unwrap_or_default();
    let options: Vec<(String, String, bool)> = functions::fitting(prj, s).into_iter().map(|d| (d.key.clone(), d.title(), d.builtin)).collect();
    let mut chosen = None;
    egui::ComboBox::from_id_salt("fn_def").selected_text(current.1).width(170.0).show_ui(ui, |ui| {
        for (key, title, builtin) in &options {
            let text = if *builtin { RichText::new(title) } else { RichText::new(title).strong() };
            if ui.selectable_label(*key == current.0, text).clicked() {
                chosen = Some(key.clone());
            }
        }
    });
    chosen
}

// ------------------------------------------------------------------------ steps

/// Said when what a step is to change is not as it was shown.
fn stale() -> String {
    tr("The list changed since it was shown. Try again.").into()
}

/// The function definition or placement scheme `edit` instead of the project's, as an edit that stays open while the
/// user types or drags: one undo step at the commit after the gesture.
pub fn open_edit(session: &mut Session, edit: Edit) -> Result<(), String> {
    let before = session.prj.property_db.clone();
    let mut after = before.clone();
    match edit {
        Edit::Function(mut def) => {
            let at = after.functions.iter().position(|d| d.key == def.key).ok_or_else(stale)?;
            // The rules of `define_function`, but pairs that no longer fit stay while the symbol or
            // the points are typed: the field marks them.
            functions::follow_through(&after.functions[at], &mut def);
            if let Ok(t) = functions::refit_through(&def, &functions::through_points(&session.prj, &def)) {
                def.through = t;
            }
            after.functions[at] = def;
        }
        Edit::Scheme(scheme) => {
            let at = after.schemes.iter().position(|s| s.name == scheme.name).ok_or_else(stale)?;
            after.schemes[at] = scheme;
        }
    }
    if before.same(&after) {
        return Ok(());
    }
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::property_db(before), FieldValue::property_db(after));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// Runs the click `step` as one undo step; one refused changes nothing and gives the reason. On success the pane
/// state `st` follows (a draft saved is closed, a definition made is selected); a text for the user may come with it.
pub fn properties_step(session: &mut Session, plugins: &Plugins, st: &mut PropertiesUi, step: Step) -> Result<Option<String>, String> {
    match step {
        Step::Define(draft) => {
            edit_copy(session, "save_user_property", |prj| draft_definition(*draft).and_then(|d| properties::define(prj, d)))?;
            st.set_draft(None);
        }
        Step::Undefine(key, id) => {
            if !session.prj.property_db.properties.iter().any(|d| d.key == key && d.id == id) {
                return Err(stale());
            }
            let answer = super::plugins_ui::run_named(session, plugins, "remove_property_definition", serde_json::json!({ "key": key }))?;
            return Ok(Some(tr_fmt!("Property removed with {} values", answer["values_removed"].as_u64().unwrap_or(0))));
        }
        Step::DeriveFunction(key) => {
            let mut made = String::new();
            edit_copy(session, "derive_function_definition", |prj| {
                let from = functions::get(prj, &key).cloned().ok_or_else(stale)?;
                let new = functions::derive(prj, &from);
                made = new.key.clone();
                functions::define(prj, new)
            })?;
            st.function = made;
        }
        Step::DeleteFunction(key) => {
            super::plugins_ui::run_named(session, plugins, "remove_function_definition", serde_json::json!({ "key": key }))?;
            if st.function == key {
                st.function.clear();
            }
        }
        Step::AddDefault(function, key) => edit_copy(session, "add_function_default", |prj| {
            prj.property_db.functions.iter_mut().find(|d| d.key == function).ok_or_else(stale)?.defaults.entry(key).or_default();
            Ok(())
        })?,
        Step::RemoveDefault(function, key) => edit_copy(session, "remove_function_default", |prj| {
            prj.property_db.functions.iter_mut().find(|d| d.key == function).and_then(|d| d.defaults.remove(&key)).map(|_| ()).ok_or_else(stale)
        })?,
        Step::NewScheme(name) => {
            edit_copy(session, "new_property_scheme", |prj| {
                if props::scheme(prj, &name).is_some() {
                    return Err(tr_fmt!("{} exists already", name));
                }
                props::define_scheme(prj, Scheme { name: name.clone(), ..Default::default() })
            })?;
            st.scheme = name;
            st.new_scheme.clear();
        }
        Step::DuplicateScheme(name) => {
            let mut made = String::new();
            edit_copy(session, "duplicate_property_scheme", |prj| {
                let scheme = props::scheme(prj, &name).cloned().ok_or_else(stale)?;
                // A free name, as `functions::derive` finds one.
                made = tr_fmt!("{} (copy)", scheme.title());
                let mut n = 1;
                while props::scheme(prj, &made).is_some() {
                    n += 1;
                    made = tr_fmt!("{} (copy {})", scheme.title(), n);
                }
                props::define_scheme(prj, Scheme { name: made.clone(), builtin: false, ..scheme })
            })?;
            st.scheme = made;
        }
        Step::DeleteScheme(name) => {
            edit_copy(session, "delete_property_scheme", |prj| {
                if !prj.property_db.schemes.iter().any(|s| s.name == name) {
                    return Err(stale());
                }
                props::remove_scheme(prj, &name);
                Ok(())
            })?;
            if st.scheme == name {
                st.scheme.clear();
            }
        }
        Step::AddEntry(name, key) => edit_copy(session, "add_scheme_property", |prj| {
            let s = prj.property_db.schemes.iter_mut().find(|s| s.name == name).ok_or_else(stale)?;
            let y = s.entries.iter().map(|e| e.offset.y + 2.8).fold(0.0, f32::max);
            s.entries.push(PlacedProp { key, offset: openecraft_core::geom::p(0.0, y), ..Default::default() });
            Ok(())
        })?,
        Step::RemoveEntry(name, row, key) => edit_copy(session, "remove_scheme_property", |prj| {
            let s = prj.property_db.schemes.iter_mut().find(|s| s.name == name).ok_or_else(stale)?;
            if s.entries.get(row).is_none_or(|e| e.key != key) {
                return Err(stale());
            }
            s.entries.remove(row);
            Ok(())
        })?,
        Step::Reapply(name) => {
            let answer = super::plugins_ui::run_named(session, plugins, "apply_property_scheme", serde_json::json!({ "name": name }))?;
            return Ok(Some(tr_fmt!("Scheme placed again at {} symbols", answer["symbols"].as_u64().unwrap_or(0))));
        }
        Step::Set(obj, key, value) => edit_copy(session, "set_property_value", |prj| {
            if !obj.exists(prj) {
                return Err(stale());
            }
            openecraft_core::tables::set_property(prj, &obj, &key, &value)
        })?,
        Step::Freeze(obj, key) => edit_copy(session, "freeze_property_value", |prj| {
            if !obj.exists(prj) {
                return Err(stale());
            }
            properties::freeze(prj, &obj, &key).map(|_| ())
        })?,
        Step::Project(key, value) => edit_copy(session, "set_project_value", |prj| properties::set_project_default(prj, &key, &value))?,
        Step::Import(library) => {
            let mut n = 0;
            edit_copy(session, "import_property_library", |prj| {
                n = properties::merge_library(prj, *library);
                Ok(())
            })?;
            return Ok(Some(tr_fmt!("Imported {} entries of the property library", n)));
        }
    }
    Ok(None)
}

/// Runs the steps the pane drew, the open edit first: the texts for the user (refusals too); a value that was refused
/// is shown by its grid instead.
pub fn run_steps(session: &mut Session, plugins: &Plugins, st: &mut PropertiesUi, out: Out) -> Vec<String> {
    let mut notices = Vec::new();
    if let Some(edit) = out.edit {
        notices.extend(open_edit(session, edit).err());
    }
    for step in out.steps {
        let value = matches!(step, Step::Set(..) | Step::Freeze(..) | Step::Project(..));
        match properties_step(session, plugins, st, step) {
            Ok(notice) => {
                if value {
                    st.values_grid.error = None;
                }
                notices.extend(notice);
            }
            Err(e) if value => st.values_grid.error = Some(e),
            Err(e) => notices.push(e),
        }
    }
    notices
}

/// The field of the pairs a definition's current passes through.
fn through_field(ui: &mut egui::Ui, def: &mut FunctionDef, points: &[String]) {
    // While the field has focus the typed text stays, with the stored pairs it was typed over;
    // the definition keeps its pairs until the text is valid. Stored once edited, empty
    // included: none. The typed text goes when the stored pairs change otherwise (undo), and
    // without focus the stored pairs show, marked where they do not fit the symbol and points.
    let id = ui.make_persistent_id(("fn_through", def.key.as_str()));
    let typed = id.with("typed");
    let stored = def.through_effective().0.to_string();
    let kept = ui.memory(|m| m.has_focus(id)).then(|| ui.data(|m| m.get_temp::<(String, String)>(typed))).flatten().filter(|(_, base)| *base == stored);
    let (mut text, mut base) = kept.unwrap_or_else(|| (stored.clone(), stored));
    let r = ui.add(egui::TextEdit::singleline(&mut text).id(id)).on_hover_text(tr("Pairs of connection points the current passes through, e.g. 1:2 3:4 5:6 N:N' (a direct energy meter); empty: none"));
    let checked = functions::check_through(&text, points);
    if let (Ok(norm), true) = (&checked, r.changed()) {
        def.through = Some(norm.clone());
        base = def.through_effective().0.to_string();
    }
    let error = if r.has_focus() { checked.err() } else { functions::refit_through(def, points).err() };
    if r.has_focus() {
        ui.data_mut(|m| m.insert_temp(typed, (text, base)));
    } else {
        ui.data_mut(|m| m.remove::<(String, String)>(typed));
    }
    let inherited = !r.has_focus() && def.through_effective().1;
    if let Some(e) = error {
        r.on_hover_text(e);
    }
    if inherited {
        ui.weak(tr("inherited from the symbol"));
    }
}

/// The pairs a definition's current passes through, marked where inherited from the
/// built-in definition of the symbol it is placed on.
fn through_label(ui: &mut egui::Ui, d: &FunctionDef) {
    let (text, inherited) = d.through_effective();
    ui.horizontal(|ui| {
        ui.label(text);
        if inherited {
            ui.weak(tr("inherited from the symbol"));
        }
    });
}

#[cfg(test)]
mod tests;
