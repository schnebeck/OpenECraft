//! EPLAN parts XML (the parts management export of EPLAN Platform: `<part>` elements
//! with `P_ARTICLE_*` attributes, optionally with `<variant>` children): read into
//! parts and written for EPLAN. Multi-language texts (`de_DE@Schütz;en_US@Contactor;`)
//! take the English text, otherwise German, otherwise the first one. Product groups
//! are mapped by their exchange numbers ([`crate::productgroups`]).
//!
//! Function templates (`<functiontemplate>`), connection point definitions
//! (`<terminal>`) and drilling patterns (`<construction>`) are read as well, also from
//! separate files as in EPLAN Data Portal archives ([`from_eplan_documents`]).
//! Connection points on a plug (`terminalNr` / `devicetag` `X10`) are named
//! `X10.1`, so that the designations of a part stay unique; they keep the wires their
//! clamps take. Drilling patterns give the mounting holes (through or tapped) and the
//! cutout of the part; of the further patterns a part lists (`constructionPosition`
//! with a name), the first of cutouts only is its front cutout (the opening in the door
//! in front of it on the mounting plate), the others are kept as its other drilling
//! patterns. Rail data or texts naming a rail give its mounting on a rail.
//!
//! Accessory positions (`<accessoryposition>`, also of accessory lists) give the accessories,
//! required ones too; assembly and module positions (`<assemblyposition>`, `<moduleposition>`)
//! give the components. [`to_eplan_xml`] writes the accessory and assembly positions and the
//! further variants of a part, so that the parts read back as they were.

use crate::productgroups::{self, Classification};
use crate::xml::{self, Element};
use crate::{Component, ConnectionPoint, Cutout, DrillingPattern, Exit, FnKind, FunctionTemplate, LinkKind, Part, PartLink, PlacedCutout};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

/// The text looks like an EPLAN parts XML file.
pub fn is_eplan_xml(text: &str) -> bool {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    t.starts_with('<') && t.contains("P_ARTICLE_PARTNR")
}

/// `de_DE`, `en_US`, `??_??`: the code of an entry of a multi-language value.
fn is_language(code: &str) -> bool {
    let b = code.as_bytes();
    b.len() == 5 && b[2] == b'_' && [b[0], b[1], b[3], b[4]].iter().all(|c| c.is_ascii_alphabetic() || *c == b'?')
}

/// The entries of a multi-language value (`de_DE@Eingang;en_US@Input;`): the language code
/// of each (`??_??` for the language neutral text) and its text, trimmed and without the
/// `{{…}}` around it. A `//` before a code is skipped. A `;` ends an entry only before the
/// next language code: texts may contain it. Empty when the value has no language code.
pub fn language_entries(value: &str) -> Vec<(String, String)> {
    if !value.contains('@') {
        return Vec::new();
    }
    let mut segments: Vec<&str> = value.split(';').collect();
    if segments.last().is_some_and(|s| s.trim().is_empty()) {
        segments.pop();
    }
    let mut raw: Vec<(&str, String)> = Vec::new();
    for seg in segments {
        match seg.trim_start().trim_start_matches('/').split_once('@').filter(|(l, _)| is_language(l.trim())) {
            Some((l, t)) => raw.push((l.trim(), t.to_string())),
            None => {
                if let Some((_, t)) = raw.last_mut() {
                    t.push(';');
                    t.push_str(seg);
                }
            }
        }
    }
    raw.iter()
        .map(|(l, t)| (l.to_string(), t.trim()))
        .map(|(l, t)| (l, t.strip_prefix("{{").and_then(|t| t.strip_suffix("}}")).unwrap_or(t).to_string()))
        .collect()
}

/// The text of a multi-language value in the preferred language. Language neutral
/// texts (`??_??@{{LOGO!}};//??_??@LOGO!;`) come after English and German.
pub fn language_text(value: &str) -> String {
    let entries: Vec<(String, String)> = language_entries(value).into_iter().filter(|(_, t)| !t.is_empty()).collect();
    for lang in ["en_US", "en_GB", "de_DE", "??_??"] {
        if let Some((_, t)) = entries.iter().find(|(l, _)| l.eq_ignore_ascii_case(lang)) {
            return t.clone();
        }
    }
    entries.first().map(|(_, t)| t.clone()).unwrap_or_else(|| value.trim().to_string())
}

fn attr<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    el.attributes.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str()).filter(|v| !v.trim().is_empty())
}

/// A number written by EPLAN (`45`, `45.5`, `45,5`); 0 if there is none or it is no finite number (`NaN`, `inf`).
fn num(v: Option<&str>) -> f32 {
    v.map(|s| s.trim().replace(',', ".")).and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0)
}

/// Designation of a connection point, with its plug if it has one (`X10.1`).
fn pin_name(plug: Option<&str>, name: &str) -> String {
    match plug.map(str::trim).filter(|p| !p.is_empty()) {
        Some(plug) => format!("{plug}.{}", name.trim()),
        None => name.trim().to_string(),
    }
}

/// Function of an EPLAN function definition (category / group / id). PLC connection
/// points (category 300, group 1): 2 digital input, 3 digital output, 4 analog input,
/// 5 analog output; the multi-function ones (6) by their name (`I1`, `Q2`, `AI1`).
fn function_kind(category: u32, group: u32, id: u32, description: &str) -> FnKind {
    match (category, group, id) {
        (300, 1, 2) => FnKind::PlcInput,
        (300, 1, 3) => FnKind::PlcOutput,
        (300, 1, 4) => FnKind::PlcAnalogInput,
        (300, 1, 5) => FnKind::PlcAnalogOutput,
        (300, 1, 6) => {
            let d = description.trim().to_uppercase();
            let numbered = |prefix: &str| d.strip_prefix(prefix).and_then(|r| r.chars().next()).is_some_and(|c| c.is_ascii_digit());
            if numbered("AI") || numbered("AE") {
                FnKind::PlcAnalogInput
            } else if numbered("AO") || numbered("AA") {
                FnKind::PlcAnalogOutput
            } else if numbered("I") || numbered("DI") || numbered("E") {
                FnKind::PlcInput
            } else if numbered("Q") || numbered("DO") || numbered("A") {
                FnKind::PlcOutput
            } else {
                FnKind::Generic
            }
        }
        _ => FnKind::Generic,
    }
}

