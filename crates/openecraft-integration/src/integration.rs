//! Integration layer for enterprise systems: ERP, PDM, PLM, ECAD, MCAD, procurement
//! and wiring machines. Every connector speaks the same neutral field vocabulary
//! ([`Field`]); files of the other system are read by header names (CSV) or keys
//! (JSON) with aliases and the column mapping of a [`Profile`]. Exports store the
//! exported values as a baseline, so an import knows which values changed on both
//! sides since (conflicts). Imports never change the project directly: they give a
//! list of [`Change`]s that is reviewed and then applied.

use crate::model::{natural_cmp, PartRef, Project};
use crate::analysis::Analysis;
use crate::issue::{Issue, Severity};
use crate::wiring::{self, Mark};
use openecraft_core::interchange::{Action, FieldChange, Kind, Matched, Proposal, Row};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
pub use openecraft_core::cross_select::{bom, number, BomLine};

mod connectors;

pub use connectors::exchange;
pub use crate::model::integration::{Direction, DocLink, Field, Integration, ItemLink, Profile, SyncEntry, Unplaced};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum System {
    Erp,
    Pdm,
    Plm,
    Ecad,
    Mcad,
    Procurement,
    WiringMachine,
}

impl System {
    pub const ALL: [System; 7] = [System::Erp, System::Pdm, System::Plm, System::Ecad, System::Mcad, System::Procurement, System::WiringMachine];

    pub fn title(self) -> &'static str {
        match self {
            System::Erp => tr("ERP"),
            System::Pdm => tr("PDM"),
            System::Plm => tr("PLM"),
            System::Ecad => tr("ECAD (PCB)"),
            System::Mcad => tr("MCAD"),
            System::Procurement => tr("Procurement"),
            System::WiringMachine => tr("Wiring machine"),
        }
    }
}

fn normalize(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// What an imported value changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Target {
    /// A part of the project (commercial data and its links to other systems), by part
    /// number.
    Part,
    /// A device, by device tag.
    Device,
    /// The position of a device in the panel layout, by device tag.
    Placement,
    /// A routed wire, by its two ends (`from|to`).
    Wire,
    /// A page, by page name.
    Document,
    /// The project itself (empty key).
    Project,
}

impl Target {
    pub fn title(self) -> &'static str {
        match self {
            Target::Part => tr("Part"),
            Target::Device => tr("Device"),
            Target::Placement => tr("Placement"),
            Target::Wire => tr("Wire"),
            Target::Document => tr("Document"),
            Target::Project => tr("Project"),
        }
    }
}

/// A connector: the file format of one kind of system, in both directions.
pub struct Connector {
    pub id: &'static str,
    pub system: System,
    pub title: &'static str,
    pub help: &'static str,
    /// File extension of the export.
    pub extension: &'static str,
    /// What imports change and which fields they take over (in this order).
    pub target: Target,
    pub accepts: &'static [Field],
    pub export: fn(&Project, &Analysis) -> String,
    /// Column names of the other system's own files, before the general aliases.
    pub columns: &'static [(Field, &'static str)],
    /// Reads a file in a format of the other system (neither CSV nor JSON) into
    /// records; `None` for a file that is not in such a format.
    pub read: Option<Reader>,
}

impl Connector {
    /// The file of this connector's export of a project whose files are named `stem`
    /// (`openecraft_core::projects::file_stem`): the same in the editor and on the
    /// command line.
    pub fn file_name(&self, stem: &str) -> String {
        format!("{stem}_{}.{}", self.id, self.extension)
    }
}

/// Reads a file of another system into records (see [`Connector::read`]).
pub type Reader = fn(&[u8]) -> Option<Result<String, String>>;

