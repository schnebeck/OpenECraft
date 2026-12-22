//! Editing in tables: devices, connections, terminals, cables, plug pins, PLC points,
//! pages, the project parts and the results of the inspection as rows with editable columns, for changing many at once (filter, fill, find and replace) and for the
//! round trip through a spreadsheet (CSV with the row key in the first column).

use openecraft_i18n::{tr, tr_const, tr_fmt};
use crate::index::Index;
use crate::model::*;
use crate::netlist::{pin_designation, Net, Netlist};
use crate::parts::PartRef;
use crate::symbols::Func;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableKind {
    Devices,
    Connections,
    Terminals,
    Cables,
    Plugs,
    Plc,
    Pages,
    Parts,
    /// The circuits of the inspection and test report with their results.
    Inspection,
    /// The data, visual inspection and verdict of the inspection and test report.
    InspectionData,
}

/// A column: English name (CSV header, translated where shown) and whether it can be changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    pub name: &'static str,
    pub editable: bool,
}

const fn col(name: &'static str, editable: bool) -> Column {
    Column { name, editable }
}

const DEVICES: [Column; 5] =
    [col(tr_const!("Device tag"), true), col(tr_const!("Function text"), true), col(tr_const!("Description"), true), col(tr_const!("Part"), true), col(tr_const!("Pages"), false)];
const CONNECTIONS: [Column; 10] = [
    col(tr_const!("From"), false),
    col(tr_const!("To"), false),
    col(tr_const!("Potential"), false),
    col(tr_const!("Wire number"), true),
    col(tr_const!("Colour"), true),
    col(tr_const!("Cross-section"), true),
    col(tr_const!("Cable"), true),
    col(tr_const!("Core"), true),
    col(tr_const!("Pages"), false),
    col(tr_const!("Wire type"), true),
];
const TERMINALS: [Column; 4] = [col(tr_const!("Strip"), true), col(tr_const!("Terminal"), true), col(tr_const!("Function text"), true), col(tr_const!("Pages"), false)];
const CABLES: [Column; 8] = [
    col(tr_const!("Cable"), true),
    col(tr_const!("Type"), true),
    col(tr_const!("Cores"), true),
    col(tr_const!("Cross-section"), true),
    col(tr_const!("Length"), true),
    col(tr_const!("Part"), true),
    col(tr_const!("Description"), true),
    col(tr_const!("Wires"), false),
];
const PLUGS: [Column; 6] = [
    col(tr_const!("Plug"), false),
    col(tr_const!("Pin"), true),
    col(tr_const!("Function text"), true),
    col(tr_const!("Socket side"), false),
    col(tr_const!("Pin side"), false),
    col(tr_const!("Potential"), false),
];
const PLC: [Column; 9] = [
    col(tr_const!("PLC card"), false),
    col(tr_const!("Address"), true),
    col(tr_const!("Direction"), false),
    col(tr_const!("Function text"), true),
    col(tr_const!("Connected"), false),
    col(tr_const!("Page"), false),
    col(tr_const!("Channel"), false),
    col(tr_const!("Data type"), false),
    col(tr_const!("Symbolic address"), true),
];
const PAGES: [Column; 4] = [col(tr_const!("Page"), true), col(tr_const!("Description"), true), col(tr_const!("Page type"), false), col(tr_const!("Released"), false)];
const PARTS: [Column; 9] = [
    col(tr_const!("Part number"), false),
    col(tr_const!("Description"), true),
    col(tr_const!("Manufacturer"), true),
    col(tr_const!("Supplier"), true),
    col(tr_const!("Order number"), true),
    col(tr_const!("Price"), true),
    col(tr_const!("Voltage"), true),
    col(tr_const!("Current"), true),
    col(tr_const!("Devices"), false),
];
/// The editable columns are the fields of the results (`inspection::Field` by title).
const INSPECTION: [Column; 24] = [
    col(tr_const!("Circuit"), false),
    col(tr_const!("Description"), false),
    col(tr_const!("Protective device"), false),
    col(tr_const!("RCD"), false),
    col(tr_const!("Zs max (Ω)"), false),
    col(tr_const!("Protective conductor (Ω)"), true),
    col(tr_const!("Insulation test voltage (V)"), true),
    col(tr_const!("Insulation L–PE (MΩ)"), true),
    col(tr_const!("Insulation N–PE (MΩ)"), true),
    col(tr_const!("Insulation L–N (MΩ)"), true),
    col(tr_const!("Loop impedance Zs (Ω)"), true),
    col(tr_const!("Voltage drop (%)"), true),
    col(tr_const!("RCD trip current (mA)"), true),
    col(tr_const!("RCD trip time (ms)"), true),
    col(tr_const!("RCD trip time at 5 × IΔn (ms)"), true),
    col(tr_const!("Contact voltage UB (V)"), true),
    col(tr_const!("Polarity"), true),
    col(tr_const!("Phase sequence"), true),
    col(tr_const!("Function test"), true),
    col(tr_const!("Result"), false),
    col(tr_const!("Tested by"), true),
    col(tr_const!("Date"), true),
    col(tr_const!("Test instrument"), true),
    col(tr_const!("Remark"), true),
];
/// The data of the inspection and test report and its visual inspection, one row each.
const INSPECTION_DATA: [Column; 3] = [col(tr_const!("Item"), false), col(tr_const!("Value"), true), col(tr_const!("Note"), false)];

