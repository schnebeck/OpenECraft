//! Grid connection commands: the country, grid operator and site of the project, the
//! profiles of the grid operators (bundled, imported), the requirements in effect,
//! the free module spaces of the distribution, and the project wizard for meter
//! cabinets that plans or generates a whole project from a few answers.

use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::grid;
use openecraft_core::model::Project;
use openecraft_core::project_wizard::{self as wizard, Wizard};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct GridOperator;

impl Plugin for GridOperator {
    fn info(&self) -> Info {
        info("grid_operator", tr_const!("Grid operator"), tr_const!("Country, grid operator and site of the project, the technical connection conditions of the grid operators and the project wizard for meter cabinets"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

const WIZARD: crate::params::Param = param(
    "wizard",
    Kind::Object,
    tr_const!("Answers of the wizard: country, operator, site {street, postcode, town}, network (TnS, TnCS, TnC, Tt), service_fuse, building (single_family, two_family, apartments, commercial), units, general, heat_pump and charging (none, household, own_meter), heat_pump_kw, charging_points, charging_kw, pv_kwp, pv_full_feed_in, commercial_kw, mounting (ehz, three_point), main_breaker, makers {cabinet, main_breaker, protection, surge}, rows, media, surge, circuits, reserve"),
);

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project in one `Ctx::edit`, so each is one named step of typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "grid_operators",
        help: tr_const!("Lists the countries with national rules and the grid operators of a country; with a postcode or a town those that serve it"),
        params: &[
            optional("country", Kind::Str, tr_const!("Country, e.g. DE (default: that of the project)")),
            optional("postcode", Kind::Str, tr_const!("Postcode of the site")),
            optional("town", Kind::Str, tr_const!("Town of the site")),
        ],
        run: |c, a| grid_operators(c.project(), a),
    },
    CtxSpec {
        name: "grid_requirements",
        help: tr_const!("Shows the rules in effect for the project: the national ones with those of the grid operator, their documents and notes"),
        params: &[],
        run: |c, a| grid_requirements(c.project(), a),
    },
    CtxSpec {
        name: "export_grid_profiles",
        help: tr_const!("The grid operator profiles the project brings along as JSON, or all of them"),
        params: &[optional("all", Kind::Bool, tr_const!("Also the bundled profiles"))],
        run: |c, a| export_grid_profiles(c.project(), a),
    },
    CtxSpec {
        name: "module_fill",
        help: tr_const!("Module spaces of the mounting rails of every enclosure: offered, taken and free"),
        params: &[],
        run: |c, a| module_fill(c.project(), a),
    },
    CtxSpec {
        name: "plan_meter_cabinet",
        help: tr_const!("Plans a meter cabinet and its distribution from the answers of the wizard without changing the project: meters, parts of the chosen manufacturers, cabinets, panels, module spaces and notes"),
        params: &[WIZARD],
        run: |c, a| plan_meter_cabinet(c.project(), a),
    },
    CtxSpec {
        name: "generate_meter_cabinet",
        help: tr_const!("Replaces the open project with the project the wizard generates from its answers: pages, devices, meter cabinets with panels and devices, site and grid operator"),
        params: &[WIZARD],
        run: |c, a| c.edit(|prj| generate_meter_cabinet(prj, a)),
    },
    CtxSpec {
        name: "grid_settings",
        help: tr_const!("Shows or changes the country, the grid operator and the site of the project and the module spaces of the distribution to keep free"),
        params: &[
            optional("country", Kind::Str, tr_const!("Country of the site, e.g. DE (empty: no grid connection)")),
            optional("operator", Kind::Str, tr_const!("Profile id of the grid operator, e.g. de-netze-bw (empty: national rules only)")),
            optional("operator_name", Kind::Str, tr_const!("Name of a grid operator without a profile: the project gets a profile of its own for it, with the national rules")),
            optional("street", Kind::Str, tr_const!("Street and number of the site")),
            optional("postcode", Kind::Str, tr_const!("Postcode of the site")),
            optional("town", Kind::Str, tr_const!("Town of the site")),
            optional("reserve", Kind::Num, tr_const!("Module spaces of the distribution to keep free, %")),
        ],
        run: grid_settings,
    },
    CtxSpec {
        name: "import_grid_profiles",
        help: tr_const!("Takes grid operator profiles (JSON: one profile or a list) into the project, in the place of those of the same id"),
        params: &[param("json", Kind::Str, tr_const!("The profiles as JSON text"))],
        run: import_grid_profiles,
    },
];

fn profile_json(p: &grid::Profile) -> Value {
    json!({
        "id": p.id,
        "name": p.name,
        "country": p.country,
        "verified": p.verified,
        "checked": p.checked,
        "documents": p.documents.iter().map(|d| json!({"title": d.title, "url": d.url})).collect::<Vec<_>>(),
    })
}

fn settings(prj: &Project) -> Value {
    let g = &prj.grid;
    let rules = grid::rules(prj);
    json!({
        "country": g.country,
        "operator": g.operator,
        "operator_name": rules.as_ref().and_then(|r| r.operator.as_ref().map(|o| o.name.clone())).unwrap_or_default(),
        "site": {"street": g.site.street, "postcode": g.site.postcode, "town": g.site.town},
        "reserve": g.reserve,
        "profiles": g.profiles.len(),
    })
}

fn grid_settings(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        if let Some(c) = a.str("country") {
            prj.grid.country = c.trim().to_uppercase();
        }
        if let Some(o) = a.str("operator") {
            let o = o.trim();
            let lib = grid::library(prj);
            if !o.is_empty() && !lib.iter().any(|p| p.id == o && !grid::is_national(p)) {
                return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No grid operator profile {}", o)));
            }
            if let Some(p) = lib.iter().find(|p| p.id == o) {
                prj.grid.country = p.country.clone();
            }
            prj.grid.operator = o.to_string();
        }
        if let Some(name) = a.str("operator_name").map(str::trim).filter(|n| !n.is_empty()) {
            if prj.grid.country.is_empty() {
                return Err(tr_fmt!("The project has no country: set it with {}", "grid_settings"));
            }
            let lib = grid::library(prj);
            prj.grid.operator = match grid::operator_named(&lib, &prj.grid.country, name) {
                Some(p) => p.id.clone(),
                None => {
                    let p = grid::own_profile(&lib, &prj.grid.country, name);
                    let id = p.id.clone();
                    grid::add_profiles(prj, vec![p]);
                    id
                }
            };
        }
        for (name, field) in [("street", &mut prj.grid.site.street), ("postcode", &mut prj.grid.site.postcode), ("town", &mut prj.grid.site.town)] {
            if let Some(v) = a.str(name) {
                *field = v.trim().to_string();
            }
        }
        if let Some(r) = a.num("reserve") {
            if !(0.0..=100.0).contains(&r) {
                return Err(tr_fmt!("{} must lie between {} and {}", "reserve", 0, 100));
            }
            prj.grid.reserve = r;
        }
        Ok(settings(prj))
    })
}