pub static CONNECTORS: &[Connector] = &[
    Connector {
        id: "erp",
        system: System::Erp,
        title: tr_const!("ERP item master and bill of materials (CSV)"),
        help: tr_const!("Exports the bill of materials with the item master data; imports ERP numbers, prices, stock and lead times"),
        extension: "csv",
        target: Target::Part,
        accepts: &[Field::ErpNumber, Field::Description, Field::Price, Field::Currency, Field::Stock, Field::LeadTime],
        export: connectors::erp,
        columns: &[],
        read: None,
    },
    Connector {
        id: "pdm",
        system: System::Pdm,
        title: tr_const!("PDM documents and metadata (JSON)"),
        help: tr_const!("Exports the project and page metadata with the revisions; imports document numbers, revisions and states"),
        extension: "json",
        target: Target::Document,
        accepts: &[Field::DocumentNumber, Field::Revision, Field::State],
        export: connectors::pdm,
        columns: &[],
        read: None,
    },
    Connector {
        id: "plm",
        system: System::Plm,
        title: tr_const!("PLM engineering BOM (JSON)"),
        help: tr_const!("Exports the engineering BOM (locations, devices, parts); imports item IDs, revisions and lifecycle states"),
        extension: "json",
        target: Target::Part,
        accepts: &[Field::ItemId, Field::Revision, Field::Lifecycle],
        export: connectors::plm,
        columns: &[],
        read: None,
    },
    Connector {
        id: "ecad",
        system: System::Ecad,
        title: tr_const!("ECAD components and netlist (JSON)"),
        help: tr_const!("Exports the devices and point-to-point connections for PCB design; imports part assignments and descriptions of the components"),
        extension: "json",
        target: Target::Device,
        accepts: &[Field::PartNumber, Field::Description],
        export: connectors::ecad,
        columns: &[],
        read: None,
    },
    Connector {
        id: "mcad",
        system: System::Mcad,
        title: tr_const!("MCAD device placement (CSV)"),
        help: tr_const!("Exports the positions and sizes of the devices in the panel layout; imports positions changed in the MCAD system"),
        extension: "csv",
        target: Target::Placement,
        accepts: &[Field::X, Field::Y, Field::Z],
        export: connectors::mcad,
        columns: &[],
        read: None,
    },
    Connector {
        id: "procurement",
        system: System::Procurement,
        title: tr_const!("Procurement order list (CSV)"),
        help: tr_const!("Exports the order list per supplier (required quantity less stock, rounded to packs); imports order confirmations"),
        extension: "csv",
        target: Target::Part,
        accepts: &[Field::OrderStatus, Field::Ordered, Field::Delivery, Field::Stock, Field::Price],
        export: connectors::procurement,
        columns: &[],
        read: None,
    },
    Connector {
        id: "wiring_machine",
        system: System::WiringMachine,
        title: tr_const!("Wiring machine job list (CSV)"),
        help: tr_const!("Exports the wires with cut length, stripping and ferrules for wire processing machines; imports the processing feedback as wiring marks"),
        extension: "csv",
        target: Target::Wire,
        accepts: &[Field::Status, Field::Note],
        export: connectors::wiring_machine,
        columns: &[],
        read: None,
    },
    Connector {
        id: "kicad",
        system: System::Ecad,
        title: tr_const!("KiCad netlist (.net)"),
        help: tr_const!("Exports the devices and potentials as a KiCad netlist for the PCB editor; imports part numbers and descriptions from a KiCad netlist or bill of materials (CSV)"),
        extension: "net",
        target: Target::Device,
        accepts: &[Field::PartNumber, Field::Description],
        export: crate::kicad::net::export,
        columns: &[(Field::Tag, "Reference")],
        read: Some(connectors::kicad_records),
    },
    Connector {
        id: "freecad",
        system: System::Mcad,
        title: tr_const!("FreeCAD panel layout (macro, .FCStd)"),
        help: tr_const!("Exports the panel layout as a FreeCAD macro that builds it with named solids; imports the positions of devices moved in the saved FreeCAD document (.FCStd)"),
        extension: "FCMacro",
        target: Target::Placement,
        accepts: &[Field::X, Field::Y, Field::Z],
        export: connectors::freecad,
        columns: &[],
        read: Some(connectors::freecad_records),
    },
];

pub fn connector(id: &str) -> Option<&'static Connector> {
    CONNECTORS.iter().find(|c| c.id == id.trim())
}

/// Most entries kept in the log.
pub const LOG_SIZE: usize = 200;

/// Adds an entry to the log of an integration, dropping the oldest beyond [`LOG_SIZE`].
fn record(integ: &mut Integration, entry: SyncEntry) {
    integ.log.push(entry);
    if integ.log.len() > LOG_SIZE {
        let n = integ.log.len() - LOG_SIZE;
        integ.log.drain(..n);
    }
}

/// Imported data: one record per row / JSON object, by neutral field.
pub type Record = BTreeMap<Field, String>;

/// The field a column name stands for: the profile's mapping first, then the codes
/// and aliases.
pub fn column_field(name: &str, mapping: &BTreeMap<String, String>) -> Option<Field> {
    let n = normalize(name);
    if n.is_empty() {
        return None;
    }
    if let Some(f) = mapping.iter().find(|(_, col)| normalize(col) == n).and_then(|(code, _)| Field::from_code(code)) {
        return Some(f);
    }
    Field::ALL.into_iter().find(|f| normalize(f.code()) == n).or_else(|| Field::ALL.into_iter().find(|f| f.aliases().iter().any(|a| normalize(a) == n)))
}