/// The EPLAN product subgroup of circuit breakers.
const CIRCUIT_BREAKER: u16 = 194;

/// The contacts of a circuit breaker given as one function without a kind, an input and
/// an output each (`N1 N2 1 2 3 4 5 6`), or as such a function for each pole (`1 2`,
/// `3 4`, `5 6`), become a breaker of as many poles: inputs, then outputs. A number
/// written twice where its pair asks for the odd one before it (`1 2 2 4` for `1 2 3 4`)
/// is corrected; other data is left as it is.
fn breaker(functions: &mut Vec<FunctionTemplate>) {
    let poles = functions.len() > 1 && functions.len() <= 4 && functions.iter().all(|f| f.kind == FnKind::Generic && f.pin_list().len() == 2);
    if poles {
        let pins = functions.iter().map(|f| f.pins.trim()).collect::<Vec<_>>().join(" ");
        functions.truncate(1);
        functions[0].pins = pins;
    }
    let [f] = functions.as_mut_slice() else { return };
    let mut pins = f.pin_list();
    if f.kind != FnKind::Generic || pins.is_empty() || pins.len() > 8 || pins.len() % 2 != 0 {
        return;
    }
    for i in (0..pins.len()).step_by(2) {
        let twice = pins.iter().filter(|p| **p == pins[i]).count() > 1;
        if let Some(before) = pins[i + 1].parse::<u32>().ok().filter(|n| twice && n % 2 == 0).and_then(|n| n.checked_sub(1)).map(|n| n.to_string()) {
            if !pins.contains(&before) {
                pins[i] = before;
            }
        }
    }
    if (1..pins.len()).any(|i| pins[..i].contains(&pins[i])) {
        return;
    }
    f.kind = match pins.len() / 2 {
        1 => FnKind::Breaker1,
        2 => FnKind::Breaker2,
        3 => FnKind::Breaker3,
        _ => FnKind::Breaker4,
    };
    let (inputs, outputs): (Vec<_>, Vec<_>) = pins.chunks(2).map(|pair| (pair[0].as_str(), pair[1].as_str())).unzip();
    f.pins = [inputs, outputs].concat().join(" ");
}

/// A function template with a connection point; main functions without one (PLC box,
/// black box) are left out.
fn function_template(el: &Element) -> Option<FunctionTemplate> {
    let designation = attr(el, "connectionDesignation")?;
    let description = attr(el, "connectiondescription").map(language_text).unwrap_or_default();
    let n = |name: &str| num(attr(el, name)) as u32;
    let kind = function_kind(n("functiondefcategory"), n("functiondefgroup"), n("functiondefid"), &description);
    // Several connection points are one designation per line, all of the same plug.
    let plug = attr(el, "terminalNr");
    let pins: Vec<String> = designation.split_whitespace().map(|name| pin_name(plug, name)).collect();
    Some(FunctionTemplate { kind, pins: pins.join(" "), description })
}

/// Cross-section in mm² of an AWG size (0 for 1/0, -1 for 2/0, …), rounded to 0.01 mm².
pub fn awg_mm2(awg: f32) -> f32 {
    let d = 0.127 * 92f32.powf((36.0 - awg) / 39.0);
    (std::f32::consts::FRAC_PI_4 * d * d * 100.0).round() / 100.0
}

/// Connection points of a `<terminal>` definition in EPLAN coordinates (y up from the
/// lower edge) with the direction of their wires; the points carry their name and the
/// wires the clamp takes (cross-sections in mm², otherwise converted from AWG).
fn terminal_points(el: &Element) -> Vec<([f32; 3], [f32; 3], ConnectionPoint)> {
    el.all("terminalPosition")
        .filter_map(|t| {
            let name = attr(t, "name")?;
            let v = |a: &str| num(attr(t, a));
            let mm2 = |metric: &str, awg: &str| match (v(metric), v(awg)) {
                (m, _) if m > 0.0 => m,
                (_, a) if a > 0.0 => awg_mm2(a),
                _ => 0.0,
            };
            let point = ConnectionPoint {
                pin: pin_name(attr(t, "devicetag"), name),
                min_cross_section: mm2("mincrosssection", "mincrosssectionawg"),
                max_cross_section: mm2("maxcrosssection", "maxcrosssectionawg"),
                max_wires: v("maxwirecount").max(0.0) as u32,
                ..Default::default()
            };
            Some(([v("xpos"), v("ypos"), v("zpos")], [v("xdir"), v("ydir"), v("zdir")], point))
        })
        .collect()
}

/// The connection points in the part's front view (y down from the upper edge).
fn connection_points(points: &[([f32; 3], [f32; 3], ConnectionPoint)], height: f32) -> Vec<ConnectionPoint> {
    points
        .iter()
        .map(|(p, d, point)| {
            let exit = match d {
                [_, y, _] if *y > 0.5 => Exit::Up,
                [_, y, _] if *y < -0.5 => Exit::Down,
                [x, _, _] if *x < -0.5 => Exit::Left,
                [x, _, _] if *x > 0.5 => Exit::Right,
                [_, _, z] if z.abs() > 0.5 => Exit::Front,
                _ if p[1] < height / 2.0 => Exit::Down,
                _ => Exit::Up,
            };
            ConnectionPoint { pos: [p[0], height - p[1], p[2]], exit, ..point.clone() }
        })
        .collect()
}

/// A position of a drilling pattern (`<drillingPosition>`), EPLAN coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drill {
    /// Through hole of this diameter (type 1).
    Hole([f32; 2], f32),
    /// Tapped hole of this nominal size (type 2: `M4`).
    Thread([f32; 2], f32),
    /// Opening for the device around its centre, turned by an angle (degrees,
    /// counter-clockwise): rectangular (type 3, height and width) or round (holes larger
    /// than a screw, as for command devices).
    Cutout([f32; 2], Cutout, f32),
}

/// Holes up to this diameter take screws (the clearance hole of M16 is 17.5 mm); larger
/// ones are openings for the device (command devices: 22.5 mm).
const MAX_SCREW_HOLE: f32 = 18.0;

