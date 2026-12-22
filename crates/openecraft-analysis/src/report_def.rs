//! Reports built from formats (roadmap 3.20, `docs/roadmap/plans/3-20-report-definitions.md`):
//! a [`ReportDef`] gives the same [`Table`] as a report function.

use openecraft_core::analysis::Analysis;
use openecraft_core::block_format::{check_report_format, describe, elements, evaluate_at, evaluate_text_in, parse, Derived};
use openecraft_core::ext::{ReadsFn, Report, ReportSteps, StampFn, StepReads};
use openecraft_core::fluid;
use openecraft_core::frame::with_column_offsets;
use openecraft_core::format_lang::{find_function, Value};
use openecraft_core::forms::{Aggregate, ReportColumn, ReportDef, ReportRoot};
use openecraft_core::index::Index;
use openecraft_core::marking;
use openecraft_core::model::{natural_cmp, Project};
use openecraft_core::netlist::{Connection, Netlist};
use openecraft_core::params::Text;
use openecraft_core::plc_hw;
use openecraft_core::process;
use openecraft_core::properties::{device_place, find_symbol, keep_device_symbols, DerivedKind, Object};
use openecraft_core::report_queries::{Area, Reader};
use openecraft_core::schema::path::Node;
use openecraft_core::settings;
use openecraft_core::table::Table;
use openecraft_core::units::UnitGroup;
use openecraft_i18n::{tr_const, tr_fmt};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

mod points;
mod strips;
mod routes;
mod shipped;
pub use shipped::shipped;

/// What every definition reads of the project: the pages, the rest and the information (`project.*`).
const PROJECT: [Area; 3] = [Area::Pages, Area::Rest, Area::Info];

/// The areas of the analysis the rows of `root` come from.
pub fn root_areas(root: &ReportRoot) -> &'static [Area] {
    match root.derived() {
        // The bonding reads the field and the layout, which are in the rest of the project.
        None | Some(DerivedKind::Bonding) => &[],
        Some(DerivedKind::Route | DerivedKind::Bundle) => &[Area::Routing],
        Some(DerivedKind::FieldCable) => &[Area::Field],
        Some(DerivedKind::Net | DerivedKind::PlcChannel) => &[Area::Netlist],
        Some(DerivedKind::Hose | DerivedKind::Tubing) => &[Area::Open],
        Some(DerivedKind::Loop) => &[Area::Index],
        Some(DerivedKind::Marker) => &[Area::Index, Area::Connections],
        Some(DerivedKind::Connection | DerivedKind::Terminal | DerivedKind::PlugPin | DerivedKind::ConnectionPoint | DerivedKind::CableCore) => &[Area::Connections],
        Some(DerivedKind::TerminalStrip) => &[Area::Netlist, Area::Open],
        Some(DerivedKind::StripElement) => &[],
    }
}

/// The areas a definition without a code step declares ([`Report::areas`]).
pub fn areas(def: &ReportDef) -> Vec<Area> {
    PROJECT.iter().chain(root_areas(&def.root)).copied().collect()
}

/// The key of a definition for the queries ([`Report::key`]): a hash of all its fields and of the
/// registration of its declared code step (`ReportDef` has numbers that are not `Hash`; the key only
/// lives as long as the process).
fn key_of(def: &ReportDef, step: Option<&StepReads>) -> u64 {
    let mut h = DefaultHasher::new();
    format!("{def:?}").hash(&mut h);
    step.map(|s| s.id).hash(&mut h);
    h.finish()
}

/// The reads, areas and key ([`Report::key`]) of a definition and its declared code step (`None`: no step), as the
/// definitions of a project and the shipped ones declare them.
pub(crate) fn declared(def: &ReportDef, step: Option<StepReads>) -> (Arc<ReadsFn>, Vec<Area>, u64) {
    let (def, key) = (def.clone(), key_of(def, step.as_ref()));
    let mut areas = areas(&def);
    for a in step.iter().flat_map(|s| &s.areas) {
        if !areas.contains(a) {
            areas.push(*a);
        }
    }
    let reads: Arc<ReadsFn> = Arc::new(move |rd: &Reader| Ok(run_stepped(rd, &def, step.as_ref()).unwrap_or_else(error_table)));
    (reads, areas, key)
}

