//! The views of a project: groups of pages and devices, places, `ProjectView`.

use openecraft_core::index::{DeviceEntry, Index, Loc};
use openecraft_core::model::{PageKind, Project};
use openecraft_core::sections;
use openecraft_core::structure::{self, Aspect, Dt, Structures};
use openecraft_i18n::{tr_const, tr_fmt, translate, Lang};
use serde::{Deserialize, Serialize};

/// The icon of a page kind in page lists.
pub fn page_icon(kind: PageKind) -> &'static str {
    match kind {
        PageKind::Schematic => "🗋",
        PageKind::Cover => "🏷",
        PageKind::Report(_) => "📊",
        PageKind::Mounting(_) | PageKind::Drilling(_) | PageKind::Model(_) => "🗄",
        PageKind::Overview => "🗺",
        PageKind::Graphic => "✏",
        PageKind::Document => "📎",
        PageKind::InstallationPlan(_) => "🗺",
    }
}

/// A row of a page list: a page, or the pages of the panel layout (mounting layout,
/// drilling pattern and model view pages) of the list, at the place of the first one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageRow {
    Page(usize),
    /// By enclosure, in the order their first page occurs.
    Panels(Vec<PanelPages>),
}

/// The pages of the panel layout of one enclosure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelPages {
    pub enclosure: u64,
    pub pages: Vec<usize>,
}

/// The pages `shown` (indices) as rows: the pages of the panel layout gathered by
/// enclosure, the other pages as they are.
pub fn page_rows(prj: &Project, shown: &[usize]) -> Vec<PageRow> {
    let mut panels: Vec<PanelPages> = Vec::new();
    for &i in shown {
        let Some(enclosure) = prj.pages[i].kind.enclosure() else { continue };
        match panels.iter_mut().find(|p| p.enclosure == enclosure) {
            Some(p) => p.pages.push(i),
            None => panels.push(PanelPages { enclosure, pages: vec![i] }),
        }
    }
    let mut panels = Some(panels);
    let mut rows = Vec::new();
    for &i in shown {
        if prj.pages[i].kind.enclosure().is_none() {
            rows.push(PageRow::Page(i));
        } else if let Some(p) = panels.take() {
            rows.push(PageRow::Panels(p));
        }
    }
    rows
}

/// The title of the pages of an enclosure: its name, which may change.
pub fn panel_title(prj: &Project, enclosure: u64) -> String {
    match prj.layout.enclosures.iter().find(|e| e.id == enclosure) {
        Some(e) => e.name.clone(),
        None => tr_fmt!("No enclosure {}", enclosure),
    }
}

/// The pages `shown` (indices) as the page tree of the project: grouped level by
/// level by the aspects it chooses, otherwise by their whole designation
/// (`=A1+CAB1&EFS`), the groups in the order their first page occurs.
pub use openecraft_core::page_tree::{title as group_title, tree as page_tree, Group};

/// Device tags grouped by their structure (=function+location), the groups in the order
/// of their identifiers ([`sort_groups`] without a manual order); the tags keep their order.
pub fn device_groups<'a>(tags: impl IntoIterator<Item = &'a String>) -> Vec<(String, Vec<&'a String>)> {
    let mut groups = unsorted_groups(tags);
    sort_groups(&Structures::default(), &mut groups);
    groups
}

fn unsorted_groups<'a>(tags: impl IntoIterator<Item = &'a String>) -> Vec<(String, Vec<&'a String>)> {
    let mut groups: Vec<(String, Vec<&String>)> = Vec::new();
    for tag in tags {
        let st = Dt::parse(tag).structure();
        match groups.iter_mut().find(|g| g.0 == st) {
            Some(g) => g.1.push(tag),
            None => groups.push((st, vec![tag])),
        }
    }
    groups
}

/// Sorts groups by their structure (`=A1+CAB1`), aspect by aspect in the order of a tag,
/// none first, each in the order of the structure management `s`.
pub fn sort_groups<T>(s: &Structures, groups: &mut [(String, T)]) {
    let order = s.identifier_order();
    groups.sort_by_cached_key(|g| {
        let dt = Dt::parse_structure(&g.0);
        Aspect::ALL.map(|a| (!dt.get(a).is_empty(), order.rank(a, dt.get(a))))
    });
}

/// [`device_groups`] with every device also in the groups of its further reference
/// designations (`=B2-K5` puts it under `=B2` as well).
pub fn device_groups_in<'a>(prj: &Project, tags: impl IntoIterator<Item = &'a String>) -> Vec<(String, Vec<&'a String>)> {
    let tags: Vec<&String> = tags.into_iter().collect();
    let mut groups = unsorted_groups(tags.iter().copied());
    for tag in tags {
        for d in structure::further_designations(prj, tag).iter().filter(|d| structure::is_designation(d)) {
            let st = Dt::parse(d).structure();
            if st.is_empty() {
                continue;
            }
            match groups.iter_mut().find(|g| g.0 == st) {
                Some(g) if !g.1.contains(&tag) => g.1.push(tag),
                Some(_) => {}
                None => groups.push((st, vec![tag])),
            }
        }
    }
    sort_groups(&prj.structures, &mut groups);
    groups
}