/// The positions of a `<construction>` drilling pattern, and their records as they are
/// (kept with the part: what a subtype or the third dimension means is not known).
fn drill_holes(el: &Element) -> (Vec<Drill>, Vec<serde_json::Value>) {
    let positions: Vec<&Element> = el.all("drillingPosition").collect();
    let drills = positions
        .iter()
        .filter_map(|h| {
            let v = |a: &str| num(attr(h, a));
            let pos = [v("xpos"), v("ypos")];
            let (d1, d2) = (v("dimension1"), v("dimension2"));
            Some(match v("type") as u32 {
                2 => Drill::Thread(pos, d1),
                3 if d1 > 0.0 && d2 > 0.0 => Drill::Cutout(pos, Cutout::Rect { w: d2, h: d1 }, v("angle")),
                3 => return None,
                _ if d1 > MAX_SCREW_HOLE => Drill::Cutout(pos, Cutout::Round { d: d1 }, 0.0),
                _ => Drill::Hole(pos, d1),
            })
        })
        .collect();
    let records = positions.iter().map(|h| serde_json::Value::Object(h.attributes.iter().map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone()))).collect())).collect();
    (drills, records)
}

/// The name of a `constructionPosition`: the drilling pattern it places; an empty name
/// is no name (the part's own pattern).
fn position_name(c: &Element) -> Option<&str> {
    attr(c, "name").filter(|n| !n.trim().is_empty())
}

/// A drilling pattern placed on a part `width` × `height` with its offset (EPLAN
/// coordinates): its holes from the upper left corner, their size (the thread of tapped
/// ones, otherwise the diameter of the through holes) and its cutouts from the middle.
fn place_pattern(drills: &[Drill], offset: [f32; 2], width: f32, height: f32) -> (Vec<[f32; 2]>, Option<String>, Vec<PlacedCutout>) {
    let at = |p: &[f32; 2]| [p[0] + offset[0], height - (p[1] + offset[1])];
    let holes = drills.iter().filter_map(|h| match h { Drill::Hole(p, _) | Drill::Thread(p, _) => Some(at(p)), Drill::Cutout(..) => None }).collect();
    let thread = drills.iter().find_map(|h| match h { Drill::Thread(_, d) if *d > 0.0 => Some(format!("M{d}")), _ => None });
    let hole = drills.iter().find_map(|h| match h { Drill::Hole(_, d) if *d > 0.0 => Some(format!("Ø{d}")), _ => None });
    let cutouts = drills
        .iter()
        .filter_map(|h| match h {
            Drill::Cutout(p, shape, angle) => {
                let [x, y] = at(p);
                Some(PlacedCutout { shape: *shape, offset: [x - width / 2.0, y - height / 2.0], angle: *angle, radius: 0.0 })
            }
            _ => None,
        })
        .collect();
    (holes, thread.or(hole), cutouts)
}

/// Texts that say a part snaps onto a mounting rail.
const RAIL_WORDS: [&str; 9] = ["din rail", "din-rail", "top hat rail", "top-hat rail", "mounting rail", "rail mount", "hutschiene", "tragschiene", "en 60715"];

/// Rails by their names (in [`rail_text`]).
const RAIL_NAMES: [&str; 4] = ["ts35", "ts15", "ts32", "g32"];