fn grid_operators(prj: &Project, a: &Args) -> Result<Value, String> {
    let lib = grid::library(prj);
    let country = a.str("country").map(|c| c.trim().to_uppercase()).unwrap_or_else(|| prj.grid.country.clone());
    let countries: Vec<Value> = grid::countries(&lib).into_iter().map(|(c, n)| json!({"country": c, "name": n})).collect();
    let operators: Vec<Value> = grid::operators(&lib, &country).into_iter().map(profile_json).collect();
    let (postcode, town) = (a.str("postcode").unwrap_or_default(), a.str("town").unwrap_or_default());
    let found: Vec<Value> = grid::lookup(&lib, &country, postcode, town)
        .into_iter()
        .map(|(p, m)| json!({"id": p.id, "name": p.name, "by": m.key()}))
        .collect();
    Ok(json!({"countries": countries, "country": country, "operators": operators, "suggested": found}))
}

fn grid_requirements(prj: &Project, _: &Args) -> Result<Value, String> {
    let Some(r) = grid::rules(prj) else { return Err(tr_fmt!("The project has no country: set it with {}", "grid_settings")) };
    let (mut notes, mut checks) = (Vec::new(), Vec::new());
    for p in r.national.iter().chain(&r.operator) {
        notes.extend(p.notes.iter().map(|n| json!({"profile": p.id, "note": n})));
        checks.extend(p.checks.iter().map(|c| json!({"profile": p.id, "check": c})));
    }
    Ok(json!({
        "name": r.name(),
        "verified": r.verified(),
        "national": r.national.as_ref().map(profile_json),
        "operator": r.operator.as_ref().map(profile_json),
        "requirements": serde_json::to_value(&r.rules).unwrap_or(Value::Null),
        "notes": notes,
        "checks": checks,
    }))
}