impl TableKind {
    pub const ALL: [TableKind; 10] = [
        TableKind::Devices,
        TableKind::Connections,
        TableKind::Terminals,
        TableKind::Cables,
        TableKind::Plugs,
        TableKind::Plc,
        TableKind::Pages,
        TableKind::Parts,
        TableKind::Inspection,
        TableKind::InspectionData,
    ];

    pub fn title(self) -> &'static str {
        match self {
            TableKind::Devices => tr("Devices"),
            TableKind::Connections => tr("Connections"),
            TableKind::Terminals => tr("Terminals"),
            TableKind::Cables => tr("Cables"),
            TableKind::Plugs => tr("Plugs"),
            TableKind::Plc => tr("PLC"),
            TableKind::Pages => tr("Pages"),
            TableKind::Parts => tr("Parts"),
            TableKind::Inspection => tr("Inspection and test report"),
            TableKind::InspectionData => tr("Inspection and test report: data"),
        }
    }

    /// Name on the command line.
    pub fn key(self) -> &'static str {
        match self {
            TableKind::Devices => "devices",
            TableKind::Connections => "connections",
            TableKind::Terminals => "terminals",
            TableKind::Cables => "cables",
            TableKind::Plugs => "plugs",
            TableKind::Plc => "plc",
            TableKind::Pages => "pages",
            TableKind::Parts => "parts",
            TableKind::Inspection => "inspection",
            TableKind::InspectionData => "inspection_data",
        }
    }

    pub fn from_key(s: &str) -> Option<TableKind> {
        TableKind::ALL.into_iter().find(|k| k.key() == s.trim().to_ascii_lowercase())
    }

    pub fn columns(self) -> &'static [Column] {
        match self {
            TableKind::Devices => &DEVICES,
            TableKind::Connections => &CONNECTIONS,
            TableKind::Terminals => &TERMINALS,
            TableKind::Cables => &CABLES,
            TableKind::Plugs => &PLUGS,
            TableKind::Plc => &PLC,
            TableKind::Pages => &PAGES,
            TableKind::Parts => &PARTS,
            TableKind::Inspection => &INSPECTION,
            TableKind::InspectionData => &INSPECTION_DATA,
        }
    }

    /// Index of a column by its English name (case-insensitive).
    pub fn column(self, name: &str) -> Option<usize> {
        self.columns().iter().position(|c| c.name.eq_ignore_ascii_case(name.trim()))
    }
}

mod registry;
pub use registry::{class_of, column_count, column_index, filter_rows, object_of, property_cell, property_cell_with, property_columns, rows_in, rows_with, PropColumn, ViewUnits};

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Identifies the row: device tag, first wire id of a connection, terminal symbol id.
    pub key: String,
    pub cells: Vec<String>,
    /// Page and item to jump to.
    pub target: Option<(usize, u64)>,
    /// Lies (partly) on a released page: cannot be changed.
    pub locked: bool,
}

fn pages_text(prj: &Project, pages: impl IntoIterator<Item = usize>) -> String {
    let mut v: Vec<usize> = pages.into_iter().collect();
    v.sort();
    v.dedup();
    v.iter().map(|&p| prj.pages[p].name.clone()).collect::<Vec<_>>().join(", ")
}

/// Symbol whose function text stands for the device: the main function, else the first.
fn device_symbol(idx: &Index, tag: &str) -> Option<(usize, u64)> {
    let dev = idx.devices.get(tag)?;
    dev.mains.first().or(dev.others.first()).or(dev.auxs.first()).or(dev.overviews.first()).map(|l| (l.page, l.sym_id))
}

fn symbol(prj: &Project, at: (usize, u64)) -> Option<&SymbolInst> {
    prj.pages.get(at.0)?.symbols.iter().find(|s| s.id == at.1)
}

/// Connections that are in a table: nets of `open` with wires, or their wires when
/// the project numbers every wire ([`crate::wirenum::units`]).
fn connection_nets<'a>(prj: &Project, open: &'a Netlist) -> Vec<std::borrow::Cow<'a, Net>> {
    crate::wirenum::units(prj, open).into_iter().filter(|n| !n.wires.is_empty()).collect()
}

fn net_key(net: &Net) -> String {
    net.wires.iter().map(|w| w.1).min().unwrap_or(0).to_string()
}