/// A text in lower case with the names of rails written together: `ts 35` → `ts35`,
/// `35 x 15` → `35x15`, `g 32` → `g32`.
fn rail_text(text: &str) -> String {
    let chars: Vec<char> = text.to_lowercase().replace('×', "x").chars().collect();
    // `w` ends `out` as a word of its own.
    let ends = |out: &str, w: &str| out.ends_with(w) && !out[..out.len() - w.len()].chars().next_back().is_some_and(char::is_alphanumeric);
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_whitespace() {
            let next = chars[i + 1..].iter().find(|c| !c.is_whitespace()).copied();
            let join = match (out.chars().next_back(), next) {
                (Some(p), Some('x')) if p.is_ascii_digit() => true,
                (Some('x'), Some(n)) if n.is_ascii_digit() => out.chars().rev().nth(1).is_some_and(|c| c.is_ascii_digit()),
                (Some(_), Some(n)) if n.is_ascii_digit() => ends(&out, "ts") || ends(&out, "g"),
                _ => false,
            };
            if join {
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// `pattern` stands on its own in `text`: no letter or digit before it, no digit after.
fn standalone(text: &str, pattern: &str) -> bool {
    text.match_indices(pattern).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + pattern.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(|c| c.is_ascii_digit())
    })
}

/// The mounting of a part on a rail by EPLAN's rail data (snap height, centre offset)
/// or by its texts (description and others): `Mounting rail 35 mm`,
/// `Mounting rail 35 x 15 mm`, `Mounting rail 15 mm` or `Mounting rail G 32` by the rail
/// they name; `None` for parts that are not snapped onto a rail, and for rails, whose
/// description starts with one.
fn rail_mounting(snap_height: f32, center_offset: f32, description: &str, others: &[&str]) -> Option<String> {
    let lead = rail_text(description.trim());
    if RAIL_WORDS.iter().chain(&RAIL_NAMES).any(|w| lead.starts_with(w)) {
        return None;
    }
    let text = rail_text(&std::iter::once(description).chain(others.iter().copied()).collect::<Vec<_>>().join("\n"));
    let named = RAIL_WORDS.iter().any(|w| text.contains(w)) || RAIL_NAMES[..3].iter().any(|w| standalone(&text, w));
    if !named && snap_height <= 0.0 && center_offset == 0.0 {
        return None;
    }
    Some(if standalone(&text, "35x15") || text.contains("ts35x15") {
        "Mounting rail 35 x 15 mm".into()
    } else if standalone(&text, "ts15") || text.contains("15 mm rail") {
        "Mounting rail 15 mm".into()
    } else if standalone(&text, "ts32") || standalone(&text, "g32") {
        "Mounting rail G 32".into()
    } else {
        "Mounting rail 35 mm".into()
    })
}

fn part_of(el: &Element, variant: Option<&Element>) -> Option<Part> {
    // Values of the variant win over those of the part.
    let get = |name: &str| variant.and_then(|v| attr(v, name)).or_else(|| attr(el, name));
    let templates: Vec<&Element> = variant.into_iter().flat_map(|v| v.all("functiontemplate")).collect();
    let templates = if templates.is_empty() { el.all("functiontemplate").collect() } else { templates };
    part_from(&get, templates)
}

/// The fields a part of an EPLAN project export (`O117` record) carries: the parts XML
/// name and the number of its attribute in the `P11` element of the record.
const PROJECT_FIELDS: &[(&str, &str)] = &[
    ("P_ARTICLE_PARTNR", "P22001"),
    ("P_ARTICLE_TYPENR", "P22002"),
    ("P_ARTICLE_ORDERNR", "P22003"),
    ("P_ARTICLE_DESCR1", "P22004"),
    ("P_ARTICLE_DESCR2", "P22005"),
    ("P_ARTICLE_MANUFACTURER", "P22007"),
    ("P_ARTICLE_SUPPLIER", "P22008"),
    ("P_ARTICLE_NOTE", "P22009"),
    ("P_ARTICLE_HEIGHT", "P22012"),
    ("P_ARTICLE_WIDTH", "P22013"),
    ("P_ARTICLE_DEPTH", "P22014"),
    ("P_ARTICLE_PRODUCTSUBGROUP", "P22028"),
    ("P_ARTICLE_PRODUCTGROUP", "P22041"),
    ("P_ARTICLE_QUANTITYUNIT", "P22042"),
    ("P_ARTICLE_WEIGHT", "P22046"),
    ("P_ARTICLE_CERTIFICATE", "P22048"),
    ("P_ARTICLE_PRODUCTTOPGROUP", "P22138"),
    ("P_ARTICLE_GROUPSYMBOLMACRO", "P22145"),
    ("P_ARTICLE_EXTERNAL_DOCUMENT_1", "P22149"),
    ("P_ARTICLE_EXTERNAL_DOCUMENT_2", "P22150"),
    ("P_ARTICLE_EXTERNAL_DOCUMENT_3", "P22151"),
    ("P_ARTICLE_EXTERNAL_DOCUMENT_4", "P22235"),
    ("P_ARTICLE_EXTERNAL_DOCUMENT_5", "P22236"),
    ("P_ARTICLE_EXTERNAL_DOCUMENT_6", "P22237"),
    ("P_ARTICLE_SPACING_LEFT", "P22152"),
    ("P_ARTICLE_SPACING_RIGHT", "P22153"),
    ("P_ARTICLE_SPACING_ABOVE", "P22154"),
    ("P_ARTICLE_SPACING_BELOW", "P22155"),
    ("P_ARTICLE_SNAPHEIGHT", "P22211"),
    ("P_ARTICLE_MIDDLEOFFSET", "P22215"),
];

/// The values of the attributes `NAME_1`, `NAME_2` … of an element, in index order.
fn indexed(el: Option<&Element>, name: &str) -> Vec<String> {
    let attrs: &[(String, String)] = el.map(|e| e.attributes.as_slice()).unwrap_or_default();
    let mut found: Vec<(usize, String)> =
        attrs.iter().filter_map(|(k, v)| Some((k.strip_prefix(name)?.strip_prefix('_')?.parse::<usize>().ok()?, v.clone()))).collect();
    found.sort_by_key(|(i, _)| *i);
    found.into_iter().map(|(_, v)| v).collect()
}

/// One `S99x5` child of an `O117` record of an EPLAN project export as the
/// `functiontemplate` element the parts XML holds: `A1381`, `A1382` and `A1383` are
/// the function definition, the `P11` child of the record holds the connection point
/// (`P21000_n` its designations and `P21007_n` their descriptions, each joined in index
/// order as the parts XML joins them, `P20030` the plug of its points).
fn template_of_s99x5(s99: &Element) -> Element {
    let p11 = s99.child("P11");
    let mut attributes: Vec<(String, String)> = Vec::new();
    let mut add = |name: &str, value: Option<&str>| {
        if let Some(v) = value {
            attributes.push((name.into(), v.into()));
        }
    };
    for (name, from) in [("functiondefcategory", "A1381"), ("functiondefgroup", "A1382"), ("functiondefid", "A1383")] {
        add(name, attr(s99, from));
    }
    add("terminalNr", p11.and_then(|p| attr(p, "P20030")));
    let designations = indexed(p11, "P21000");
    match designations.first() {
        Some(_) => add("connectionDesignation", Some(&designations.join("\n"))),
        None => add("connectionDesignation", p11.and_then(|p| attr(p, "P21000"))),
    }
    let descriptions = indexed(p11, "P21007");
    if !descriptions.is_empty() {
        add("connectiondescription", Some(&descriptions.join("\n")));
    }
    Element { name: "functiontemplate".into(), attributes, ..Default::default() }
}

/// The function templates of one `O117` record of an EPLAN project export: every
/// `S99x5` child becomes a `functiontemplate` element ([`template_of_s99x5`]), in the
/// order of the record; empty when the record holds none.
pub fn function_templates_from_export(el: &Element) -> Vec<Element> {
    el.all("S99x5").map(template_of_s99x5).collect()
}

/// The part of the properties of one `O117` record of an EPLAN project export (its `P11`
/// attributes by their numbers, [`PROJECT_FIELDS`]) and its function templates
/// ([`function_templates_from_export`]); `None` when the record names no part number.
pub fn from_project_properties(props: &BTreeMap<String, String>, templates: &[Element]) -> Option<Part> {
    let get = |name: &str| {
        PROJECT_FIELDS.iter().find(|(n, _)| *n == name).and_then(|(_, number)| props.get(*number)).map(String::as_str)
    };
    part_from(&get, templates.iter().collect())
}

fn part_from<'a>(get: &dyn Fn(&str) -> Option<&'a str>, templates: Vec<&Element>) -> Option<Part> {
    let text = |name: &str| get(name).map(language_text).unwrap_or_default();
    let number = text("P_ARTICLE_PARTNR");
    if number.is_empty() {
        return None;
    }
    let mut part = Part { number, ..Default::default() };
    part.type_number = text("P_ARTICLE_TYPENR");
    part.eplan_macro = text("P_ARTICLE_GROUPSYMBOLMACRO");
    part.order_number = text("P_ARTICLE_ORDERNR");
    part.manufacturer = text("P_ARTICLE_MANUFACTURER");
    part.supplier = text("P_ARTICLE_SUPPLIER");
    part.description = text("P_ARTICLE_DESCR1");
    let more: Vec<String> = ["P_ARTICLE_DESCR2", "P_ARTICLE_DESCR3", "P_ARTICLE_NOTE"].iter().map(|n| text(n)).filter(|t| !t.is_empty()).collect();
    part.note = more.join("\n");
    part.identifier = text("P_ARTICLE_ERPNR");
    part.price = num(get("P_ARTICLE_SALESPRICE_1").or_else(|| get("P_ARTICLE_PURCHASEPRICE_1")));
    part.price_unit = num(get("P_ARTICLE_PRICEUNIT")).max(0.0) as u32;
    part.pack_quantity = num(get("P_ARTICLE_PACKAGINGQUANTITY")).max(0.0) as u32;
    part.quantity_unit = text("P_ARTICLE_QUANTITYUNIT");
    part.width = num(get("P_ARTICLE_WIDTH"));
    part.height = num(get("P_ARTICLE_HEIGHT"));
    part.depth = num(get("P_ARTICLE_DEPTH"));
    part.weight = num(get("P_ARTICLE_WEIGHT"));
    part.voltage = text("P_ARTICLE_VOLTAGE");
    part.current = text("P_ARTICLE_ELECTRICALCURRENT");
    part.power = text("P_ARTICLE_ELECTRICALPOWER");
    part.certificates = text("P_ARTICLE_CERTIFICATE");
    let ul = text("P_ARTICLE_CERTIFICATE_UL");
    if !ul.is_empty() && !part.certificates.contains(&ul) {
        part.certificates = [part.certificates.trim_end(), &format!("UL: {ul}")].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join("\n");
    }
    // A number is one of EPLAN's mounting sites, 0 none.
    part.mounting = text("P_ARTICLE_MOUNTINGSITE");
    part.mounting_data.rail.center_offset = num(get("P_ARTICLE_MIDDLEOFFSET"));
    part.mounting_data.rail.clip_on = num(get("P_ARTICLE_SNAPHEIGHT"));
    part.accessory = matches!(text("P_ARTICLE_ISACCESSORY").to_ascii_lowercase().as_str(), "1" | "true" | "yes");
    if part.mounting == "0" {
        part.mounting.clear();
    }
    let rail = part.mounting_data.rail;
    if part.mounting.is_empty() || part.mounting.to_lowercase().contains("rail") {
        if let Some(m) = rail_mounting(rail.clip_on, rail.center_offset, &part.description, &[&part.mounting, &part.note]) {
            part.mounting = m;
        }
    }
    let mut tech: Vec<String> = Vec::new();
    for (key, name) in [("P_ARTICLE_CHARACTERISTICS", ""), ("P_ARTICLE_TECHNICALCHARACTERISTIC", ""), ("P_ARTICLE_POWERLOSS", "Power loss"), ("P_ARTICLE_POWERDISSIPATION", "Power loss"), ("P_ARTICLE_COLOR", "Colour")] {
        let v = text(key);
        if !v.is_empty() && !tech.iter().any(|t| name == "Power loss" && t.starts_with("Power loss:")) {
            tech.push(if name.is_empty() { v } else { format!("{name}: {v}") });
        }
    }
    // An EAN is a GTIN too; some manufacturers give their own codes as EAN.
    let ident = text("P_ARTICLE_IDENTCODE");
    let gtin = match text("P_ARTICLE_IDENTTYPE").to_ascii_uppercase().as_str() {
        "GTIN" => !ident.is_empty(),
        "EAN" => matches!(ident.len(), 8 | 12 | 13 | 14) && ident.bytes().all(|b| b.is_ascii_digit()),
        _ => false,
    };
    if gtin {
        tech.push(format!("GTIN: {ident}"));
    }
    // The product series EPLAN groups the parts by.
    let series = text("P_ARTICLE_GROUPNUMBER");
    if !series.trim().is_empty() {
        tech.push(format!("{}: {}", crate::portal::SERIES, series.trim()));
    }
    part.tech_data = tech.join("\n");
    for l in (1..=MAX_DOCUMENTS).filter_map(|i| get(&format!("P_ARTICLE_EXTERNAL_DOCUMENT_{i}")).and_then(external_document)) {
        if l.kind == LinkKind::Datasheet && part.datasheet.is_empty() {
            part.datasheet = l.url;
        } else {
            part.add_link(l);
        }
    }
    let md = &mut part.mounting_data;
    md.clearance_top = num(get("P_ARTICLE_SPACING_ABOVE"));
    md.clearance_bottom = num(get("P_ARTICLE_SPACING_BELOW"));
    md.clearance_left = num(get("P_ARTICLE_SPACING_LEFT"));
    md.clearance_right = num(get("P_ARTICLE_SPACING_RIGHT"));
    md.clearance_front = num(get("P_ARTICLE_SPACING_FRONT"));
    part.functions = templates.into_iter().filter_map(function_template).collect();
    let c = Classification {
        top_group: num(get("P_ARTICLE_PRODUCTTOPGROUP")) as u16,
        group: num(get("P_ARTICLE_PRODUCTGROUP")) as u16,
        subgroup: num(get("P_ARTICLE_PRODUCTSUBGROUP")) as u16,
    };
    productgroups::apply(&mut part, c);
    if c.subgroup == CIRCUIT_BREAKER {
        breaker(&mut part.functions);
    }
    let texts = [part.description.clone(), part.note.clone()];
    crate::filter::complete_enclosure(&mut part, &[&texts[0], &texts[1]]);
    crate::tidy::part(&mut part);
    Some(part)
}