/// The report definitions of a project as reports named by them, for
/// [`openecraft_core::ext::Registry::report_source`]; `steps` are the code steps they may
/// name. `run` looks its definition up by name in the project it runs on, so a later version of
/// the project runs the later definition; `reads` holds the definition as this version of the
/// project has it ([`Report::key`]), so the source is asked again for each version. A definition
/// with a code step that declares its reads ([`openecraft_core::ext::Registry::report_step_reads`])
/// reads its areas and those of the step; one with a step that does not reads everything: the step
/// gets the whole project and analysis; so does one that uses what only a newer version knows. One that does not run (its formats, its
/// step that no plugin has or that failed) gives a table that says why ([`Table::failed`]):
/// an error would be shown as an empty report.
pub fn reports(prj: &Project, steps: &ReportSteps) -> Vec<Report> {
    prj.forms
        .report_defs
        .iter()
        .filter(|d| !d.name.is_empty())
        .map(|d| {
            let (name, steps) = (d.name.clone(), steps.clone());
            let title = if d.title.is_empty() { d.name.clone() } else { d.title.clone() };
            let step = steps.get(&d.code).and_then(|s| s.reads.clone());
            let declared = (d.unknown().is_none() && (d.code.is_empty() || step.is_some())).then(|| declared(d, step));
            Report {
                name: d.name.clone(),
                title: Text::Owned(title),
                keywords: Vec::new(),
                run: Arc::new(move |prj: &Project, an: &Analysis| {
                    let table = match prj.forms.report_defs.iter().find(|d| d.name == name) {
                        Some(d) => run_with(prj, an, d, &steps),
                        None => Err(tr_fmt!("Unknown report: {}", name)),
                    };
                    Ok(table.unwrap_or_else(error_table))
                }),
                areas: declared.as_ref().map(|(_, a, _)| a.clone()).unwrap_or_default(),
                key: declared.as_ref().map(|(_, _, k)| *k),
                // A format can show a setting, which the files of this computer give.
                stamp: declared.is_some().then(|| Arc::new(settings::stamp) as Arc<StampFn>),
                reads: declared.map(|(r, _, _)| r),
            }
        })
        .collect()
}

/// The table of a definition that does not run.
pub(crate) fn error_table(error: String) -> Table {
    let mut t = Table::new([tr_const!("Error")]);
    t.push(vec![error], None);
    t.failed = true;
    t
}

/// The page index and item a row jumps to.
type Target = Option<(usize, u64)>;

/// What a row is evaluated at: an object, or an element of its set `ReportDef::each`.
type At = (Object, Option<Node>);

/// The table of a report definition after its code step (`ReportDef::code`), one of `steps`.
pub fn run_with(prj: &Project, an: &Analysis, def: &ReportDef, steps: &ReportSteps) -> Result<Table, String> {
    after_step(prj, an, def, run(prj, an, def)?, steps)
}

/// `table`, the rows of `def`, after its code step; without one as it is.
pub fn after_step(prj: &Project, an: &Analysis, def: &ReportDef, table: Table, steps: &ReportSteps) -> Result<Table, String> {
    if def.code.is_empty() {
        return Ok(table);
    }
    match steps.get(&def.code) {
        Some(step) => fitted(&def.code, (step.run)(prj, an, table)?, prj.pages.len()),
        None => Err(tr_fmt!("Unknown report step: {}", def.code)),
    }
}

/// The table of code step `step` as the views may read it: every row as long as the headers (one with more values is
/// refused: they would be lost), a width per column, a target per row on a page there is, and no column beyond the last.
fn fitted(step: &str, mut t: Table, pages: usize) -> Result<Table, String> {
    let n = t.headers.len();
    if let Some(row) = t.rows.iter().find(|r| r.len() > n) {
        return Err(tr_fmt!("The report step {} gave a row with {} values for {} columns", step, row.len(), n));
    }
    t.rows.iter_mut().for_each(|r| r.resize(n, String::new()));
    t.widths.resize(n, 1.0);
    t.widths.iter_mut().filter(|w| !w.is_finite() || **w <= 0.0).for_each(|w| *w = 1.0);
    t.targets.resize(t.rows.len(), None);
    t.targets.iter_mut().filter(|t| t.is_some_and(|(page, _)| page >= pages)).for_each(|t| *t = None);
    t.sum_rows = t.sum_rows.min(t.rows.len());
    for columns in [&mut t.tag_columns, &mut t.device_link_columns, &mut t.on_demand, &mut t.not_summed] {
        columns.retain(|c| *c < n);
    }
    t.units.retain(|(value, unit)| *value < n && *unit < n);
    t.tree_column = t.tree_column.filter(|c| *c < n);
    t.depth.resize(if t.tree_column.is_some() { t.rows.len() } else { 0 }, 0);
    Ok(t)
}