/// The rows of a table. `nl`: potentials, `open`: connections (terminal sides apart).
#[allow(clippy::too_many_lines)]
pub fn rows(prj: &Project, nl: &Netlist, open: &Netlist, kind: TableKind) -> Vec<Row> {
    let mut out = Vec::new();
    match kind {
        TableKind::Devices => {
            let idx = Index::build(prj);
            for tag in idx.sorted_tags() {
                let dev = &idx.devices[tag];
                let locs: Vec<_> = dev.mains.iter().chain(&dev.auxs).chain(&dev.others).chain(&dev.overviews).collect();
                let target = device_symbol(&idx, tag);
                let data = prj.devices.get(tag);
                out.push(Row {
                    key: tag.clone(),
                    cells: vec![
                        tag.clone(),
                        target.and_then(|t| symbol(prj, t)).map(|s| s.function_text.clone()).unwrap_or_default(),
                        data.map(|d| d.description.clone()).unwrap_or_default(),
                        data.and_then(|d| d.parts.first()).map(|r| r.number.clone()).unwrap_or_default(),
                        pages_text(prj, locs.iter().map(|l| l.page)),
                    ],
                    target,
                    locked: locs.iter().any(|l| prj.pages[l.page].locked),
                });
            }
        }
        TableKind::Connections => {
            let points = crate::model::connection::Index::all(prj);
            for net in connection_nets(prj, open).iter().map(|u| &**u) {
                let wires = crate::wirenum::wires_of(prj, net);
                let mut ends: Vec<String> = net
                    .pins
                    .iter()
                    .filter(|p| prj.symbol(&prj.pages[p.page].symbols[p.sym].sym).is_some_and(|d| d.func.has_tag()))
                    .map(|p| pin_designation(prj, *p))
                    .collect();
                ends.sort_by(|a, b| natural_cmp(a, b));
                ends.dedup();
                let first = |f: fn(&Wire) -> &String| wires.iter().map(|w| f(w)).find(|v| !v.is_empty()).cloned().unwrap_or_default();
                let potential = crate::potentials::potential_of(prj, nl, net);
                let page = net.wires.iter().map(|w| w.0).min().unwrap_or(0);
                out.push(Row {
                    key: net_key(net),
                    cells: vec![
                        ends.first().cloned().unwrap_or_default(),
                        ends.get(1..).map(|r| r.join(", ")).unwrap_or_default(),
                        potential,
                        crate::wirenum::number_in(prj, &points, net),
                        first(|w| &w.color),
                        first(|w| &w.cross_section),
                        first(|w| &w.cable),
                        first(|w| &w.core),
                        pages_text(prj, net.wires.iter().map(|w| w.0)),
                        first(|w| &w.wire_type),
                    ],
                    target: net.wires.iter().map(|w| w.1).min().map(|id| (page, id)),
                    locked: net.wires.iter().any(|w| prj.pages[w.0].locked),
                });
            }
            out.sort_by(|a, b| natural_cmp(&a.cells[0], &b.cells[0]).then_with(|| natural_cmp(&a.cells[1], &b.cells[1])));
        }
        TableKind::Terminals => {
            for strip in crate::strips::strip_tags(prj) {
                for t in crate::strips::terminals(prj, &strip) {
                    let s = &prj.pages[t.page].symbols[t.sym];
                    out.push(Row {
                        key: t.id.to_string(),
                        cells: vec![strip.clone(), t.key.clone(), s.function_text.clone(), prj.pages[t.page].name.clone()],
                        target: Some((t.page, t.id)),
                        locked: prj.pages[t.page].locked,
                    });
                }
            }
        }
        TableKind::Cables => {
            for c in &prj.cables {
                let wires: Vec<(usize, u64)> =
                    prj.pages.iter().enumerate().flat_map(|(pi, pg)| pg.wires.iter().filter(|w| w.cable == c.tag).map(move |w| (pi, w.id))).collect();
                out.push(Row {
                    key: c.id.to_string(),
                    cells: vec![
                        c.tag.clone(),
                        c.cable_type.clone(),
                        c.cores.clone(),
                        c.cross_section.clone(),
                        if c.length > 0.0 { format!("{}", c.length) } else { String::new() },
                        c.part.clone(),
                        c.description.clone(),
                        wires.len().to_string(),
                    ],
                    target: wires.first().copied(),
                    locked: false,
                });
            }
        }
        TableKind::Plugs => {
            for plug in crate::plugs::plug_tags(prj) {
                for r in crate::plugs::rows(prj, &plug, nl, open) {
                    let Some(first) = r.pins.first() else { continue };
                    out.push(Row {
                        key: first.id.to_string(),
                        cells: vec![plug.clone(), r.label.clone(), r.function_text.clone(), r.socket.clone(), r.pin.clone(), r.potential.clone()],
                        target: Some((first.page, first.id)),
                        locked: r.pins.iter().any(|p| prj.pages[p.page].locked),
                    });
                }
            }
        }
        TableKind::Plc => {
            for p in crate::plc::points(prj, nl) {
                let dir = if p.direction.is_none() {tr("Unknown")} else if p.input { tr("Input") } else { tr("Output") };
                out.push(Row {
                    key: p.channel_index.map(|i|format!("{}:{i}",p.id)).unwrap_or_else(||p.id.to_string()),
                    cells: vec![p.card.clone(), p.address.clone(), dir.to_string(), p.function_text.clone(), p.connected.clone(), prj.pages[p.page].name.clone(),p.channel.clone(),p.data_type.clone(),p.symbolic.clone()],
                    target: Some((p.page, p.id)),
                    locked: prj.pages[p.page].locked,
                });
            }
        }
        TableKind::Pages => {
            for (i, pg) in prj.pages.iter().enumerate() {
                out.push(Row {
                    key: pg.id.to_string(),
                    cells: vec![pg.name.clone(), pg.description.clone(), pg.kind.label(), if pg.locked { tr("yes").to_string() } else { String::new() }],
                    target: Some((i, 0)),
                    locked: pg.locked,
                });
            }
        }
        TableKind::Parts => {
            for part in &prj.parts {
                let used = prj.devices.values().filter(|d| d.parts.iter().any(|r| r.number == part.number)).count();
                out.push(Row {
                    key: part.number.clone(),
                    cells: vec![
                        part.number.clone(),
                        part.description.clone(),
                        part.manufacturer.clone(),
                        part.supplier.clone(),
                        part.order_number.clone(),
                        if part.price > 0.0 { format!("{}", part.price) } else { String::new() },
                        part.voltage.clone(),
                        part.current.clone(),
                        used.to_string(),
                    ],
                    target: None,
                    locked: false,
                });
            }
        }
        TableKind::Inspection => out = inspection_rows(prj, nl, open),
        TableKind::InspectionData => out = inspection_data_rows(prj, nl, open),
    }
    out
}

