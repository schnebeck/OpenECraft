//! Page templates: a new page with its type, plot frame, title block, structure,
//! description and content (frame graphics, fixed texts, symbols). Built-in ones
//! cover the common page types; companies save their own and share them as files.

use openecraft_i18n::{tr, tr_const, tr_fmt};
use crate::model::{PageKind, Project};
use crate::ops::{self};
use crate::structure::Dt;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub use crate::model::page_templates::PageTemplate;

const BUILTIN: [(&str, PageKind, &str, &str); 6] = [
    (tr_const!("Schematic"), PageKind::Schematic, "", tr_const!("Schematic")),
    (tr_const!("Schematic A4 portrait"), PageKind::Schematic, "A4 portrait", tr_const!("Schematic")),
    (tr_const!("Overview"), PageKind::Overview, "", tr_const!("Overview")),
    (tr_const!("Graphics A4 portrait"), PageKind::Graphic, "A4 portrait", tr_const!("Graphics")),
    (tr_const!("Cover sheet"), PageKind::Cover, "", tr_const!("Cover sheet")),
    (tr_const!("Document A4 portrait"), PageKind::Document, "A4 portrait", tr_const!("Document")),
];

/// The built-in templates (descriptions in the current language).
pub fn builtin() -> Vec<PageTemplate> {
    BUILTIN
        .iter()
        .map(|(name, kind, frame, description)| PageTemplate {
            name: name.to_string(),
            kind: *kind,
            frame: frame.to_string(),
            description: tr(description).to_string(),
            ..Default::default()
        })
        .collect()
}

pub fn is_builtin(name: &str) -> bool {
    BUILTIN.iter().any(|b| b.0 == name)
}

/// Shown name: built-in templates are translated.
pub fn display_name(name: &str) -> String {
    match BUILTIN.iter().find(|b| b.0 == name) {
        Some(b) => tr(b.0).to_string(),
        None => name.to_string(),
    }
}

/// All templates of a project as its standards resolve them (General's, each replaced by the one
/// its key resolves to, then those only other standards have), then the built-in ones none of
/// them replaces.
pub fn all(prj: &Project) -> Vec<PageTemplate> {
    let mut v: Vec<PageTemplate> = prj.resolved_items("page_template", |s| s.page_template, |t| &t.name).into_iter().cloned().collect();
    for t in builtin() {
        if !v.iter().any(|x| x.name == t.name) {
            v.push(t);
        }
    }
    v
}

pub fn find(prj: &Project, name: &str) -> Option<PageTemplate> {
    all(prj).into_iter().find(|t| t.name == name || display_name(&t.name) == name)
}

/// Inserts a page made from a template at position `at`. Returns its index.
pub fn insert(prj: &mut Project, t: &PageTemplate, at: usize) -> usize {
    let at = ops::add_page(prj, t.kind, at);
    let page = &mut prj.pages[at];
    page.frame = t.frame.clone();
    page.title_block = t.title_block.clone();
    page.scale = t.scale;
    // Only a size the page can keep: none of `Page::GRIDS` or a type that is no drawing gives none.
    page.grid = t.grid;
    page.grid = page.own_grid().unwrap_or(0.0);
    if !t.description.is_empty() {
        page.description = t.description.clone();
    }
    t.structure.apply_to(page);
    page.values.extend(t.values.clone());
    if !t.content.is_empty() {
        ops::paste(prj, at, &t.content, t.content.bounds().min);
    }
    at
}

/// A template of a page: its settings and its whole content, with the data of its devices.
pub fn from_page(prj: &Project, page_i: usize, name: &str) -> PageTemplate {
    let page = &prj.pages[page_i];
    let all: BTreeSet<u64> = ops::all_ids(page).into_iter().collect();
    PageTemplate {
        name: name.trim().to_string(),
        kind: page.kind,
        frame: page.frame.clone(),
        title_block: page.title_block.clone(),
        description: page.description.clone(),
        scale: page.scale,
        grid: page.own_grid().unwrap_or(0.0),
        structure: Dt::of_page(page),
        values: page.values.iter().map(|(k, v)| (k.to_string(), v.to_string())).chain(prj.row_values(page.id)).collect(),
        content: ops::copy_with_data(prj, page_i, &all),
    }
}

/// A template of the project made from the template `name` (a built-in one or one of a standard
/// too) under the new name `new_name`, to be changed and saved; `cover::copy_template` gives a
/// cover sheet its built-in layout as items too. Refused for a name a template has already.
pub fn copy(prj: &Project, name: &str, new_name: &str) -> Result<PageTemplate, String> {
    let new_name = new_name.trim();
    if new_name.is_empty() {
        return Err(tr("A page template needs a name").into());
    }
    if all(prj).iter().any(|t| t.name == new_name || display_name(&t.name) == new_name) {
        return Err(tr_fmt!("There is a page template {} already", new_name));
    }
    let mut t = find(prj, name).ok_or_else(|| tr_fmt!("No page template {}", name))?;
    t.name = new_name.to_string();
    Ok(t)
}

/// Adds a template to the project or replaces the one of the same name; refused for one a
/// standard shadows ([`Project::refuse_shadowed`]).
pub fn save(prj: &mut Project, t: PageTemplate) -> Result<(), String> {
    prj.refuse_shadowed("page_template", &t.name)?;
    match prj.page_templates.iter_mut().find(|x| x.name == t.name) {
        Some(x) => *x = t,
        None => prj.page_templates.push(t),
    }
    Ok(())
}

/// Removes the project's template `name`: whether it had one; refused for one a standard shadows.
pub fn remove(prj: &mut Project, name: &str) -> Result<bool, String> {
    prj.refuse_shadowed("page_template", name)?;
    let n = prj.page_templates.len();
    prj.page_templates.retain(|t| t.name != name);
    prj.drop_general_pin("page_template", name);
    Ok(prj.page_templates.len() != n)
}

/// File format for exchanging page templates.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub page_templates: Vec<PageTemplate>,
}

impl Library {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Library, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }
}

/// Adds the templates of a library (same names are replaced). Returns the number taken and the
/// names of those left out because a standard of the project shadows them.
pub fn merge(prj: &mut Project, lib: Library) -> (usize, Vec<String>) {
    let (mut n, mut shadowed) = (0, Vec::new());
    for t in lib.page_templates {
        if prj.shadowed("page_template", &t.name).is_some() {
            shadowed.push(t.name);
        } else if save(prj, t).is_ok() {
            n += 1;
        }
    }
    (n, shadowed)
}

#[cfg(test)]
mod tests;