/// [`run`] on a project without its analysis: it is built only when the root needs it.
pub fn run_alone(prj: &Project, def: &ReportDef) -> Result<Table, String> {
    let an = if def.root.analysed() { Analysis::build(prj) } else { Analysis::default() };
    run(prj, &an, def)
}

/// The table of a report definition without its code step; a format that does not parse or names a property that
/// the objects of the root do not have is refused. `an` is the analysis of `prj`, read by roots that are
/// [`ReportRoot::analysed`].
pub fn run(prj: &Project, an: &Analysis, def: &ReportDef) -> Result<Table, String> {
    run_until(prj, DerivedRows::of(prj, an, &def.root).as_ref(), def, &|| false)
}

/// [`run`] through a reader of the queries: the project as [`PROJECT`] has it and the areas of
/// the analysis the root reads.
fn run_in(rd: &Reader, def: &ReportDef) -> Result<Table, String> {
    let prj = rd.view(&PROJECT);
    // Found by the address of the project: the scope of the caller is not that of the view.
    with_column_offsets(&prj, || run_until(&prj, DerivedRows::read(&prj, rd, &def.root).as_ref(), def, &|| false))
}

/// [`run_in`] and its code step `step`, as [`run_with`] runs them.
fn run_stepped(rd: &Reader, def: &ReportDef, step: Option<&StepReads>) -> Result<Table, String> {
    let table = run_in(rd, def)?;
    match step {
        Some(step) => fitted(&def.code, (step.run)(rd, table)?, rd.project(&[Area::Pages]).pages.len()),
        None => Ok(table),
    }
}

/// Whether `def` can run: it names nothing this version does not know, its formats parse and name properties that the
/// objects of the root have. Reads no rows.
pub fn check(prj: &Project, def: &ReportDef) -> Result<(), String> {
    if let Some(name) = def.unknown() {
        return Err(tr_fmt!("The report definition uses {}, which this version of OpenECraft does not know: it may need a newer version", name));
    }
    // The rows of an analysis have no sets.
    if def.root.analysed() && !def.each.trim().is_empty() {
        return Err(tr_fmt!("{} does not lead to a set of objects", def.each.trim()));
    }
    for (i, f) in def.formats().enumerate().filter(|(_, f)| !f.trim().is_empty()) {
        parse(f).map_err(|e| describe(f, &e))?;
        if let Some(error) = check_report_format(prj, &def.root, &def.at_object(i, f).0).errors.into_iter().next() {
            return Err(error);
        }
    }
    Ok(())
}