/// The circuits of the inspection and test report with their results.
fn inspection_rows(prj: &Project, nl: &Netlist, open: &Netlist) -> Vec<Row> {
    use crate::inspection::Field;
    let mut out = Vec::new();
    for c in crate::inspection::circuits(prj, nl, &crate::netlist::connections(prj, nl, open)) {
        let mut cells = vec![c.circuit.clone(), c.description.clone().unwrap_or_default(), c.device_text(), c.rcd_text(), c.zs_max.map(|v| format!("{v:.2}")).unwrap_or_default()];
        cells.extend(Field::ALL.iter().filter(|f| f.is_test()).map(|f| c.cell(*f)));
        cells.push(c.verdict.title().into());
        cells.extend(Field::ALL.iter().filter(|f| !f.is_test()).map(|f| c.cell(*f)));
        out.push(Row { key: c.circuit.clone(), cells, target: Some(c.target), locked: false });
    }
    out
}

/// The data of the report (key: the field), the items of the visual inspection (key:
/// `check.<item>`, own items `own.<n>` with their text as `own.<n>.title`; the last row
/// adds one), the values of the sources of SELV, PELV and separated circuits (key:
/// `source.<device>.<field>`) and the limits (key: `limit.<name>`).
fn inspection_data_rows(prj: &Project, nl: &Netlist, open: &Netlist) -> Vec<Row> {
    use crate::inspection::{answer_text, Report, SourceField, CHECKS};
    let report = Report::of(prj, nl, &crate::netlist::connections(prj, nl, open));
    let h = &report.header;
    let row = |key: String, cells: Vec<String>, target| Row { key, cells, target, locked: false };
    let answers = || tr("OK, Not OK or Not applicable").to_string();
    let mut out: Vec<Row> = report
        .header_fields()
        .into_iter()
        .map(|f| {
            let note = if f.is_answer() { answers() } else { report.limit(f.key()).map(|l| l.text()).unwrap_or_default() };
            row(f.key().into(), vec![f.title().into(), f.display(h), note], None)
        })
        .collect();
    for (key, title) in CHECKS {
        let a = h.checks.get(key).map(|a| answer_text(a)).unwrap_or_default();
        out.push(row(format!("check.{key}"), vec![tr(title).into(), a, answers()], None));
    }
    for (i, c) in h.own_checks.iter().enumerate() {
        out.push(row(format!("own.{}.title", i + 1), vec![tr_fmt!("Own item {}", i + 1), c.title.clone(), tr("Empty: removes the item").into()], None));
        out.push(row(format!("own.{}", i + 1), vec![c.title.clone(), answer_text(&c.answer), answers()], None));
    }
    out.push(row(format!("own.{}.title", h.own_checks.len() + 1), vec![tr("New own item of the visual inspection").into(), String::new(), String::new()], None));
    for s in &report.sources {
        for f in SourceField::ALL {
            let note = match f {
                SourceField::Measure => tr("SELV, PELV, Electrical separation or none").to_string(),
                _ => s.limits.get(&s.result.measure).and_then(|l| l.iter().find(|l| l.key == f.key())).map(|l| l.text()).unwrap_or_default(),
            };
            out.push(row(format!("source.{}.{}", s.device, f.key()), vec![format!("{}: {}", s.device, f.title()), f.display(&s.result), note], Some(s.target)));
        }
    }
    for l in &report.settings {
        let title = crate::inspection::LIMITS.iter().find(|x| x.0 == l.key).map_or("", |x| x.1);
        let note = tr_fmt!("Default {} ({})", crate::inspection::limit_text(l.default), l.source);
        out.push(row(format!("limit.{}", l.key), vec![tr(title).into(), crate::inspection::limit_text(l.value), note], None));
    }
    out
}