fn value_text(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn object_record(obj: &serde_json::Map<String, Value>, mapping: &BTreeMap<String, String>) -> Record {
    let mut r = Record::new();
    for (k, v) in obj {
        if let (Some(f), Some(text)) = (column_field(k, mapping), value_text(v)) {
            r.entry(f).or_insert(text);
        }
    }
    r
}

fn json_records(v: &Value, mapping: &BTreeMap<String, String>, out: &mut Vec<Record>) {
    match v {
        Value::Array(list) => {
            for item in list {
                match item {
                    Value::Object(o) => {
                        out.push(object_record(o, mapping));
                        for nested in o.values().filter(|n| n.is_array()) {
                            json_records(nested, mapping, out);
                        }
                    }
                    other => json_records(other, mapping, out),
                }
            }
        }
        Value::Object(o) => {
            // The project object of the PDM export is a record of its own.
            if let Some(Value::Object(p)) = o.get("project") {
                let mut r = object_record(p, mapping);
                r.insert(Field::Document, String::new());
                out.push(r);
            }
            for (k, nested) in o {
                if nested.is_array() && k != "revisions" {
                    json_records(nested, mapping, out);
                }
            }
        }
        _ => {}
    }
}

/// Records of a CSV (header row, `;` or `,`) or JSON file (arrays of objects).
pub fn records(text: &str, mapping: &BTreeMap<String, String>) -> Result<Vec<Record>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let trimmed = text.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        let v: Value = serde_json::from_str(trimmed).map_err(|e| tr_fmt!("Not a valid JSON file: {}", e))?;
        let mut out = Vec::new();
        json_records(&v, mapping, &mut out);
        out.retain(|r| !r.is_empty());
        return Ok(out);
    }
    let rows = openecraft_parts::parse_csv(text);
    let Some((header, body)) = rows.split_first() else { return Ok(Vec::new()) };
    let cols: Vec<Option<Field>> = header.iter().map(|h| column_field(h, mapping)).collect();
    if cols.iter().all(Option::is_none) {
        return Err(tr("No known column in the header row").into());
    }
    Ok(body
        .iter()
        .map(|row| {
            let mut r = Record::new();
            for (c, f) in row.iter().zip(&cols) {
                if let Some(f) = f {
                    r.entry(*f).or_insert_with(|| c.trim().to_string());
                }
            }
            r
        })
        .collect())
}


/// A number as written in exports and compared by imports.
pub fn fmt_number(v: f32) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Wiring state of a wire processing feedback: wired, problem or open.
pub fn wire_state(text: &str) -> Option<&'static str> {
    match normalize(text).as_str() {
        "ok" | "done" | "wired" | "finished" | "processed" | "1" | "true" | "yes" | "io" | "fertig" | "erledigt" => Some("wired"),
        "fault" | "error" | "failed" | "problem" | "nok" | "nio" | "rejected" | "0" | "false" | "fehler" => Some("problem"),
        "open" | "" | "pending" | "offen" => Some("open"),
        _ => None,
    }
}

pub fn part_mut<'a>(prj: &'a mut Project, number: &str) -> Option<&'a mut crate::model::Part> {
    if !prj.parts.iter().any(|p| p.number == number) {
        let p = crate::parts::catalog().iter().find(|p| p.number == number)?.clone();
        prj.parts.push(p);
    }
    prj.parts.iter_mut().find(|p| p.number == number)
}

fn wire_key(w: &crate::panel::RoutedWire) -> String {
    format!("{}|{}", w.from, w.to)
}

fn find_wire<'a>(an: &'a Analysis, key: &str) -> Option<&'a crate::panel::RoutedWire> {
    let (a, b) = key.split_once('|')?;
    an.wiring.iter().find(|w| (w.from == a && w.to == b) || (w.from == b && w.to == a))
}

fn placement(prj: &Project, tag: &str) -> Option<(usize, usize)> {
    prj.layout.enclosures.iter().enumerate().find_map(|(e, enc)| enc.items.iter().position(|i| i.kind == crate::panel::ItemKind::Device && i.tag == tag).map(|i| (e, i)))
}

fn opt_number(v: Option<f32>) -> String {
    v.map(fmt_number).unwrap_or_default()
}