/// A level of the structure tree: the structure up to it (`=A1.P2`), its text (`.P2`),
/// its title with the description of the identifier, the items of exactly this
/// structure and the levels below.
#[derive(Clone, Debug, PartialEq)]
pub struct Node<T> {
    pub structure: String,
    pub label: String,
    pub title: String,
    pub items: Vec<T>,
    pub children: Vec<Node<T>>,
}

/// Groups by structure ([`structure_groups`], [`device_groups`]) as a tree of the
/// levels of their structures (`=A1` › `.P2` › `+CAB1`), in the order of the groups;
/// the group without structure is a node with an empty structure.
pub fn structure_tree<T>(prj: &Project, groups: Vec<(String, Vec<T>)>) -> Vec<Node<T>> {
    let mut roots: Vec<Node<T>> = Vec::new();
    for (st, items) in groups {
        let steps = structure::steps(&st);
        if steps.is_empty() {
            roots.push(Node { structure: String::new(), label: String::new(), title: String::new(), items, children: Vec::new() });
            continue;
        }
        let mut items = Some(items);
        let mut level = &mut roots;
        let last = steps.len() - 1;
        for (k, step) in steps.into_iter().enumerate() {
            let pos = match level.iter().position(|n| n.structure == step.structure) {
                Some(p) => p,
                None => {
                    let desc = prj.structures.entry(step.aspect, &step.id).map(|e| e.description.as_str()).filter(|d| !d.is_empty());
                    let label = prj.structures.notation.label(step.aspect, &step.label);
                    let title = desc.map_or_else(|| label.clone(), |d| format!("{label}  {d}"));
                    level.push(Node { structure: step.structure, label, title, items: Vec::new(), children: Vec::new() });
                    level.len() - 1
                }
            };
            let node = &mut level[pos];
            if k == last {
                node.items.extend(items.take().unwrap_or_default());
            }
            level = &mut node.children;
        }
    }
    roots
}

/// The name of a device in a list grouped by structure: without the structure when
/// the list has groups; in the notation of the project.
pub fn device_title(prj: &Project, tag: &str, structured: bool) -> String {
    prj.structures.notation.show(&if structured { Dt::parse(tag).name } else { tag.to_string() })
}

/// How a device is shown at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceKind {
    /// Main function (coil, motor).
    Main,
    /// Auxiliary function (contacts).
    Aux,
    /// Terminals, PLC points and others without main / aux relation.
    Other,
}

impl PlaceKind {
    /// English title (empty for others), translated where it is shown.
    pub fn title(self) -> &'static str {
        match self {
            PlaceKind::Main => tr_const!("Main"),
            PlaceKind::Aux => tr_const!("Aux"),
            PlaceKind::Other => "",
        }
    }
}

/// A place a device is shown on: a symbol on a page.
#[derive(Clone, Debug)]
pub struct Place {
    pub kind: PlaceKind,
    pub loc: Loc,
    /// Cross reference of the place, e.g. `=A1/3.4`.
    pub reference: String,
    /// English name of the symbol, `?` if the project has no such symbol.
    pub symbol: &'static str,
    /// The label of the symbol or, without one, its pins (`13-14`).
    pub extra: String,
}