/// A number typed into a cell (`1,5` or `1.5`; empty is 0).
fn number(value: &str) -> Result<f32, String> {
    if value.is_empty() {
        return Ok(0.0);
    }
    value.replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite()).ok_or(()).map_err(|_| tr_fmt!("Not a number: {}", value))
}

/// Sets a text field; whether it changed.
fn set_text(field: &mut String, value: &str) -> bool {
    if field == value {
        return false;
    }
    *field = value.to_string();
    true
}

/// A placed symbol by its id: page and index.
fn symbol_at(prj: &Project, id: u64) -> Option<(usize, usize)> {
    prj.pages.iter().enumerate().find_map(|(pi, pg)| pg.symbols.iter().position(|s| s.id == id).map(|si| (pi, si)))
}

/// The refusal of a row on released pages: their list stays for the next revision (`crate::model::released`).
fn locked_error(prj: &Project, pages: impl IntoIterator<Item = u64>) -> String {
    crate::model::released::Refusal::of(prj, pages).refuse()
}

/// Changes one cell. Returns whether something changed.
#[allow(clippy::too_many_lines)]
fn set(prj: &mut Project, open: &Netlist, kind: TableKind, key: &str, column: usize, value: &str) -> Result<bool, String> {
    let Some(c) = kind.columns().get(column) else { return Err(tr_fmt!("Unknown column: {}", column)) };
    if !c.editable {
        return Err(tr_fmt!("Column {} cannot be changed", tr(c.name)));
    }
    let value = value.trim();
    match kind {
        TableKind::Devices => {
            let idx = Index::build(prj);
            let Some(dev) = idx.devices.get(key) else { return Err(tr_fmt!("No device {}", key)) };
            let pages = dev.mains.iter().chain(&dev.auxs).chain(&dev.others).chain(&dev.overviews).map(|l| prj.pages[l.page].id);
            let released = crate::model::released::Refusal::of(prj, pages);
            if !released.is_empty() {
                return Err(released.refuse());
            }
            match column {
                0 => {
                    if value == key {
                        return Ok(false);
                    }
                    if value.is_empty() || idx.devices.contains_key(value) {
                        return Err(tr_fmt!("Device {} already exists", value));
                    }
                    crate::ops::rename_device(prj, key, value);
                }
                1 => {
                    let Some((page, id)) = device_symbol(&idx, key) else { return Ok(false) };
                    let s = prj.pages[page].symbols.iter_mut().find(|s| s.id == id).unwrap();
                    let text = value.replace("\\n", "\n");
                    if s.function_text == text {
                        return Ok(false);
                    }
                    s.function_text = text;
                }
                2 => {
                    let d = prj.devices.entry(key.to_string()).or_default();
                    if d.description == value {
                        return Ok(false);
                    }
                    d.description = value.to_string();
                }
                _ => {
                    let d = prj.devices.entry(key.to_string()).or_default();
                    match (d.parts.first().map(|r| r.number.as_str()), value.is_empty()) {
                        (Some(n), _) if n == value => return Ok(false),
                        (None, true) => return Ok(false),
                        (Some(_), true) => {
                            // The row goes with its accessories (roadmap 2.22).
                            match d.parts[0].id {
                                0 => drop(d.parts.remove(0)),
                                id => drop(crate::model::part_refs::remove(&mut d.parts, id)),
                            }
                        }
                        (Some(_), false) => d.parts[0].number = value.to_string(),
                        (None, false) => d.parts.push(PartRef { number: value.to_string(), count: 1, total:false, ..Default::default() }),
                    }
                }
            }
        }
        TableKind::Connections => {
            let id: u64 = key.parse().map_err(|_| tr_fmt!("No connection {}", key))?;
            let Some(net) = crate::wirenum::unit_of_wire(prj, open, id) else { return Err(tr_fmt!("No connection {}", key)) };
            let net = &net;
            if net.wires.iter().any(|w| prj.pages[w.0].locked) {
                return Err(locked_error(prj, net.wires.iter().map(|w| prj.pages[w.0].id)));
            }
            if column == 3 {
                if crate::wirenum::number_of(prj, net) == value {
                    return Ok(false);
                }
                crate::wirenum::set(prj, net, value, true);
                return Ok(true);
            }
            if column == 6 && !value.is_empty() && prj.cable(value).is_none() {
                return Err(tr_fmt!("Unknown cable {}", value));
            }
            let mut changed = false;
            // The points placed by hand on the lines that give the value give the new one; the
            // cable and core go onto the wire under every point, so all of them take those.
            for &(pi, line) in net.wires.iter().filter(|_| matches!(column, 4..=7)) {
                let pg = &mut prj.pages[pi];
                let Some(w) = pg.wires.iter().find(|w| w.id == line) else { continue };
                for c in pg.conn_defs.iter_mut().filter(|c| c.line == line && !c.hidden && c.lies_on(w)) {
                    let now = match column {
                        4 => &c.color,
                        5 => &c.cross_section,
                        6 => &c.cable,
                        _ => &c.core,
                    };
                    if (now.is_empty() && column < 6) || now == value {
                        continue;
                    }
                    match column {
                        4 => c.color = value.to_string(),
                        5 => c.cross_section = value.to_string(),
                        6 => {
                            c.set_cable(value);
                            if value.is_empty() {
                                c.core.clear();
                            }
                        }
                        _ => c.core = value.to_string(),
                    }
                    changed = true;
                }
            }
            for (pi, wid) in &net.wires {
                let Some(w) = prj.pages[*pi].wires.iter_mut().find(|w| w.id == *wid) else { continue };
                if column == 6 {
                    if w.cable != value {
                        w.set_cable(value);
                        changed = true;
                    }
                } else {
                    let field = match column {
                        4 => &mut w.color,
                        5 => &mut w.cross_section,
                        9 => &mut w.wire_type,
                        _ => &mut w.core,
                    };
                    if field != value {
                        *field = value.to_string();
                        changed = true;
                    }
                }
                if column == 6 && value.is_empty() {
                    w.core.clear();
                }
            }
            return Ok(changed);
        }
        TableKind::Terminals => {
            let id: u64 = key.parse().map_err(|_| tr_fmt!("No terminal {}", key))?;
            let symbols = prj.symbol_table();
            let at = prj.pages.iter().enumerate().find_map(|(pi, pg)| pg.symbols.iter().position(|s| s.id == id).map(|si| (pi, si)));
            let Some((pi, si)) = at.filter(|&(pi, si)| symbols.get(&prj.pages[pi].symbols[si].sym).map(|d| d.func) == Some(Func::Terminal)) else {
                return Err(tr_fmt!("No terminal {}", key));
            };
            if column == 1 {
                return set_terminal_key(prj, pi, si, value);
            }
            if column == 0 {
                crate::strips::check_strip_change(prj, pi, si, value)?;
            }
            let s = &mut prj.pages[pi].symbols[si];
            let text = if column == 2 { value.replace("\\n", "\n") } else { value.to_string() };
            let current = match column {
                0 => &s.tag,
                1 => &s.label,
                _ => &s.function_text,
            };
            if *current == text {
                return Ok(false);
            }
            match column {
                0 => s.set_tag(text),
                1 => s.label = text,
                _ => s.function_text = text,
            }
        }
        TableKind::Cables => {
            let id: u64 = key.parse().map_err(|_| tr_fmt!("No cable {}", key))?;
            let Some(i) = prj.cables.iter().position(|c| c.id == id) else { return Err(tr_fmt!("No cable {}", key)) };
            if column == 0 {
                return crate::ops::rename_project_cable(prj,id,value);
            }
            let c = &mut prj.cables[i];
            return Ok(match column {
                1 => set_text(&mut c.cable_type, value),
                2 => set_text(&mut c.cores, value),
                3 => set_text(&mut c.cross_section, value),
                4 => {
                    let v = number(value)?;
                    let changed = (c.length - v).abs() > f32::EPSILON;
                    c.length = v;
                    changed
                }
                5 => set_text(&mut c.part, value),
                _ => set_text(&mut c.description, value),
            });
        }
        TableKind::Plugs | TableKind::Plc => {
            if kind==TableKind::Plc && key.contains(':') {
                let (id,index)=key.split_once(':').unwrap();
                let id=id.parse().map_err(|_|tr_fmt!("No connection point {}",key))?;
                let index=index.parse().map_err(|_|tr_fmt!("No connection point {}",key))?;
                let field=match column {1=>"address",3=>"comment",7=>"data_type",8=>"symbol",_=>return Ok(false)};
                return crate::plc::channels::set(prj,id,index,field,&value.replace("\\n","\n"));
            }
            let id: u64 = key.parse().map_err(|_| tr_fmt!("No connection point {}", key))?;
            let Some((pi, si)) = symbol_at(prj, id) else { return Err(tr_fmt!("No connection point {}", key)) };
            if prj.pages[pi].locked {
                return Err(locked_error(prj, [prj.pages[pi].id]));
            }
            if kind == TableKind::Plc && column == 8 {
                let s = &prj.pages[pi].symbols[si];
                if s.own(prj, "plc.symbolic").unwrap_or_default() == value {
                    return Ok(false);
                }
                crate::properties::put(prj, &crate::properties::Object::Function(id), "plc.symbolic", value);
                return Ok(true);
            }
            let s = &mut prj.pages[pi].symbols[si];
            return Ok(if column == 1 { set_text(&mut s.label, value) } else { set_text(&mut s.function_text, &value.replace("\\n", "\n")) });
        }
        TableKind::Pages => {
            let id: u64 = key.parse().map_err(|_| tr_fmt!("No page {}", key))?;
            let Some(pg) = prj.pages.iter_mut().find(|p| p.id == id) else { return Err(tr_fmt!("No page {}", key)) };
            if pg.locked {
                let id = pg.id;
                return Err(locked_error(prj, [id]));
            }
            return Ok(if column == 0 { set_text(&mut pg.name, value) } else { set_text(&mut pg.description, value) });
        }
        TableKind::Parts => {
            let Some(part) = prj.parts.iter_mut().find(|p| p.number == key) else { return Err(tr_fmt!("No part {}", key)) };
            return Ok(match column {
                1 => set_text(&mut part.description, value),
                2 => set_text(&mut part.manufacturer, value),
                3 => set_text(&mut part.supplier, value),
                4 => set_text(&mut part.order_number, value),
                5 => {
                    let v = number(value)?;
                    let changed = (part.price - v).abs() > f32::EPSILON;
                    part.price = v;
                    changed
                }
                // Rated voltage and current as the sizing reads them ("400 V AC", "16 A").
                6 => {
                    crate::sizing::check_rating("part.voltage", value)?;
                    set_text(&mut part.voltage, value.trim())
                }
                7 => {
                    crate::sizing::check_rating("part.current", value)?;
                    set_text(&mut part.current, value.trim())
                }
                _ => return Err(tr_fmt!("Unknown column: {}", column)),
            });
        }
        TableKind::Inspection => {
            let nl = Netlist::build(prj, true);
            if !crate::electrical::feeds(prj, &nl).iter().any(|f| f.device == key) {
                return Err(tr_fmt!("No circuit {}", key));
            }
            let Some(field) = crate::inspection::Field::from_key(c.name) else { return Err(tr_fmt!("Unknown column: {}", column)) };
            return crate::inspection::set(prj, key, field, value);
        }
        TableKind::InspectionData => {
            let Some(rest) = key.strip_prefix("source.") else { return crate::inspection::set_header(prj, key, value) };
            let field = rest.rsplit_once('.').and_then(|(d, f)| crate::inspection::SourceField::from_key(f).map(|f| (d, f)));
            let Some((device, field)) = field.filter(|(d, _)| crate::inspection::sources(prj).iter().any(|s| s.device == *d)) else { return Err(tr_fmt!("Row {} not found", key)) };
            return crate::inspection::set_source(prj, device, field, value);
        }
    }
    Ok(true)
}