/// Current value of a field in the project, None if the target does not exist.
pub fn current(prj: &Project, an: &Analysis, target: Target, key: &str, field: Field) -> Option<String> {
    let link = || prj.integration.items.get(key).cloned().unwrap_or_default();
    Some(match target {
        Target::Part => {
            let part = crate::parts::find_part(prj, None, key)?;
            match field {
                Field::ErpNumber => link().erp_number,
                Field::ItemId => link().item_id,
                Field::Revision => link().revision,
                Field::Lifecycle => link().lifecycle,
                Field::Stock => opt_number(link().stock),
                Field::LeadTime => link().lead_time.map(|d| d.to_string()).unwrap_or_default(),
                Field::OrderStatus => link().order_status,
                Field::Ordered => opt_number(link().ordered),
                Field::Delivery => link().delivery,
                Field::Description => part.description.clone(),
                Field::Price => fmt_number(part.price),
                Field::Currency => part.currency.clone(),
                Field::OrderNumber => part.order_number.clone(),
                Field::Supplier => part.supplier.clone(),
                _ => return None,
            }
        }
        Target::Device => {
            let d = prj.devices.get(key)?;
            match field {
                Field::PartNumber => d.parts.first().map(|r| r.number.clone()).unwrap_or_default(),
                Field::Description => d.description.clone(),
                _ => return None,
            }
        }
        Target::Placement => {
            let (e, i) = placement(prj, key)?;
            let it = &prj.layout.enclosures[e].items[i];
            match field {
                Field::X => fmt_number(it.x),
                Field::Y => fmt_number(it.y),
                Field::Z => fmt_number(it.z),
                _ => return None,
            }
        }
        Target::Wire => {
            let w = find_wire(an, key)?;
            match field {
                Field::Status => match wiring::mark_of(prj, w).map(|m| m.mark) {
                    None => "open",
                    Some(Mark::Done) => "wired",
                    Some(Mark::Problem) => "problem",
                }
                .to_string(),
                Field::Note => wiring::mark_of(prj, w).map(|m| m.note.clone()).unwrap_or_default(),
                _ => return None,
            }
        }
        Target::Project => doc_field(Some(&prj.integration.project), field)?,
        Target::Document => {
            let i = crate::structure::find_page(prj, key).ok().flatten()?;
            doc_field(prj.integration.page_link(&prj.pages[i], &prj.pages), field)?
        }
    })
}

/// A field of a document link (an empty one for a document without link).
fn doc_field(link: Option<&DocLink>, field: Field) -> Option<String> {
    let link = link.cloned().unwrap_or_default();
    match field {
        Field::DocumentNumber => Some(link.number),
        Field::Revision => Some(link.revision),
        Field::State => Some(link.state),
        _ => None,
    }
}

/// Keys of all objects a connector's imports can change (for the baseline).
fn keys(prj: &Project, an: &Analysis, target: Target) -> Vec<String> {
    match target {
        Target::Part => bom(prj, an).into_iter().map(|l| l.part).collect(),
        Target::Device => prj.devices.keys().cloned().collect(),
        Target::Placement => prj.layout.enclosures.iter().flat_map(|e| &e.items).filter(|i| i.kind == crate::panel::ItemKind::Device && !i.tag.is_empty()).map(|i| i.tag.clone()).collect(),
        Target::Wire => an.wiring.iter().map(wire_key).collect(),
        Target::Document | Target::Project => std::iter::once(String::new()).chain(prj.pages.iter().map(crate::structure::page_full_name)).collect(),
    }
}

/// The pages by the document keys of exchange files, built once per export or import
/// (the rules of [`crate::structure::find_page`]: a name only one page has, otherwise
/// the full name only one page has).
struct PageIndex {
    names: HashMap<String, Vec<usize>>,
    full: HashMap<String, Vec<usize>>,
}

impl PageIndex {
    fn new(prj: &Project) -> PageIndex {
        let mut ix = PageIndex { names: HashMap::new(), full: HashMap::new() };
        for (i, p) in prj.pages.iter().enumerate() {
            ix.names.entry(p.name.clone()).or_default().push(i);
            ix.full.entry(crate::structure::page_full_name(p)).or_default().push(i);
        }
        ix
    }

    fn find(&self, key: &str) -> Option<usize> {
        let one = |m: &HashMap<String, Vec<usize>>| match m.get(key.trim()).map(Vec::as_slice) {
            Some(&[i]) => Some(i),
            _ => None,
        };
        one(&self.names).or_else(|| one(&self.full))
    }
}

/// Baseline entry with the id of the page a document key named at the export, so an
/// import finds a page that was renamed or moved since.
fn page_id_key(key: &str) -> String {
    format!("{:?}|{key}|page_id", Target::Document)
}