impl Place {
    /// `/3.4 Aux NO contact 13-14`, the texts translated by `tr`.
    pub fn text(&self, tr: impl Fn(&'static str) -> &'static str) -> String {
        let kind = match self.kind {
            PlaceKind::Other => "",
            k => tr(k.title()),
        };
        format!("{} {kind} {} {}", self.reference, tr(self.symbol), self.extra).trim().to_string()
    }
}

/// The places of a device: main functions, then auxiliary ones, then the others.
pub fn places(prj: &Project, dev: &DeviceEntry) -> Vec<Place> {
    let mut out = Vec::new();
    for (kind, locs) in [(PlaceKind::Main, &dev.mains), (PlaceKind::Aux, &dev.auxs), (PlaceKind::Other, &dev.others)] {
        for loc in locs {
            let Some(inst) = prj.pages.get(loc.page).and_then(|p| p.symbols.iter().find(|s| s.id == loc.sym_id)) else { continue };
            let symbol = prj.symbol(&inst.sym).map(|d| d.name).unwrap_or("?");
            let extra = if inst.label.is_empty() { inst.pins.join("-") } else { inst.label.clone() };
            out.push(Place { kind, loc: *loc, reference: loc.reference(prj), symbol, extra });
        }
    }
    out
}

/// A project as the web page of the project server shows it (read only).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectView {
    pub title: String,
    pub description: String,
    pub company: String,
    pub creator: String,
    pub date: String,
    /// Revision of the project info (not the server's revision).
    pub revision: String,
    /// All pages in project order.
    pub pages: Vec<PageView>,
    /// The sections in tree order.
    pub sections: Vec<SectionView>,
    /// The pages grouped by structure.
    pub structures: Vec<StructureView>,
    /// The devices grouped by structure.
    pub devices: Vec<DeviceGroupView>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageView {
    pub id: u64,
    /// Name within its section or structure (`3`).
    pub name: String,
    /// Name with structure (`=A1+CAB1/3`).
    pub full_name: String,
    pub description: String,
    pub icon: String,
    /// Section of the page; 0: the top level.
    pub section: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SectionView {
    pub id: u64,
    /// 0: the top level.
    pub parent: u64,
    /// `2.3  Main supply`.
    pub title: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StructureView {
    /// `=A1+CAB1&EFS`: the group with those above it; empty: pages without structure.
    pub structure: String,
    /// The group's identifier with its description.
    pub title: String,
    /// Ids of the pages directly in the group.
    pub pages: Vec<u64>,
    /// Level in the page tree: 0 at the top; a group follows the group it is in.
    pub depth: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceGroupView {
    /// Empty: devices without structure.
    pub structure: String,
    pub devices: Vec<DeviceView>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceView {
    pub tag: String,
    /// The tag without the structure of its group.
    pub title: String,
    pub places: Vec<PlaceView>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaceView {
    /// Id of the page.
    pub page: u64,
    /// `/3.4 Aux NO contact 13-14` in the language of the view.
    pub text: String,
}

/// The devices of the shipped view `devices_by_structure` (as the editor's Devices pane lists
/// them, also under their further designations), a group for every structure with devices of its
/// own in the order of the tree.
fn device_view(prj: &Project, idx: &Index, lang: Lang) -> Vec<DeviceGroupView> {
    let def = crate::shipped().into_iter().find(|v| v.name == "devices_by_structure").expect("a shipped view");
    let Ok(rows) = crate::rows(prj, idx, &def) else { return Vec::new() };
    let Ok(root) = crate::tree(prj, &def, &rows, &crate::ViewParams::default()) else { return Vec::new() };
    let mut groups = Vec::new();
    let mut nodes = vec![&root];
    while let Some(node) = nodes.pop() {
        if !node.rows.is_empty() {
            let devices = node
                .rows
                .iter()
                .filter_map(|&i| match &rows.rows[i].object {
                    openecraft_core::properties::Object::Device(tag) => Some(tag),
                    _ => None,
                })
                .map(|tag| DeviceView {
                    tag: tag.clone(),
                    title: device_title(prj, tag, node.structured),
                    places: places(prj, &idx.devices[tag]).iter().map(|p| PlaceView { page: prj.pages[p.loc.page].id, text: p.text(|t| translate(t, lang)) }).collect(),
                })
                .collect();
            let structure = node.key.split_once(':').map_or("", |(_, s)| s).to_string();
            groups.push(DeviceGroupView { structure, devices });
        }
        nodes.extend(node.children.iter().rev());
    }
    groups
}

/// The view of a project with the texts in `lang`.
pub fn project_view(prj: &Project, idx: &Index, lang: Lang) -> ProjectView {
    let pages = prj
        .pages
        .iter()
        .enumerate()
        .map(|(i, pg)| PageView {
            id: pg.id,
            name: pg.name.clone(),
            full_name: structure::page_full_name(pg),
            description: pg.description.clone(),
            icon: page_icon(pg.kind).into(),
            section: sections::of_page(prj, i),
        })
        .collect();
    let section_list = sections::tree(prj)
        .into_iter()
        .map(|(id, _)| SectionView { id, parent: sections::get(prj, id).map_or(0, |s| s.parent), title: sections::title(prj, id) })
        .collect();
    let all: Vec<usize> = (0..prj.pages.len()).collect();
    let tree = page_tree(prj, &all);
    let structures = openecraft_core::page_tree::flatten(&tree)
        .into_iter()
        .map(|(depth, g)| StructureView { title: group_title(prj, g), structure: g.designation.clone(), pages: g.pages.iter().map(|&i| prj.pages[i].id).collect(), depth })
        .collect();
    let devices = device_view(prj, idx, lang);
    let info = &prj.info;
    ProjectView {
        title: info.name.clone(),
        description: info.description.clone(),
        company: info.company.clone(),
        creator: info.creator.clone(),
        date: info.date.clone(),
        revision: info.revision.clone(),
        pages,
        sections: section_list,
        structures,
        devices,
    }
}

#[cfg(test)]
mod tests;
