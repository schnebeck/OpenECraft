//! Pages generated from a design specification (roadmap 6.9): the project data and a
//! list of loads, each with its tag, kind, starter and rated power ([`DesignSpec`]), become
//! a whole project: cover sheet, a supply page with the mains and the 24 V DC of the
//! control circuits, the pages of each load under its own function (`=M1`) and the
//! report pages. Motors are drawn by the motor starter templates and sized from the
//! power, their motor protection switch reports to a PLC input card (`=PLC-A1`); socket
//! outlets and lighting are 230 V circuits; 24 V valves are switched by a PLC output card
//! (`=PLC-A2`). The specification is JSON or a sheet (CSV, Excel: [`DesignSpec::from_rows`]).
//! A person or an agent writes it; the project it yields passes the checks.

use crate::model::*;
use crate::sample::{add_page, number_wires, Pg};
use crate::structure::{Aspect, Dt};
use openecraft_i18n::{tr, tr_fmt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How a motor is started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Starter {
    #[default]
    DirectOnLine,
    StarDelta,
    Reversing,
}

impl Starter {
    /// The built-in project template that draws it.
    pub fn template(self) -> &'static str {
        match self {
            Starter::DirectOnLine => "Motor starter direct on line",
            Starter::StarDelta => "Motor starter star-delta",
            Starter::Reversing => "Motor starter reversing",
        }
    }
}

/// What a load is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadKind {
    /// A three-phase motor with its starter.
    #[default]
    Motor,
    /// A 230 V socket outlet circuit.
    Outlet,
    /// A 230 V lighting circuit.
    Lighting,
    /// A 24 V DC solenoid valve, switched by the PLC.
    Valve,
}

/// A load of the specification.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Load {
    /// The function its pages and devices get (`M1` → `=M1-Q1`): letters and digits.
    pub tag: String,
    /// What it drives; empty: the tag.
    pub description: String,
    pub kind: LoadKind,
    /// How a motor is started.
    pub starter: Starter,
    /// Rated power of a motor, kW (up to [`MAX_KW`]).
    pub power_kw: f32,
}

/// A design specification.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DesignSpec {
    pub name: String,
    pub description: String,
    pub company: String,
    /// Date of the project (`2026-12-19`).
    pub date: String,
    pub loads: Vec<Load>,
}

/// The largest motor the starter templates size parts for, kW.
pub const MAX_KW: f32 = 15.0;

/// The function of the supply page.
const SUPPLY: &str = "SUP";

/// The function of the PLC cards.
const PLC: &str = "PLC";

/// Points of a PLC card ([`GEN.PLC-DI16`, `GEN.PLC-DO16`]).
const CARD_POINTS: usize = 16;

/// The sample specification of the tests and the documentation.
pub const SAMPLE: &str = include_str!("design_spec/sample.json");

/// The sample as a sheet (`;` separated): the same project as [`SAMPLE`].
pub const SAMPLE_SHEET: &str = include_str!("design_spec/sample.csv");

impl DesignSpec {
    pub fn from_json(text: &str) -> Result<DesignSpec, String> {
        serde_json::from_str(text).map_err(|e| tr_fmt!("Not a valid design specification: {}", e))
    }

    /// The specification of a sheet: rows `name`, `description`, `company`, `date` with
    /// their value, then a header row starting with `tag` (columns `tag`, `description`,
    /// `kind`, `starter`, `power_kw`) and one load per row.
    pub fn from_rows(rows: &[Vec<String>]) -> Result<DesignSpec, String> {
        let mut spec = DesignSpec::default();
        let mut header: Option<Vec<String>> = None;
        for row in rows {
            // Empty rows: the gaps of a workbook, formatted rows below the last load.
            if row.iter().all(|c| c.trim().is_empty()) {
                continue;
            }
            let cell = |i: usize| row.get(i).map(|c| c.trim()).unwrap_or_default();
            let Some(columns) = &header else {
                match cell(0).to_ascii_lowercase().as_str() {
                    "name" => spec.name = cell(1).into(),
                    "description" => spec.description = cell(1).into(),
                    "company" => spec.company = cell(1).into(),
                    "date" => spec.date = cell(1).into(),
                    "tag" => header = Some(row.iter().map(|c| c.trim().to_ascii_lowercase()).collect()),
                    "" => {}
                    other => return Err(tr_fmt!("Not a valid design specification: {}", tr_fmt!("unknown row {}", other))),
                }
                continue;
            };
            let mut load = serde_json::Map::new();
            for (i, column) in columns.iter().enumerate().filter(|(i, c)| !c.is_empty() && !cell(*i).is_empty()) {
                let v = cell(i);
                let value = if column == "power_kw" { serde_json::json!(v.replace(',', ".").parse::<f64>().map_err(|_| tr_fmt!("Load {}: power {} kW is not above 0 and up to {} kW", cell(0), v, MAX_KW))?) } else { serde_json::json!(v) };
                load.insert(column.clone(), value);
            }
            spec.loads.push(serde_json::from_value(load.into()).map_err(|e| tr_fmt!("Not a valid design specification: {}", e))?);
        }
        Ok(spec)
    }

