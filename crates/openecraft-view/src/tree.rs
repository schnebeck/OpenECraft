//! Views as definitions (roadmap 2.41, `docs/roadmap/plans/2-41-views.md`): a [`ViewDef`]
//! evaluated in two steps. [`rows`] runs its formats once per object; [`tree`] filters the rows
//! by the inputs and a work area and groups them level by level, running none. The titles and
//! cells of rows are made one by one for those shown ([`row_title`], [`cells`]).

use crate::messages::{comment_rows, issue_rows, CommentRow, IssueRow};
use crate::project::{device_title, sort_groups, structure_tree, Node};
use openecraft_core::analysis::Analysis;
use openecraft_core::block_format::{self, compare, describe, evaluate_text, ERROR_TEXT};
use openecraft_core::format_lang::Value;
use openecraft_core::forms::{LevelKey, ReportRoot, ViewDef};
use openecraft_core::index::Index;
use openecraft_core::model::{natural_cmp, Project};
use openecraft_core::properties::Object;
use openecraft_core::sections;
use openecraft_core::netlist::pin_designation;
use openecraft_core::structure::{self, Dt, WorkArea};
use openecraft_core::{conndef, wirenum};
use openecraft_i18n::{tr, tr_fmt};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// An object of a view.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub object: Object,
    /// What a row of a numbering unit, a message or a comment shows and leads to.
    pub item: Option<Box<Item>>,
    /// The group keys of each level; several only for further designations, the own one first.
    keys: Vec<Vec<String>>,
    /// The texts of each input, lower case.
    search: Vec<Vec<String>>,
}

/// What a row of a kind outside the properties of the project carries: its names are read without
/// the interpreter.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// Root `wire_unit`.
    Unit(WireUnit),
    /// Root `issue`.
    Issue(IssueRow),
    /// Root `comment`.
    Comment(CommentRow),
}

impl Item {
    /// The value of one of its names ([`WIRE_NAMES`], [`crate::ISSUE_NAMES`], [`crate::COMMENT_NAMES`]).
    fn value(&self, text: &str) -> Option<Value> {
        match self {
            Item::Unit(u) => u.value(text),
            Item::Issue(i) => i.value(text),
            Item::Comment(c) => c.value(text),
        }
    }

    fn title(&self) -> String {
        match self {
            Item::Unit(u) => u.title(),
            Item::Issue(i) => i.issue.message(),
            Item::Comment(c) => c.title(),
        }
    }
}

impl Row {
    /// The numbering unit of a row of the root `wire_unit`.
    pub fn unit(&self) -> Option<&WireUnit> {
        match self.item.as_deref() {
            Some(Item::Unit(u)) => Some(u),
            _ => None,
        }
    }

    /// The message of a row of the root `issue`.
    pub fn issue(&self) -> Option<&IssueRow> {
        match self.item.as_deref() {
            Some(Item::Issue(i)) => Some(i),
            _ => None,
        }
    }

    /// The comment of a row of the root `comment`.
    pub fn comment(&self) -> Option<&CommentRow> {
        match self.item.as_deref() {
            Some(Item::Comment(c)) => Some(c),
            _ => None,
        }
    }
}

/// A numbering unit of the connections (root `wire_unit`, `wirenum::units`) with the texts its row
/// shows, made once per analysis ([`wire_units`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WireUnit {
    /// Its wire number; empty when it has none.
    pub number: String,
    /// The connection points it joins, sorted, ` – ` between them.
    pub points: String,
    /// The name of its net.
    pub name: String,
    /// Its wires as page and id; the first leads to it and keys its row ([`Object::Wire`]).
    pub wires: Vec<(usize, u64)>,
}

/// The names a view of numbering units reads, without the interpreter: the number, the connection
/// points and the name of the net of a unit.
pub const WIRE_NAMES: [&str; 3] = ["wire.number", "wire.points", "wire.name"];

impl WireUnit {
    /// The value of one of [`WIRE_NAMES`].
    fn value(&self, text: &str) -> Option<Value> {
        let [number, points, name] = WIRE_NAMES;
        Some(Value::Text(match text.trim() {
            t if t == number => self.number.clone(),
            t if t == points => self.points.clone(),
            t if t == name => self.name.clone(),
            _ => return None,
        }))
    }

