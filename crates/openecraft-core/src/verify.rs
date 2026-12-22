//! Project verification: checks the project data itself – unique ids, references
//! between its parts, stored values, options and subprojects – beside the
//! engineering checks of [`crate::analysis::Analysis`], and repairs what can be
//! repaired without a decision.

use openecraft_i18n::{tr, tr_fmt};
use crate::model::*;
use crate::options::Item;
use crate::properties::{self, Object};
use crate::analysis::Analysis;
use crate::issue::Severity;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub severity: Severity,
    pub message: String,
    /// Page index and object id to show.
    pub target: Option<(usize, u64)>,
    /// [`repair`] fixes it.
    pub repairable: bool,
}

/// Result of a verification.
#[derive(Clone, Debug, Default)]
pub struct Verification {
    pub findings: Vec<Finding>,
    /// Errors and warnings of the engineering checks.
    pub check_errors: usize,
    pub check_warnings: usize,
}

impl Verification {
    pub fn count(&self, severity: Severity) -> usize {
        self.findings.iter().filter(|f| f.severity == severity).count()
    }

    pub fn repairable(&self) -> usize {
        self.findings.iter().filter(|f| f.repairable).count()
    }

    /// No errors in the data and the checks.
    pub fn passed(&self) -> bool {
        self.count(Severity::Error) == 0 && self.check_errors == 0
    }
}

/// All hidden ids of the project; those of pages and page items with the page index
/// they are on (only these can be repaired).
fn ids(prj: &Project) -> Vec<(u64, Option<usize>)> {
    let mut v = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        v.push((pg.id, Some(pi)));
        // The drawn ids of a page on disk without loading it (`Page::drawn_ids`).
        v.extend(crate::options::item_ids(pg).into_iter().map(|id| (id, Some(pi))));
    }
    v.extend(prj.ids_off_pages().into_iter().map(|id| (id, None)));
    v
}

/// Device tags something in the project refers to.
fn used_tags(prj: &Project) -> BTreeSet<String> {
    let mut tags: BTreeSet<String> = prj.pages.iter().flat_map(|p| p.symbols.iter()).map(|s| s.tag.clone()).collect();
    for p in prj.model_options.options.iter().flat_map(|o| &o.parked) {
        match &p.item {
            Item::Symbol(s) => {
                tags.insert(s.tag.clone());
            }
            Item::Page(pg) => tags.extend(pg.symbols.iter().map(|s| s.tag.clone())),
            _ => {}
        }
    }
    tags.extend(prj.layout.enclosures.iter().flat_map(|e| e.items.iter()).map(|i| i.tag.clone()));
    tags.remove("");
    tags
}

fn unused<'a, V>(map: &'a ByDevice<V>, tags: &BTreeSet<String>, field: &str) -> Vec<&'a String> {
    map.keys().filter(|t| !tags.contains(*t) && !field.contains(&format!("\"{t}\""))).collect()
}

/// The analysis with the reports and checks of the host, the check results of a verification come from.
pub type Analyse = fn(&Project) -> Analysis;

/// The data check alone (ids, references, options, subprojects), without the issues of
/// the other checks: what opening a project folder that changed since this app wrote it
/// (a merge, a pull) runs, in the editor and on the command line.
pub fn verify_data(prj: &Project) -> Verification {
    verify_with(prj, &Analysis::default())
}