/// [`run`] for a job beside the window: ends soon once `cancelled`, with an error or a table that is no use.
/// `derived` are the rows of the analysis for an analysed root ([`DerivedRows::of`]), which the caller may keep as long as
/// the project and the language are the same.
pub fn run_until(prj: &Project, derived: Option<&DerivedRows>, def: &ReportDef, cancelled: &dyn Fn() -> bool) -> Result<Table, String> {
    check(prj, def)?;
    // The rows of an analysis reach no device.
    let _kept = (!def.root.analysed()).then(|| keep_device_symbols(prj));
    // A format that only names a property of a row is its value: most columns of the shipped definitions, for which the
    // evaluator would run at every row.
    let plain: HashMap<&str, &'static str> = derived
        .iter()
        .flat_map(|d| def.formats().filter_map(move |f| Some((f.as_str(), d.kind.property(&f.split('.').map(String::from).collect::<Vec<_>>())?))))
        .collect();
    let eval = |(obj, element): &At, text: &str| -> Value {
        if cancelled() {
            return Value::Empty;
        }
        let named = derived.zip(plain.get(text)).and_then(|(rows, name)| match obj {
            Object::Derived(kind, row) => rows.value(*kind, *row, name),
            _ => None,
        });
        if let Some(v) = named {
            return v;
        }
        let found = match element {
            None => evaluate_text_in(prj, derived.map(|d| d as &dyn Derived), obj, text),
            Some(element) => evaluate_at(prj, obj, element, text),
        };
        match found {
            Ok(c) => c.value,
            Err(e) => Value::Error(describe(text, &e)),
        }
    };
    let each = def.each.trim();
    let mut rows: Vec<(At, Target, Vec<Value>)> = Vec::new();
    for (obj, target) in objects(prj, &def.root, derived) {
        if cancelled() {
            return Err(String::new());
        }
        let whole = (obj, None);
        if !def.filter.trim().is_empty() && !eval(&whole, &def.filter).truth() {
            continue;
        }
        let ats: Vec<(At, Target)> = if each.is_empty() {
            vec![(whole, target)]
        } else {
            let obj = whole.0;
            // A set that fails is said: without its rows the report would look complete.
            let found = elements(prj, &obj, each).map_err(|e| format!("{}: {e}", obj.title(prj)))?;
            found.into_iter().map(|n| (element_place(prj, &n).or(target), n)).map(|(target, n)| ((obj.clone(), Some(n)), target)).collect()
        };
        for (at, target) in ats {
            let keys = def.sorts.iter().map(|s| eval(&at, &s.format)).collect();
            rows.push((at, target, keys));
        }
    }
    let by_value: Vec<bool> = (0..def.sorts.len()).map(|i| all_amounts(rows.iter().map(|r| &r.2[i]))).collect();
    rows.sort_by(|a, b| {
        let keys = def.sorts.iter().zip(&by_value).zip(a.2.iter().zip(&b.2));
        keys.map(|((s, by), (x, y))| if s.descending { compare(y, x, *by) } else { compare(x, y, *by) }).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
    });
    // Each row of the table: its target and the objects it stands for.
    let mut groups: Vec<(Target, Vec<&At>)> = Vec::new();
    let mut by_key: HashMap<Vec<String>, usize> = HashMap::new();
    let levels: Vec<&String> = def.groups.iter().filter(|g| !g.trim().is_empty()).collect();
    for (obj, target, _) in &rows {
        if levels.is_empty() {
            groups.push((*target, vec![obj]));
            continue;
        }
        let key = levels.iter().map(|g| key(&eval(obj, g))).collect();
        let i = *by_key.entry(key).or_insert_with(|| {
            groups.push((*target, Vec::new()));
            groups.len() - 1
        });
        groups[i].1.push(obj);
    }
    let cell = |c: &ReportColumn, objs: &[&At], total: bool| -> String {
        if c.aggregate == Some(Aggregate::Count) {
            return objs.len().to_string();
        }
        if c.format.trim().is_empty() {
            return String::new();
        }
        let values = || objs.iter().map(|o| eval(o, &c.format));
        match &c.aggregate {
            None if total => String::new(),
            None => objs.first().map(|o| eval(o, &c.format).text()).unwrap_or_default(),
            Some(Aggregate::List) => {
                let mut seen: HashSet<String> = HashSet::new();
                items(values()).iter().filter(|v| seen.insert(key(v))).map(Value::text).collect::<Vec<_>>().join(", ")
            }
            Some(a) => combine(a.clone(), values().collect()).text(),
        }
    };
    let mut cells: Vec<Vec<String>> = groups.iter().map(|(_, objs)| def.columns.iter().map(|c| cell(c, objs, false)).collect()).collect();
    let mut targets: Vec<Option<(usize, u64)>> = groups.iter().map(|g| g.0).collect();
    // A report without rows has nothing to add up.
    let total = def.total && !rows.is_empty();
    if total {
        let all: Vec<&At> = rows.iter().map(|r| &r.0).collect();
        cells.push(def.columns.iter().map(|c| cell(c, &all, true)).collect());
        targets.push(None);
    }
    let shown: Vec<usize> = (0..def.columns.len()).filter(|&i| !def.columns[i].optional || cells.iter().any(|r| !r[i].is_empty())).collect();
    let mut t = Table::new(shown.iter().map(|&i| def.columns[i].header.clone()));
    t.widths = shown.iter().map(|&i| if def.columns[i].width > 0.0 { def.columns[i].width } else { 1.0 }).collect();
    for (target, row) in targets.into_iter().zip(cells) {
        t.push(shown.iter().map(|&i| row[i].clone()).collect(), target);
    }
    t.tag_columns = shown.iter().enumerate().filter(|(_, &i)| def.columns[i].tags).map(|(k, _)| k).collect();
    t.device_link_columns = shown.iter().enumerate().filter(|(_, &i)| def.columns[i].device_links).map(|(k, _)| k).collect();
    t.sum_rows = usize::from(total);
    let no_sum = |c: &ReportColumn| matches!(c.aggregate, Some(Aggregate::Min | Aggregate::Max | Aggregate::Avg | Aggregate::List));
    t.not_summed = shown.iter().enumerate().filter(|(_, &i)| no_sum(&def.columns[i])).map(|(k, _)| k).collect();
    Ok(t)
}