/// Most external documents of a part read and written.
const MAX_DOCUMENTS: usize = 20;

/// An external document of a part (`https://…&#10;en_US@@Datasheet;`): the first line
/// is its address, the rest its name in several languages. Only web addresses.
fn external_document(value: &str) -> Option<PartLink> {
    let (url, name) = value.split_once('\n').unwrap_or((value, ""));
    let url = url.trim();
    if !crate::api::is_web_link(url) || !url.starts_with("http") {
        return None;
    }
    let name = language_text(name);
    // The name may start with the language of the document (`en@@Datasheet`).
    let name = name.rsplit("@@").next().unwrap_or_default().trim_start_matches('@').trim();
    let kind = LinkKind::guess_named(url, name);
    let title = if name.eq_ignore_ascii_case(kind.title()) || name.eq_ignore_ascii_case(kind.key()) { "" } else { name };
    Some(PartLink::new(kind, url).titled(title))
}

/// The elements named `name` (the root or below, not inside one another).
fn collect<'a>(el: &'a Element, name: &str, out: &mut Vec<&'a Element>) {
    if el.name.eq_ignore_ascii_case(name) {
        out.push(el);
        return;
    }
    for c in &el.children {
        collect(c, name, out);
    }
}

/// The part number variant `variant` of part `partnr` gets when it has no number of its own: the
/// part's number for variant `1` (or none), `{partnr}-V{variant}` for a further one. EPLAN writes
/// the part number on the `<part>` only and tells its variants apart by `P_ARTICLE_VARIANT`; an
/// accessory names its part by both (`<accessoryposition partnr variant>`). The numbers of the parts
/// of an import are those of [`variant_numbers`].
pub fn variant_number(partnr: &str, variant: &str) -> String {
    match variant_id(variant).as_str() {
        "1" => partnr.to_string(),
        v => format!("{partnr}-V{v}"),
    }
}