/// The terminal column holds the key of a terminal (`3`, or `3@2` on a level set on its
/// symbol), changed by [`crate::panel::set_terminal_key`]: designation, level, jumper and order
/// in one step, refused as a whole, and a placed strip refitted to its blocks.
fn set_terminal_key(prj: &mut Project, pi: usize, si: usize, value: &str) -> Result<bool, String> {
    let s = &prj.pages[pi].symbols[si];
    let (tag, id) = (s.tag.clone(), s.id);
    crate::panel::set_terminal_key(prj, &tag, id, value)
}

/// Sets property `key` of `obj` as [`crate::properties::set`] does, the way every front end
/// does it (`set_properties`, the property table of the editor), next to the terminals
/// table, which takes the same step. Of a terminal symbol the number is its key (`3`,
/// `3@2`; a bare number of a terminal with a level of its own takes it back to 1) and the
/// label its designation (a level of its own stays); a change that touches its level goes
/// through [`crate::panel::set_terminal_key`], checked and refitted, and any other number
/// or designation of a terminal leaves a placed strip fitted to its blocks too. A further
/// placement of a terminal changes the terminal.
pub fn set_property(prj: &mut Project, obj: &crate::properties::Object, key: &str, value: &str) -> Result<(), String> {
    if let (crate::properties::Object::Function(id), "terminal.number" | "function.label") = (obj, key) {
        let id = prj.editable_function(*id)?;
        let symbols = prj.symbol_table();
        let terminal = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.id == id).filter(|s| symbols.get(&s.sym).is_some_and(|d| s.func(&d) == Func::Terminal));
        if let Some(s) = terminal {
            let (tag, own, value) = (s.tag.clone(), s.own_level(), value.trim());
            let keyed = crate::strips::parse_key(value).1.is_some();
            let key_of = match key {
                "terminal.number" if keyed || own.is_some() => Some(value.to_string()),
                "function.label" if keyed => Some(value.to_string()),
                "function.label" if own.is_some() => Some(crate::strips::key_of(value, own)),
                _ => None,
            };
            return match key_of {
                Some(k) => crate::panel::set_terminal_key(prj, &tag, id, &k).map(|_| ()),
                None => crate::panel::refitting(prj, &tag, |prj| crate::properties::set(prj, obj, key, value)),
            };
        }
    }
    crate::properties::set(prj, obj, key, value)
}