fn document_target(key: &str) -> Target {
    if key.is_empty() {
        Target::Project
    } else {
        Target::Document
    }
}

fn baseline_key(target: Target, key: &str, field: Field) -> String {
    format!("{target:?}|{key}|{}", field.code())
}



/// Exports with a connector: the file content. Stores the exported values as the
/// baseline for conflicts of later imports and logs the export.
pub fn export(prj: &mut Project, an: &Analysis, c: &Connector, date: &str) -> String {
    prj.integration.drop_deleted_pages(&prj.pages);
    let text = (c.export)(prj, an);
    let mut base = BTreeMap::new();
    let count = if c.target == Target::Document {
        let links = prj.integration.links_of_pages(&prj.pages);
        let pages = prj.pages.iter().zip(links).map(|(p, l)| (crate::structure::page_full_name(p), Some(p.id), l));
        let docs: Vec<_> = std::iter::once((String::new(), None, Some(&prj.integration.project))).chain(pages).collect();
        for (k, id, link) in &docs {
            let target = document_target(k);
            for &f in c.accepts {
                if let Some(v) = doc_field(*link, f) {
                    base.insert(baseline_key(target, k, f), v);
                }
            }
            if let Some(id) = id {
                base.insert(page_id_key(k), id.to_string());
            }
        }
        let n = docs.len();
        let all: Vec<usize> = (0..prj.pages.len()).collect();
        remember_documents(prj, c, &all);
        n
    } else {
        let ks = keys(prj, an, c.target);
        for k in &ks {
            for &f in c.accepts {
                if let Some(v) = current(prj, an, c.target, k, f) {
                    base.insert(baseline_key(c.target, k, f), v);
                }
            }
        }
        ks.len()
    };
    prj.integration.baseline.insert(c.id.to_string(), base);
    record(&mut prj.integration, SyncEntry { date: date.to_string(), connector: c.id.to_string(), direction: Direction::Export, count, conflicts: 0 });
    text
}

/// A value an import would change.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub target: Target,
    pub key: String,
    pub field: Field,
    pub old: String,
    pub new: String,
    /// The value was also changed in the project since the last export.
    pub conflict: bool,
}

/// Result of reading a file of another system.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    pub changes: Vec<Change>,
    /// Keys of records that match nothing in the project.
    pub unmatched: Vec<String>,
    pub records: usize,
}

impl Preview {
    pub fn conflicts(&self) -> usize {
        self.changes.iter().filter(|c| c.conflict).count()
    }
}

fn record_key(prj: &Project, an: &Analysis, target: Target, r: &Record) -> Option<String> {
    let get = |f: Field| r.get(&f).map(|s| s.trim()).filter(|s| !s.is_empty());
    match target {
        Target::Part => get(Field::PartNumber).map(str::to_string).or_else(|| {
            // ERP / PLM systems may only send their own number.
            let erp = get(Field::ErpNumber).or(get(Field::ItemId))?;
            prj.integration.items.iter().find(|(_, l)| l.erp_number == erp || l.item_id == erp).map(|(k, _)| k.clone())
        }),
        Target::Device | Target::Placement => get(Field::Tag).map(str::to_string),
        Target::Wire => match (get(Field::From), get(Field::To)) {
            (Some(a), Some(b)) => Some(format!("{a}|{b}")),
            _ => {
                let n = get(Field::WireNumber)?;
                let mut hits = an.wiring.iter().filter(|w| w.number == n);
                match (hits.next(), hits.next()) {
                    (Some(w), None) => Some(wire_key(w)),
                    _ => Some(format!("{n}|")),
                }
            }
        },
        Target::Document | Target::Project => r.get(&Field::Document).map(|s| s.trim().to_string()),
    }
}

/// Value of an imported field in the form the project stores.
fn imported_value(field: Field, text: &str) -> Option<String> {
    let t = text.trim();
    match field {
        Field::Price | Field::Stock | Field::Ordered | Field::X | Field::Y | Field::Z => {
            if t.is_empty() {
                Some(String::new())
            } else {
                number(t).map(fmt_number)
            }
        }
        Field::LeadTime => {
            if t.is_empty() {
                Some(String::new())
            } else {
                number(t).map(|d| (d.max(0.0).round() as u32).to_string())
            }
        }
        Field::Status => wire_state(t).map(str::to_string),
        _ => Some(t.to_string()),
    }
}

/// The content of a file of another system as the text [`import`] reads: a file in a
/// format of the other system (a KiCad netlist, a FreeCAD document) is read by the
/// connector into records, CSV and JSON files stay what they are.
pub fn decode(c: &Connector, bytes: &[u8]) -> Result<String, String> {
    c.read.and_then(|read| read(bytes)).unwrap_or_else(|| Ok(String::from_utf8_lossy(bytes).into_owned()))
}

