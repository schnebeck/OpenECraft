//! Electrical calculations: supply and installation conditions, short circuit and
//! selectivity, loads and power supply budgets, safety functions (ISO 13849-1) and
//! the rule libraries / customer rule sets the project is verified against.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::tr;
use openecraft_core::electrical::Electrical;
use openecraft_core::engine::{FieldValue, TypedOp};
use openecraft_core::table::Table;
use openecraft_core::rules::{Condition, Level, LimitOverrides, Op, RuleSet, Scope};
use egui::{Color32, RichText};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Supply,
    ShortCircuit,
    Loads,
    Safety,
    Rules,
}

#[derive(Default)]
pub struct ElectricalUi {
    pub open: bool,
    pub tab: Tab,
    /// Customer rule set being edited.
    pub rule_set: Option<usize>,
}

/// A report table with a jump button per row that has a target.
pub fn table_grid(ui: &mut egui::Ui, id: &str, t: &Table, jump: &mut Option<(usize, u64)>) {
    if t.rows.is_empty() {
        ui.weak(tr("Nothing to show."));
        return;
    }
    egui::ScrollArea::both().id_salt(id).max_height(260.0).auto_shrink([false, true]).show(ui, |ui| table_rows(ui, id, t, jump));
}

/// The header and the rows of [`table_grid`], without a scroll area of their own.
pub fn table_rows(ui: &mut egui::Ui, id: &str, t: &Table, jump: &mut Option<(usize, u64)>) {
    egui::Grid::new(id).striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
        ui.label("");
        for h in t.header_texts() {
            ui.label(RichText::new(h).strong());
        }
        ui.end_row();
        for (row, target) in t.rows.iter().zip(&t.targets) {
            match target {
                Some(tg) => {
                    if icons::button(ui, Icon::Next, tr("Click to show")).clicked() {
                        *jump = Some(*tg);
                    }
                }
                None => {
                    ui.label("");
                }
            }
            for c in row {
                ui.label(c);
            }
            ui.end_row();
        }
    });
}

pub fn combo<T: PartialEq + Copy>(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut T, all: &[T], title: impl Fn(T) -> String) {
    egui::ComboBox::from_id_salt(id).selected_text(title(*value)).show_ui(ui, |ui| {
        for x in all {
            ui.selectable_value(value, *x, title(*x));
        }
    });
}

/// An optional limit: checkbox and value.
pub fn limit_num(ui: &mut egui::Ui, label: &str, v: &mut Option<f32>, default: f32, suffix: &str, speed: f64) {
    let mut on = v.is_some();
    ui.checkbox(&mut on, label);
    match (on, v.as_mut()) {
        (true, Some(x)) => {
            ui.add(egui::DragValue::new(x).speed(speed).range(0.0..=100000.0).clamp_existing_to_range(false).suffix(suffix));
        }
        (true, None) => *v = Some(default),
        (false, _) => {
            *v = None;
            ui.label("");
        }
    }
    ui.end_row();
}

pub fn limit_flag(ui: &mut egui::Ui, label: &str, v: &mut Option<bool>) {
    let mut on = v.unwrap_or(false);
    // Written on a click only: a `Some(false)` of an imported rule set stays as it is while shown.
    if ui.checkbox(&mut on, label).changed() {
        *v = on.then_some(true);
    }
    ui.label("");
    ui.end_row();
}

pub fn condition_edit(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug + Copy, c: &mut Condition, scope: Scope) {
    egui::ComboBox::from_id_salt((id, "field")).selected_text(&c.field).width(110.0).show_ui(ui, |ui| {
        for f in scope.fields() {
            ui.selectable_value(&mut c.field, f.to_string(), *f);
        }
    });
    ui.add(egui::TextEdit::singleline(&mut c.field).desired_width(90.0)).on_hover_text(tr("Field; tech:<name> for tech data of parts, prop:<name> for project properties"));
    combo(ui, (id, "op"), &mut c.op, &Op::ALL, |o| o.title().into());
    if c.op.needs_value() {
        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut c.value, 110.0));
    }
}

pub fn result_color(ok: bool) -> Color32 {
    if ok {
        crate::style::ok()
    } else {
        crate::style::error()
    }
}