/// The sum, least, greatest or mean of values, as the functions of the format language give it
/// for a set; nothing for no values, the first error of a value as it is.
fn combine(a: Aggregate, values: Vec<Value>) -> Value {
    let mut values = items(values);
    if let Some(i) = values.iter().position(|v| matches!(v, Value::Error(_))) {
        return values.swap_remove(i);
    }
    if values.is_empty() {
        return Value::Empty;
    }
    let name = match a {
        Aggregate::Min => "min",
        Aggregate::Max => "max",
        Aggregate::Avg => "avg",
        _ => "sum",
    };
    find_function(name).map_or(Value::Empty, |f| (f.code)(&[Value::List(values)]).unwrap_or_else(Value::Error))
}

/// The values that show something, with the items of the lists among them.
fn items(values: impl IntoIterator<Item = Value>) -> Vec<Value> {
    let mut out = Vec::new();
    for v in values {
        match v {
            Value::List(list) => out.extend(items(list)),
            v if v.is_empty() => {}
            v => out.push(v),
        }
    }
    out
}

/// What equal values have in common: a quantity is the same in every unit (`1 kW`, `1000 W`; nine
/// decimals leave out the rounding of converting it), other values by their text.
fn key(v: &Value) -> String {
    match v {
        Value::Quantity { si, group, .. } => format!("{group:?} {:.9e}", si + 0.0),
        Value::List(list) => list.iter().map(key).collect::<Vec<_>>().join(", "),
        other => other.text(),
    }
}

/// The place a row about an element of a set jumps to, if it has one of its own.
fn element_place(prj: &Project, element: &Node) -> Target {
    match element {
        Node::Pin { symbol: id, .. } | Node::Object(Object::Function(id)) => find_symbol(prj, *id).map(|(page, s)| (page, s.id)),
        Node::Object(Object::Device(tag)) => device_place(prj, tag),
        Node::Object(Object::Page(id)) => prj.pages.iter().position(|p| p.id == *id).map(|i| (i, 0)),
        Node::Object(_) | Node::PartReference { .. } => None,
    }
}

/// The objects of a kind in the order of the project, each with the place a row jumps to;
/// `derived` are the rows of an analysed root. A function with further placements is listed once.
fn objects(prj: &Project, root: &ReportRoot, derived: Option<&DerivedRows>) -> Vec<(Object, Option<(usize, u64)>)> {
    match root {
        ReportRoot::Page => prj.pages.iter().enumerate().map(|(i, p)| (Object::Page(p.id), Some((i, 0)))).collect(),
        ReportRoot::Function => prj.pages.iter().enumerate().flat_map(|(i, p)| p.symbols.iter().filter(|s| !s.is_placement()).map(move |s| (Object::Function(s.id), Some((i, s.id))))).collect(),
        ReportRoot::Device => prj
            .all_tags()
            .into_iter()
            .map(|t| {
                let target = device_place(prj, &t);
                (Object::Device(t), target)
            })
            .collect(),
        // A cable leads to its first definition line.
        ReportRoot::Cable => {
            let mut lines: HashMap<&str, (usize, u64)> = HashMap::new();
            for (i, d) in prj.pages.iter().enumerate().flat_map(|(i, p)| p.cable_defs.iter().map(move |d| (i, d))) {
                lines.entry(&d.cable).or_insert((i, d.id));
            }
            prj.cables.iter().map(|c| (Object::Cable(c.tag.clone()), lines.get(c.tag.as_str()).copied())).collect()
        }
        ReportRoot::Part => prj.parts.iter().map(|p| (Object::Part(p.number.clone()), None)).collect(),
        // The rows of an analysis; nothing for a root of a newer version.
        _ => derived.map(DerivedRows::objects).unwrap_or_default(),
    }
}

/// The rows of an analysed root, made once per run from the part of the analysis it reads. The names of their
/// properties are a table of the kind ([`DerivedKind::names`]); a new kind adds its arm in [`DerivedRows::of`].
pub struct DerivedRows {
    kind: DerivedKind,
    /// The values of each row in the order of the names, and the place it jumps to.
    rows: Vec<(Vec<Value>, Target)>,
}

impl Derived for DerivedRows {
    fn value(&self, kind: DerivedKind, row: u32, name: &str) -> Option<Value> {
        let (values, _) = self.rows.get(row as usize).filter(|_| kind == self.kind)?;
        values.get(kind.names().iter().position(|n| *n == name)?).cloned()
    }
}

impl DerivedRows {
    /// The rows of `root` from `an`, the analysis of `prj`; none for a root that reads the project alone.
    pub fn of(prj: &Project, an: &Analysis, root: &ReportRoot) -> Option<Self> {
        Self::read(prj, &Reader::plain(prj, an), root)
    }