/// Reads a file of another system with a connector and lists what would change.
pub fn import(prj: &Project, an: &Analysis, c: &Connector, text: &str, mapping: &BTreeMap<String, String>) -> Result<Preview, String> {
    // The connector's own column names, unless the profile maps the field.
    let mut columns: BTreeMap<String, String> = c.columns.iter().map(|(f, name)| (f.code().to_string(), name.to_string())).collect();
    columns.extend(mapping.iter().map(|(k, v)| (k.clone(), v.clone())));
    let recs = records(&decode(c, text.as_bytes())?, &columns)?;
    let base = prj.integration.baseline.get(c.id);
    let documents = c.target == Target::Document;
    let index = documents.then(|| PageIndex::new(prj));
    let links = if documents { prj.integration.links_of_pages(&prj.pages) } else { Vec::new() };
    let mut out = Preview { records: recs.len(), ..Default::default() };
    for r in &recs {
        // The object the GUID of the record names in this project: found also when it was renamed since.
        let by_guid = r.get(&Field::Guid).and_then(|g| openecraft_core::objectid::object_of_guid(&prj.info.id, g));
        let page_by_guid = by_guid.filter(|_| documents).and_then(|id| prj.pages.iter().position(|p| p.id == id));
        let tag_by_guid = by_guid.filter(|_| matches!(c.target, Target::Device | Target::Placement)).and_then(|id| prj.names.tag_of(id)).map(str::to_string);
        let by_key = record_key(prj, an, c.target, r);
        let Some(key) = by_key.or_else(|| tag_by_guid.clone()).or_else(|| page_by_guid.map(|i| crate::structure::page_full_name(&prj.pages[i]))) else { continue };
        let target = if documents { document_target(&key) } else { c.target };
        // The object the changes are made to: by GUID, else by the key of the file; the baseline
        // keeps the values under the key of the export, which the file names.
        let object = match &tag_by_guid {
            Some(tag) if c.accepts.iter().any(|&f| current(prj, an, target, tag, f).is_some()) => tag.clone(),
            _ => key.clone(),
        };
        // The page of a document: by GUID, by name, otherwise the page the key named at the export,
        // otherwise the page that has the document number as its foreign key (renamed since).
        let page = index.as_ref().filter(|_| target == Target::Document).and_then(|ix| {
            page_by_guid
                .or_else(|| ix.find(&key))
                .or_else(|| {
                    let id: u64 = base?.get(&page_id_key(&key))?.parse().ok()?;
                    prj.pages.iter().position(|p| p.id == id)
                })
                .or_else(|| {
                    let number = r.get(&Field::DocumentNumber).map(|n| n.trim()).filter(|n| !n.is_empty())?;
                    let id = prj.foreign_keys.object(c.id, number)?;
                    prj.pages.iter().position(|p| p.id == id)
                })
        });
        let value = |f: Field| match (target, page) {
            (Target::Document, Some(i)) => doc_field(links[i], f),
            (Target::Document, None) => None,
            _ => current(prj, an, target, &object, f),
        };
        // Changes name the object as it is called now.
        let changed = match page {
            Some(i) => crate::structure::page_full_name(&prj.pages[i]),
            None => object.clone(),
        };
        let mut matched = false;
        for &f in c.accepts {
            let Some(text) = r.get(&f) else {
                matched |= value(f).is_some();
                continue;
            };
            let Some(old) = value(f) else { continue };
            matched = true;
            // Empty values of other systems do not clear data, except the wiring note.
            if text.trim().is_empty() && f != Field::Note {
                continue;
            }
            let Some(new) = imported_value(f, text) else { continue };
            if new == old {
                continue;
            }
            // Unchanged in the other system since the export: the project's value stays.
            let exported = base.and_then(|b| b.get(&baseline_key(target, &key, f)));
            if exported == Some(&new) {
                continue;
            }
            let conflict = exported.is_some_and(|b| *b != old);
            out.changes.push(Change { target, key: changed.clone(), field: f, old, new, conflict });
        }
        if !matched && !c.accepts.iter().all(|f| !r.contains_key(f)) {
            out.unmatched.push(key.replace('|', " – "));
        }
    }
    out.unmatched.sort_by(|a, b| natural_cmp(a, b));
    out.unmatched.dedup();
    Ok(out)
}

