//! Project templates in the editor: the templates of the backstage (the bundled ones
//! and those of the user: the templates folder the command line shares, in the
//! browser the storage of the editor), the values asked for by a parametric template,
//! saving the project as a template and the Template pane (name, parameters, formulas
//! and the conditions of the pages).

use super::{edit_copy, keep_refusal, show_refusal, stale_list};
use crate::session::Session;
use egui::RichText;
use openecraft_core::engine::{self, FieldValue, Op, TypedOp};
use openecraft_core::model::Project;
use openecraft_core::project_templates::{self as templates, TemplateFormula, TemplateParameter};
use openecraft_i18n::tr;
use openecraft_ui::icons::{self, Icon};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Storage key of the templates of the user where there is no templates folder.
pub const STORAGE_KEY: &str = "project_templates";

#[derive(Default)]
pub struct TemplatesUi {
    pub open: bool,
    /// Templates of the user kept by the editor (browser).
    pub stored: Vec<Project>,
    /// The templates to choose from; read again after a change.
    pub library: Option<Vec<(Project, bool)>>,
    pub errors: Vec<String>,
    pub start: Option<Start>,
    pub save: Option<Save>,
    /// The names of the templates used lately, last first (`crate::recent`).
    pub recent: Vec<String>,
}

/// A template a project is started from: the name, creator and date of the project and
/// the values of the parameters of a parametric template.
pub struct Start {
    pub template: Project,
    pub values: BTreeMap<String, String>,
    pub name: String,
    /// Created by and the date of the new project.
    pub creator: String,
    pub date: String,
    /// The project takes up the US conventions (`openecraft_core::us::adopt`); off: metric and IEC.
    pub us: bool,
}

/// The project to save as a template.
pub struct Save {
    pub name: String,
    pub description: String,
}

impl TemplatesUi {
    /// With the templates of the user kept by the editor.
    pub fn new(stored: Vec<Project>) -> TemplatesUi {
        TemplatesUi { stored, ..Default::default() }
    }

    /// Reads the templates again when they are shown next.
    pub fn reload(&mut self) {
        self.library = None;
    }
}

/// Folder of the templates of the user; `None` in the browser.
pub fn folder() -> Option<PathBuf> {
    openecraft_client::places::templates_dir()
}

/// Where the pane keeps the reason of a refused click.
pub const ERROR_KEY: &str = "template_error";

/// A click of the pane that adds or removes a row: one undo step each.
pub enum Step {
    /// A new parameter, named after the number of the parameters.
    AddParameter,
    /// Removes the parameter of the row and the name; refused when the row holds another name now.
    DeleteParameter(usize, String),
    /// A new formula, named after the number of the formulas.
    AddFormula,
    /// Removes the formula of the row and the name; refused when the row holds another name now.
    DeleteFormula(usize, String),
}

/// The fields the pane edits: the template and the condition of every page.
pub struct Draft {
    pub template: templates::TemplateDefinition,
    pub conditions: Vec<String>,
}

