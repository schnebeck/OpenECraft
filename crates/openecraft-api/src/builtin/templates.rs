//! Project template commands: the name, parameters and formulas of the open project
//! as a template, with the conditions of its pages (`set_page --condition`), and the
//! project generated from a design specification with the motor starter templates.

use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::Project;
use openecraft_core::project_templates::{self as templates, TemplateFormula, TemplateParameter};
use openecraft_core::design_spec::{self, DesignSpec};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub struct Templates;

impl Plugin for Templates {
    fn info(&self) -> Info {
        info("project_templates", tr_const!("Project templates"), tr_const!("Name, parameters, formulas and page conditions of a project template"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

const NAME: crate::params::Param = param("name", Kind::Str, tr_const!("Name of the placeholder, e.g. POWER_KW for {POWER_KW}: letters, digits and _"));

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "get_template",
        help: tr_const!("Shows the open project as a template: name, parameters, formulas with their values at the defaults, the pages with a condition and the mistakes"),
        params: &[],
        run: |c, a| get_template(c.project(), a),
    },
    CtxSpec {
        name: "set_template",
        help: tr_const!("Changes the name and description of the open project as a template (save_project_template saves it)"),
        params: &[
            optional("name", Kind::Str, tr_const!("Name in the list of templates")),
            optional("description", Kind::Str, tr_const!("Description")),
        ],
        run: set_template,
    },
    CtxSpec {
        name: "set_template_parameter",
        help: tr_const!("Creates or changes a parameter of the template: a value asked for when a project is started from it, filling {NAME} in the texts of the project"),
        params: &[
            NAME,
            optional("label", Kind::Str, tr_const!("Label shown when the value is asked for")),
            optional("unit", Kind::Str, tr_const!("Unit, e.g. kW")),
            optional("default", Kind::Str, tr_const!("Default value")),
            optional("choices", Kind::Str, tr_const!("Allowed values separated by commas (empty: any value)")),
            optional("number", Kind::Bool, tr_const!("The value must be a number")),
        ],
        run: set_template_parameter,
    },
    CtxSpec {
        name: "set_template_formula",
        help: tr_const!("Creates or changes a formula of the template: a value worked out from the parameters and the formulas before it, filling {NAME}"),
        params: &[
            NAME,
            optional("formula", Kind::Str, tr_const!("Formula: numbers, \"texts\", names, + - * / ^, comparisons, & and sqrt, abs, round, ceil, floor, min, max, if, step")),
            optional("label", Kind::Str, tr_const!("Label shown with the value")),
            optional("unit", Kind::Str, tr_const!("Unit, e.g. A")),
        ],
        run: set_template_formula,
    },
    CtxSpec {
        name: "remove_template_parameter",
        help: tr_const!("Removes a parameter or formula of the template"),
        params: &[NAME],
        run: remove_template_parameter,
    },
    CtxSpec {
        name: "generate_from_specification",
        help: tr_const!("Replaces the open project with the project a design specification yields: cover sheet, supply page, the pages of each load under its own function (motors sized from their power and reporting to a PLC input card, socket outlet and lighting circuits, valves switched by a PLC output card) and report pages"),
        params: &[
            optional(
                "specification",
                Kind::Object,
                tr_const!("Design specification: name, description, company, date and loads [{tag (M1), description, kind (motor, outlet, lighting, valve), starter (direct_on_line, star_delta, reversing), power_kw (motors, up to 15)}]"),
            ),
            optional("sheet", Kind::Str, tr_const!("The design specification as a sheet (CSV, ; separated): rows name, description, company, date, then a header row tag;description;kind;starter;power_kw and one load per row")),
        ],
        run: |c, a| c.edit(|prj| generate_from_specification(prj, a)),
    },
];

fn template_json(prj: &Project) -> Value {
    let def = &prj.template;
    let values: BTreeMap<String, String> = templates::values(def, &BTreeMap::new()).unwrap_or_default().into_iter().collect();
    json!({
        "name": def.name,
        "description": def.description,
        "parameters": def.parameters.iter().map(|p| json!({ "name": p.name, "label": p.label, "unit": p.unit, "default": p.default, "choices": p.choices, "number": p.number })).collect::<Vec<_>>(),
        "formulas": def.formulas.iter().map(|f| json!({ "name": f.name, "label": f.label, "unit": f.unit, "formula": f.formula, "value": values.get(&f.name) })).collect::<Vec<_>>(),
        "pages": prj.pages.iter().filter(|p| !p.condition.is_empty()).map(|p| json!({ "page": p.name, "condition": p.condition })).collect::<Vec<_>>(),
        "problems": templates::problems(prj),
    })
}

fn get_template(prj: &Project, _: &Args) -> Result<Value, String> {
    Ok(template_json(prj))
}

pub fn generate_from_specification(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let spec = match (a.value("specification"), a.str("sheet")) {
        (Some(v), None) => serde_json::from_value(v.clone()).map_err(|e| tr_fmt!("Not a valid design specification: {}", e))?,
        (None, Some(sheet)) => DesignSpec::from_rows(&openecraft_core::xlsx::rows_of_csv(sheet))?,
        _ => return Err(tr("Give the design specification either as JSON or as a sheet").into()),
    };
    // The step that replaces the project cannot name objects whose ids repeat: they are repaired first.
    let mut seen = std::collections::HashSet::new();
    if !prj.object_ids().into_iter().all(|id| seen.insert(id)) {
        return Err(tr("Objects of the open project repeat an id: repair them first (Verify project, check_project_data with repair)").into());
    }
    let generated = design_spec::build(&spec)?;
    let copy = prj.working_copy();
    *prj = generated;
    crate::sign_new_project(prj);
    // A new project in the place of a working copy creates its objects as it did.
    prj.go_on_as(&copy);
    Ok(json!({ "name": prj.info.name, "pages": prj.pages.iter().map(|p| json!({ "page": p.name, "description": p.description })).collect::<Vec<_>>(), "devices": prj.devices.len() }))
}

/// The changed template, refused with its first mistake.
fn checked(prj: &Project) -> Result<Value, String> {
    match templates::problems(prj).into_iter().next() {
        Some(p) => Err(p),
        None => Ok(template_json(prj)),
    }
}

fn set_template(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        if let Some(n) = a.str("name") {
            prj.template.name = n.trim().into();
        }
        if let Some(d) = a.str("description") {
            prj.template.description = d.into();
        }
        checked(prj)
    })
}