    /// The specification of a file: JSON, an Excel workbook (its first sheet) or CSV.
    pub fn from_file(bytes: &[u8]) -> Result<DesignSpec, String> {
        if bytes.starts_with(b"PK") {
            let rows = crate::xlsx::read(bytes)?.into_iter().next().map(|(_, rows)| rows).unwrap_or_default();
            return DesignSpec::from_rows(&rows);
        }
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim_start_matches('\u{feff}');
        if text.trim_start().starts_with('{') {
            DesignSpec::from_json(text)
        } else {
            DesignSpec::from_rows(&crate::xlsx::rows_of_csv(text))
        }
    }

    /// The mistakes of the specification, one message each.
    pub fn problems(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.loads.is_empty() {
            v.push(tr("The specification has no loads").to_string());
        }
        let mut seen = BTreeSet::new();
        for l in &self.loads {
            if l.tag.is_empty() || !l.tag.chars().all(|c| c.is_ascii_alphanumeric()) || [SUPPLY, PLC].iter().any(|t| l.tag.eq_ignore_ascii_case(t)) {
                v.push(tr_fmt!("Load tag '{}': letters and digits, not SUP or PLC", l.tag));
            } else if !seen.insert(l.tag.to_ascii_uppercase()) {
                v.push(tr_fmt!("Load tag {} is used twice", l.tag));
            }
            if l.kind == LoadKind::Motor && !(l.power_kw > 0.0 && l.power_kw <= MAX_KW) {
                v.push(tr_fmt!("Load {}: power {} kW is not above 0 and up to {} kW", l.tag, l.power_kw, MAX_KW));
            }
        }
        v
    }
}

/// The project the specification yields; fails with its mistakes.
pub fn build(spec: &DesignSpec) -> Result<Project, String> {
    let problems = spec.problems();
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let mut prj = Project { pages: Vec::new(), ..Default::default() };
    prj.info = ProjectInfo {
        name: spec.name.clone(),
        description: spec.description.clone(),
        company: spec.company.clone(),
        date: spec.date.clone(),
        revision: "A".into(),
        ..Default::default()
    };
    prj.apply_preset(crate::potentials::Preset::Iec60204);
    prj.wire_colors = true;
    // The supply page is the source of the mains and the 24 V: each load page refers to it
    // alone, so its cross references stay short however many loads there are.
    prj.xref.interruptions = InterruptionMode::Star;
    prj.structures.define(Aspect::Function, SUPPLY, tr("Supply"));
    add_page(&mut prj, "1", tr("Cover sheet"), PageKind::Cover);
    supply(&mut prj);
    let (mut inputs, mut outputs, mut circuits) = (0, 0, 0);
    for l in &spec.loads {
        let description = if l.description.trim().is_empty() { l.tag.clone() } else { l.description.clone() };
        prj.structures.define(Aspect::Function, &l.tag, &description);
        match l.kind {
            LoadKind::Motor => {
                feeder(&mut prj, l, &description)?;
                ready_input(&mut prj, inputs, &description);
                inputs += 1;
            }
            LoadKind::Outlet | LoadKind::Lighting => {
                circuit(&mut prj, l, &description, circuits);
                circuits += 1;
            }
            LoadKind::Valve => {
                valve(&mut prj, l, &description, outputs);
                outputs += 1;
            }
        }
    }
    if inputs + outputs > 0 {
        prj.structures.define(Aspect::Function, PLC, tr("PLC"));
        let cards = |n: usize, first: usize, part: &'static str| (0..n.div_ceil(CARD_POINTS)).map(move |c| (card(first, c * CARD_POINTS), part));
        let all: Vec<(String, &str)> = cards(inputs, 1, "GEN.PLC-DI16").chain(cards(outputs, 2, "GEN.PLC-DO16")).collect();
        add_devices(&mut prj, &all.iter().map(|(t, p)| (t.as_str(), *p)).collect::<Vec<_>>());
    }
    for k in [ReportKind::TerminalDiagram, ReportKind::DeviceList, ReportKind::BillOfMaterials] {
        let name = (prj.pages.len() + 1).to_string();
        add_page(&mut prj, &name, k.title(), PageKind::Report(k.into()));
    }
    number_wires(&mut prj);
    Ok(prj)
}