    /// [`DerivedRows::of`] from the areas of the analysis `rd` reads ([`root_areas`]); `prj` is its project or a view of it.
    fn read(prj: &Project, rd: &Reader, root: &ReportRoot) -> Option<Self> {
        Some(match root.derived()? {
            DerivedKind::Net => Self::nets(prj, rd.netlist()),
            DerivedKind::PlcChannel => Self::plc(prj, rd.netlist()),
            DerivedKind::Hose => Self::hoses(prj, rd.open()),
            DerivedKind::Tubing => Self::tubing(prj, rd.open()),
            DerivedKind::Loop => Self::loops(prj, rd.index()),
            DerivedKind::Marker => Self::markers(prj, rd.index(), rd.connections()),
            DerivedKind::Connection => Self::connections(prj, rd.connections()),
            DerivedKind::Terminal => points::terminals(prj, rd.connections()),
            DerivedKind::PlugPin => points::plug_pins(prj, rd.connections()),
            DerivedKind::ConnectionPoint => points::connection_points(prj, rd.connections()),
            DerivedKind::CableCore => points::cores(prj, rd.connections()),
            DerivedKind::TerminalStrip => strips::strips(prj, rd.netlist(), rd.open()),
            DerivedKind::StripElement => strips::strip_elements(prj),
            DerivedKind::Route => routes::routes(prj, rd.routing()),
            DerivedKind::Bundle => routes::bundles(rd.routing()),
            DerivedKind::FieldCable => routes::field_cables(prj, rd.field()),
            DerivedKind::Bonding => routes::bonding(prj),
        })
    }

    fn new(kind: DerivedKind, rows: Vec<(Vec<Value>, Target)>) -> Self {
        debug_assert!(rows.iter().all(|(values, _)| values.len() == kind.names().len()), "a value per name of {kind:?}");
        DerivedRows { kind, rows }
    }

    fn objects(&self) -> Vec<(Object, Target)> {
        self.rows.iter().enumerate().map(|(i, (_, target))| (Object::Derived(self.kind, i as u32), *target)).collect()
    }

    /// The nets of a netlist in the natural order of their names, with the data of their potential: its `type` as it
    /// is shown and its `kind` as it is stored, the same in every language.
    fn nets(prj: &Project, nl: &Netlist) -> Self {
        let mut nets: Vec<_> = nl.nets.iter().collect();
        nets.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        let rows = nets
            .into_iter()
            .map(|net| {
                let (pins, pages) = crate::reports::potential_cells(prj, net);
                let defined = prj.potential(&net.name);
                let def = defined.cloned().unwrap_or_default();
                let values = vec![
                    text_value(&net.name),
                    Value::Bool(net.named),
                    text_value(defined.map(|d| d.kind.title()).unwrap_or_default()),
                    // The names of the variants are what the file has.
                    text_value(&defined.map(|d| format!("{:?}", d.kind)).unwrap_or_default()),
                    quantity_value(&def.voltage, UnitGroup::Voltage),
                    text_value(&def.color),
                    // Typed with `mm²`, which a quantity would show as `mm2`: a text, as in the overview.
                    text_value(&def.cross_section),
                    text_value(&pins),
                    text_value(&pages),
                ];
                (values, crate::reports::net_place(prj, net))
            })
            .collect();
        Self::new(DerivedKind::Net, rows)
    }

    /// The PLC points of a netlist in the order of the PLC assignment, each leading to its symbol: its cells there, the
    /// other data of the point, the place of its card in the hardware (`controller` is the station whose address space
    /// the address is in) and the numbers of its address.
    fn plc(prj: &Project, nl: &Netlist) -> Self {
        let rows = openecraft_core::plc::points(prj, nl)
            .into_iter()
            .map(|p| {
                let mut values = crate::reports::plc_cells(&p).map(|v| text_value(&v)).to_vec();
                let card = prj.plc_cards.get(&p.card).cloned().unwrap_or_default();
                let (byte, bit) = address_numbers(&p.address);
                values.extend([
                    text_value(&p.symbolic),
                    text_value(&p.data_type),
                    text_value(&p.channel),
                    text_value(&p.terminal),
                    text_value(prj.plc.card_station(&card)),
                    text_value(&plc_hw::card_domain(prj, &p.card)),
                    number_value(prj.plc.card_rack(&card)),
                    number_value(&card.slot),
                    byte,
                    bit,
                ]);
                (values, Some((p.page, p.id)))
            })
            .collect();
        Self::new(DerivedKind::PlcChannel, rows)
    }

