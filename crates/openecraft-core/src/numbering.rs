//! Offline numbering of device tags and pages (in the spirit of EPLAN's "Number
//! devices" and "Renumber pages"). Device tags are numbered per structure and
//! identifying letter in schematic order (page, column, top to bottom) after a
//! format such as `letter & n` (`-K1`), `letter & page & column` (`-K34`) or the
//! NFPA style `page & column & letter` (`-34CR`); the device keeps its structure, and
//! everything that refers to its tag follows (see [`ops::rename_device`]). Pages are
//! numbered with a start value and step, optionally restarting per structure and
//! keeping sub-pages (`3.a`); in every section counting starts again after the
//! section's number (`2.3.1`), the sections themselves can be numbered 1, 2, 3 …
//! The device formats are those of the tags given on placement ([`crate::allocation::TagFormat`]),
//! expressions of the format language (`pad_digits(page, 2)` writes page 9 as `09`; the syntax
//! `{letter}{n}` of older versions is still read), and every tag a run gives is marked as given
//! automatically.

use crate::allocation::{TagFormat, DEVICE};
use crate::index::{Index, Loc};
use crate::model::Project;
use crate::ops;
use crate::sections;
use crate::structure::{self, Dt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Formats offered for device tags: (format, example).
pub const DEVICE_FORMATS: [(&str, &str); 5] = [
    ("letter & n", "-K1"),
    ("letter & page & \".\" & n", "-K3.1"),
    ("letter & page & column", "-K34"),
    ("page & column & letter", "-34K"),
    ("letter & pad_digits(page, 2) & \".\" & column & row", "-K03.4B"),
];

/// Settings of the device numbering.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceNumbering {
    /// An expression of the format language ([`TagFormat`]): `letter`: identifying letter(s), `n`:
    /// counter, `page`: page name, `column` / `row`: where the device's main function stands;
    /// `pad_digits(page, 2)`: at least two digits.
    pub format: String,
    pub start: u32,
    pub step: u32,
    /// Only devices whose main function is on these pages (indices); empty = all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<usize>,
    /// Only these identifying letters (e.g. `K`, `Q`); empty = all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub letters: Vec<String>,
    /// Terminal strips, plugs and PLC cards keep their tags.
    pub skip_terminals: bool,
}

impl Default for DeviceNumbering {
    fn default() -> Self {
        DeviceNumbering { format: DEVICE_FORMATS[0].0.into(), start: 1, step: 1, pages: Vec::new(), letters: Vec::new(), skip_terminals: true }
    }
}

pub use crate::structure::letters_of;


/// Where a device is numbered from: its first main function, otherwise its first
/// other function (terminal, PLC point …), otherwise its first auxiliary function.
fn anchor(prj: &Project, idx: &Index, tag: &str) -> Option<Loc> {
    let d = idx.devices.get(tag)?;
    let first = |v: &[Loc]| v.iter().min_by(|a, b| key(prj, a).cmp(&key(prj, b))).copied();
    first(&d.mains).or_else(|| first(&d.others)).or_else(|| first(&d.auxs))
}

/// Schematic order: page, column, top to bottom, left to right.
type Order = (usize, usize, i64, i64);

fn key(prj: &Project, l: &Loc) -> Order {
    let frame = crate::frame::of_page(prj, l.page);
    (l.page, frame.column_index(l.pos), (l.pos.y * 10.0) as i64, (l.pos.x * 10.0) as i64)
}

/// The new tags of the devices the settings cover: (old, new), only changed ones, in
/// schematic order. Devices with a function on a released page are left out; a format
/// that cannot be read ([`TagFormat::parse`]) renames none.
pub fn plan_devices(prj: &Project, opts: &DeviceNumbering) -> Vec<(String, String)> {
    let Ok(format) = TagFormat::parse(&opts.format) else { return Vec::new() };
    let idx = Index::build(prj);
    let locked: HashSet<&str> = prj.pages.iter().filter(|pg| pg.locked).flat_map(|pg| pg.symbols.iter().map(|s| s.tag.as_str())).collect();
    let terminal = |tag: &str| {
        prj.strips.contains_key(tag)
            || prj.plugs.contains_key(tag)
            || prj.plc_cards.contains_key(tag)
            || idx.devices.get(tag).is_some_and(|d| d.mains.is_empty() && !d.others.is_empty())
    };
    let mut todo: Vec<(Order, String, Loc)> = Vec::new();
    let mut keep: HashSet<String> = HashSet::new();
    for tag in idx.devices.keys() {
        let dt = Dt::parse(tag);
        let covered = anchor(prj, &idx, tag).filter(|l| {
            letters_of(&dt.name).is_some_and(|l| opts.letters.is_empty() || opts.letters.iter().any(|x| x.eq_ignore_ascii_case(&l)))
                && (opts.pages.is_empty() || opts.pages.contains(&l.page))
                && !locked.contains(tag.as_str())
                && !(opts.skip_terminals && terminal(tag))
        });
        match covered {
            Some(l) => todo.push((key(prj, &l), tag.clone(), l)),
            None => {
                keep.insert(tag.clone());
            }
        }
    }
    // Cables and harnesses share the tag space, devices that are not placed (or not
    // on analysed pages) keep their tags.
    keep.extend(prj.cables.iter().map(|c| c.tag.clone()));
    keep.extend(prj.harnesses.iter().map(|h| h.tag.clone()));
    let moving: HashSet<&str> = todo.iter().map(|t| t.1.as_str()).collect();
    keep.extend(prj.unplaced_tags().filter(|t| !moving.contains(t)).map(String::from));
    keep.extend(prj.all_tags().into_iter().filter(|t| !moving.contains(t.as_str())));
    todo.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    // Counted in u64: a start near the largest u32 cannot overflow.
    let step = u64::from(opts.step.max(1));
    let mut counters: BTreeMap<String, u64> = BTreeMap::new();
    let mut used = keep;
    let mut out = Vec::new();
    for (_, tag, loc) in todo {
        let dt = Dt::parse(&tag);
        let letter = letters_of(&dt.name).unwrap_or_default();
        let frame = crate::frame::of_page(prj, loc.page);
        // The rung of a ladder frame numbered after the page names the page itself.
        let page = if crate::frame::rungs_name_page(prj, loc.page) { "" } else { prj.pages[loc.page].name.as_str() };
        let (column, row) = (crate::frame::column_of(prj, loc.page, loc.pos), frame.row_of(loc.pos));
        let filled = format.fill(&letter, page, &column, &row);
        let base = filled.head;
        let make = |dt: &Dt, name: String| Dt { name: format!("-{name}"), ..dt.clone() }.tag();
        let new = if let Some((digits, after)) = filled.counter {
            let group = format!("{}{base}{{n}}{after}", dt.structure());
            let c = counters.entry(group).or_insert(opts.start.into());
            loop {
                let t = make(&dt, format!("{base}{:0digits$}{after}", *c));
                *c += step;
                if !used.contains(&t) {
                    break t;
                }
            }
        } else {
            let plain = make(&dt, base.clone());
            if used.contains(&plain) {
                (2..).map(|k| make(&dt, format!("{base}.{k}"))).find(|t| !used.contains(t)).unwrap_or(plain)
            } else {
                plain
            }
        };
        used.insert(new.clone());
        if new != tag {
            out.push((tag, new));
        }
    }
    out
}