/// Mains rails out to the feeders and the 24 V DC of their control circuits.
fn supply(prj: &mut Project) {
    let page = add_page(prj, "2", tr("Supply"), PageKind::Schematic);
    prj.pages[page].function = SUPPLY.into();
    let mut g = Pg { prj, page };
    for ((y, key), name) in [(24.0, "pot_l1"), (32.0, "pot_l2"), (40.0, "pot_l3"), (48.0, "pot_n"), (56.0, "pot_pe")].into_iter().zip(["L1", "L2", "L3", "N", "PE"]) {
        g.sym(key, 20.0, y, 3, "", "", "").w(24.0, y, 400.0, y).sym("intr", 400.0, y, 3, "", name, "");
    }
    g.sym("cb1", 60.0, 80.0, 0, "-F1", "", "").w(60.0, 24.0, 60.0, 76.0).w(60.0, 84.0, 60.0, 92.0);
    g.sym("psu", 60.0, 96.0, 0, "-T1", "", "24 V DC");
    g.w(68.0, 48.0, 68.0, 92.0).w(76.0, 56.0, 76.0, 92.0);
    g.path(&[(60.0, 112.0), (60.0, 128.0)]).sym("intr", 60.0, 128.0, 0, "", "+24V", "");
    g.path(&[(68.0, 112.0), (68.0, 120.0), (84.0, 120.0), (84.0, 128.0)]).sym("intr", 84.0, 128.0, 0, "", "0V", "");
    // Their cross references, to a page of each load, run down below them: beside each other
    // they would run into the next point.
    let n = g.prj.pages[page].symbols.len();
    for s in &mut g.prj.pages[page].symbols[n - 2..] {
        s.xref_place = Some(TextPlace { offset: crate::geom::p(2.5, 7.0), anchor: crate::symbols::Anchor::Left, angle: 270.0 });
    }
    g.text(160.0, 100.0, &tr_fmt!("Supply {} V / 50 Hz, TN-S", 400), 3.0);
    add_devices(prj, &[("=SUP-F1", "GEN.MCB-1P-C6"), ("=SUP-T1", "GEN.PS-24DC-5A")]);
}

/// Device data with one part each, copied into the project from the built-in catalog.
fn add_devices(prj: &mut Project, devices: &[(&str, &str)]) {
    let db = crate::parts::PartsDb::default();
    for (tag, part) in devices {
        crate::parts::ensure_in_project(prj, &db, part);
        prj.devices.insert(tag.to_string(), DeviceData { parts: vec![PartRef { number: part.to_string(), ..Default::default() }], ..Default::default() });
    }
}

/// The PLC card of point `n` (from 0): inputs on the odd cards (`=PLC-A1`, `-A3`), outputs
/// on the even ones (`=PLC-A2`, `-A4`).
fn card(first: usize, n: usize) -> String {
    format!("={PLC}-A{}", first + 2 * (n / CARD_POINTS))
}

/// The address of point `n` of the inputs or outputs (`I0.0`, `Q1.7`).
fn address(prefix: char, n: usize) -> String {
    format!("{prefix}{}.{}", n / 8, n % 8)
}

/// A new schematic page of the function `tag` after the others.
fn load_page(prj: &mut Project, tag: &str, description: &str) -> usize {
    let name = (prj.pages.len() + 1).to_string();
    let page = add_page(prj, &name, description, PageKind::Schematic);
    prj.pages[page].function = tag.into();
    page
}

/// The motor protection switch of the motor just copied in reports to PLC input `n`
/// (its free contact 13-14, beside the control circuit on its last page).
fn ready_input(prj: &mut Project, n: usize, description: &str) {
    let page = prj.pages.len() - 1;
    let x = 370.0;
    let mut g = Pg { prj, page };
    g.sym("no", x, 100.0, 0, "-Q1", "", "").pins(&["13", "14"]).w(x, 24.0, x, 96.0).w(x, 104.0, x, 152.0);
    g.sym("plc_in", x, 156.0, 0, &card(1, n), &address('I', n), &tr_fmt!("{} ready", description));
}

