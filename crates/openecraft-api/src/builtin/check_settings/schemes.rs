//! Check schemes (roadmap 2.34, library kind `check_scheme`): per check whether it runs, the
//! level of its messages and its category, per kind of message its level. The project uses
//! one of them, by its ID (the name is only shown); `set_check` and `set_message_level` change that
//! one. A command names a scheme by its ID or its name.

use crate::params::{optional, param, Args, Kind};
use crate::Ctx;
use super::super::CtxSpec;
use openecraft_core::model::checks::CheckScheme;
use openecraft_core::model::Project;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_check_schemes",
        help: tr_const!("Lists the check schemes of the project with their checks and message levels, and the one the project uses"),
        params: &[],
        run: |c, _| Ok(list(c.project())),
    },
    CtxSpec {
        name: "define_check_scheme",
        help: tr_const!("Adds a check scheme or changes its description; a new one may start as a copy of another"),
        params: &[
            param("name", Kind::Str, tr_const!("Name of the check scheme")),
            optional("description", Kind::Str, tr_const!("Description of the check scheme")),
            optional("copy_of", Kind::Str, tr_const!("Check scheme a new one copies")),
            optional("origin", Kind::Str, tr_const!("Level of a check scheme of a master library that projects copy: company or the name of a standard; empty: the project's own")),
        ],
        run: define,
    },
    CtxSpec {
        name: "use_check_scheme",
        help: tr_const!("Lets the project use a check scheme (empty name: none, every check as it is)"),
        params: &[param("name", Kind::Str, tr_const!("Name or ID of the check scheme"))],
        run: use_scheme,
    },
    CtxSpec {
        name: "set_check_scheme_trades",
        help: tr_const!("Sets the trades whose checks a check scheme runs; the checks of other trades find nothing under it"),
        params: &[
            param("name", Kind::Str, tr_const!("Name or ID of the check scheme")),
            param("trades", Kind::Str, tr_const!("Trades separated by commas (electrical, fluid, process, installation, mechanical); empty: every trade")),
        ],
        run: set_trades,
    },
    CtxSpec {
        name: "delete_check_scheme",
        help: tr_const!("Deletes a check scheme; a project that used it uses none"),
        params: &[param("name", Kind::Str, tr_const!("Name or ID of the check scheme"))],
        run: delete,
    },
];

fn scheme_json(s: &CheckScheme) -> Value {
    let checks: serde_json::Map<String, Value> = s
        .checks
        .iter()
        .map(|(name, e)| (name.clone(), json!({ "enabled": e.enabled, "severity": e.severity.map(|l| l.key()), "category": e.category })))
        .collect();
    let levels: serde_json::Map<String, Value> = s.levels.iter().map(|(code, l)| (code.clone(), json!(l.key()))).collect();
    json!({ "id": s.id, "name": s.name, "origin": s.origin, "description": s.description, "checks": checks, "levels": levels, "trades": s.trades })
}

fn list(prj: &Project) -> Value {
    let s = &prj.check_settings;
    let active = s.active();
    json!({ "scheme": active.map(|a| a.name.as_str()).unwrap_or_default(), "scheme_id": active.map(|a| a.id.as_str()).unwrap_or_default(), "schemes": s.schemes.iter().map(scheme_json).collect::<Vec<_>>() })
}

fn name_of(a: &Args) -> Result<String, String> {
    let name = a.req("name").trim().to_string();
    if name.is_empty() {
        return Err(openecraft_i18n::tr("A check scheme needs a name").to_string());
    }
    Ok(name)
}

fn unknown(name: &str) -> String {
    crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No check scheme is named {}", name))
}

fn define(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = name_of(a)?;
        let s = &mut prj.check_settings;
        s.upgrade();
        let copy_of = a.str("copy_of").map(str::trim).filter(|c| !c.is_empty());
        let exists = s.schemes.iter().any(|x| x.name == name);
        if let Some(from) = copy_of {
            if exists {
                return Err(crate::coded(crate::ErrorKind::NameConflict, tr_fmt!("A check scheme named {} exists already", name)));
            }
            let mut copy = s.find(from).cloned().ok_or_else(|| unknown(from))?;
            copy.name = name.clone();
            copy.origin.clear();
            s.add(copy);
        } else if !exists {
            s.add(CheckScheme { name: name.clone(), ..CheckScheme::default() });
        }
        let scheme = s.schemes.iter_mut().find(|x| x.name == name).expect("added above");
        if let Some(d) = a.str("description") {
            scheme.description = d.trim().to_string();
        }
        if let Some(o) = a.str("origin") {
            scheme.origin = o.trim().to_string();
        }
        Ok(scheme_json(scheme))
    })
}

fn use_scheme(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name").trim().to_string();
        let s = &mut prj.check_settings;
        s.upgrade();
        s.scheme_id = match name.as_str() {
            "" => String::new(),
            _ => s.find(&name).ok_or_else(|| unknown(&name))?.id.clone(),
        };
        Ok(list(prj))
    })
}

fn set_trades(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = name_of(a)?;
        let mut trades: Vec<String> = a.req("trades").split(',').map(|t| t.trim().to_ascii_lowercase()).filter(|t| !t.is_empty()).collect();
        if let Some(bad) = trades.iter().find(|t| !crate::is_snake_case(t)) {
            return Err(tr_fmt!("{} is no trade (e.g. electrical, fluid)", bad));
        }
        trades.sort();
        trades.dedup();
        let s = &mut prj.check_settings;
        s.upgrade();
        let id = s.find(&name).ok_or_else(|| unknown(&name))?.id.clone();
        let scheme = s.schemes.iter_mut().find(|x| x.id == id).expect("found above");
        scheme.trades = trades;
        Ok(scheme_json(scheme))
    })
}

fn delete(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = name_of(a)?;
        let s = &mut prj.check_settings;
        s.upgrade();
        let id = s.find(&name).ok_or_else(|| unknown(&name))?.id.clone();
        s.schemes.retain(|x| x.id != id);
        if s.scheme_id == id {
            s.scheme_id.clear();
        }
        Ok(list(prj))
    })
}

#[cfg(test)]
mod tests;