fn import_grid_profiles(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let list = grid::import(a.req("json"))?;
        let ids: Vec<String> = list.iter().map(|p| p.id.clone()).collect();
        grid::add_profiles(prj, list);
        Ok(json!({"imported": ids}))
    })
}

fn export_grid_profiles(prj: &Project, a: &Args) -> Result<Value, String> {
    let list = if a.flag("all") { grid::library(prj) } else { prj.grid.profiles.clone() };
    Ok(json!({"json": grid::export(&list)}))
}

fn module_fill(prj: &Project, _: &Args) -> Result<Value, String> {
    let mut out = Vec::new();
    for e in &prj.layout.enclosures {
        let fill = openecraft_core::panel::modules::fill(prj, e);
        let (all, used) = fill.iter().fold((0.0, 0.0), |(a, u), f| (a + f.modules, u + f.used.min(f.modules)));
        out.push(json!({
            "enclosure": e.name,
            "modules": all,
            "used": used,
            "free": all - used,
            "rails": fill.iter().map(|f| json!({"rail": f.rail, "modules": f.modules, "used": f.used, "free": f.free()})).collect::<Vec<_>>(),
        }));
    }
    Ok(json!({"enclosures": out, "free_percent": grid::free_modules(prj), "reserve": prj.grid.reserve}))
}

fn answers(a: &Args, prj: &Project) -> Result<Wizard, String> {
    let v = a.value("wizard").cloned().unwrap_or(Value::Null);
    let mut w: Wizard = serde_json::from_value(v.clone()).map_err(|e| tr_fmt!("Not valid answers of the wizard: {}", e))?;
    w.check().map_err(|name| super::common::too_large(name, v.get(name)))?;
    if w.profiles.is_empty() {
        w.profiles = prj.grid.profiles.clone();
    }
    Ok(w)
}

/// The plan of the wizard as JSON.
pub fn plan_json(plan: &wizard::Plan) -> Value {
    json!({
        "rules": plan.rules.as_ref().map(|r| r.name()),
        "meters": plan.meters.iter().map(|m| json!({
            "function": m.function,
            "title": m.title,
            "mounting": m.mounting.key(),
            "transformer": m.transformer,
            "main_breaker": m.main_breaker,
            "main_breaker_part": m.main_breaker_part,
            "main_switch": m.main_switch,
            "meter": m.meter_part,
            "residual_current_devices": m.rcds.iter().map(|r| r.part.clone()).collect::<Vec<_>>(),
            "circuits": m.circuits.iter().map(|c| json!({"title": c.title, "poles": c.poles, "current": c.current, "part": c.part, "rcd": c.rcd.map(|i| i + 1)})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "surge": plan.surge,
        "cabinet_maker": plan.cabinet_maker,
        "cabinets": plan.cabinets.iter().map(|c| json!({"part": c.part, "panels": c.panels})).collect::<Vec<_>>(),
        "module_spaces": plan.module_spaces,
        "modules": plan.modules,
        "free_percent": plan.free(),
        "generic": plan.generic,
        "notes": plan.notes,
    })
}

fn plan_meter_cabinet(prj: &Project, a: &Args) -> Result<Value, String> {
    let w = answers(a, prj)?;
    Ok(plan_json(&wizard::plan(&w, &wizard::catalog())))
}

fn generate_meter_cabinet(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let w = answers(a, prj)?;
    // The step that replaces the project cannot name objects whose ids repeat: they are repaired first.
    let mut seen = std::collections::HashSet::new();
    if !prj.object_ids().into_iter().all(|id| seen.insert(id)) {
        return Err(tr("Objects of the open project repeat an id: repair them first (Verify project, check_project_data with repair)").into());
    }
    let parts = wizard::catalog();
    let plan = wizard::plan(&w, &parts);
    if plan.cabinets.is_empty() {
        return Err(plan.notes.join("\n"));
    }
    let copy = prj.working_copy();
    *prj = wizard::project(&w, &plan, &parts);
    crate::sign_new_project(prj);
    // A new project in the place of a working copy creates its objects as it did.
    prj.go_on_as(&copy);
    Ok(json!({"name": prj.info.name, "pages": prj.pages.len(), "devices": prj.devices.len(), "plan": plan_json(&plan)}))
}

#[cfg(test)]
mod tests;