    /// The title of its row: the number, `–` without one, and the connection points.
    pub fn title(&self) -> String {
        if self.number.is_empty() {
            format!("–  {}", self.points)
        } else {
            format!("{}  {}", self.number, self.points)
        }
    }
}

/// The numbering units of the analysis `an` of `prj` that have wires, in the order of the kind: by
/// number, then by the connection points.
pub fn wire_units(prj: &Project, an: &Analysis) -> Vec<WireUnit> {
    let points = conndef::Index::all(prj);
    let mut units: Vec<WireUnit> = wirenum::units(prj, &an.open)
        .iter()
        .filter(|n| !n.wires.is_empty())
        .map(|net| {
            let mut pins: Vec<String> = net.pins.iter().map(|p| pin_designation(prj, *p)).collect();
            pins.sort_by(|a, b| natural_cmp(a, b));
            pins.dedup();
            WireUnit { number: wirenum::number_in(prj, &points, net), points: pins.join(" – "), name: net.name.clone(), wires: net.wires.clone() }
        })
        .collect();
    units.sort_by(|a, b| natural_cmp(&a.number, &b.number).then_with(|| natural_cmp(&a.points, &b.points)));
    units
}

/// The objects a view keeps, before its inputs and a work area.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewRows {
    /// In the order shown.
    pub rows: Vec<Row>,
    /// The first message of a format that failed at an object.
    pub error: Option<String>,
}

/// What the user of a view chose.
#[derive(Clone, Debug, Default)]
pub struct ViewParams<'a> {
    /// The text typed, by the name of its input.
    pub inputs: BTreeMap<String, String>,
    pub area: Option<&'a WorkArea>,
    /// The object of the editor (the page open), shown whatever the work area.
    pub current: Option<Object>,
}

/// A group of a view with the groups below it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeNode {
    /// `1:=A1.P2`: the number of the level and the key; unique among its siblings.
    pub key: String,
    pub title: String,
    /// The rows directly in the group, as indices into [`ViewRows::rows`].
    pub rows: Vec<usize>,
    pub children: Vec<TreeNode>,
    /// The rows here and below, once per place.
    pub count: usize,
    /// Below a structure level: devices are titled without their structure.
    pub structured: bool,
    /// The number of the rows of the group above that come before this one; `None`: after all of
    /// them. Only the panel layout stands among the pages.
    pub among: Option<usize>,
}

impl TreeNode {
    /// The group the keys `path` lead to from this one.
    pub fn at(&self, path: &[String]) -> Option<&TreeNode> {
        path.iter().try_fold(self, |node, key| node.children.iter().find(|c| c.key == *key))
    }

    /// The index of its level in [`ViewDef::levels`]; `None` for the root.
    pub fn level(&self) -> Option<usize> {
        self.key.split_once(':').and_then(|(n, _)| n.parse::<usize>().ok()).and_then(|n| n.checked_sub(1))
    }

    /// Its key without the number of the level: a structure, a designation, the id of a section or
    /// of an enclosure, empty for the group of the panel layout.
    pub fn id(&self) -> &str {
        self.key.split_once(':').map_or("", |(_, id)| id)
    }

    fn count_rows(&mut self) {
        self.count = self.rows.len() + self.children.iter().map(|c| c.count).sum::<usize>();
    }
}