/// A variant id as a reference compares it: none is variant `1`.
fn variant_id(variant: &str) -> String {
    match variant.trim() {
        "" => "1".to_string(),
        v => v.to_string(),
    }
}

/// The variant id (`P_ARTICLE_VARIANT`, otherwise the place counted from 1) and the part number of
/// each variant of a `<part>` element, in their order; one entry for a part without variants. A
/// variant with a `P_ARTICLE_PARTNR` of its own keeps it. Otherwise variant `1`, or the first variant
/// when none is `1`, gets the part's number, each other one `{partnr}-V{id}` ([`variant_number`]);
/// a number met before gets `-<place>` appended. The number is empty when there is none.
pub fn variant_numbers(el: &Element) -> Vec<(String, String)> {
    let partnr = attr(el, "P_ARTICLE_PARTNR").map(language_text).unwrap_or_default();
    let variants: Vec<&Element> = el.all("variant").collect();
    if variants.is_empty() {
        return vec![("1".to_string(), partnr)];
    }
    let own = |v: &Element| attr(v, "P_ARTICLE_PARTNR").map(language_text);
    let ids: Vec<String> = variants.iter().enumerate().map(|(i, v)| attr(v, "P_ARTICLE_VARIANT").map_or_else(|| (i + 1).to_string(), variant_id)).collect();
    let plain = variants.iter().zip(&ids).position(|(v, id)| own(v).is_none() && id == "1").or_else(|| variants.iter().position(|v| own(v).is_none()));
    let mut out: Vec<(String, String)> = Vec::new();
    for (i, (v, id)) in variants.iter().zip(ids).enumerate() {
        let mut number = match own(v) {
            Some(n) => n,
            None if partnr.is_empty() => String::new(),
            None if Some(i) == plain => partnr.clone(),
            None => format!("{partnr}-V{id}"),
        };
        let first = number.clone();
        let mut k = i + 1;
        while !number.is_empty() && out.iter().any(|(_, n)| *n == number) {
            number = format!("{first}-{k}");
            k += 1;
        }
        out.push((id, number));
    }
    out
}

/// A yes of an EPLAN Bool attribute.
fn flag(v: Option<&str>) -> bool {
    v.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
}

/// The children named `name`, in the order of their `pos`.
fn by_pos<'a>(el: &'a Element, name: &'a str) -> Vec<&'a Element> {
    let mut found: Vec<&Element> = el.all(name).collect();
    found.sort_by(|a, b| num(attr(a, "pos")).total_cmp(&num(attr(b, "pos"))));
    found
}

/// An accessory list (`<accessorylist>`): its accessories, and whether choosing it inserts them all
/// (`P_ARTICLEACCESSORYLIST_INSERT_COMPLETE`).
struct AccessoryList {
    complete: bool,
    /// Part number and variant of each accessory.
    parts: Vec<(String, String)>,
}

fn accessory_list(el: &Element) -> AccessoryList {
    let complete = flag(attr(el, "P_ARTICLEACCESSORYLIST_INSERT_COMPLETE").or_else(|| attr(el, "P_ARTICLE_ACCESSORYLIST_INSERT_COMPLETE")));
    let parts = by_pos(el, "accessorylistposition").into_iter().filter_map(|p| Some((attr(p, "partnr")?.trim().to_string(), attr(p, "variant").unwrap_or_default().to_string()))).collect();
    AccessoryList { complete, parts }
}

/// The part numbers of the variants of the parts of an import ([`variant_numbers`]) by part number
/// and variant id.
type Numbers = HashMap<(String, String), String>;

/// The number of variant `variant` of part `partnr`: the one it got in this import, otherwise
/// [`variant_number`] (a part of another catalog).
fn number_of(numbers: &Numbers, partnr: &str, variant: &str) -> String {
    numbers.get(&(partnr.to_string(), variant_id(variant))).cloned().unwrap_or_else(|| variant_number(partnr, variant))
}

/// The accessories of a part from its `<accessoryposition>`s (those of the variant, otherwise those
/// of the part), in their order: a `necessary` one is a required accessory too. A position naming
/// an accessory list of the documents gives the list's accessories, required when the position is
/// necessary and the list is inserted complete.
fn read_accessories(part: &mut Part, positions: &[&Element], lists: &HashMap<String, AccessoryList>, numbers: &Numbers) {
    for p in positions {
        let Some(name) = attr(p, "partnr").map(str::trim) else { continue };
        let necessary = flag(attr(p, "necessary"));
        let (numbers, required) = match lists.get(name) {
            Some(list) => (list.parts.iter().map(|(n, v)| number_of(numbers, n, v)).collect(), necessary && list.complete),
            None => (vec![number_of(numbers, name, attr(p, "variant").unwrap_or_default())], necessary),
        };
        for n in numbers {
            if required && !part.required_accessories.contains(&n) {
                part.required_accessories.push(n.clone());
            }
            if !part.accessories.contains(&n) {
                part.accessories.push(n);
            }
        }
    }
}