/// The Template pane: the project as a template; true when the user asks to save it as a template. The fields
/// edit a copy that becomes an edit of the session while it is typed (one undo step when the typing ends); the
/// clicks that add or remove a row are steps of their own, a refused one shows its reason on top of the pane.
pub fn template_pane(session: &mut Session, ui: &mut egui::Ui) -> bool {
    show_refusal(ui, ERROR_KEY);
    let defaults: BTreeMap<String, String> = templates::values(&session.prj.template, &BTreeMap::new()).unwrap_or_default().into_iter().collect();
    let problems = templates::problems(&session.prj);
    let (name_hint, mut steps) = (session.prj.info.name.clone(), Vec::new());
    let mut prj = Draft { template: session.prj.template.clone(), conditions: session.prj.pages.iter().map(|p| p.condition.clone()).collect() };
    let mut save = false;
    egui::ScrollArea::vertical().id_salt("template_pane").auto_shrink([false, false]).show(ui, |ui| {
        ui.weak(tr("Parameters are asked for when a project is started from the template; formulas work out further values. Both fill {NAME} in the texts of the project. A page with a condition (REPORTS=yes) is left out when it does not hold."));
        ui.add_space(4.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            egui::Grid::new("template_info").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                ui.label(tr("Name"));
                ui.add(egui::TextEdit::singleline(&mut prj.template.name).hint_text(name_hint).desired_width(260.0));
                ui.end_row();
                ui.label(tr("Description"));
                ui.add(egui::TextEdit::singleline(&mut prj.template.description).desired_width(f32::INFINITY));
                ui.end_row();
            });
        });
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header_with(ui, tr("Parameters"), |ui| {
                if icons::text_button(ui, Icon::Plus, tr("Parameter")).clicked() {
                    steps.push(Step::AddParameter);
                }
            });
            egui::ScrollArea::horizontal().id_salt("template_parameters_scroll").auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("template_parameters").striped(true).num_columns(7).spacing([10.0, 4.0]).show(ui, |ui| {
                    for h in [tr("Name"), tr("Label"), tr("Unit"), tr("Default"), tr("Choices (separated by commas)"), tr("Numeric"), ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (i, p) in prj.template.parameters.iter_mut().enumerate() {
                        ui.add_sized([100.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut p.name));
                        ui.add_sized([160.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut p.label));
                        ui.add_sized([40.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut p.unit));
                        ui.add_sized([90.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut p.default));
                        let mut choices = p.choices.join(", ");
                        if ui.add_sized([140.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut choices)).changed() {
                            p.choices = choices.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
                        }
                        ui.checkbox(&mut p.number, "");
                        if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                            steps.push(Step::DeleteParameter(i, p.name.clone()));
                        }
                        ui.end_row();
                    }
                });
            });
        });
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header_with(ui, tr("Formulas"), |ui| {
                if icons::text_button(ui, Icon::Plus, tr("Formula")).on_hover_text(tr("sqrt, abs, round(x, digits), ceil, floor, min, max, if(condition, then, else), step(x, limit, value, …, otherwise); & joins texts")).clicked() {
                    steps.push(Step::AddFormula);
                }
            });
            egui::ScrollArea::horizontal().id_salt("template_formulas_scroll").auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("template_formulas").striped(true).num_columns(6).spacing([10.0, 4.0]).show(ui, |ui| {
                    for h in [tr("Name"), tr("Label"), tr("Unit"), tr("Formula"), tr("Value"), ""] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (i, f) in prj.template.formulas.iter_mut().enumerate() {
                        ui.add_sized([100.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut f.name));
                        ui.add_sized([160.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut f.label));
                        ui.add_sized([40.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut f.unit));
                        ui.add_sized([320.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut f.formula).hint_text(tr("e.g. round(POWER_KW * 2, 1)")));
                        ui.label(defaults.get(&f.name).cloned().unwrap_or_default());
                        if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                            steps.push(Step::DeleteFormula(i, f.name.clone()));
                        }
                        ui.end_row();
                    }
                });
            });
        });
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            openecraft_ui::ui_kit::card_header(ui, tr("Page conditions"));
            egui::ScrollArea::horizontal().id_salt("template_pages_scroll").auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("template_pages").striped(true).num_columns(3).spacing([10.0, 4.0]).show(ui, |ui| {
                    for h in [tr("Page"), tr("Description"), tr("Condition")] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (pg, condition) in session.prj.pages.iter().zip(&mut prj.conditions) {
                        ui.label(&pg.name);
                        ui.label(&pg.description);
                        ui.add_sized([200.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(condition).hint_text(tr("always")));
                        ui.end_row();
                    }
                });
            });
        });
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            for p in &problems {
                ui.colored_label(crate::style::lock(), p);
            }
            save = icons::text_button(ui, Icon::Template, tr("Save as project template…")).clicked();
        });
    });
    let writes = session.prj.writes();
    let mut error = open_template(session, prj).err();
    let acted = !steps.is_empty() || session.prj.writes() != writes;
    for step in steps {
        if let Err(e) = template_step(session, step) {
            error = Some(e);
        }
    }
    keep_refusal(ui.ctx(), ERROR_KEY, error, acted);
    save
}

/// The template and the page conditions `after` instead of the project's, as an edit that stays open while the
/// user types: one undo step at the commit after the gesture.
pub fn open_template(session: &mut Session, after: Draft) -> Result<(), String> {
    let prj: &Project = &session.prj;
    let conditions_changed = prj.pages.len() != after.conditions.len() || prj.pages.iter().zip(&after.conditions).any(|(p, c)| p.condition != *c);
    let mut ops = Vec::new();
    if after.template != prj.template {
        ops.push(TypedOp::set_field(FieldValue::template(prj.template.clone()), FieldValue::template(after.template)));
    }
    if conditions_changed {
        // Only here the project is copied: the conditions are page fields, set by the pages' ids (old files may repeat them).
        let mut next = prj.clone();
        for (pg, c) in next.pages.iter_mut().zip(after.conditions) {
            pg.condition = c;
        }
        ops.extend(engine::diff(prj, &next));
    }
    if ops.is_empty() {
        return Ok(());
    }
    session.apply_ops(ops.into_iter().map(Op::Typed).collect()).map_err(|e| e.to_string())
}

/// Runs the click `step` as one undo step (an edit still open is committed first); a refused one changes nothing.
pub fn template_step(session: &mut Session, step: Step) -> Result<(), String> {
    let stale = || Err(stale_list().to_string());
    match step {
        Step::AddParameter => edit_copy(session, "add_template_parameter", |prj| {
            let n = prj.template.parameters.len() + 1;
            prj.template.parameters.push(TemplateParameter { name: format!("PARAMETER{n}"), ..Default::default() });
            Ok(())
        }),
        Step::DeleteParameter(i, name) => edit_copy(session, "delete_template_parameter", |prj| {
            if prj.template.parameters.get(i).is_none_or(|p| p.name != name) {
                return stale();
            }
            prj.template.parameters.remove(i);
            Ok(())
        }),
        Step::AddFormula => edit_copy(session, "add_template_formula", |prj| {
            let n = prj.template.formulas.len() + 1;
            prj.template.formulas.push(TemplateFormula { name: format!("VALUE{n}"), formula: "0".into(), ..Default::default() });
            Ok(())
        }),
        Step::DeleteFormula(i, name) => edit_copy(session, "delete_template_formula", |prj| {
            if prj.template.formulas.get(i).is_none_or(|f| f.name != name) {
                return stale();
            }
            prj.template.formulas.remove(i);
            Ok(())
        }),
    }
}

/// The label of a parameter or formula in the current language, else its name.
pub fn label(label: &str, name: &str) -> String {
    if label.is_empty() { name.to_string() } else { templates::shown(label) }
}