/// A socket outlet or lighting circuit of 230 V: circuit breaker -F1 on the `n`th phase
/// (L1, L2, L3 in turn) and the socket outlet -X1 or the luminaire -E1.
fn circuit(prj: &mut Project, l: &Load, description: &str, n: usize) {
    let outlet = l.kind == LoadKind::Outlet;
    let title = if outlet { tr_fmt!("Socket outlets {}", description) } else { tr_fmt!("Lighting {}", description) };
    let page = load_page(prj, &l.tag, &title);
    let phase = n % 3;
    let mut g = Pg { prj, page };
    for (y, name) in [(24.0 + 8.0 * phase as f32, ["L1", "L2", "L3"][phase]), (48.0, "N"), (56.0, "PE")] {
        g.sym("intr", 20.0, y, 1, "", name, "").w(20.0, y, 400.0, y);
    }
    let (key, tag) = if outlet { ("socket", "-X1") } else { ("luminaire", "-E1") };
    g.sym("cb1", 60.0, 80.0, 0, "-F1", "", description).w(60.0, 24.0 + 8.0 * phase as f32, 60.0, 76.0).w(60.0, 84.0, 60.0, 180.0);
    g.sym(key, 60.0, 184.0, 0, tag, "", description);
    g.w(68.0, 48.0, 68.0, 180.0).w(76.0, 56.0, 76.0, 180.0);
    // Behind a B16 breaker 2.5 mm², behind a B10 1.5 mm²; black like the other power circuits.
    let mm2 = if outlet { "2.5 mm²" } else { "1.5 mm²" };
    for w in g.prj.pages[page].wires.iter_mut().filter(|w| w.a.x == 60.0 && w.a.y == 84.0) {
        w.color = "BK".into();
        w.cross_section = mm2.into();
    }
    let f = |t: &str| format!("={}{t}", l.tag);
    let parts = if outlet { [(f("-F1"), "GEN.MCB-1P-B16"), (f("-X1"), "GEN.SOCKET-F-UP")] } else { [(f("-F1"), "GEN.MCB-1P-B10"), (f("-E1"), "GEN.LAMP-CEILING-LED")] };
    add_devices(prj, &parts.iter().map(|(t, p)| (t.as_str(), *p)).collect::<Vec<_>>());
}

/// A 24 V DC solenoid valve -Y1 switched by PLC output `n`.
fn valve(prj: &mut Project, l: &Load, description: &str, n: usize) {
    let page = load_page(prj, &l.tag, &tr_fmt!("Valve {}", description));
    let mut g = Pg { prj, page };
    g.sym("intr", 20.0, 236.0, 1, "", "0V", "").w(20.0, 236.0, 400.0, 236.0);
    g.sym("plc_out", 60.0, 120.0, 0, &card(2, n), &address('Q', n), description).w(60.0, 124.0, 60.0, 156.0);
    g.sym("valve", 60.0, 160.0, 0, "-Y1", "", description).w(60.0, 164.0, 60.0, 236.0);
    let tag = format!("={}-Y1", l.tag);
    add_devices(prj, &[(tag.as_str(), "GEN.SV-24DC")]);
}

/// The power and control pages of a load, drawn by its starter template under the
/// function of its tag.
fn feeder(prj: &mut Project, l: &Load, description: &str) -> Result<(), String> {
    let template = crate::project_templates::starter_feeder(l.starter.template()).ok_or_else(|| tr_fmt!("No template {}", l.starter.template()))?;
    let given = BTreeMap::from([("MOTOR".to_string(), description.to_string()), ("POWER_KW".to_string(), l.power_kw.to_string()), ("REPORTS".to_string(), "no".to_string())]);
    let mut one = crate::project_templates::instantiate(&template, "", "", &given)?;
    let structure = Dt::parse_structure(&format!("={}", l.tag));
    let pages: Vec<usize> = (0..one.pages.len()).filter(|&i| one.pages[i].kind == PageKind::Schematic).collect();
    for &i in &pages {
        crate::ops::set_page_structure(&mut one, i, &structure, true);
    }
    let at = prj.pages.len();
    crate::transfer::copy_pages_at(&one, &pages, prj, at, Some(crate::transfer::Folders::default()))?;
    Ok(())
}

#[cfg(test)]
mod tests;