/// The verification with the issues of the analysis `an` (its checks have run).
pub fn verify_with(prj: &Project, an: &Analysis) -> Verification {
    let mut v = Vec::new();
    let mut push = |severity, message: String, target, repairable| v.push(Finding { severity, message, target, repairable });

    // Ids.
    let mut seen = BTreeMap::new();
    // The highest counter of this working copy's client in use (none: it has no object yet).
    let mut max = None;
    for (id, pi) in ids(prj) {
        if crate::objectid::client_of(id) == prj.client {
            max = max.max(crate::objectid::given_counter(id));
        }
        if seen.insert(id, pi).is_some() {
            push(Severity::Error, tr_fmt!("Id {} is used more than once", id), pi.map(|pi| (pi, id)), pi.is_some());
        }
    }
    if max.is_some_and(|max| prj.next_id.max(prj.id_floor.0) <= max) {
        push(Severity::Error, tr("The next free id is already in use").into(), None, true);
    }

    // Pages (a name used more than once: the check `page_numbers`).
    for (pi, pg) in prj.pages.iter().enumerate() {
        if let Some(e) = pg.kind.enclosure() {
            if !prj.layout.enclosures.iter().any(|x| x.id == e) {
                push(Severity::Error, tr_fmt!("Page {} shows an enclosure that no longer exists", pg.name), Some((pi, 0)), false);
            }
        }
        for s in &pg.symbols {
            if prj.symbol(&s.sym).is_none() {
                push(Severity::Error, tr_fmt!("Page {}: unknown symbol {}", pg.name, s.sym), Some((pi, s.id)), false);
            }
        }
        for id in crate::model::structure_refs::missing_rows(pg) {
            push(Severity::Warning, tr_fmt!("Page {}: a structure identifier of the page, of a structure box or of a region names row {}, which the file lacks: set it again", pg.name, id), Some((pi, 0)), false);
        }
    }
    for (pi, id, fault) in crate::placements::faults(prj) {
        use crate::placements::Fault;
        let tag = prj.pages[pi].symbols.iter().find(|s| s.id == id).map(|s| s.tag.clone()).unwrap_or_default();
        let (severity, repairable) = match fault {
            Fault::Missing | Fault::Chain => (Severity::Error, true),
            Fault::Away => (Severity::Info, false),
            Fault::Tag => (Severity::Warning, false),
            Fault::Data => (Severity::Warning, true),
        };
        push(severity, fault.message(&tag), Some((pi, id)), repairable);
    }
    // Parked pages of model options are written like the pages: they can name a lost row too.
    for pg in prj.model_options.options.iter().flat_map(|o| &o.parked).filter_map(|p| match &p.item {
        crate::model::options::Item::Page(pg) => Some(pg),
        _ => None,
    }) {
        for id in crate::model::structure_refs::missing_rows(pg) {
            push(Severity::Warning, tr_fmt!("Page {}: a structure identifier of the page, of a structure box or of a region names row {}, which the file lacks: set it again", pg.name, id), None, false);
        }
    }
    for id in crate::model::structure_refs::missing_block_rows(prj) {
        push(Severity::Warning, tr_fmt!("A structure identifier of a report block or of pre-planning names row {}, which the file lacks: set it again", id), None, false);
    }

    for id in prj.names.keys().flat_map(|t| crate::model::names::lost_rows(t)).collect::<std::collections::BTreeSet<u64>>() {
        push(Severity::Warning, tr_fmt!("A device name names row {}, which the file lacks", id), None, false);
    }

    if !prj.device_tables_agree() {
        push(Severity::Warning, tr("Rows of the device tables are not kept under the ids of their device names").to_string(), None, true);
    }
    let (devices_agree, cables_agree, layout_agrees, harnesses_agree) = prj.refs_agree();
    if !devices_agree {
        push(Severity::Warning, tr("A symbol shows a tag other than the name of its device").to_string(), None, true);
    }
    if !cables_agree {
        push(Severity::Warning, tr("A wire, cable symbol, connection definition, cable definition, bus connection or field cable shows a tag other than the name of its cable").to_string(), None, true);
    }
    if !layout_agrees {
        push(Severity::Warning, tr("An enclosure or panel item shows a tag other than the name of its device").to_string(), None, true);
    }
    if !harnesses_agree {
        push(Severity::Warning, tr("A harness or a cable accessory shows a tag other than the name of its device").to_string(), None, true);
    }
    if !prj.side_refs_agree() {
        push(Severity::Warning, tr("A list of devices outside the pages shows a tag other than the name of its device").to_string(), None, true);
    }

    // Device data.
    let tags = used_tags(prj);
    let field = serde_json::to_string(&prj.field).unwrap_or_default();
    for t in unused(&prj.devices, &tags, &field) {
        push(Severity::Warning, tr_fmt!("Device data of {} without symbol or panel item", t), None, true);
    }
    for t in unused(&prj.strips, &tags, &field) {
        push(Severity::Warning, tr_fmt!("Terminal strip data of {} without terminals", t), None, true);
    }
    for t in unused(&prj.plugs, &tags, &field) {
        push(Severity::Warning, tr_fmt!("Plug data of {} without pins", t), None, true);
    }
    for t in unused(&prj.plc_cards, &tags, &field) {
        push(Severity::Warning, tr_fmt!("PLC card data of {} without PLC points", t), None, true);
    }
    for (tag, d) in &prj.devices {
        for p in d.parts.iter().filter(|p| !prj.parts.iter().any(|x| x.number == p.number) && !prj.placeholder(&p.number)) {
            push(Severity::Error, tr_fmt!("{}: part {} is not in the project parts", tag, p.number), None, false);
        }
        let undefined = properties::undefined_values(prj, &Object::Device(tag.clone()));
        if !undefined.is_empty() {
            push(Severity::Info, tr_fmt!("{}: {} values of undefined properties", tag, undefined.len()), None, false);
        }
    }

    // Options.
    for o in &prj.model_options.options {
        if !o.condition.is_empty() {
            if let Err(e) = prj.configuration.holds(&o.condition) {
                push(Severity::Error, tr_fmt!("Option {}: {}", o.name, e), None, false);
            }
        }
        let parked: BTreeSet<u64> = o.parked.iter().map(|p| p.item.id()).collect();
        let missing = o.members.iter().filter(|id| !parked.contains(id) && !crate::options::in_pages(prj, **id) && !in_parked_page(o, **id)).count();
        if missing > 0 {
            push(Severity::Warning, tr_fmt!("Option {}: {} assigned objects no longer exist", o.name, missing), None, true);
        }
        if !o.active {
            push(Severity::Info, tr_fmt!("Option {} is inactive: its content is hidden", o.name), None, false);
        }
    }

    // Subprojects.
    for c in &prj.subprojects.children {
        let missing = c.pages.iter().filter(|id| !prj.pages.iter().any(|p| p.id == **id)).count();
        if missing > 0 {
            push(Severity::Warning, tr_fmt!("Subproject {}: {} of its pages no longer exist", c.name, missing), None, false);
        }
        if c.out {
            push(Severity::Info, tr_fmt!("Subproject {} is being edited outside (since {})", c.name, c.exported), None, false);
        }
    }
    if let Some(p) = &prj.subprojects.parent {
        push(Severity::Info, tr_fmt!("This is subproject {} of {}", p.name, p.project), None, false);
    }

    let count = |sev| an.issues.iter().filter(|i| i.severity == sev).count();
    Verification { findings: v, check_errors: count(Severity::Error), check_warnings: count(Severity::Warning) }
}