    /// The hoses of the open netlist in the order of the hose list, each leading to the symbol at its first end: its cells
    /// there and its configuration. `medium_code` and `kind` are the medium and the `type` as the command line names
    /// them, the same in every language; `routed` says that the length is that of the panel layout, not a set one.
    fn hoses(prj: &Project, open: &Netlist) -> Self {
        let rows = fluid::hoses(prj, open)
            .iter()
            .map(|h| {
                let c = &h.config;
                let [number, from, to, medium, size, color, length_text, page] = crate::reports::hose_cells(prj, h);
                let values = vec![
                    text_value(&number),
                    text_value(&from),
                    text_value(&to),
                    text_value(&medium),
                    text_value(h.medium.code()),
                    quantity_value(&size, UnitGroup::Length),
                    text_value(&color),
                    measured(h.effective_length(), UnitGroup::Length, "m"),
                    text_value(&page),
                    Value::Bool(h.length <= 0.0 && h.routed.is_some()),
                    measured(h.cut_length(prj.fluid.allowance), UnitGroup::Length, "m"),
                    text_value(c.line.title()),
                    text_value(c.line.code()),
                    text_value(&c.part),
                    text_value(&c.fitting_a),
                    text_value(&c.fitting_b),
                    measured(c.pressure, UnitGroup::Pressure, "bar"),
                    h.routed.as_ref().map_or(Value::Empty, |r| Value::Num(r.bends as f64)),
                    text_value(&length_text),
                ];
                (values, Some((h.a.page, prj.pages[h.a.page].symbols[h.a.sym].id)))
            })
            .collect();
        Self::new(DerivedKind::Hose, rows)
    }

    /// The rows of the tubing list from the hoses of the open netlist, in its order; a row stands for many hoses and
    /// leads nowhere.
    fn tubing(prj: &Project, open: &Netlist) -> Self {
        let rows = fluid::tubing(prj, &fluid::hoses(prj, open))
            .iter()
            .map(|m| {
                let [line, size, medium, part, _, length_text, _, fittings] = crate::reports::tubing_cells(m);
                let values = vec![
                    text_value(&line),
                    text_value(m.line.code()),
                    quantity_value(&size, UnitGroup::Length),
                    text_value(&medium),
                    text_value(m.medium.code()),
                    text_value(&part),
                    Value::Num(m.pieces as f64),
                    measured(m.length, UnitGroup::Length, "m"),
                    text_value(&length_text),
                    Value::Num(m.bends as f64),
                    text_value(&fittings),
                ];
                (values, None)
            })
            .collect();
        Self::new(DerivedKind::Tubing, rows)
    }

    /// The PCT loops in the order of the PCT loop list, each leading to its first instrument: its cells there, the
    /// status and the function letter of the measured variable that are the same in every language, whether it is planned
    /// and not only found in the P&ID, and its devices that are not in the schematic yet.
    fn loops(prj: &Project, idx: &Index) -> Self {
        let rows = process::loops(prj, idx)
            .iter()
            .map(|l| {
                let [name, description, _, variable, range, _, status] = crate::reports::pct_loop_cells(l);
                let letter: String = l.functions.first().and_then(|f| f.chars().next()).into_iter().collect();
                let values = vec![
                    text_value(&name),
                    text_value(&description),
                    list_value(&l.functions),
                    text_value(&variable),
                    text_value(&range),
                    list_value(&l.devices),
                    text_value(&status),
                    text_value(l.status.code()),
                    text_value(&letter),
                    Value::Bool(l.defined),
                    list_value(&l.missing),
                ];
                (values, l.target)
            })
            .collect();
        Self::new(DerivedKind::Loop, rows)
    }

    /// The markers in the order of the marking report: its cells, `count` as a number, and the category as the CSV export
    /// names it, the same in every language. They lead nowhere, as there.
    fn markers(prj: &Project, idx: &Index, conns: &[Connection]) -> Self {
        let rows = marking::markers(prj, idx, conns)
            .iter()
            .map(|m| {
                let [material, category, text, _, enclosure, group] = crate::reports::marking_cells(m);
                let values = vec![
                    text_value(&material),
                    text_value(&category),
                    text_value(m.category.code()),
                    text_value(&text),
                    Value::Num(f64::from(m.count)),
                    text_value(&enclosure),
                    text_value(&group),
                ];
                (values, None)
            })
            .collect();
        Self::new(DerivedKind::Marker, rows)
    }