/// The locked pages a terminal is on (the check needs the page; done here so `set` stays one match).
fn terminal_locked(prj: &Project, key: &str) -> Option<String> {
    let id = key.parse::<u64>().ok()?;
    let released = crate::model::released::Refusal::of(prj, prj.pages.iter().filter(|pg| pg.symbols.iter().any(|s| s.id == id)).map(|pg| pg.id));
    (!released.is_empty()).then(|| released.refuse())
}

/// Changes one cell (refusing rows on released pages). Returns whether something
/// changed. `open` must be the connections of the project before the change.
pub fn set_cell(prj: &mut Project, open: &Netlist, kind: TableKind, key: &str, column: usize, value: &str, units: &ViewUnits) -> Result<bool, String> {
    if let Some(index) = column.checked_sub(kind.columns().len()) {
        return registry::set_property_cell(prj, kind, key, index, value, units);
    }
    if kind == TableKind::Terminals {
        if let Some(problem) = terminal_locked(prj, key) {
            return Err(problem);
        }
    }
    set(prj, open, kind, key, column, value)
}

/// The table as CSV: `Key` and the English column names, `;` separated; a property
/// column is headed by its key (names are free and may repeat).
pub fn to_csv(prj: &Project, kind: TableKind, rows: &[Row]) -> String {
    let mut out = String::from("Key");
    for c in kind.columns() {
        out.push(';');
        out.push_str(&crate::parts::csv_escape(c.name));
    }
    for c in property_columns(prj, kind, &ViewUnits::new()) {
        out.push(';');
        out.push_str(&crate::parts::csv_escape(&c.key));
    }
    out.push('\n');
    for r in rows {
        out.push_str(&r.key);
        for cell in &r.cells {
            out.push(';');
            out.push_str(&crate::parts::csv_escape(&cell.replace('\n', "\\n")));
        }
        out.push('\n');
    }
    out
}

