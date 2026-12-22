//! The views a session keeps (roadmap 2.41, `docs/roadmap/plans/2-41-views.md`): the rows of each
//! view asked for, brought up to date only when it is asked for again ([`Session::view`]), so a view
//! no pane shows costs nothing. A local view ([`openecraft_view::is_local`]) evaluates again only
//! the rows of the devices that changed: the tags the index names ([`IndexDb::changed_tags`]) and
//! the rows of the device table the history names ([`ChangeSet::devices`]); any other view
//! evaluates all its rows once after a change. A view of the analysis (the numbering units,
//! [`openecraft_view::needs_analysis`]) is built once per analysis, whatever changed; a view of the
//! messages again when the messages, the project or the language changed, since a check run of a
//! part of the project changes the messages of the same analysis.
//!
//! [`Session::view`]: crate::session::Session::view
//! [`IndexDb::changed_tags`]: openecraft_core::index::IndexDb::changed_tags

use openecraft_core::analysis::Analysis;
use openecraft_core::changes::{ChangeSet, Input};
use openecraft_core::forms::{ReportRoot, ViewDef};
use openecraft_core::index::Index;
use openecraft_core::issue::Issue;
use openecraft_core::model::Project;
use openecraft_view::{is_local, needs_analysis, rows_with, update_rows, ViewRows};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A view as last brought up to date.
struct Kept {
    def: ViewDef,
    rows: ViewRows,
    /// The history revision of the update.
    rev: u64,
    /// The tags the index changed since; `None`: any.
    stale: Option<BTreeSet<String>>,
    /// What the ops open at the update changed: dropped or committed, they change it again.
    open: ChangeSet,
    /// The id of the analysis of the update ([`Analysis::id`]).
    analysis: u64,
    /// The messages of a view of messages and the language they were read in.
    issues: Option<(Vec<Issue>, openecraft_i18n::Lang)>,
}

/// The views of a session by name.
#[derive(Default)]
pub(crate) struct Views {
    kept: BTreeMap<String, Kept>,
    /// The rows evaluated, for tests and benchmarks.
    evaluated: usize,
}

impl Views {
    /// The index was built again, changing `tags` (`None`: any).
    pub(crate) fn index_changed(&mut self, tags: Option<&BTreeSet<String>>) {
        for k in self.kept.values_mut() {
            match (&mut k.stale, tags) {
                (Some(stale), Some(tags)) => stale.extend(tags.iter().cloned()),
                (stale, _) => *stale = None,
            }
        }
    }

    /// The rows of `def` for `prj`, its index `idx` and its analysis `an` at history revision `rev`.
    /// `since` gives the changes of the history after a revision, `open` those of the ops not
    /// committed yet; `checks` the titles of the checks by name, asked for only when the rows of a
    /// view of messages are made.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn rows(&mut self, prj: &Project, idx: &Index, an: &Analysis, checks: impl FnOnce() -> HashMap<String, String>, def: ViewDef, rev: u64, since: impl FnOnce(u64) -> ChangeSet, open: ChangeSet) -> Result<&ViewRows, String> {
        let name = def.name.clone();
        let read = (def.root == ReportRoot::Issue).then(openecraft_i18n::lang);
        let tags = match self.kept.get_mut(&name).filter(|k| k.def == def) {
            Some(k) if def.root == ReportRoot::Issue => k.issues.as_ref().filter(|(issues, lang)| k.rev == rev && k.open == open && *issues == an.issues && Some(*lang) == read).map(|_| BTreeSet::new()),
            Some(k) if needs_analysis(&def) => (k.analysis == an.id).then(BTreeSet::new),
            Some(k) => {
                let mut changed = since(k.rev);
                changed.extend(&k.open);
                changed.extend(&open);
                (k.rev, k.open) = (rev, open.clone());
                let stale = k.stale.replace(BTreeSet::new());
                if is_local(&def) {
                    local_tags(idx, stale, &changed)
                } else {
                    stale.filter(|s| s.is_empty() && changed.is_empty())
                }
            }
            None => None,
        };
        match tags {
            Some(tags) if tags.is_empty() => {}
            Some(tags) => {
                let k = self.kept.get_mut(&name).expect("kept above");
                self.evaluated += update_rows(prj, idx, &k.def, &mut k.rows, &tags);
            }
            None => {
                let checks = if def.root == ReportRoot::Issue { checks() } else { HashMap::new() };
                let rows = rows_with(prj, idx, Some(an), &checks, &def).inspect_err(|_| {
                    self.kept.remove(&name);
                })?;
                self.evaluated += match def.root {
                    ReportRoot::Page => prj.pages.len(),
                    ReportRoot::Cable => prj.cables.len(),
                    ReportRoot::WireUnit | ReportRoot::Issue | ReportRoot::Comment => rows.rows.len(),
                    _ => idx.devices.len(),
                };
                let issues = read.map(|lang| (an.issues.clone(), lang));
                self.kept.insert(name.clone(), Kept { def, rows, rev, stale: Some(BTreeSet::new()), open, analysis: an.id, issues });
            }
        }
        Ok(&self.kept[&name].rows)
    }

    /// The rows evaluated so far by all views.
    pub(crate) fn evaluated(&self) -> usize {
        self.evaluated
    }
}

/// The tags whose rows a local view evaluates again: those the index changed (`stale`) and those
/// whose row of the device table changed; `None`: all, when either is not known or the parts of
/// the project (the types of the devices) changed.
fn local_tags(idx: &Index, stale: Option<BTreeSet<String>>, changed: &ChangeSet) -> Option<BTreeSet<String>> {
    let mut tags = stale?;
    if changed.contains(Input::All) || changed.contains(Input::Area("parts")) {
        return None;
    }
    let rows = changed.devices()?;
    if !rows.is_empty() {
        // shortcut: hashes every tag of the index to find the rows named, upgrade when a profile shows it.
        tags.extend(idx.devices.keys().filter(|t| matches!(Input::device(t), Input::Device(h) if rows.contains(&h))).cloned());
    }
    Some(tags)
}

#[cfg(test)]
mod tests;
