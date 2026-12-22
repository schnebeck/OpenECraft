//! Revision management: a revision stores a snapshot of all pages; changes made
//! since the last released revision are listed and marked on the pages. Released
//! pages are locked against changes.
//!
//! Release workflow: with approvers defined ([`Workflow`]) a new revision starts as
//! a draft, is submitted for review, approved or rejected by the approvers
//! (`review::Approval`, recorded with user and date) and released once approved.
//! Releasing stores a baseline of the whole project.

use openecraft_i18n::{tr, tr_const, tr_fmt};
use crate::geom::{p, P};
use crate::model::region::Region;
use crate::model::{natural_cmp, CableDef, ConnDef, Dimension, ImageItem, Junction, Page, Project, Shape, SymbolInst, TextItem, Wire};
use crate::model::page_graphics::DiskCell;
use crate::model::PageGraphics;
use crate::model::compare::Stored;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};
pub use crate::model::revision::{Revision, Snapshot, State, Workflow};

/// Status of a revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Draft,
    InReview,
    Approved,
    Rejected,
    Released,
    Checkpoint,
}

impl Status {
    pub fn title(self) -> &'static str {
        match self {
            Status::Draft => tr("draft"),
            Status::InReview => tr("in review"),
            Status::Approved => tr("approved"),
            Status::Rejected => tr("rejected"),
            Status::Released => tr("released"),
            Status::Checkpoint => tr("checkpoint"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChangeKind {
    Added,
    Removed,
    Modified,
}

impl ChangeKind {
    pub fn title(self) -> &'static str {
        match self {
            ChangeKind::Added => tr("added"),
            ChangeKind::Removed => tr("removed"),
            ChangeKind::Modified => tr("changed"),
        }
    }
}

/// One changed item of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub kind: ChangeKind,
    /// "Symbol", "Wire", "Text", "Graphic", "Dimension", "Image", "Connection
    /// definition point", "Cable definition", "T-junction", "Region" or "Page".
    pub what: &'static str,
    pub id: u64,
    pub label: String,
    /// Where to put the revision mark.
    pub pos: P,
    /// Changed properties of a changed item.
    pub details: Vec<Detail>,
}

/// A changed property: its name (English, translated where shown), old and new value.
#[derive(Clone, Debug, PartialEq)]
pub struct Detail {
    pub field: &'static str,
    pub old: String,
    pub new: String,
}

impl Change {
    /// The changed properties as text: `Device tag: -K1 › -K2; Position`.
    pub fn details_text(&self) -> String {
        self.details
            .iter()
            .map(|d| if d.old.is_empty() && d.new.is_empty() { tr(d.field).to_string() } else { format!("{}: {} › {}", tr(d.field), shown(&d.old), shown(&d.new)) })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

fn shown(s: &str) -> &str {
    if s.is_empty() { "–" } else { s }
}

/// Details of the fields that differ: (name, old, new).
fn changed(fields: &[(&'static str, String, String)]) -> Vec<Detail> {
    fields.iter().filter(|(_, a, b)| a != b).map(|(f, a, b)| Detail { field: f, old: a.clone(), new: b.clone() }).collect()
}

fn xy(q: P) -> String {
    format!("{:.0} / {:.0}", q.x, q.y)
}

/// The function a further placement shows, by its item id; empty for a function.
fn placement_of(s: &SymbolInst) -> String {
    if s.is_placement() { format!("#{}", s.function) } else { String::new() }
}

fn symbol_details(o: &SymbolInst, n: &SymbolInst) -> Vec<Detail> {
    let mut d = changed(&[
        (tr_const!("Symbol"), o.sym.clone(), n.sym.clone()),
        (tr_const!("Device tag"), o.tag.clone(), n.tag.clone()),
        (tr_const!("Designation"), o.label.clone(), n.label.clone()),
        (tr_const!("Terminal level"), o.own_level().map(|l| l.to_string()).unwrap_or_default(), n.own_level().map(|l| l.to_string()).unwrap_or_default()),
        (tr_const!("Function text"), o.function_text.clone(), n.function_text.clone()),
        (tr_const!("Connection points"), o.pins.join(" "), n.pins.join(" ")),
        (tr_const!("Position"), xy(o.pos), xy(n.pos)),
        (tr_const!("Rotation"), format!("{}°", o.rot as u32 * 90), format!("{}°", n.rot as u32 * 90)),
        (tr_const!("Mirrored"), o.mirror.to_string(), n.mirror.to_string()),
        (tr_const!("Further placement of"), placement_of(o), placement_of(n)),
        (tr_const!("Function definition"), o.function_def.clone(), n.function_def.clone()),
        (tr_const!("Auxiliary function"), o.auxiliary.to_string(), n.auxiliary.to_string()),
    ]);
    let (ov, nv) = (o.values.to_map(), n.values.to_map());
    let keys: std::collections::BTreeSet<&String> = ov.keys().chain(nv.keys()).collect();
    for k in keys {
        let (a, b) = (ov.get(k).cloned().unwrap_or_default(), nv.get(k).cloned().unwrap_or_default());
        if a != b {
            d.push(Detail { field: tr_const!("Property"), old: format!("{k} = {}", shown(&a)), new: format!("{k} = {}", shown(&b)) });
        }
    }
    if d.is_empty() {
        // Placement of the tag or the shown properties.
        d.push(Detail { field: tr_const!("Display"), old: String::new(), new: String::new() });
    }
    d
}

fn wire_details(o: &Wire, n: &Wire) -> Vec<Detail> {
    let d = changed(&[
        (tr_const!("Colour"), o.color.clone(), n.color.clone()),
        (tr_const!("Cross-section"), o.cross_section.clone(), n.cross_section.clone()),
        (tr_const!("Cable"), o.cable.clone(), n.cable.clone()),
        (tr_const!("Core"), o.core.clone(), n.core.clone()),
        (tr_const!("Position"), format!("{} – {}", xy(o.a), xy(o.b)), format!("{} – {}", xy(n.a), xy(n.b))),
    ]);
    if d.is_empty() { vec![Detail { field: tr_const!("Other properties"), old: String::new(), new: String::new() }] } else { d }
}

fn text_details(o: &TextItem, n: &TextItem) -> Vec<Detail> {
    let d = changed(&[
        (tr_const!("Text"), o.text.clone(), n.text.clone()),
        (tr_const!("Position"), xy(o.pos), xy(n.pos)),
        (tr_const!("Size"), format!("{}", o.size), format!("{}", n.size)),
        (tr_const!("Angle"), format!("{}°", o.angle), format!("{}°", n.angle)),
    ]);
    if d.is_empty() { vec![Detail { field: tr_const!("Other properties"), old: String::new(), new: String::new() }] } else { d }
}

/// Changes of one page (by page id; `page` is the current index if it still exists).
#[derive(Clone, Debug, PartialEq)]
pub struct PageChanges {
    pub page_id: u64,
    pub page: Option<usize>,
    pub name: String,
    pub changes: Vec<Change>,
}

/// How an item is found, named and compared.
struct Kind<'a, T> {
    what: &'static str,
    id: &'a dyn Fn(&T) -> u64,
    describe: &'a dyn Fn(&T) -> (String, P),
    details: &'a dyn Fn(&T, &T) -> Vec<Detail>,
}

fn diff<T: PartialEq>(old: &[T], new: &[T], k: &Kind<T>, out: &mut Vec<Change>) {
    let (id, what) = (k.id, k.what);
    for n in new {
        match old.iter().find(|o| id(o) == id(n)) {
            None => {
                let (label, pos) = (k.describe)(n);
                out.push(Change { kind: ChangeKind::Added, what, id: id(n), label, pos, details: Vec::new() });
            }
            Some(o) if o != n => {
                let (label, pos) = (k.describe)(n);
                out.push(Change { kind: ChangeKind::Modified, what, id: id(n), label, pos, details: (k.details)(o, n) });
            }
            Some(_) => {}
        }
    }
    for o in old.iter().filter(|o| !new.iter().any(|n| id(n) == id(o))) {
        let (label, pos) = (k.describe)(o);
        out.push(Change { kind: ChangeKind::Removed, what, id: id(o), label, pos, details: Vec::new() });
    }
}

fn number_details(o: &ConnDef, n: &ConnDef) -> Vec<Detail> {
    changed(&[(tr_const!("Wire number"), o.number.clone(), n.number.clone())])
}

fn no_details<T>(_: &T, _: &T) -> Vec<Detail> {
    Vec::new()
}

/// Definition points, those placed for a number ([`ConnDef::hidden`]) only with `numbers`, without
/// the binding to their line: it follows from the wires and the places, and a revision stored by an
/// older build has none.
fn unbound(points: &[ConnDef], numbers: bool) -> Vec<ConnDef> {
    points.iter().filter(|c| numbers || !c.hidden).map(|c| ConnDef { line: 0, t: 0.0, ..c.clone() }).collect()
}

/// The points placed for a number on a page, each with the ID of its wire and without its place,
/// which follows from the wire.
fn numbers_by_wire(page: &Page) -> Vec<ConnDef> {
    page.conn_defs.iter().filter(|c| c.hidden).map(|c| ConnDef { id: c.line, line: 0, t: 0.0, pos: P::default(), ..c.clone() }).collect()
}

fn mid(a: P, b: P) -> P {
    p((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

/// Item level differences between two page lists (matched by page and item ids).
pub fn compare(old: &[Page], new: &[Page]) -> Vec<PageChanges> {
    compare_drawn(old, new, &mut Drawn::default())
}

/// The hash of the graphics file of `pg` in the source of `by` (as a save writes it): that of its
/// own file while it is on disk, without loading it.
pub fn drawn_hash(pg: &Page, by: &DiskCell) -> Option<String> {
    match pg.graphics_on_disk() {
        Some(own) if own.failed().is_none() => Some(own.file_hash()),
        _ => by.hash_of(pg.graphics()),
    }
}

/// What [`compare_drawn`] keeps between calls on the same released pages: the [`drawn_hash`] of
/// each old page, and the changes of the drawn lists of each page by the hashes of both sides,
/// so that a drawing on disk that differs from the release is loaded once, not at every call.
#[derive(Default)]
pub struct Drawn {
    old: BTreeMap<u64, Option<String>>,
    diffs: BTreeMap<u64, (String, String, Arc<DrawnDiff>)>,
}

/// The changes of the drawn lists of a page.
#[derive(Default)]
pub struct DrawnDiff {
    document_changed: bool,
    refs_changed: bool,
    shape_changes: Vec<Change>,
    dimension_changes: Vec<Change>,
    image_changes: Vec<Change>,
}

fn drawn_diff(og: PageGraphics<'_>, ng: PageGraphics<'_>) -> DrawnDiff {
    let mut d = DrawnDiff { document_changed: og.document() != ng.document(), refs_changed: og.ref_drawings() != ng.ref_drawings(), ..Default::default() };
    let shape = Kind { what: "Graphic", id: &|s: &Shape| s.id, describe: &|s: &Shape| (String::new(), mid(s.a, s.b)), details: &no_details };
    diff(og.shapes(), ng.shapes(), &shape, &mut d.shape_changes);
    let dim = Kind { what: "Dimension", id: &|d: &Dimension| d.id, describe: &|d: &Dimension| (d.text.clone(), mid(d.a, d.b)), details: &no_details };
    diff(og.dimensions(), ng.dimensions(), &dim, &mut d.dimension_changes);
    let image = Kind { what: "Image", id: &|i: &ImageItem| i.id, describe: &|i: &ImageItem| (i.file.name.clone(), mid(i.a, i.b)), details: &no_details };
    diff(og.images(), ng.images(), &image, &mut d.image_changes);
    d
}

/// The changes of the drawn lists of two pages; none when either drawing cannot be read
/// (`Page::try_with_graphics`): its items are not taken as deleted.
fn readable_diff(o: &Page, n: &Page) -> Option<DrawnDiff> {
    o.try_with_graphics(|og| n.try_with_graphics(|ng| drawn_diff(og, ng))).ok()?.ok()
}

/// [`compare`] keeping what `drawn` holds: where either page of a pair has its drawing on disk,
/// the drawings are compared by hash and loaded only when they differ and their changes are not
/// in `drawn` yet (plan 3.27, section 6: the revision marks load no drawing that is the
/// release's, and one that differs once).
pub fn compare_drawn(old: &[Page], new: &[Page], drawn: &mut Drawn) -> Vec<PageChanges> {
    let mut out = Vec::new();
    for (i, n) in new.iter().enumerate() {
        let mut changes = Vec::new();
        match old.iter().find(|o| o.id == n.id) {
            None => changes.push(Change { kind: ChangeKind::Added, what: "Page", id: n.id, label: n.description.clone(), pos: p(0.0, 0.0), details: Vec::new() }),
            Some(o) => {
                let on_disk = |pg: &Page| pg.graphics_if_loaded().is_none();
                let by = n.graphics_on_disk().or(o.graphics_on_disk()).filter(|_| on_disk(o) || on_disk(n));
                let hashes = by.and_then(|by| Some((drawn.old.entry(o.id).or_insert_with(|| drawn_hash(o, by)).clone()?, drawn_hash(n, by)?)));
                // The drawn lists through `with_graphics` (a comparison of the whole project), of
                // drawings that differ and were not compared before. A drawing that cannot be read
                // marks nothing (what changed is not known) and is not kept.
                let dd = match hashes {
                    Some((h, g)) if h == g => Arc::new(DrawnDiff::default()),
                    Some((h, g)) => match drawn.diffs.get(&n.id) {
                        Some((oh, nh, dd)) if *oh == h && *nh == g => dd.clone(),
                        _ => match readable_diff(o, n) {
                            Some(dd) => {
                                let dd = Arc::new(dd);
                                drawn.diffs.insert(n.id, (h, g, dd.clone()));
                                dd
                            }
                            None => Arc::new(DrawnDiff::default()),
                        },
                    },
                    None => Arc::new(readable_diff(o, n).unwrap_or_default()),
                };
                let mut details = changed(&[
                    (tr_const!("Page name"), o.name.clone(), n.name.clone()),
                    (tr_const!("Description"), o.description.clone(), n.description.clone()),
                    (tr_const!("Structure"), crate::structure::page_structure(o), crate::structure::page_structure(n)),
                    (tr_const!("Document kind"), crate::structure::page_aspects_of(o), crate::structure::page_aspects_of(n)),
                    (tr_const!("Page type"), o.kind.label(), n.kind.label()),
                    (tr_const!("Title block"), o.title_block.clone(), n.title_block.clone()),
                    (tr_const!("Plot frame"), o.frame.clone(), n.frame.clone()),
                    (tr_const!("Scale"), crate::graphics::scale_text(o.scale), crate::graphics::scale_text(n.scale)),
                ]);
                // Page data without a value to show: named only.
                for (field, differs) in [
                    (tr_const!("Section"), o.section != n.section),
                    (tr_const!("Document"), dd.document_changed),
                    (tr_const!("Reference drawings"), dd.refs_changed),
                    (tr_const!("Page properties"), o.values != n.values),
                    (tr_const!("Macro"), o.macro_boxes != n.macro_boxes),
                    (tr_const!("Report"), o.report != n.report),
                ] {
                    if differs {
                        details.push(Detail { field, old: String::new(), new: String::new() });
                    }
                }
                if !details.is_empty() {
                    changes.push(Change { kind: ChangeKind::Modified, what: "Page", id: n.id, label: tr("page properties").into(), pos: p(0.0, 0.0), details });
                }
                let sym = Kind { what: "Symbol", id: &|s: &SymbolInst| s.id, describe: &|s: &SymbolInst| (format!("{} {}", s.tag, s.label).trim().to_string(), s.pos), details: &symbol_details };
                diff(&o.symbols, &n.symbols, &sym, &mut changes);
                let wire = Kind { what: "Wire", id: &|w: &Wire| w.id, describe: &|w: &Wire| (String::new(), mid(w.a, w.b)), details: &wire_details };
                diff(&o.wires, &n.wires, &wire, &mut changes);
                let text = Kind { what: "Text", id: &|t: &TextItem| t.id, describe: &|t: &TextItem| (t.text.lines().next().unwrap_or("").to_string(), t.pos), details: &text_details };
                diff(&o.texts, &n.texts, &text, &mut changes);
                changes.extend(dd.shape_changes.iter().cloned());
                changes.extend(dd.dimension_changes.iter().cloned());
                changes.extend(dd.image_changes.iter().cloned());
                let conn = Kind { what: "Connection definition point", id: &|c: &ConnDef| c.id, describe: &|c: &ConnDef| (String::new(), c.pos), details: &no_details };
                // A point placed for a number is the number of its wire: by the wire, whatever the
                // ID and the place of the point, and the wire is the jump target.
                let (o_numbers, n_numbers) = (numbers_by_wire(o), numbers_by_wire(n));
                diff(&unbound(&o.conn_defs, false), &unbound(&n.conn_defs, false), &conn, &mut changes);
                let place = |c: &ConnDef| [n, o].into_iter().find_map(|pg| pg.wires.iter().find(|w| w.id == c.id)).map_or(c.pos, |w| mid(w.a, w.b));
                let number = Kind { what: "Wire number", id: &|c: &ConnDef| c.id, describe: &|c: &ConnDef| (c.number.clone(), place(c)), details: &number_details };
                diff(&o_numbers, &n_numbers, &number, &mut changes);
                let cable = Kind { what: "Cable definition", id: &|c: &CableDef| c.id, describe: &|c: &CableDef| (c.cable.clone(), mid(c.a, c.b)), details: &no_details };
                diff(&o.cable_defs, &n.cable_defs, &cable, &mut changes);
                let tee = Kind { what: "T-junction", id: &|j: &Junction| j.id, describe: &|j: &Junction| (String::new(), j.pos), details: &no_details };
                diff(&o.junctions, &n.junctions, &tee, &mut changes);
                let region = Kind { what: "Region", id: &|r: &Region| r.id, describe: &|r: &Region| (r.title(), r.label_pos()), details: &no_details };
                diff(&o.regions, &n.regions, &region, &mut changes);
            }
        }
        if !changes.is_empty() {
            out.push(PageChanges { page_id: n.id, page: Some(i), name: n.name.clone(), changes });
        }
    }
    for o in old.iter().filter(|o| !new.iter().any(|n| n.id == o.id)) {
        let removed = Change { kind: ChangeKind::Removed, what: "Page", id: o.id, label: o.description.clone(), pos: p(0.0, 0.0), details: Vec::new() };
        out.push(PageChanges { page_id: o.id, page: None, name: o.name.clone(), changes: vec![removed] });
    }
    out
}

/// Changes since the revision the project marks them since (empty without one): [`pending_since`]
/// of [`marked_index`].
pub fn pending(prj: &Project) -> Vec<PageChanges> {
    marked_index(prj).map(|i| pending_since(prj, i)).unwrap_or_default()
}

/// The index of the revision the changes are marked since: the one the project chooses
/// (`revision_marking.since`), else (none chosen, or a name no revision has) the last released one.
pub fn marked_index(prj: &Project) -> Option<usize> {
    let since = prj.revision_marking.since.trim();
    (!since.is_empty()).then(|| by_name(prj, since)).flatten().or_else(|| last_released_index(prj))
}

/// Chooses the revision style the changes are marked by, by its name (empty: the built-in style), and the revision
/// they are marked since (empty: the last released one); `None` keeps what the project has. Refuses a name the
/// project does not have.
pub fn set_marking(prj: &mut Project, style: Option<&str>, since: Option<&str>) -> Result<(), String> {
    if let Some(name) = style.map(str::trim) {
        if !name.is_empty() && !prj.revision_marking.styles.iter().any(|s| s.name == name) {
            return Err(tr_fmt!("No revision style {}", name));
        }
        let id = if name.is_empty() { String::new() } else { prj.library_id(crate::model::revision_style::KIND, name) };
        prj.choose_revision_style(&id)?;
    }
    if let Some(name) = since.map(str::trim) {
        if !name.is_empty() && by_name(prj, name).is_none() {
            return Err(tr_fmt!("No revision {}", name));
        }
        prj.revision_marking.since = name.to_string();
    }
    Ok(())
}

/// The changes of the pages since revision `i` (empty without it): the pages it keeps compared
/// with those of now. The hashes of the drawings of the pages of a revision are computed once
/// per revision ([`RELEASED`]). The rest of the project: [`crate::compare::since_revision`].
pub fn pending_since(prj: &Project, i: usize) -> Vec<PageChanges> {
    let Some(r) = prj.revisions.get(i) else { return Vec::new() };
    let mut cache = RELEASED.lock().unwrap_or_else(|e| e.into_inner());
    cache.retain(|(of, _)| of.strong_count() > 0);
    let of = Arc::downgrade(&r.pages.0);
    let at = match cache.iter().position(|(held, _)| held.ptr_eq(&of)) {
        Some(at) => at,
        None => {
            cache.push((of, Drawn::default()));
            cache.len() - 1
        }
    };
    compare_drawn(&r.pages.0, &crate::properties::pages_with_rows(prj), &mut cache[at].1)
}

/// What [`pending_since`] keeps of each revision it compared with, while the revision lives.
static RELEASED: Mutex<Vec<(Weak<Vec<Page>>, Drawn)>> = Mutex::new(Vec::new());

pub fn last_released(prj: &Project) -> Option<&Revision> {
    last_released_index(prj).map(|i| &prj.revisions[i])
}

/// The index of the last released revision.
pub fn last_released_index(prj: &Project) -> Option<usize> {
    prj.revisions.iter().rposition(|r| r.state == State::Released)
}

/// The index of the revision named `name` (the last one of that name).
pub fn by_name(prj: &Project, name: &str) -> Option<usize> {
    prj.revisions.iter().rposition(|r| r.name == name.trim())
}

/// The revision being prepared (draft or in review), if any.
pub fn open_revision(prj: &Project) -> Option<usize> {
    prj.revisions.iter().rposition(|r| matches!(r.state, State::Draft | State::InReview))
}

/// Name of the revision being prepared, or the suggested name of the next one: by the numbering
/// scheme of the revision index the project chooses (roadmap F19.4), the index after the last
/// revision's, or after the last one the scheme writes when a typed index does not fit it; without
/// a scheme A → B, Z → AA, 01 → 02. Without any revision it is the one of the project (0 in a
/// project whose template counts from 0), A (the first index of the scheme) when that is blank.
pub fn next_name(prj: &Project) -> String {
    if let Some(i) = open_revision(prj) {
        return prj.revisions[i].name.clone();
    }
    let mut names = prj.revisions.iter().filter(|r| r.is_revision()).map(|r| r.name.as_str());
    match prj.revision_index_scheme() {
        Some(scheme) => names.rev().find_map(|name| scheme.after(name)).unwrap_or_else(|| first_name(prj)),
        None => match names.next_back() {
            Some(last) => successor(last),
            None => first_name(prj),
        },
    }
}

/// The name of the first revision of a project: the one it is at, A (the first index of its scheme)
/// when that is blank or not written by the scheme.
fn first_name(prj: &Project) -> String {
    let r = prj.info.revision.trim();
    match prj.revision_index_scheme() {
        Some(scheme) if r.is_empty() || scheme.number(r).is_none() => scheme.first(),
        _ if r.is_empty() => "A".into(),
        _ => r.to_string(),
    }
}

/// Whether the typed index `name` of a new revision breaks the sequence of the project's numbering
/// scheme of the revision index: the index the scheme suggests instead. None without a scheme, while
/// a revision is open (its index is taken) and for the suggested index. A revision created with it
/// anyway restarts the count: the next one follows it ([`next_name`]).
pub fn breaks_sequence(prj: &Project, name: &str) -> Option<String> {
    prj.revision_index_scheme()?;
    if open_revision(prj).is_some() {
        return None;
    }
    let expected = next_name(prj);
    (name.trim() != expected).then_some(expected)
}

/// Chooses the numbering scheme of the revision index by its name (empty: the built-in counting).
/// Refuses a name the project does not have and a scheme that cannot number.
pub fn set_index_scheme(prj: &mut Project, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return prj.choose_revision_index_scheme("");
    }
    let Some(scheme) = prj.revision_marking.index_schemes.iter().find(|s| s.name == name) else {
        return Err(tr_fmt!("No numbering scheme of the revision index {}", name));
    };
    scheme.check()?;
    let id = prj.library_id(crate::model::revision_index::KIND, name);
    prj.choose_revision_index_scheme(&id)
}

/// The name of the revision that takes a change of released pages ([`start_next`]): the open one, otherwise the
/// next. A project without any revision releases its first one (`A`) first, so the change goes into the one after (`B`).
pub fn next_for_change(prj: &Project) -> String {
    if !prj.revisions.iter().any(Revision::is_revision) {
        let first = first_name(prj);
        return match prj.revision_index_scheme() {
            Some(scheme) => scheme.after(&first).unwrap_or(first),
            None => successor(&first),
        };
    }
    next_name(prj)
}

/// The name after `last`: A → B, Z → AA, 01 → 02.
fn successor(last: &str) -> String {
    let last = last.trim().to_string();
    if let Ok(n) = last.parse::<u32>() {
        return format!("{:0width$}", n + 1, width = last.len());
    }
    let mut chars: Vec<char> = last.chars().collect();
    match chars.last_mut() {
        Some(c) if c.is_ascii_uppercase() && *c != 'Z' => *c = (*c as u8 + 1) as char,
        Some(c) if *c == 'Z' => chars.push('A'),
        _ => chars.push('A'),
    }
    chars.into_iter().collect()
}

/// The pages as a revision keeps them.
fn snapshot(prj: &Project) -> Snapshot {
    Snapshot(Arc::new(crate::properties::pages_with_rows(prj).into_owned()))
}

/// Creates a revision from the current pages. Without approval workflow it is
/// released at once (the project revision becomes its name, the revision keeps the whole
/// project; with `lock` all pages are locked), otherwise it starts as a draft.
pub fn create(prj: &mut Project, name: &str, date: &str, author: &str, description: &str, lock: bool) {
    let pages = snapshot(prj);
    let state = if prj.workflow.active() { State::Draft } else { State::Released };
    prj.revisions.push(Revision { name: name.into(), date: date.into(), author: author.into(), description: description.into(), pages, state, ..Default::default() });
    if state == State::Released {
        finish_release(prj, prj.revisions.len() - 1, lock);
    }
}

/// Starts the next revision as a draft so that the released pages `ids` can change: what they look like
/// now stays in the last released revision (a page it does not hold yet is added there; without any
/// released revision the pages are released as a revision of their own first, without the approval
/// workflow, as the state to come back to), then the pages are unlocked. An open draft takes the
/// changes. Pages a subproject holds stay locked. Returns the name of the revision that takes the changes.
pub fn start_next(prj: &mut Project, ids: &[u64], date: &str, author: &str) -> Result<String, String> {
    if let Some(sub) = ids.iter().find_map(|id| prj.subproject_holding(*id)) {
        let page = prj.pages.iter().find(|p| prj.subproject_holding(p.id) == Some(sub)).map_or("", |p| p.name.as_str());
        return Err(tr_fmt!("Page {} is out in subproject {}: insert or discard the subproject first", page, sub));
    }
    let open = open_revision(prj);
    if let Some(i) = open.filter(|i| prj.revisions[*i].state == State::InReview) {
        return Err(tr_fmt!("Revision {} is in review: withdraw it before changing released pages", prj.revisions[i].name));
    }
    let holds = |prj: &Project, id: u64| last_released(prj).is_some_and(|r| r.pages.0.iter().any(|p| p.id == id));
    if last_released(prj).is_none() {
        if let Some(i) = open {
            return Err(tr_fmt!("Release revision {} first: nothing is released yet", prj.revisions[i].name));
        }
        let name = next_name(prj);
        let (description, pages) = (tr("The released state before the changes").to_string(), snapshot(prj));
        prj.revisions.push(Revision { name, date: date.into(), author: author.into(), description, pages, state: State::Draft, ..Default::default() });
        finish_release(prj, prj.revisions.len() - 1, false);
    } else if let Some(i) = prj.revisions.iter().rposition(|r| r.state == State::Released) {
        let missing: Vec<Page> = crate::properties::pages_with_rows(prj).iter().filter(|p| ids.contains(&p.id) && !holds(prj, p.id)).cloned().collect();
        // The pages it keeps change: the next save of a folder takes a new snapshot.
        prj.revisions[i].snapshot.clear();
        Arc::make_mut(&mut prj.revisions[i].pages.0).extend(missing);
    }
    let name = match open_revision(prj) {
        Some(i) => prj.revisions[i].name.clone(),
        None => {
            let name = next_name(prj);
            let (description, pages) = (tr("Changes of released pages").to_string(), snapshot(prj));
            prj.revisions.push(Revision { name: name.clone(), date: date.into(), author: author.into(), description, pages, state: State::Draft, ..Default::default() });
            name
        }
    };
    for pg in prj.pages.iter_mut().filter(|p| ids.contains(&p.id)) {
        pg.locked = false;
    }
    Ok(name)
}

/// Runs `f`; when it is refused for released pages ([`crate::model::released::Refusal`]) and `start` says yes, the
/// next revision is started for them ([`start_next`]) and `f` runs again, in one change: nothing is changed when
/// that fails too. For callers that are not a command of the host.
pub fn change_in_next_revision<R>(prj: &mut Project, start: bool, date: &str, mut f: impl FnMut(&mut Project) -> Result<R, String>) -> Result<R, String> {
    use crate::model::released;
    released::clear();
    let author = crate::settings::signer(&[], &prj.info.creator);
    let mut work = prj.clone();
    let error = match f(&mut work) {
        Ok(done) => {
            *prj = work;
            return Ok(done);
        }
        Err(e) => e,
    };
    let refusal = released::take(&error);
    let Some(refusal) = refusal.as_ref().filter(|r| start && r.can_start_revision()) else {
        return Err(refusal.map_or(error, |r| r.command_message()));
    };
    let mut work = prj.clone();
    let done = start_next(&mut work, &refusal.pages, date, &author).and_then(|_| f(&mut work))?;
    *prj = work;
    Ok(done)
}

fn finish_release(prj: &mut Project, i: usize, lock: bool) {
    if lock {
        for pg in &mut prj.pages {
            pg.locked = true;
        }
    }
    prj.info.revision = prj.revisions[i].name.clone();
    let (pages, project) = (snapshot(prj), Stored(Arc::new(crate::compare::stored_copy(prj))));
    let r = &mut prj.revisions[i];
    r.state = State::Released;
    (r.pages, r.project) = (pages, project);
    r.snapshot.clear();
    r.project_snapshot.clear();
}

/// Keeps the project as it is now as a checkpoint (#1178): a revision that locks no pages and
/// takes no revision index, listed and compared with the revisions. Its name must be new among
/// them.
pub fn add_checkpoint(prj: &mut Project, name: &str, date: &str, author: &str, description: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(tr("A checkpoint needs a name").into());
    }
    if prj.revisions.iter().any(|r| r.name.trim() == name) {
        return Err(tr_fmt!("A revision or checkpoint {} exists already", name));
    }
    let (pages, project) = (snapshot(prj), Stored(Arc::new(crate::compare::stored_copy(prj))));
    prj.revisions.push(Revision { name: name.into(), date: date.into(), author: author.into(), description: description.into(), pages, state: State::Checkpoint, project, ..Default::default() });
    Ok(())
}

/// Decisions of the current review round of revision `i`, the latest per user.
pub fn decisions(prj: &Project, i: usize) -> Vec<&crate::review::Approval> {
    let Some(r) = prj.revisions.get(i) else { return Vec::new() };
    let mut out: Vec<&crate::review::Approval> = Vec::new();
    for a in prj.review.approvals.iter().filter(|a| !a.deleted && a.revision == r.name && a.round == r.round) {
        match out.iter_mut().find(|o| o.user.eq_ignore_ascii_case(&a.user)) {
            Some(o) => *o = a,
            None => out.push(a),
        }
    }
    out
}

pub fn status(prj: &Project, i: usize) -> Status {
    let Some(r) = prj.revisions.get(i) else { return Status::Draft };
    match r.state {
        State::Released => Status::Released,
        State::Checkpoint => Status::Checkpoint,
        State::Draft => Status::Draft,
        State::InReview => {
            let d = decisions(prj, i);
            if d.iter().any(|a| !a.approved) {
                Status::Rejected
            } else if d.iter().filter(|a| a.approved && prj.workflow.is_approver(&a.user)).count() >= prj.workflow.needed() {
                Status::Approved
            } else {
                Status::InReview
            }
        }
    }
}

/// Submits a draft (or a revision in review again, e.g. after a rejection) for
/// review with the current pages; earlier approvals become void.
pub fn submit(prj: &mut Project, i: usize) -> Result<(), String> {
    match prj.revisions.get(i).map(|r| r.state) {
        Some(State::Draft | State::InReview) => {}
        _ => return Err(tr("Only revisions that are not released can be submitted").into()),
    }
    let pages = snapshot(prj);
    let r = &mut prj.revisions[i];
    r.pages = pages;
    r.snapshot.clear();
    r.round += 1;
    r.state = State::InReview;
    Ok(())
}

/// Takes a revision in review back to draft.
pub fn withdraw(prj: &mut Project, i: usize) {
    if let Some(r) = prj.revisions.get_mut(i).filter(|r| r.state == State::InReview) {
        r.state = State::Draft;
    }
}

/// Removes a revision that is not released, or a checkpoint.
pub fn discard(prj: &mut Project, i: usize) {
    if prj.revisions.get(i).is_some_and(|r| r.state != State::Released) {
        prj.revisions.remove(i);
    }
}

/// Changes the date, the author and the description of revision or checkpoint `i`; `None` keeps
/// what it has. The index and the pages it keeps stay as they are.
pub fn edit(prj: &mut Project, i: usize, date: Option<&str>, author: Option<&str>, description: Option<&str>) -> Result<(), String> {
    let r = prj.revisions.get_mut(i).ok_or_else(|| tr("No such revision"))?;
    for (field, value) in [(&mut r.date, date), (&mut r.author, author), (&mut r.description, description)] {
        if let Some(v) = value {
            *field = v.trim().to_string();
        }
    }
    Ok(())
}

/// Deletes revision or checkpoint `i` whatever its state, a released one too: the pages and the
/// project it kept are gone, and the changes are marked since the released revision before it.
/// The project's revision becomes the name of the last released revision left (empty: none), and
/// a choice to mark since it is taken back. The pages stay locked or unlocked as they are.
pub fn delete(prj: &mut Project, i: usize) -> Result<Revision, String> {
    if i >= prj.revisions.len() {
        return Err(tr("No such revision").into());
    }
    let r = prj.revisions.remove(i);
    if r.state == State::Released && prj.info.revision == r.name {
        prj.info.revision = last_released(prj).map(|l| l.name.clone()).unwrap_or_default();
    }
    if prj.revision_marking.since.trim() == r.name && by_name(prj, &r.name).is_none() {
        prj.revision_marking.since.clear();
    }
    Ok(r)
}

/// Records the decision of `user` on revision `i` in review.
pub fn decide(prj: &mut Project, i: usize, user: &str, date: &str, approved: bool, note: &str) -> Result<(), String> {
    use crate::review::Record;
    let Some(r) = prj.revisions.get(i) else { return Err(tr("Unknown revision").into()) };
    if r.state != State::InReview {
        return Err(tr("The revision is not in review").into());
    }
    if !prj.workflow.is_approver(user) {
        return Err(tr_fmt!("{} is not an approver of this project", user));
    }
    let (name, round) = (r.name.clone(), r.round);
    let existing = prj.review.approvals.iter_mut().find(|a| !a.deleted && a.revision == name && a.round == round && a.user.eq_ignore_ascii_case(user));
    match existing {
        Some(a) => {
            a.approved = approved;
            a.date = date.into();
            a.note = note.into();
            a.bump();
        }
        None => {
            let id = prj.new_id();
            prj.review.approvals.push(crate::review::Approval {
                id,
                rev: 1,
                deleted: false,
                revision: name,
                round,
                user: user.trim().into(),
                date: date.into(),
                approved,
                note: note.into(),
            });
        }
    }
    Ok(())
}

/// Releases an approved revision; the pages must still be the approved ones.
pub fn release(prj: &mut Project, i: usize, lock: bool) -> Result<(), String> {
    match status(prj, i) {
        Status::Approved => {}
        Status::Draft if !prj.workflow.active() => {}
        Status::Released => return Err(tr("The revision is already released").into()),
        _ => return Err(tr("The revision is not approved").into()),
    }
    // Any change of the pages counts (only releasing locks them).
    let unlocked = |pages: &[Page]| pages.iter().map(|p| {
        let mut p = p.clone();
        p.locked = false;
        p.conn_defs = unbound(&p.conn_defs, true);
        p
    }).collect::<Vec<_>>();
    if prj.revisions[i].state == State::InReview && unlocked(&prj.revisions[i].pages.0) != unlocked(&crate::properties::pages_with_rows(prj)) {
        return Err(tr("The pages were changed after the submission; submit the revision again").into());
    }
    finish_release(prj, i, lock);
    Ok(())
}

/// Report row: page, kind, item, description and jump target.
pub type OverviewRow = (String, String, String, String, Option<(usize, u64)>);

/// Report rows of the changes since the revision the project marks them since ([`marked_index`]).
pub fn overview(prj: &Project) -> Vec<OverviewRow> {
    marked_index(prj).map(|i| overview_since(prj, i)).unwrap_or_default()
}

/// Report rows of the changes of the pages since revision `i`.
pub fn overview_since(prj: &Project, i: usize) -> Vec<OverviewRow> {
    let mut rows = Vec::new();
    let mut pages = pending_since(prj, i);
    pages.sort_by(|a, b| a.page.unwrap_or(usize::MAX).cmp(&b.page.unwrap_or(usize::MAX)).then_with(|| natural_cmp(&a.name, &b.name)));
    for pc in pages {
        for c in &pc.changes {
            let target = pc.page.map(|pi| (pi, if c.kind == ChangeKind::Removed || c.what == "Page" { 0 } else { c.id }));
            let label = match (c.label.is_empty(), c.details.is_empty()) {
                (_, true) => c.label.clone(),
                (true, false) => c.details_text(),
                (false, false) => format!("{} ({})", c.label, c.details_text()),
            };
            rows.push((pc.name.clone(), c.kind.title().to_string(), tr(c.what).to_string(), label, target));
        }
    }
    rows
}

#[cfg(test)]
mod tests;