fn set(prj: &mut Project, an: &Analysis, ch: &Change) -> bool {
    let num = || number(&ch.new);
    match ch.target {
        Target::Part => {
            let link_field = matches!(ch.field, Field::ErpNumber | Field::ItemId | Field::Revision | Field::Lifecycle | Field::Stock | Field::LeadTime | Field::OrderStatus | Field::Ordered | Field::Delivery);
            if link_field {
                let l = prj.integration.items.entry(ch.key.clone()).or_default();
                match ch.field {
                    Field::ErpNumber => l.erp_number = ch.new.clone(),
                    Field::ItemId => l.item_id = ch.new.clone(),
                    Field::Revision => l.revision = ch.new.clone(),
                    Field::Lifecycle => l.lifecycle = ch.new.clone(),
                    Field::Stock => l.stock = num(),
                    Field::LeadTime => l.lead_time = num().map(|d| d as u32),
                    Field::OrderStatus => l.order_status = ch.new.clone(),
                    Field::Ordered => l.ordered = num(),
                    _ => l.delivery = ch.new.clone(),
                }
                return true;
            }
            let Some(p) = part_mut(prj, &ch.key) else { return false };
            match ch.field {
                Field::Description => p.description = ch.new.clone(),
                Field::Price => p.price = num().unwrap_or(p.price),
                Field::Currency => p.currency = ch.new.clone(),
                Field::OrderNumber => p.order_number = ch.new.clone(),
                Field::Supplier => p.supplier = ch.new.clone(),
                _ => return false,
            }
            true
        }
        Target::Device => {
            let Some(d) = prj.devices.get_mut(&ch.key) else { return false };
            match ch.field {
                Field::PartNumber => match d.parts.first_mut() {
                    Some(r) => r.number = ch.new.clone(),
                    None => d.parts.push(PartRef { number: ch.new.clone(), count: 1, total:false, ..Default::default() }),
                },
                Field::Description => d.description = ch.new.clone(),
                _ => return false,
            }
            if ch.field == Field::PartNumber && !prj.parts.iter().any(|p| p.number == ch.new) {
                if let Some(p) = crate::parts::catalog().iter().find(|p| p.number == ch.new) {
                    prj.parts.push(p.clone());
                }
            }
            true
        }
        Target::Placement => {
            let (Some((e, i)), Some(v)) = (placement(prj, &ch.key), num()) else { return false };
            let it = &mut prj.layout.enclosures[e].items[i];
            match ch.field {
                Field::X => it.x = v,
                Field::Y => it.y = v,
                Field::Z => it.z = v,
                _ => return false,
            }
            true
        }
        Target::Wire => {
            let Some(w) = find_wire(an, &ch.key) else { return false };
            let note = wiring::mark_of(prj, w).map(|m| m.note.clone()).unwrap_or_default();
            let mark = wiring::mark_of(prj, w).map(|m| m.mark);
            match ch.field {
                Field::Status => {
                    let mark = match ch.new.as_str() {
                        "wired" => Some(Mark::Done),
                        "problem" => Some(Mark::Problem),
                        _ => None,
                    };
                    wiring::set_mark(prj, w, mark, &note);
                }
                Field::Note => match mark {
                    Some(m) => wiring::set_mark(prj, w, Some(m), &ch.new),
                    None => return false,
                },
                _ => return false,
            }
            true
        }
        Target::Document | Target::Project => {
            let doc = if ch.target == Target::Project {
                &mut prj.integration.project
            } else {
                let Ok(Some(i)) = crate::structure::find_page(prj, &ch.key) else { return false };
                prj.integration.page_link_mut(&prj.pages[i], &prj.pages)
            };
            match ch.field {
                Field::DocumentNumber => doc.number = ch.new.clone(),
                Field::Revision => doc.revision = ch.new.clone(),
                Field::State => doc.state = ch.new.clone(),
                _ => return false,
            }
            true
        }
    }
}

/// The pages with a document number of the connector remember it as their foreign key of
/// the system `c.id`, so that an import finds a page renamed since by its number.
fn remember_documents(prj: &mut Project, c: &Connector, pages: &[usize]) {
    let links = prj.integration.links_of_pages(&prj.pages);
    let keys: Vec<(String, u64)> =
        pages.iter().filter_map(|&i| Some((links.get(i).copied().flatten()?.number.trim().to_string(), prj.pages.get(i)?.id))).filter(|(n, _)| !n.is_empty()).collect();
    for (number, page) in keys {
        if let Some(old) = prj.foreign_keys.foreign(c.id, page).map(str::to_string).filter(|o| *o != number) {
            prj.foreign_keys.put(c.id, &old, None);
        }
        prj.foreign_keys.put(c.id, &number, Some(page));
    }
}

