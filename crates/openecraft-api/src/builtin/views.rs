//! Views: the shipped navigators and lists of objects and the commands that keep those of a
//! project. Listing and running them needs all plugins: `list_views` and `run_view` of
//! [`crate::output`].

use super::{add_ctx_commands, info, CtxSpec};
use crate::params::{param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use openecraft_core::forms::ViewDef;
use openecraft_core::index::Index;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct ProjectViews;

impl Plugin for ProjectViews {
    fn info(&self) -> Info {
        info("project_views", tr_const!("Project views"), tr_const!("Navigators and lists of objects as definitions"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.views.extend(openecraft_view::shipped());
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "define_view",
        help: tr_const!("Stores a view definition in the project: a navigator or list of objects, listed by list_views; a definition of the same name is replaced"),
        params: &[param("definition", Kind::Str, tr_const!("The definition as JSON with its name (snake_case) and title: root (device, page, cable, wire_unit, issue, comment), filter, levels (by: structure, type, page_tree, section, panel_layout or {\"format\": \"…\"}), leaf (the title of an object as a format), sorts (format, descending), columns (header, format, width) and inputs (name, label, of: the formats searched)"))],
        run: define_view,
    },
    CtxSpec {
        name: "delete_view",
        help: tr_const!("Deletes a view definition of the project"),
        params: &[param("name", Kind::Str, tr_const!("Name of the view definition"))],
        run: delete_view,
    },
];

/// The definition in the JSON text of a parameter.
pub(crate) fn definition(json: &str) -> Result<ViewDef, String> {
    serde_json::from_str(json).map_err(|e| tr_fmt!("Invalid view definition: {}", e))
}

/// Stores a definition after running it once, so that one no view can show is refused before it
/// is kept. A format that fails at an object is named in the answer: it depends on the data of
/// the moment.
fn define_view(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    let def = definition(a.req("definition"))?;
    if !crate::is_snake_case(&def.name) {
        return Err(tr_fmt!("The name of a view definition must be snake_case: {}", def.name));
    }
    if openecraft_view::shipped().iter().any(|v| v.name == def.name) {
        return Err(tr_fmt!("{} is the name of a built-in view", def.name));
    }
    let prj = ctx.project();
    let an = openecraft_view::needs_analysis(&def).then(|| openecraft_core::analysis::Analysis::build(prj));
    let error = openecraft_view::rows_in(prj, &Index::build(prj), an.as_ref(), &def)?.error;
    ctx.edit(|prj| {
        let defs = &mut prj.forms.view_defs;
        match defs.iter_mut().find(|d| d.name == def.name) {
            Some(d) => *d = def.clone(),
            None => defs.push(def.clone()),
        }
        Ok(json!({ "name": def.name, "definitions": defs.len(), "error": error }))
    })
}

fn delete_view(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name");
        let i = prj.forms.view_defs.iter().position(|d| d.name == name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No view definition named {}", name)))?;
        prj.forms.view_defs.remove(i);
        Ok(json!({ "removed": name }))
    })
}

#[cfg(test)]
mod tests;