    /// The connections in the order of the connection list, each leading to the symbol at its source end: its cells
    /// there, its key (parallel cores share one), the devices of its ends, where its target end is drawn, its harness and
    /// whether its wires are drawn from end to end.
    fn connections(prj: &Project, conns: &[Connection]) -> Self {
        let rows = conns
            .iter()
            .map(|c| {
                let mut values = crate::reports::connection_cells(prj, c).map(|v| text_value(&v)).to_vec();
                values.extend([
                    text_value(&c.key.to_string()),
                    text_value(&crate::reports::device_of(prj, c.a)),
                    text_value(&crate::reports::device_of(prj, c.b)),
                    text_value(&crate::reports::pin_place(prj, c.b)),
                    text_value(&c.harness),
                    Value::Bool(c.route_traced),
                ]);
                (values, crate::reports::connection_target(prj, c))
            })
            .collect();
        Self::new(DerivedKind::Connection, rows)
    }
}

/// A stored `f32` in `unit` of `group` as a quantity with the digits it shows (`100.3`, not the `100.30000305` an `f64`
/// makes of it); empty when it is not set.
fn measured(x: f32, group: UnitGroup, unit: &str) -> Value {
    match (x.to_string().parse::<f64>(), group.unit(unit)) {
        (Ok(x), Some(unit)) if x.is_finite() && x > 0.0 => Value::quantity(x, unit),
        _ => Value::Empty,
    }
}

fn text_value(text: &str) -> Value {
    if text.is_empty() {
        Value::Empty
    } else {
        Value::Text(text.to_string())
    }
}

/// Texts as a list, shown with commas between them; empty without any.
fn list_value(texts: &[String]) -> Value {
    if texts.is_empty() {
        Value::Empty
    } else {
        Value::List(texts.iter().map(|t| text_value(t)).collect())
    }
}

/// A text typed for a quantity: a quantity where it shows as it was typed (`24 V`), so that it sorts and compares by
/// its value, else the text (`400 V AC`).
fn quantity_value(text: &str, group: UnitGroup) -> Value {
    let amount = text.split_once(' ').and_then(|(number, unit)| Some((number.parse::<f64>().ok().filter(|x| x.is_finite())?, group.unit(unit)?)));
    amount.map(|(number, unit)| Value::quantity(number, unit)).filter(|v| v.text() == text).unwrap_or_else(|| text_value(text))
}

/// A text typed for a number: a number where it shows as it was typed (`4`), else the text (`04`, `X2`).
fn number_value(text: &str) -> Value {
    let number = text.parse::<f64>().ok().filter(|x| x.is_finite()).map(Value::Num);
    number.filter(|v| v.text() == text).unwrap_or_else(|| text_value(text))
}

/// The byte and the bit of a PLC address (`I1.7`), the byte alone of a word (`IW64`); nothing for other texts.
fn address_numbers(address: &str) -> (Value, Value) {
    let number = |x: u32| Value::Num(f64::from(x));
    match plc_hw::parse_address(address) {
        Some(a) => (number(a.byte), number(a.bit)),
        None => (plc_hw::parse_word_address(address).map_or(Value::Empty, |(_, byte)| number(byte)), Value::Empty),
    }
}

/// The number of a value that is sorted by value, with the kind of a quantity (in SI).
fn amount(v: &Value) -> Option<(Option<UnitGroup>, f64)> {
    match v {
        Value::Num(x) => Some((None, *x)),
        Value::Bool(b) => Some((None, f64::from(u8::from(*b)))),
        Value::Quantity { si, group, .. } => Some((Some(*group), *si)),
        _ => None,
    }
}

/// Whether the values of a sort are all numbers or all quantities of one kind, the empty ones apart. One answer
/// for all rows: a mix of both ways to compare would be no order.
fn all_amounts<'a>(values: impl Iterator<Item = &'a Value>) -> bool {
    let mut kinds = values.filter(|v| !v.is_empty()).map(|v| amount(v).map(|(kind, _)| kind));
    let Some(Some(first)) = kinds.next() else { return false };
    kinds.all(|k| k == Some(first))
}

/// Two values of a sort by value, the empty ones first, or by their text in natural order.
fn compare(a: &Value, b: &Value, by_value: bool) -> Ordering {
    if !by_value {
        return natural_cmp(&a.text(), &b.text());
    }
    match (amount(a), amount(b)) {
        (Some((_, x)), Some((_, y))) => x.total_cmp(&y),
        (x, y) => x.is_some().cmp(&y.is_some()),
    }
}

#[cfg(test)]
mod tests;