/// What an import would change as the rows of a proposal (`interchange`): one row per
/// object with its changed fields, conflicts marked, and a row for each record that
/// matches nothing in the project. Applied by [`apply`].
pub fn proposal(c: &Connector, preview: &Preview) -> Proposal {
    let kind = |t: Target| match t {
        Target::Part => Kind::Part,
        Target::Device => Kind::Device,
        Target::Placement => Kind::Placement,
        Target::Wire => Kind::Wire,
        Target::Document => Kind::Document,
        Target::Project => Kind::Project,
    };
    let mut out = Proposal { system: c.id.to_string(), ..Default::default() };
    for ch in &preview.changes {
        let change = FieldChange { field: ch.field.code().to_string(), old: ch.old.clone(), new: ch.new.clone(), conflict: ch.conflict };
        match out.rows.iter_mut().find(|r| r.kind == kind(ch.target) && r.key == ch.key) {
            Some(r) => r.changes.push(change),
            None => out.rows.push(Row { kind: kind(ch.target), key: ch.key.clone(), foreign: String::new(), action: Action::Change, object: None, matched: Some(Matched::Key), changes: vec![change], reason: String::new(), records_key: false }),
        }
    }
    for key in &preview.unmatched {
        out.rows.push(Row { kind: kind(c.target), key: key.clone(), foreign: String::new(), action: Action::Ambiguous, object: None, matched: None, changes: Vec::new(), reason: tr("Matches nothing in the project").to_string(), records_key: false });
    }
    out
}

/// Applies the changes of an import (conflicts only with `overwrite`), logs the
/// import and returns the number of changed values. The pages of the documents it
/// changes remember their document number as foreign key of the connector.
pub fn apply(prj: &mut Project, an: &Analysis, c: &Connector, changes: &[Change], overwrite: bool, date: &str) -> usize {
    let mut n = 0;
    let mut conflicts = 0;
    let mut pages = Vec::new();
    for ch in changes {
        if ch.conflict && !overwrite {
            conflicts += 1;
            continue;
        }
        if set(prj, an, ch) {
            n += 1;
            if ch.target == Target::Document {
                if let Ok(Some(i)) = crate::structure::find_page(prj, &ch.key) {
                    pages.push(i);
                }
            }
            // The applied value is the common state of both systems now.
            if let Some(b) = prj.integration.baseline.get_mut(c.id) {
                b.insert(baseline_key(ch.target, &ch.key, ch.field), ch.new.clone());
            }
        }
    }
    remember_documents(prj, c, &pages);
    record(&mut prj.integration, SyncEntry { date: date.to_string(), connector: c.id.to_string(), direction: Direction::Import, count: n, conflicts });
    n
}

/// Lifecycle states of parts that should not be used any more.
pub fn blocked_state(state: &str) -> bool {
    matches!(normalize(state).as_str(), "obsolete" | "discontinued" | "blocked" | "phaseout" | "eol" | "endoflife" | "inactive" | "superseded" | "abgekuendigt" | "gesperrt" | "auslauf")
}

/// Project check: devices using parts that the PLM / ERP system marks as obsolete or
/// blocked.
pub fn problems(prj: &Project) -> Vec<Issue> {
    let mut out = Vec::new();
    for (number, link) in prj.integration.items.iter().filter(|(_, l)| blocked_state(&l.lifecycle)) {
        let devices: Vec<&str> = prj.devices.iter().filter(|(_, d)| d.parts.iter().any(|r| &r.number == number)).map(|(t, _)| t.as_str()).collect();
        if devices.is_empty() {
            continue;
        }
        out.push(crate::issue!(Severity::Warning, None, "Part {} is {} in the PLM system (used by {})", number, link.lifecycle, devices.join(", ")));
    }
    // Links of older files by page name that belong to no page.
    for (name, _, why) in prj.integration.unplaced_links(&prj.pages) {
        let full: Vec<String> = prj.pages.iter().filter(|p| p.name == name).map(crate::structure::page_full_name).collect();
        out.push(match why {
            Unplaced::NoPage => crate::issue!(Severity::Warning, None, "The PDM document link of page {} names no page", name),
            Unplaced::Replaced => crate::issue!(Severity::Warning, None, "Page {} has two PDM document links, the older one by its name is kept apart", full.join(", ")),
            Unplaced::SeveralPages => crate::issue!(Severity::Warning, None, "The PDM document link of page {} names several pages: {}", name, full.join(", ")),
        });
    }
    out
}

#[cfg(test)]
mod tests;