/// The components of a part from its `<assemblyposition>`s and `<moduleposition>`s (those of the
/// variant, otherwise those of the part), each in the order of its `pos`, with their `count`
/// (1 when it is missing). A part named twice gets the sum of its counts.
fn read_components(part: &mut Part, el: &Element, variant: Option<&Element>, numbers: &Numbers) {
    let positions = |e: &'_ Element| -> Vec<Component> {
        ["assemblyposition", "moduleposition"]
            .iter()
            .flat_map(|name| by_pos(e, name))
            .filter_map(|p| {
                let number = number_of(numbers, attr(p, "partnr")?.trim(), attr(p, "variant").unwrap_or_default());
                let count = num(attr(p, "count"));
                Some(Component { number, quantity: if count > 0.0 { count } else { 1.0 } })
            })
            .filter(|c| !c.number.is_empty())
            .collect()
    };
    let own = variant.map(positions).unwrap_or_default();
    for c in if own.is_empty() { positions(el) } else { own } {
        match part.components.iter_mut().find(|k| k.number == c.number) {
            Some(k) => k.quantity += c.quantity,
            None => part.components.push(c),
        }
    }
}

/// The parts of an EPLAN parts XML file. A part with several variants gives one whole part per
/// variant, numbered by [`variant_numbers`].
pub fn from_eplan_xml(text: &str) -> Result<Vec<Part>, String> {
    from_eplan_documents(&[text])
}

/// The parts of several EPLAN parts XML documents (parts, connection point
/// definitions, drilling patterns, accessory lists). Parts get the connection points and mounting
/// holes they refer to (`P_ARTICLE_REF_TERMINAL_NAME`, `P_ARTICLE_REF_CONSTRUCTION_NAME`) and
/// their accessories (`<accessoryposition>`, also by an accessory list).
pub fn from_eplan_documents(texts: &[&str]) -> Result<Vec<Part>, String> {
    let roots = texts.iter().map(|t| xml::parse(t.trim_start_matches('\u{feff}'))).collect::<Result<Vec<_>, _>>()?;
    let mut terminals = HashMap::new();
    let mut constructions = HashMap::new();
    let mut lists = HashMap::new();
    let mut parts = Vec::new();
    for root in &roots {
        let mut found = Vec::new();
        collect(root, "terminal", &mut found);
        for t in found {
            terminals.insert(attr(t, "P_PART_TERMINAL_NAME").unwrap_or_default().to_string(), terminal_points(t));
        }
        let mut found = Vec::new();
        collect(root, "construction", &mut found);
        for c in found {
            constructions.insert(attr(c, "P_PART_CONSTRUCTION_NAME").unwrap_or_default().to_string(), drill_holes(c));
        }
        let mut found = Vec::new();
        collect(root, "accessorylist", &mut found);
        for l in found {
            if let Some(name) = attr(l, "P_PART_ACCESSORYLIST_NAME") {
                lists.insert(name.trim().to_string(), accessory_list(l));
            }
        }
    }
    // The numbers of all variants first: an accessory may be a variant of a part read later.
    let mut elements = Vec::new();
    for root in &roots {
        collect(root, "part", &mut elements);
    }
    let mut numbers = Numbers::new();
    for el in &elements {
        let partnr = attr(el, "P_ARTICLE_PARTNR").map(language_text).unwrap_or_default();
        let assigned = variant_numbers(el);
        for (id, number) in &assigned {
            numbers.entry((partnr.clone(), id.clone())).or_insert_with(|| number.clone());
        }
        // A reference without a variant names the variant with the part's number.
        if let Some((_, number)) = assigned.iter().find(|(_, n)| *n == partnr) {
            numbers.entry((partnr.clone(), "1".to_string())).or_insert_with(|| number.clone());
        }
    }
    for el in elements {
        let variants: Vec<Option<&Element>> = el.all("variant").map(Some).collect();
        let variants = if variants.is_empty() { vec![None] } else { variants };
        let assigned = variant_numbers(el);
        let mut read: Vec<Part> = Vec::new();
        for (v, (_, number)) in variants.into_iter().zip(assigned) {
            let Some(mut part) = part_of(el, v) else { continue };
            if !number.is_empty() {
                part.number = number;
            }
            let own: Vec<&Element> = v.map(|v| by_pos(v, "accessoryposition")).unwrap_or_default();
            let positions = if own.is_empty() { by_pos(el, "accessoryposition") } else { own };
            read_accessories(&mut part, &positions, &lists, &numbers);
            read_components(&mut part, el, v, &numbers);
            read.push(part);
        }
        let points = attr(el, "P_ARTICLE_REF_TERMINAL_NAME").and_then(|n| terminals.get(n));
        let own = attr(el, "P_ARTICLE_REF_CONSTRUCTION_NAME");
        let holes = own.and_then(|n| constructions.get(n));
        // Where each drilling pattern sits on the part: the part's own (the position
        // without a name), then the further ones by their names.
        let offset_of = |c: &Element| [num(attr(c, "offsetx")), num(attr(c, "offsety"))];
        let positions: Vec<&Element> = el.all("constructionPosition").collect();
        let offset = positions.iter().find(|c| position_name(c).is_none_or(|n| Some(n) == own)).map(|c| offset_of(c)).unwrap_or_default();
        let further: Vec<(&str, [f32; 2])> = positions.iter().filter_map(|c| Some((position_name(c).filter(|n| Some(*n) != own)?, offset_of(c)))).collect();
        for mut part in read {
            if let Some(points) = points {
                part.connection_points = connection_points(points, part.height);
            }
            if let Some((holes, records)) = holes {
                if !records.is_empty() {
                    let mut data = part.source_data.as_ref().map(|d| d.as_ref().clone()).unwrap_or_else(|| serde_json::json!({}));
                    if let Some(map) = data.as_object_mut() {
                        map.insert("eplan_drilling".into(), serde_json::Value::Array(records.clone()));
                        part.source_data = Some(data.into());
                    }
                }
                let md = &mut part.mounting_data;
                let (found, size, cutouts) = place_pattern(holes, offset, part.width, part.height);
                if !found.is_empty() {
                    md.holes = found;
                }
                if let Some(size) = size {
                    md.hole_thread = size;
                }
                if !cutouts.is_empty() {
                    md.cutouts = cutouts;
                }
            }
            for (name, offset) in &further {
                let Some((drills, _)) = constructions.get(*name) else { continue };
                let (holes, size, cutouts) = place_pattern(drills, *offset, part.width, part.height);
                let md = &mut part.mounting_data;
                // The first of cutouts only: the opening in the door in front of the
                // part on the mounting plate (the front of a circuit breaker; not its
                // cutout when it is mounted in the door). The others are kept.
                if holes.is_empty() && !cutouts.is_empty() && md.front_cutouts.is_empty() {
                    md.front_cutouts = cutouts;
                } else if !holes.is_empty() || !cutouts.is_empty() {
                    md.patterns.push(DrillingPattern { name: name.to_string(), hole_thread: size.unwrap_or_default(), holes, cutouts });
                }
            }
            parts.push(part);
        }
    }
    if parts.is_empty() {
        return Err("the file has no EPLAN parts (P_ARTICLE_PARTNR)".into());
    }
    Ok(parts)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\n', "&#10;")
}