/// What the user did in the pane beside editing values, done after drawing as one undo step each.
/// Items are named by their index.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    AddCoordination,
    RemoveCoordination(usize),
    AddSafety,
    RemoveSafety(usize),
    /// Adds a subsystem to the safety function.
    AddSubsystem(usize),
    /// Removes the subsystem (safety function, subsystem).
    RemoveSubsystem(usize, usize),
    /// Verifies against the rule library (id) or no longer.
    Library(String, bool),
    AddRuleSet,
    RemoveRuleSet(usize),
    /// Verifies against the customer rule set (index) or no longer.
    RuleSetActive(usize, bool),
    /// Adds a check to the rule set.
    AddCheck(usize),
    /// Removes the check (rule set, check).
    RemoveCheck(usize, usize),
    /// Adds a condition to the check (rule set, check).
    AddCondition(usize, usize),
    /// Removes the condition (rule set, check, condition).
    RemoveCondition(usize, usize, usize),
}

/// The op that sets the electrical data of the project, now `before`, to `after`.
pub fn electrical_op(before: Electrical, after: Electrical) -> TypedOp {
    TypedOp::set_field(FieldValue::electrical(before), FieldValue::electrical(after))
}

/// Customer rule sets `sets` in `el`: they replace those of the same name.
pub fn merge_rule_sets(el: &mut Electrical, sets: Vec<RuleSet>) {
    for s in sets {
        match el.rule_sets.iter_mut().find(|r| r.name == s.name) {
            Some(r) => *r = s,
            None => el.rule_sets.push(s),
        }
    }
}

pub fn rule_set_editor(ui: &mut egui::Ui, ri: usize, r: &mut RuleSet, actions: &mut Vec<Action>) {
    egui::Grid::new("rs_head").num_columns(2).show(ui, |ui| {
        ui.label(tr("Name"));
        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut r.name, 240.0));
        ui.end_row();
        ui.label(tr("Source"));
        ui.add(egui::TextEdit::singleline(&mut r.source).hint_text(tr("Customer, plant or standard")).desired_width(240.0));
        ui.end_row();
        ui.label(tr("Description"));
        ui.add(openecraft_ui::ui_kit::text_field(ui, &mut r.description, 400.0));
        ui.end_row();
    });
    ui.collapsing(tr("Limits"), |ui| {
        let l: &mut LimitOverrides = &mut r.limits;
        egui::Grid::new("rs_limits").num_columns(2).show(ui, |ui| {
            limit_num(ui, tr("Voltage drop"), &mut l.voltage_drop, 5.0, " %", 0.1);
            limit_num(ui, tr("Disconnection of final circuits"), &mut l.disconnect_final, 0.4, " s", 0.01);
            limit_num(ui, tr("Disconnection of distribution circuits"), &mut l.disconnect_distribution, 5.0, " s", 0.1);
            limit_num(ui, tr("Smallest cross-section of power circuits"), &mut l.min_cross_section_power, 1.5, " mm²", 0.05);
            limit_num(ui, tr("Smallest cross-section of control circuits"), &mut l.min_cross_section_control, 0.5, " mm²", 0.05);
            limit_num(ui, tr("Load reserve"), &mut l.load_reserve, 20.0, " %", 1.0);
            limit_num(ui, tr("Highest phase unbalance"), &mut l.max_unbalance, 20.0, " %", 1.0);
            limit_flag(ui, tr("Total selectivity"), &mut l.total_selectivity);
            limit_flag(ui, tr("Shielded drive cables"), &mut l.shield_drive_cables);
            limit_flag(ui, tr("Shielded analogue cables"), &mut l.shield_analog_cables);
            limit_flag(ui, tr("Surge protection"), &mut l.surge_protection);
        });
    });
    ui.label(RichText::new(tr("Checks")).strong());
    ui.weak(tr("Every item of the scope that meets the conditions must meet the requirement."));
    for (ci, c) in r.checks.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                combo(ui, ("ck_scope", ci), &mut c.scope, &Scope::ALL, |s| s.title().into());
                combo(ui, ("ck_level", ci), &mut c.level, &Level::ALL, |l| l.title().into());
                ui.add(egui::TextEdit::singleline(&mut c.message).hint_text(tr("Message")).desired_width(320.0));
                if icons::button(ui, Icon::Delete, tr("Delete")).clicked() {
                    actions.push(Action::RemoveCheck(ri, ci));
                }
            });
            let scope = c.scope;
            for (wi, w) in c.when.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(tr("if"));
                    condition_edit(ui, ("ck_when", ci, wi), w, scope);
                    if icons::button(ui, Icon::Close, tr("Remove")).clicked() {
                        actions.push(Action::RemoveCondition(ri, ci, wi));
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label(tr("then"));
                condition_edit(ui, ("ck_req", ci), &mut c.require, scope);
                if icons::text_button(ui, Icon::Plus, tr("Condition")).clicked() {
                    actions.push(Action::AddCondition(ri, ci));
                }
            });
        });
    }
    if icons::text_button(ui, Icon::Plus, tr("Check")).clicked() {
        actions.push(Action::AddCheck(ri));
    }
}