fn set_template_parameter(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name").trim();
        let def = &mut prj.template;
        let i = match def.parameters.iter().position(|p| p.name == name) {
            Some(i) => i,
            None => {
                def.parameters.push(TemplateParameter { name: name.into(), ..Default::default() });
                def.parameters.len() - 1
            }
        };
        let p = &mut def.parameters[i];
        for (key, field) in [("label", &mut p.label), ("unit", &mut p.unit), ("default", &mut p.default)] {
            if let Some(v) = a.str(key) {
                *field = v.into();
            }
        }
        if let Some(c) = a.str("choices") {
            p.choices = c.split(',').map(str::trim).filter(|c| !c.is_empty()).map(String::from).collect();
        }
        if a.value("number").is_some() {
            p.number = a.flag("number");
        }
        checked(prj)
    })
}

fn set_template_formula(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name").trim();
        let def = &mut prj.template;
        let i = match def.formulas.iter().position(|f| f.name == name) {
            Some(i) => i,
            None => {
                if a.str("formula").is_none_or(|f| f.trim().is_empty()) {
                    return Err(tr_fmt!("A new formula {} needs its formula", name));
                }
                def.formulas.push(TemplateFormula { name: name.into(), ..Default::default() });
                def.formulas.len() - 1
            }
        };
        let f = &mut def.formulas[i];
        for (key, field) in [("formula", &mut f.formula), ("label", &mut f.label), ("unit", &mut f.unit)] {
            if let Some(v) = a.str(key) {
                *field = v.into();
            }
        }
        checked(prj)
    })
}

fn remove_template_parameter(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name").trim();
        let def = &mut prj.template;
        let before = def.parameters.len() + def.formulas.len();
        def.parameters.retain(|p| p.name != name);
        def.formulas.retain(|f| f.name != name);
        if def.parameters.len() + def.formulas.len() == before {
            return Err(tr_fmt!("The template has no parameter {}", name));
        }
        checked(prj)
    })
}

#[cfg(test)]
mod tests;