/// The `P_ARTICLE_*` attributes of a part, the empty ones left out.
fn attributes(p: &Part) -> Vec<(String, String)> {
    let c = productgroups::classify(p);
    let lang = |t: &str| if t.is_empty() { String::new() } else { format!("en_US@{t};") };
    let n = |v: f32| if v == 0.0 { String::new() } else { format!("{v}") };
    let attrs = [
        ("P_ARTICLE_PARTNR", p.number.clone()),
        ("P_ARTICLE_TYPENR", p.type_number.clone()),
        ("P_ARTICLE_ORDERNR", p.order_number.clone()),
        ("P_ARTICLE_MANUFACTURER", p.manufacturer.clone()),
        ("P_ARTICLE_SUPPLIER", p.supplier.clone()),
        ("P_ARTICLE_DESCR1", lang(&p.description)),
        ("P_ARTICLE_NOTE", lang(&p.note)),
        ("P_ARTICLE_ERPNR", p.identifier.clone()),
        ("P_ARTICLE_SALESPRICE_1", n(p.price)),
        ("P_ARTICLE_PRICEUNIT", if p.price_unit > 0 { p.price_unit.to_string() } else { String::new() }),
        ("P_ARTICLE_PACKAGINGQUANTITY", if p.pack_quantity > 0 { p.pack_quantity.to_string() } else { String::new() }),
        ("P_ARTICLE_QUANTITYUNIT", p.quantity_unit.clone()),
        ("P_ARTICLE_WIDTH", n(p.width)),
        ("P_ARTICLE_HEIGHT", n(p.height)),
        ("P_ARTICLE_MIDDLEOFFSET", n(p.effective_rail_mount().center_offset)),
        ("P_ARTICLE_SNAPHEIGHT", n(p.mounting_data.rail.clip_on)),
        ("P_ARTICLE_DEPTH", n(p.depth)),
        ("P_ARTICLE_WEIGHT", n(p.weight)),
        ("P_ARTICLE_VOLTAGE", p.voltage.clone()),
        ("P_ARTICLE_ELECTRICALCURRENT", p.current.clone()),
        ("P_ARTICLE_ELECTRICALPOWER", p.power.clone()),
        ("P_ARTICLE_CERTIFICATE", p.certificates.clone()),
        ("P_ARTICLE_CHARACTERISTICS", lang(&p.tech_data)),
        ("P_ARTICLE_PRODUCTTOPGROUP", c.top_group.to_string()),
        ("P_ARTICLE_PRODUCTGROUP", c.group.to_string()),
        ("P_ARTICLE_PRODUCTSUBGROUP", c.subgroup.to_string()),
        ("P_ARTICLE_ISACCESSORY", if p.accessory { "1".into() } else { String::new() }),
    ];
    let documents = p.all_links().into_iter().filter(PartLink::is_web).take(MAX_DOCUMENTS).enumerate().map(|(i, l)| {
        let name = if l.title.is_empty() { l.kind.title() } else { &l.title };
        (format!("P_ARTICLE_EXTERNAL_DOCUMENT_{}", i + 1), format!("{}\n{}", l.url.trim(), lang(name)))
    });
    attrs.into_iter().map(|(k, v)| (k.to_string(), v)).chain(documents).filter(|(_, v)| !v.is_empty()).collect()
}

/// The accessory and assembly positions of a part, each naming its part by number.
fn write_positions(out: &mut String, p: &Part) {
    let required = p.required_accessories.iter().filter(|r| !p.accessories.contains(r));
    for (i, number) in p.accessories.iter().chain(required).enumerate() {
        let necessary = if p.required_accessories.contains(number) { "1" } else { "0" };
        let _ = writeln!(out, "    <accessoryposition partnr=\"{}\" necessary=\"{necessary}\" pos=\"{}\" />", esc(number), i + 1);
    }
    for (i, c) in p.components.iter().enumerate() {
        let _ = writeln!(out, "    <assemblyposition partnr=\"{}\" count=\"{}\" pos=\"{}\" />", esc(&c.number), c.quantity, i + 1);
    }
}

fn write_attributes(out: &mut String, attrs: &[(String, String)]) {
    for (k, v) in attrs {
        let _ = write!(out, " {k}=\"{}\"", esc(v));
    }
}

/// The parts as EPLAN parts XML (texts in `en_US`), for the import into EPLAN: each part its own
/// `<part>` with its accessory and assembly positions, as [`from_eplan_documents`] reads variants
/// (whole parts with numbers of their own). A part variant ([`Part::variant_of`]) of a part of the
/// export is written whole, with what it takes from its base.
pub fn to_eplan_xml(parts: &[Part]) -> String {
    let by_number: HashMap<&str, &Part> = parts.iter().map(|p| (p.number.as_str(), p)).collect();
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<partsmanagement>\n");
    for p in parts {
        let p = crate::variant::resolve(p, &|n| by_number.get(n).copied());
        out.push_str("  <part");
        write_attributes(&mut out, &attributes(&p));
        if p.accessories.is_empty() && p.required_accessories.is_empty() && p.components.is_empty() {
            out.push_str(" />\n");
            continue;
        }
        out.push_str(">\n");
        write_positions(&mut out, &p);
        out.push_str("  </part>\n");
    }
    out.push_str("</partsmanagement>\n");
    out
}

#[cfg(test)]
mod tests;