/// Refuses a definition that no view can show, with the reason.
pub fn check(def: &ViewDef) -> Result<(), String> {
    if !matches!(def.root, ReportRoot::Device | ReportRoot::Page | ReportRoot::Cable | ReportRoot::WireUnit | ReportRoot::Issue | ReportRoot::Comment) {
        return Err(tr("A view cannot list this kind of object yet").into());
    }
    let of_pages = |by: &LevelKey| matches!(by, LevelKey::PageTree | LevelKey::Section | LevelKey::PanelLayout);
    let of_devices = |by: &LevelKey| matches!(by, LevelKey::Structure | LevelKey::Type);
    let fits = |by: &LevelKey| match def.root {
        ReportRoot::Page => !of_devices(by),
        ReportRoot::Device => !of_pages(by),
        _ => !of_devices(by) && !of_pages(by),
    };
    if !def.levels.iter().all(|l| fits(&l.by)) {
        return Err(tr("A level of the view does not group this kind of object").into());
    }
    let levels = def.levels.iter().filter_map(|l| match &l.by {
        LevelKey::Format(f) => Some(f),
        _ => None,
    });
    let needed: Vec<&String> = levels.chain(def.sorts.iter().map(|s| &s.format)).chain(def.inputs.iter().flat_map(|i| &i.of)).collect();
    if needed.iter().any(|f| f.trim().is_empty()) || def.inputs.iter().any(|i| i.of.is_empty()) {
        return Err(tr("A level, a sort and an input of a view need a format").into());
    }
    if def.inputs.iter().enumerate().any(|(i, input)| input.name.trim().is_empty() || def.inputs[..i].iter().any(|o| o.name == input.name)) {
        return Err(tr("The inputs of a view need names of their own").into());
    }
    if def.columns.iter().any(|c| c.aggregate.is_some() || c.optional || c.tags || c.device_links) {
        return Err(tr("A column of a view has only a header, a format and a width").into());
    }
    let formats = needed.into_iter().chain([&def.filter, &def.leaf]).chain(def.columns.iter().map(|c| &c.format));
    for f in formats.filter(|f| !f.trim().is_empty()) {
        block_format::parse(f).map_err(|e| describe(f, &e))?;
    }
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// How many values [`value`] has read on this thread.
    static EVALUATED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The value of a format at an object. The tag and the further designations of a device, which
/// the shipped views read for every row, are read without the interpreter.
fn value(prj: &Project, object: &Object, text: &str) -> Value {
    #[cfg(test)]
    EVALUATED.with(|n| n.set(n.get() + 1));
    if let Object::Device(tag) = object {
        match text.trim() {
            "device.tag" => return Value::Text(tag.clone()),
            structure::FURTHER_DESIGNATIONS => return Value::Text(structure::further_designations(prj, tag).join("\n")),
            _ => {}
        }
    }
    match evaluate_text(prj, object, text) {
        Ok(c) => c.value,
        Err(e) => Value::Error(describe(text, &e)),
    }
}

/// A value as a key, a title or a cell.
fn shown(v: Value) -> String {
    match v {
        Value::Error(_) => ERROR_TEXT.to_string(),
        v => v.text(),
    }
}

/// The structures a device is listed under: its own, then those of its further designations.
fn structures_of(prj: &Project, tag: &str) -> Vec<String> {
    let mut keys = vec![Dt::parse(tag).structure()];
    for d in structure::further_designations(prj, tag).iter().filter(|d| structure::is_designation(d)) {
        let st = Dt::parse(d).structure();
        if !st.is_empty() && !keys.contains(&st) {
            keys.push(st);
        }
    }
    keys
}

/// The objects of a view in the order shown, with what [`tree`] groups and filters by. A view of
/// the analysis ([`needs_analysis`]) takes [`rows_in`].
pub fn rows(prj: &Project, idx: &Index, def: &ViewDef) -> Result<ViewRows, String> {
    rows_in(prj, idx, None, def)
}

/// Whether the rows of the view come from an analysis of the project: the numbering units and the
/// messages of its check ([`Analysis::issues`]).
pub fn needs_analysis(def: &ViewDef) -> bool {
    matches!(def.root, ReportRoot::WireUnit | ReportRoot::Issue)
}

/// [`rows`] with the analysis `an` of `prj`, which a view of numbering units or messages needs.
pub fn rows_in(prj: &Project, idx: &Index, an: Option<&Analysis>, def: &ViewDef) -> Result<ViewRows, String> {
    rows_with(prj, idx, an, &HashMap::new(), def)
}

/// [`rows_in`] with the titles of the checks by their names (`checks`), which a message shows and
/// is found by; a check without one shows its name.
pub fn rows_with(prj: &Project, idx: &Index, an: Option<&Analysis>, checks: &HashMap<String, String>, def: &ViewDef) -> Result<ViewRows, String> {
    check(def)?;
    let item = |i: Item| Some(Box::new(i));
    let objects: Vec<(Object, Option<Box<Item>>)> = match def.root {
        ReportRoot::WireUnit => {
            let an = an.ok_or_else(|| tr("A view of numbering units needs the analysis of the project").to_string())?;
            wire_units(prj, an).into_iter().map(|u| (Object::Wire(u.wires[0].1), item(Item::Unit(u)))).collect()
        }
        ReportRoot::Issue => {
            let an = an.ok_or_else(|| tr("A view of messages needs the check of the project").to_string())?;
            issue_rows(prj, &an.issues, checks).into_iter().map(|i| (Object::Issue(i.issue.finding_key()), item(Item::Issue(i)))).collect()
        }
        ReportRoot::Comment => comment_rows(prj).into_iter().map(|c| (Object::Comment(c.id), item(Item::Comment(c)))).collect(),
        ReportRoot::Cable => prj.cables.iter().map(|c| (Object::Cable(c.tag.clone()), None)).collect(),
        ReportRoot::Page => prj.pages.iter().map(|p| (Object::Page(p.id), None)).collect(),
        _ => idx.sorted_tags().into_iter().map(|t| (Object::Device(t.clone()), None)).collect(),
    };
    let mut error = None;
    let mut sorted: Vec<(Row, Vec<Value>)> = objects.into_iter().filter_map(|(object, item)| row(prj, def, object, item, &mut error)).collect();
    sorted.sort_by(|a, b| {
        let mut orders = def.sorts.iter().zip(a.1.iter().zip(&b.1)).map(|(s, (x, y))| if s.descending { compare(y, x) } else { compare(x, y) });
        orders.find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
    });
    Ok(ViewRows { rows: sorted.into_iter().map(|(row, _)| row).collect(), error })
}

/// The row of `object` with its sort values; none when the filter leaves it out. The first failure
/// of a format goes to `error`.
fn row(prj: &Project, def: &ViewDef, object: Object, item: Option<Box<Item>>, error: &mut Option<String>) -> Option<(Row, Vec<Value>)> {
    let mut read = |object: &Object, text: &str| -> Value {
        let v = item.as_ref().and_then(|u| u.value(text)).unwrap_or_else(|| value(prj, object, text));
        if let (Value::Error(message), None) = (&v, &*error) {
            *error = Some(message.clone());
        }
        v
    };
    let tag = match &object {
        Object::Device(tag) => tag.as_str(),
        _ => "",
    };
    if !def.filter.trim().is_empty() && !read(&object, &def.filter).truth() {
        return None;
    }
    let keys = def
        .levels
        .iter()
        .map(|l| match &l.by {
            LevelKey::Structure => structures_of(prj, tag),
            LevelKey::Type => vec![structure::type_designation(prj, tag).unwrap_or_default()],
            LevelKey::Format(f) => vec![shown(read(&object, f))],
            // Grouped from the project by the tree: the pages carry no key.
            LevelKey::PageTree | LevelKey::Section | LevelKey::PanelLayout => Vec::new(),
        })
        .collect();
    let mut text = |f: &String| match read(&object, f) {
        Value::Error(_) => String::new(),
        v => v.text().to_lowercase(),
    };
    let search = def.inputs.iter().map(|i| i.of.iter().map(&mut text).collect()).collect();
    let by = def.sorts.iter().map(|s| read(&object, &s.format)).collect();
    Some((Row { object, item, keys, search }, by))
}

/// Whether a row of the view reads nothing but its device's tag and row of the device table (and
/// the parts of the project, for its type), so that only the rows of the devices that changed are
/// evaluated again ([`update_rows`]): the levels are built-in keys or the tag or the further
/// designations, and so are the filter and the texts of the inputs; it sorts by nothing but the tag.
pub fn is_local(def: &ViewDef) -> bool {
    let own = |f: &str| matches!(f.trim(), "" | "device.tag" | structure::FURTHER_DESIGNATIONS);
    def.root == ReportRoot::Device
        && def.sorts.is_empty()
        && own(&def.filter)
        && def.levels.iter().all(|l| match &l.by {
            LevelKey::Format(f) => own(f),
            _ => true,
        })
        && def.inputs.iter().flat_map(|i| &i.of).all(|f| own(f))
}

/// The order of the rows of a view that sorts by nothing: that of [`Index::sorted_tags`].
fn tag_order(a: &str, b: &str) -> Ordering {
    natural_cmp(a, b).then_with(|| a.cmp(b))
}

/// Brings `rows` of a local view ([`is_local`]) up to date for the devices `tags`, which may have
/// been added, removed or changed: their rows are made again from `prj` and `idx`, the others kept.
/// Gives how many rows were evaluated.
pub fn update_rows(prj: &Project, idx: &Index, def: &ViewDef, rows: &mut ViewRows, tags: &BTreeSet<String>) -> usize {
    debug_assert!(is_local(def));
    fn tag_of(r: &Row) -> &str {
        match &r.object {
            Object::Device(t) => t,
            _ => "",
        }
    }
    let mut evaluated = 0;
    for tag in tags {
        let at = rows.rows.partition_point(|r| tag_order(tag_of(r), tag) == Ordering::Less);
        let held = rows.rows.get(at).is_some_and(|r| tag_of(r) == tag);
        let made = idx.devices.contains_key(tag).then(|| row(prj, def, Object::Device(tag.clone()), None, &mut rows.error)).flatten();
        evaluated += usize::from(idx.devices.contains_key(tag));
        match (held, made) {
            (true, Some((r, _))) => rows.rows[at] = r,
            (true, None) => {
                rows.rows.remove(at);
            }
            (false, Some((r, _))) => rows.rows.insert(at, r),
            (false, None) => {}
        }
    }
    evaluated
}

/// The groups of the rows the inputs and the work area keep, below a root node with an empty key
/// and title. Runs no format. The titles are in the language of the moment.
pub fn tree(prj: &Project, def: &ViewDef, rows: &ViewRows, params: &ViewParams) -> Result<TreeNode, String> {
    let mut wanted: Vec<(usize, String)> = Vec::new();
    for (name, text) in &params.inputs {
        let i = def.inputs.iter().position(|i| i.name == *name).ok_or_else(|| tr_fmt!("The view {} has no input named {}", def.name, name))?;
        if !text.is_empty() {
            wanted.push((i, text.to_lowercase()));
        }
    }
    // The page of each row of a view of pages, by its place in the project.
    let at: HashMap<u64, usize> = if def.root == ReportRoot::Page { prj.pages.iter().enumerate().map(|(i, p)| (p.id, i)).collect() } else { HashMap::new() };
    let pages: Vec<usize> = rows.rows.iter().map(|r| if let Object::Page(id) = r.object { at.get(&id).copied().unwrap_or(usize::MAX) } else { usize::MAX }).collect();
    let in_area = |i: usize| match (&rows.rows[i].object, params.area) {
        (_, None) => true,
        (object, _) if params.current.as_ref() == Some(object) => true,
        (Object::Device(tag), Some(area)) => area.shows_device(tag),
        (Object::Page(_), Some(area)) => prj.pages.get(pages[i]).is_some_and(|p| area.shows_page(p)),
        _ => true,
    };
    let kept = |i: usize| in_area(i) && wanted.iter().all(|(w, text)| rows.rows[i].search[*w].iter().any(|t| t.contains(text.as_str())));
    let shown = (0..rows.rows.len()).filter(|&i| kept(i)).collect();
    let mut root = TreeNode::default();
    Grouping { prj, def, rows: &rows.rows, pages }.fill(&mut root, 0, shown);
    Ok(root)
}

/// The grouping of one run of [`tree`].
struct Grouping<'a> {
    prj: &'a Project,
    def: &'a ViewDef,
    rows: &'a [Row],
    /// The index of the page of each row in a view of pages.
    pages: Vec<usize>,
}