/// Renumbers the devices (see [`plan_devices`]); returns the renamed ones. Every new tag is
/// marked as given automatically.
pub fn renumber_devices(prj: &mut Project, opts: &DeviceNumbering) -> Vec<(String, String)> {
    let plan = plan_devices(prj, opts);
    // Through temporary tags, so that swapped tags do not merge two devices.
    for (i, (old, _)) in plan.iter().enumerate() {
        ops::rename_device(prj, old, &format!("\u{1}{i}"));
    }
    for (i, (_, new)) in plan.iter().enumerate() {
        ops::rename_device(prj, &format!("\u{1}{i}"), new);
        prj.numbering.record(DEVICE, new, new, None);
    }
    plan
}

/// Settings of the page numbering.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageNumbering {
    pub start: u32,
    pub step: u32,
    /// Counting starts again on every page whose structure differs from the page
    /// before.
    pub per_structure: bool,
    /// Pages with a suffix (`3.a`, `3.1`) stay sub-pages of the page before.
    pub subpages: bool,
    /// The sections are numbered 1, 2, 3 … on every level first.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sections: bool,
    /// Only these pages (indices); empty = all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<usize>,
}

impl Default for PageNumbering {
    fn default() -> Self {
        PageNumbering { start: 1, step: 1, per_structure: false, subpages: true, sections: false, pages: Vec::new() }
    }
}

/// New page names: (page index, new name) of the pages that change. Released pages
/// keep their name.
pub fn plan_pages(prj: &Project, opts: &PageNumbering) -> Vec<(usize, String)> {
    let step = u64::from(opts.step.max(1));
    let renumbered = if opts.sections { sections::renumbered(prj) } else { Default::default() };
    let mut n: Option<u64> = None;
    let mut structure_before: Option<String> = None;
    let mut section_before: Option<u64> = None;
    let mut out = Vec::new();
    for (i, pg) in prj.pages.iter().enumerate() {
        if !opts.pages.is_empty() && !opts.pages.contains(&i) {
            continue;
        }
        let s = structure::page_designation(pg);
        let section = sections::of_page(prj, i);
        if (opts.per_structure && structure_before.as_ref().is_some_and(|b| *b != s)) || section_before.is_some_and(|b| b != section) {
            n = None;
        }
        structure_before = Some(s);
        section_before = Some(section);
        let prefix = match renumbered.get(&section) {
            Some(full) => sections::prefix_of(prj, full),
            None => sections::prefix(prj, section),
        };
        let suffix = sections::local_name(prj, i).split_once('.').map(|(_, x)| x).filter(|x| !x.is_empty());
        let name = match (opts.subpages, suffix, n) {
            (true, Some(sfx), Some(cur)) => format!("{prefix}{cur}.{sfx}"),
            _ => {
                let next = n.map_or(opts.start.into(), |c| c + step);
                n = Some(next);
                match (opts.subpages, suffix) {
                    (true, Some(sfx)) => format!("{prefix}{next}.{sfx}"),
                    _ => format!("{prefix}{next}"),
                }
            }
        };
        if name != pg.name && !pg.locked {
            out.push((i, name));
        }
    }
    out
}

/// Renumbers the pages (and the sections, see [`sections::renumber`]); returns how
/// many pages were renamed.
pub fn renumber_pages(prj: &mut Project, opts: &PageNumbering) -> usize {
    let before: Vec<String> = prj.pages.iter().map(|p| p.name.clone()).collect();
    if opts.sections {
        sections::renumber(prj);
    }
    for (i, name) in plan_pages(prj, opts) {
        prj.pages[i].name = name;
    }
    prj.pages.iter().zip(&before).filter(|(p, b)| p.name != **b).count()
}

#[cfg(test)]
mod tests;