fn in_parked_page(o: &crate::options::ModelOption, id: u64) -> bool {
    o.parked.iter().any(|p| matches!(&p.item, Item::Page(pg) if crate::options::item_ids(pg).contains(&id)))
}

/// Repairs the repairable findings. Returns what was done.
pub fn repair(prj: &mut Project) -> Vec<String> {
    let mut done = Vec::new();
    // Duplicate ids get new ones.
    prj.fix_next_id();
    let mut seen: BTreeSet<u64> = prj.ids_off_pages().into_iter().collect();
    let mut renumbered = 0;
    // The new ids of renumbered symbols, for their further placements.
    let mut new = std::collections::BTreeMap::new();
    let client = prj.client;
    for pi in 0..prj.pages.len() {
        let mut fresh = |id: &mut u64, next: &mut u64| {
            if !seen.insert(*id) {
                *id = crate::objectid::make(client, *next);
                *next += 1;
                seen.insert(*id);
                renumbered += 1;
            }
        };
        // Not below the floor: the ids under it were given before (another branch, an undo).
        let mut next = prj.next_id.max(prj.id_floor.0);
        let pg = &mut prj.pages[pi];
        fresh(&mut pg.id, &mut next);
        let old: Vec<u64> = pg.symbols.iter().map(|s| s.id).collect();
        crate::options::item_ids_mut(pg, |id| fresh(id, &mut next));
        for (old, s) in old.into_iter().zip(&pg.symbols).filter(|(old, s)| *old != s.id) {
            new.entry(old).or_insert(s.id);
        }
        prj.next_id = next;
    }
    crate::placements::renumbered(prj, &new);
    if renumbered > 0 {
        done.push(tr_fmt!("{} duplicate ids renumbered", renumbered));
    }

    let (placements, dropped) = crate::placements::repair(prj);
    if placements > 0 {
        done.push(tr_fmt!("{} further placements repaired", placements));
    }
    if !dropped.is_empty() {
        done.push(tr_fmt!("Texts of further placements dropped, as their functions have others: {}", dropped.join(", ")));
    }
    if !prj.device_tables_agree() {
        prj.adopt_device_ids();
        done.push(tr("Rows of the device tables moved under the ids of their device names").to_string());
    }
    let (devices, cables, layout, harnesses) = prj.refs_agree();
    let side = prj.side_refs_agree();
    if !devices || !cables || !layout || !harnesses || !side {
        prj.bind_devices();
    }
    if !devices {
        done.push(tr("Symbols bound to the device of their tag").to_string());
    }
    if !cables {
        done.push(tr("Wires, cable symbols, connection definitions, cable definitions, bus connections and field cables bound to the cable of their tag").to_string());
    }
    if !layout {
        done.push(tr("Enclosures and panel items bound to the device of their tag").to_string());
    }
    if !harnesses {
        done.push(tr("Harnesses and cable accessories bound to the device of their tag").to_string());
    }
    if !side {
        done.push(tr("Lists of devices outside the pages bound to the device of their tag").to_string());
    }

    let tags = used_tags(prj);
    let field = serde_json::to_string(&prj.field).unwrap_or_default();
    let mut removed = 0;
    macro_rules! drop_unused {
        ($($map:ident),*) => {$(
            let gone: Vec<String> = unused(&prj.$map, &tags, &field).into_iter().cloned().collect();
            removed += gone.len();
            for t in gone {
                prj.$map.remove(&t);
            }
        )*};
    }
    drop_unused!(devices, strips, plugs, plc_cards);
    if removed > 0 {
        done.push(tr_fmt!("{} unused device data records removed", removed));
    }

    let mut members = 0;
    let exists: Vec<BTreeSet<u64>> = prj
        .model_options
        .options
        .iter()
        .map(|o| o.members.iter().copied().filter(|id| o.parked.iter().any(|p| p.item.id() == *id) || crate::options::in_pages(prj, *id) || in_parked_page(o, *id)).collect())
        .collect();
    for (o, keep) in prj.model_options.options.iter_mut().zip(exists) {
        members += o.members.len() - keep.len();
        o.members = keep;
    }
    if members > 0 {
        done.push(tr_fmt!("{} option assignments of deleted objects removed", members));
    }
    done
}