impl Grouping<'_> {
    /// Puts `rows` into `node`, grouped by the levels from `level` on.
    fn fill(&self, node: &mut TreeNode, level: usize, rows: Vec<usize>) {
        match self.def.levels.get(level).map(|l| &l.by) {
            None => node.rows = rows,
            Some(LevelKey::Structure) => {
                let mut groups = self.structures(level, &rows);
                if groups.iter().all(|g| g.0.is_empty()) {
                    return self.fill(node, level + 1, rows);
                }
                sort_groups(&self.prj.structures, &mut groups);
                node.children = structure_tree(self.prj, groups).into_iter().map(|n| self.structure_node(n, level)).collect();
            }
            Some(LevelKey::PageTree) => {
                let by_page: HashMap<usize, usize> = rows.iter().map(|&i| (self.pages[i], i)).collect();
                let shown: Vec<usize> = rows.iter().map(|&i| self.pages[i]).collect();
                node.children = crate::project::page_tree(self.prj, &shown).iter().map(|g| self.page_group(g, level, &by_page)).collect();
            }
            Some(LevelKey::Section) => {
                if self.prj.sections.is_empty() {
                    return self.fill(node, level + 1, rows);
                }
                let mut by_section: HashMap<u64, Vec<usize>> = HashMap::new();
                for i in rows {
                    by_section.entry(sections::of_page(self.prj, self.pages[i])).or_default().push(i);
                }
                self.section(node, level, 0, &mut by_section);
            }
            Some(LevelKey::PanelLayout) => {
                let enclosure = |i: usize| self.prj.pages.get(self.pages[i]).and_then(|p| p.kind.enclosure());
                let mut enclosures: Vec<(u64, Vec<usize>)> = Vec::new();
                let mut others = Vec::new();
                let mut among = None;
                for i in rows {
                    let Some(e) = enclosure(i) else {
                        others.push(i);
                        continue;
                    };
                    among.get_or_insert(others.len());
                    match enclosures.iter_mut().find(|p| p.0 == e) {
                        Some(p) => p.1.push(i),
                        None => enclosures.push((e, vec![i])),
                    }
                }
                self.fill(node, level + 1, others);
                if let Some(among) = among {
                    let mut group = TreeNode { key: format!("{}:", level + 1), title: tr("Panel layout").to_string(), among: Some(among), ..Default::default() };
                    for (e, rows) in enclosures {
                        let mut child = TreeNode { key: format!("{}:{e}", level + 1), title: crate::project::panel_title(self.prj, e), ..Default::default() };
                        self.fill(&mut child, level + 1, rows);
                        group.children.push(child);
                    }
                    group.count_rows();
                    node.children.push(group);
                }
            }
            Some(by) => {
                let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
                for i in rows {
                    groups.entry(self.rows[i].keys[level][0].as_str()).or_default().push(i);
                }
                let mut groups: Vec<(&str, Vec<usize>)> = groups.into_iter().collect();
                groups.sort_by(|a, b| a.0.is_empty().cmp(&b.0.is_empty()).then_with(|| natural_cmp(a.0, b.0)));
                for (key, rows) in groups {
                    let title = match by {
                        _ if !key.is_empty() => key,
                        LevelKey::Type => tr("(no part)"),
                        _ => tr("(none)"),
                    };
                    let mut child = TreeNode { key: format!("{}:{key}", level + 1), title: title.to_string(), structured: node.structured, ..Default::default() };
                    self.fill(&mut child, level + 1, rows);
                    node.children.push(child);
                }
            }
        }
        node.count_rows();
    }

    /// A group of the page tree with the groups below it; `by_page` gives the row of a page.
    fn page_group(&self, g: &crate::project::Group, level: usize, by_page: &HashMap<usize, usize>) -> TreeNode {
        let title = if g.designation.is_empty() { tr("(no structure)").to_string() } else { crate::project::group_title(self.prj, g) };
        let mut node = TreeNode { key: format!("{}:{}", level + 1, g.designation), title, ..Default::default() };
        self.fill(&mut node, level + 1, g.pages.iter().map(|p| by_page[p]).collect());
        node.children.extend(g.children.iter().map(|c| self.page_group(c, level, by_page)));
        node.count_rows();
        node
    }

    /// The rows of the pages directly in the section `id` (0: none) into `node`, then every
    /// section below it, also those without pages shown; `by_section` gives the rows of each.
    fn section(&self, node: &mut TreeNode, level: usize, id: u64, by_section: &mut HashMap<u64, Vec<usize>>) {
        self.fill(node, level + 1, by_section.remove(&id).unwrap_or_default());
        for c in sections::children(self.prj, id) {
            let mut child = TreeNode { key: format!("{}:{c}", level + 1), title: sections::title(self.prj, c), ..Default::default() };
            self.section(&mut child, level, c, by_section);
            node.children.push(child);
        }
        node.count_rows();
    }

    /// The rows by structure: each under its own, then those listed there by a further designation.
    fn structures(&self, level: usize, rows: &[usize]) -> Vec<(String, Vec<usize>)> {
        let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
        let mut places: HashMap<&str, usize> = HashMap::new();
        let own = rows.iter().map(|&i| (i, &self.rows[i].keys[level][0]));
        let further = rows.iter().flat_map(|&i| self.rows[i].keys[level][1..].iter().map(move |k| (i, k)));
        for (i, key) in own.chain(further) {
            let at = *places.entry(key).or_insert_with(|| {
                groups.push((key.clone(), Vec::new()));
                groups.len() - 1
            });
            groups[at].1.push(i);
        }
        groups
    }

    /// A level of the structure tree: the groups of its own rows, then the deeper structures.
    fn structure_node(&self, n: Node<usize>, level: usize) -> TreeNode {
        let title = if n.structure.is_empty() { tr("(no structure)").to_string() } else { n.title };
        let mut node = TreeNode { key: format!("{}:{}", level + 1, n.structure), title, structured: true, ..Default::default() };
        self.fill(&mut node, level + 1, n.items);
        node.children.extend(n.children.into_iter().map(|c| self.structure_node(c, level)));
        node.count_rows();
        node
    }
}