/// Applies a CSV written by [`to_csv`] (and changed in a spreadsheet): every editable
/// cell that differs is set. Rows are found by their key. Returns the number of
/// changed cells and the problems of single rows.
pub fn apply_csv(prj: &mut Project, nl: &Netlist, open: &Netlist, kind: TableKind, text: &str) -> Result<(usize, Vec<String>), String> {
    let records = crate::parts::parse_csv(text.trim_start_matches('\u{feff}'));
    let Some((header, data)) = records.split_first() else { return Err(tr("The file is empty").to_string()) };
    if !header.first().is_some_and(|h| h.trim().eq_ignore_ascii_case("Key")) {
        return Err(tr("The first column must be Key").to_string());
    }
    let columns: Vec<Option<usize>> = header.iter().skip(1).map(|h| column_index(prj, kind, h)).collect();
    let current = rows_in(prj, nl, open, kind, &ViewUnits::new());
    let built_in = kind.columns().len();
    let (mut changed, mut problems) = (0, Vec::new());
    // Device renames last, so that the other cells still find the device by its key.
    let mut renames = Vec::new();
    for r in data.iter().filter(|r| r.first().is_some_and(|k| !k.trim().is_empty())) {
        let key = r[0].trim();
        let Some(row) = current.iter().find(|x| x.key == key) else {
            problems.push(tr_fmt!("Row {} not found", key));
            continue;
        };
        for (i, c) in columns.iter().enumerate() {
            let (Some(c), Some(value)) = (c, r.get(i + 1)) else { continue };
            let value = value.trim();
            if (*c < built_in && !kind.columns()[*c].editable) || row.cells.get(*c).is_none_or(|cell| *cell == value.replace("\\n", "\n")) {
                continue;
            }
            if kind == TableKind::Devices && *c == 0 {
                renames.push((key.to_string(), value.to_string()));
                continue;
            }
            match set_cell(prj, open, kind, key, *c, value, &ViewUnits::new()) {
                Ok(true) => changed += 1,
                Ok(false) => {}
                Err(e) => problems.push(format!("{key}: {e}")),
            }
        }
    }
    for (key, value) in renames {
        match set_cell(prj, open, kind, &key, 0, &value, &ViewUnits::new()) {
            Ok(true) => changed += 1,
            Ok(false) => {}
            Err(e) => problems.push(format!("{key}: {e}")),
        }
    }
    Ok((changed, problems))
}

/// Rows whose cells contain `filter` (case-insensitive; empty: all rows).
pub fn matches(row: &Row, filter: &str) -> bool {
    let f = filter.trim().to_lowercase();
    f.is_empty() || row.key.to_lowercase() == f || row.cells.iter().any(|c| c.to_lowercase().contains(&f))
}

/// Replaces `find` by `replace` in column `column` of the given rows. Returns the
/// number of changed cells, the problems and the released pages of the rows it refused
/// (all of them, so that one revision can take every row).
/// An empty `find` sets the whole cell (fill).
#[allow(clippy::too_many_arguments)]
pub fn replace(prj: &mut Project, open: &Netlist, kind: TableKind, rows: &[Row], column: usize, find: &str, replace: &str, units: &ViewUnits) -> (usize, Vec<String>, crate::model::released::Refusal) {
    let (mut changed, mut problems, mut refused) = (0, Vec::new(), crate::model::released::Refusal::default());
    for r in rows {
        let Some(cell) = r.cells.get(column) else { continue };
        let new = if find.is_empty() { replace.to_string() } else if cell.contains(find) { cell.replace(find, replace) } else { continue };
        match set_cell(prj, open, kind, &r.key, column, &new, units) {
            Ok(true) => changed += 1,
            Ok(false) => {}
            Err(e) => {
                if let Some(refusal) = crate::model::released::take(&e) {
                    refused.merge(refusal);
                }
                problems.push(format!("{}: {e}", r.cells.first().cloned().unwrap_or_default()));
            }
        }
    }
    (changed, problems, refused)
}

#[cfg(test)]
mod tests;