/// The title of a row in a group ([`TreeNode::structured`]).
pub fn row_title(prj: &Project, def: &ViewDef, row: &Row, structured: bool) -> String {
    if !def.leaf.trim().is_empty() {
        return shown(value_of(prj, row, &def.leaf));
    }
    if let Some(item) = &row.item {
        return item.title();
    }
    match &row.object {
        Object::Device(tag) => device_title(prj, tag, structured),
        other => other.title(prj),
    }
}

/// The texts of a row in the columns of the view.
pub fn cells(prj: &Project, def: &ViewDef, row: &Row) -> Vec<String> {
    def.columns.iter().map(|c| if c.format.trim().is_empty() { String::new() } else { shown(value_of(prj, row, &c.format)) }).collect()
}

/// The value of a format at a row: the names of a numbering unit, a message or a comment from its
/// [`Item`].
fn value_of(prj: &Project, row: &Row, text: &str) -> Value {
    row.item.as_ref().and_then(|u| u.value(text)).unwrap_or_else(|| value(prj, &row.object, text))
}

/// The place a row leads to, as page and item: the first main function of a device, else its
/// first auxiliary or other one, its first overview symbol or device box; the first wire of a
/// numbering unit; the first core of a cable; the target of a message.
pub fn target(idx: &Index, row: &Row) -> Option<(usize, u64)> {
    match row.item.as_deref() {
        Some(Item::Unit(unit)) => return unit.wires.first().copied(),
        Some(Item::Issue(i)) => return i.issue.target,
        Some(Item::Comment(_)) => return None,
        None => {}
    }
    let tag = match &row.object {
        Object::Device(tag) => tag,
        Object::Cable(tag) => return idx.cable_cores.get(tag)?.first().map(|c| (c.0, c.1)),
        _ => return None,
    };
    let dev = idx.devices.get(tag)?;
    [&dev.mains, &dev.auxs, &dev.others, &dev.overviews, &dev.boxes].into_iter().find_map(|locs| locs.first()).map(|l| (l.page, l.sym_id))
}

#[cfg(test)]
mod tests;
