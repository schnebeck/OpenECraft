//! Live function references shared by property fields, drawing and extension queries.

use crate::index::{DeviceEntry, Index, Loc};
use crate::model::{ContactImageForm, Project, SymbolInst, DEFAULT_INTERRUPTION_TEXT};
use crate::netlist::PinRef;
use crate::representation;
use crate::symbols::{BlockRow, ContactKind, Func, Prim, SymbolDef};
use std::cell::OnceCell;

pub const PROPERTY: &str = crate::properties::CROSS_REFERENCES;

/// The cross reference text of an interruption point that differs from the project's
/// ([`crate::model::CrossRefs::interruption_text`]).
pub const TEXT_PROPERTY: &str = "function.cross_reference_text";

/// Whether an interruption point is incoming or outgoing in the chain of
/// [`crate::model::InterruptionMode::Chain`]: `Incoming`, `Outgoing`, or none to take it from
/// the direction of its arrow.
pub const DIRECTION_PROPERTY: &str = "function.interruption_direction";

/// The direction an interruption point is given by [`DIRECTION_PROPERTY`]: `Some(true)`
/// outgoing, `Some(false)` incoming, `None` from its arrow.
pub fn chain_direction(prj: &Project, symbol: &SymbolInst) -> Option<bool> {
    let value = symbol.own(prj, DIRECTION_PROPERTY)?;
    let value = value.trim();
    if value.eq_ignore_ascii_case("outgoing") {
        Some(true)
    } else if value.eq_ignore_ascii_case("incoming") {
        Some(false)
    } else {
        None
    }
}

/// Whether a function shows its cross references: `Automatic`, `Never` or `Always`
/// (see [`Display`]); a function without a value takes its device's
/// ([`DEVICE_DISPLAY_PROPERTY`]).
pub const DISPLAY_PROPERTY: &str = "function.xref_display";

/// The [`DISPLAY_PROPERTY`] of every function of a device without a value of its own.
pub const DEVICE_DISPLAY_PROPERTY: &str = "device.xref_display";

/// The display switch of the cross references of a function.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    /// As the drawing decides: a function beside another one of its device leaves out
    /// the references that one shows.
    #[default]
    Automatic,
    /// No cross references.
    Never,
    /// Every cross reference, also those the function beside it shows.
    Always,
}

impl Display {
    pub const ALL: [Display; 3] = [Display::Automatic, Display::Never, Display::Always];

    /// The stored value.
    pub fn code(self) -> &'static str {
        match self {
            Display::Automatic => "Automatic",
            Display::Never => "Never",
            Display::Always => "Always",
        }
    }

    pub fn from_code(code: &str) -> Option<Display> {
        Display::ALL.into_iter().find(|d| d.code().eq_ignore_ascii_case(code.trim()))
    }
}

/// The display switch in effect at a function, as the property chain gives it: the value
/// of the function (its own, its function definition's, the project's), else the value of
/// its device (its own, the project's), else automatic.
pub fn display(prj: &Project, symbol: &SymbolInst) -> Display {
    let defaults = &prj.property_db.project_defaults;
    let code = |v: Option<&String>| v.and_then(|v| Display::from_code(v));
    let own = |v: Option<std::borrow::Cow<str>>| v.and_then(|v| Display::from_code(&v));
    own(symbol.own(prj, DISPLAY_PROPERTY))
        .or_else(|| crate::functions::of_symbol(prj, symbol).and_then(|f| code(f.defaults.get(DISPLAY_PROPERTY))))
        .or_else(|| code(defaults.get(DISPLAY_PROPERTY)))
        .or_else(|| own(prj.device_own(&symbol.tag, DEVICE_DISPLAY_PROPERTY)))
        .or_else(|| code(defaults.get(DEVICE_DISPLAY_PROPERTY)))
        .unwrap_or_default()
}

/// The references to functions of one representation type a function lists: with
/// [`crate::model::CrossRefs::first_only`] the first in schematic order, else all in
/// their order.
pub fn per_type<'a>(prj: &Project, locs: impl Iterator<Item = &'a Loc>) -> Vec<&'a Loc> {
    if prj.xref.first_only {
        locs.min_by_key(|l| l.order(prj)).into_iter().collect()
    } else {
        locs.collect()
    }
}

/// The cross references a function shows ([`of_symbol`]), none where its display switch
/// says never; what the drawing, the reference fields and `list_cross_references` show.
pub fn shown(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, symbol: &SymbolInst) -> Vec<Reference> {
    if display(prj, symbol) == Display::Never {
        return Vec::new();
    }
    of_symbol(prj, idx, page_i, def, symbol)
}

/// The auxiliary functions `auxs` of device `tag` in the order of its cross references
/// and contact image: first those its device definition has (the function templates of
/// its parts, matched by kind and designations, then by kind), in the order of the
/// definition; then the others by connection point designation, numeric ones first,
/// then alphanumeric ones (shorter first), then those without; equal ones keep their
/// order in `auxs` (schematic order).
pub fn aux_order(prj: &Project, tag: &str, auxs: &[Loc]) -> Vec<Loc> {
    let symbols: Vec<Option<&SymbolInst>> = auxs.iter().map(|l| prj.pages.get(l.page).and_then(|p| p.symbols.iter().find(|s| s.id == l.sym_id))).collect();
    let defined = definition_places(prj, tag, &symbols);
    let mut order: Vec<usize> = (0..auxs.len()).collect();
    order.sort_by_cached_key(|&i| (defined[i].unwrap_or(usize::MAX), designation_key(symbols[i].map(|s| s.pins.as_slice()).unwrap_or_default()), i));
    order.into_iter().map(|i| auxs[i]).collect()
}

/// The auxiliary functions of `device` its main function refers to and shows in its contact image, in [`aux_order`]:
/// one shown by a pair cross-reference is left out, its references go to that one (EPLAN).
pub fn main_auxs(prj: &Project, tag: &str, device: &DeviceEntry) -> Vec<Loc> {
    let mut auxs = aux_order(prj, tag, &device.auxs);
    auxs.retain(|l| pairs(prj, device, l.sym_id).is_empty());
    auxs
}

/// The pair cross-references of the function `function` of `device` ([`representation::pair_cross_reference`]).
pub fn pairs<'a>(prj: &Project, device: &'a DeviceEntry, function: u64) -> Vec<&'a Loc> {
    let pair = |l: &&Loc| prj.pages[l.page].symbols.iter().any(|s| s.id == l.sym_id && s.function == function && representation::placed_type(prj, l.page, s).key == "pair_cross_reference");
    device.overviews.iter().filter(pair).collect()
}

/// The place in the device definition of each of the auxiliary functions `symbols`, if it
/// has one.
fn definition_places(prj: &Project, tag: &str, symbols: &[Option<&SymbolInst>]) -> Vec<Option<usize>> {
    let mut places = vec![None; symbols.len()];
    let Some(device) = prj.devices.get(tag).filter(|d| !d.parts.is_empty() && symbols.len() > 1) else { return places };
    // The contacts the function templates of its parts define, as often as each part is
    // there, but no more often than there are functions to match.
    let most = u32::try_from(symbols.len()).unwrap_or(u32::MAX);
    // A variant defines the contacts of its base (roadmap 2.22), which the project holds with it.
    let find = |n: &str| prj.parts.iter().find(|p| p.number == n);
    let parts: Vec<_> = device.parts.iter().filter_map(|r| find(&r.number).map(|p| (openecraft_parts::variant::resolve(p, &find), r.quantity().min(most)))).collect();
    let templates: Vec<(ContactKind, Vec<String>)> = parts
        .iter()
        .flat_map(|(p, n)| (0..*n).flat_map(move |_| p.functions.iter()))
        .filter_map(|f| Some((template_contact(f.kind)?, f.pin_list())))
        .take(symbols.len().saturating_mul(64))
        .collect();
    let functions: Vec<Option<(ContactKind, &[String])>> =
        symbols.iter().map(|s| s.and_then(|s| Some((prj.symbol(&s.sym)?.contact_kind()?, s.pins.as_slice())))).collect();
    let mut used = vec![false; templates.len()];
    for same_pins in [true, false] {
        for (i, f) in functions.iter().enumerate() {
            let (Some((kind, pins)), None) = (f, places[i]) else { continue };
            let found = templates.iter().enumerate().position(|(t, (k, p))| !used[t] && k == kind && (!same_pins || p.as_slice() == *pins));
            if let Some(t) = found {
                used[t] = true;
                places[i] = Some(t);
            }
        }
    }
    places
}

/// The contact a function template of a part defines.
fn template_contact(kind: openecraft_parts::FnKind) -> Option<ContactKind> {
    use openecraft_parts::FnKind;
    Some(match kind {
        FnKind::No => ContactKind::No,
        FnKind::Nc => ContactKind::Nc,
        FnKind::Changeover => ContactKind::Changeover,
        FnKind::NoOnDelay => ContactKind::NoOnDelay,
        FnKind::NcOnDelay => ContactKind::NcOnDelay,
        FnKind::NoOffDelay => ContactKind::NoOffDelay,
        FnKind::NcOffDelay => ContactKind::NcOffDelay,
        FnKind::MainContacts3 | FnKind::MainContacts4 | FnKind::MainContact => ContactKind::MainNo,
        _ => return None,
    })
}

/// Sort key of the connection point designations of a function: its first one, numeric
/// before alphanumeric (by length, then text) before none.
fn designation_key(pins: &[String]) -> (u8, u64, usize, String) {
    match pins.iter().map(|p| p.trim()).find(|p| !p.is_empty()) {
        Some(d) if d.bytes().all(|b| b.is_ascii_digit()) => (0, d.parse().unwrap_or(u64::MAX), 0, String::new()),
        Some(d) => (1, 0, d.chars().count(), d.to_string()),
        None => (2, 0, 0, String::new()),
    }
}

/// The placeholders of the cross reference text of interruption points.
pub const PLACEHOLDERS: [&str; 7] = ["ref", "page", "column", "device", "device.short", "pin", "label"];

#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
    pub text: String,
    pub page: Option<usize>,
    /// The symbol it leads to; 0 for a missing one and for a linked device of the other discipline.
    pub sym_id: u64,
}

impl Reference {
    fn missing() -> Reference {
        Reference { text: "?".into(), page: None, sym_id: 0 }
    }
}

/// The further placements of the function `function` of `device` in types that count for cross references (roadmap 2.19):
/// by type, then in schematic order; with [`crate::model::CrossRefs::first_only`] the first of each type.
pub fn placed<'a>(prj: &Project, device: &'a DeviceEntry, function: u64) -> Vec<&'a Loc> {
    // Each page once: a strip can have hundreds of overviews, and each of its functions asks in every frame.
    let mut pages: Vec<usize> = device.overviews.iter().map(|loc| loc.page).collect();
    pages.sort_unstable();
    pages.dedup();
    let mut found: Vec<(usize, &Loc)> = pages
        .into_iter()
        .flat_map(|page| prj.pages.get(page).into_iter().flat_map(|p| &p.symbols).filter(|s| s.is_placement() && s.function == function).map(move |s| (page, s)))
        .filter_map(|(page, s)| {
            let loc = device.overviews.iter().find(|loc| loc.page == page && loc.sym_id == s.id)?;
            let ty = representation::placed_type(prj, page, s);
            let at = representation::TYPES.iter().position(|t| t.key == ty.key)?;
            ty.counts_for_cross_reference.then_some((at, loc))
        })
        .collect();
    found.sort_by_cached_key(|(ty, loc)| (*ty, loc.order(prj)));
    if prj.xref.first_only {
        found.dedup_by_key(|(ty, _)| *ty);
    }
    found.into_iter().map(|(_, loc)| loc).collect()
}

/// Does the reference of `symbol` to `sym_id` on `page` join a function and one of its further placements?
pub fn joins_placement(prj: &Project, symbol: &SymbolInst, page: usize, sym_id: u64) -> bool {
    symbol.is_placement() || prj.pages[page].symbols.iter().any(|s| s.id == sym_id && s.is_placement())
}

/// An authored field replaces the automatic reference annotation.
pub fn has_field(def: &SymbolDef, symbol: &SymbolInst) -> bool {
    symbol.props.iter().any(|p| p.key == PROPERTY) || def.prims.iter().any(|p| matches!(p,
        Prim::PropertyBlock(block) if block.rows.iter().any(|row| matches!(row, BlockRow::Property(key) if key == PROPERTY))))
}

/// The cross references in the tag block of a symbol ([`shown`]): the contacts of a coil are in its contact image and
/// an interruption point writes its own beside it.
pub fn in_tag_block(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, symbol: &SymbolInst) -> Vec<Reference> {
    if has_field(def, symbol) || symbol.func(def) == Func::Interruption || display(prj, symbol) == Display::Never {
        return Vec::new();
    }
    let contacts = !matches!(symbol.func(def), Func::Main { mirror: true });
    references(prj, idx, page_i, def, symbol, contacts)
}

/// References follow the current device index, section names and reference settings.
pub fn of_symbol(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, symbol: &SymbolInst) -> Vec<Reference> {
    references(prj, idx, page_i, def, symbol, true)
}

/// [`of_symbol`]; without `contacts` the main function of a device leaves out its contacts
/// and the other functions its contact image shows ([`in_contact_image`]), keeping the rest, PLC points and boxes.
fn references(prj: &Project, idx: &Index, page_i: usize, def: &SymbolDef, symbol: &SymbolInst, contacts: bool) -> Vec<Reference> {
    let mut refs = Vec::new();
    let mut add = |loc: &Loc| {
        if loc.sym_id != symbol.id { refs.push(Reference { text: loc.reference_from(prj, page_i), page: Some(loc.page), sym_id: loc.sym_id }); }
    };
    if let Some((page, f)) = prj.function_place(symbol).filter(|_| !symbol.tag.is_empty()) {
        add(&Loc { page, sym_id: f.id, pos: f.pos });
        return refs;
    }
    let device = idx.devices.get(&symbol.tag).filter(|_| !symbol.tag.is_empty());
    match symbol.func(def) {
        // A contact shown by a pair cross-reference refers to it alone, below.
        Func::Aux(_) | Func::Auxiliary if device.is_some_and(|d| !pairs(prj, d, symbol.id).is_empty()) => {}
        Func::Aux(_) | Func::Auxiliary => {
            if let Some(device) = device.filter(|d| !d.mains.is_empty()) {
                for loc in per_type(prj, device.mains.iter()) { add(loc); }
            } else { refs.push(Reference::missing()); }
        }
        Func::Overview | Func::Plc => {
            if let Some(device) = device { for loc in per_type(prj, device.mains.iter()) { add(loc); } }
        }
        Func::Main { .. } if !symbol.box_role.is_device() => {
            if let Some(device) = device { for loc in per_type(prj, device.mains.iter().filter(|l| l.page != page_i)) { add(loc); } }
        }
        Func::Main { .. } => {
            if let Some(device) = device {
                for loc in &main_auxs(prj, &symbol.tag, device) {
                    if contacts || !image_shows(prj, loc) {
                        add(loc);
                    }
                }
                for loc in &device.plc_points { add(loc); }
                for loc in per_type(prj, device.boxes.iter().filter(|l| l.page != page_i)) { add(loc); }
            }
        }
        Func::Interruption => {
            let others = idx.interruption_targets(prj, &symbol.interruption_key(), symbol.id);
            refs.extend(others.iter().map(|loc| Reference { text: interruption_text(prj, idx, page_i, symbol, loc), page: Some(loc.page), sym_id: loc.sym_id }));
            if refs.is_empty() { refs.push(Reference::missing()); }
        }
        _ => {}
    }
    if matches!(symbol.func(def), Func::Main { .. }) && !symbol.tag.is_empty() {
        refs.extend(fluid(prj, idx, page_i, &symbol.tag).into_iter().map(|(text, page)| Reference { text, page, sym_id: 0 }));
    }
    if let Some(device) = device.filter(|_| !symbol.is_placement()) {
        let placed = placed(prj, device, symbol.id);
        refs.extend(placed.into_iter().map(|loc| Reference { text: loc.reference_from(prj, page_i), page: Some(loc.page), sym_id: loc.sym_id }));
    }
    refs
}

/// Whether the contact image of a main function with one (`mirror`) has a row for the auxiliary function `symbol`: for
/// each contact, and for a function that is none (a shunt trip, a motor operator) in the form that has room for its own
/// symbol. The others are in the tag block of the main function.
pub fn in_contact_image(prj: &Project, def: &SymbolDef, symbol: &SymbolInst) -> bool {
    let own_symbol = || !symbol.auxiliary && !prj.xref.hide_contact_image && prj.xref.contact_image_form == ContactImageForm::Mirror;
    def.contact_kind().is_some() || own_symbol()
}

fn image_shows(prj: &Project, loc: &Loc) -> bool {
    let symbol = prj.pages.get(loc.page).and_then(|p| p.symbols.iter().find(|s| s.id == loc.sym_id));
    symbol.is_some_and(|s| prj.symbol(&s.sym).is_some_and(|def| in_contact_image(prj, &def, s)))
}

pub fn text(refs: &[Reference]) -> String {
    refs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join("\n")
}

/// Linked devices of the other discipline, shared with electro-fluid annotations.
pub fn fluid(prj: &Project, idx: &Index, page_i: usize, tag: &str) -> Vec<(String, Option<usize>)> {
    let forward = prj.fluid.links.get(tag).into_iter().flatten().map(|t| t.as_str());
    let reverse = prj.fluid.links.iter().filter(|(_, tags)| tags.iter().any(|t| t == tag)).map(|(t, _)| t.as_str());
    forward.chain(reverse).map(|other| {
        let rel = prj.structures.notation.show(&crate::structure::relative(&prj.pages[page_i], other));
        match idx.devices.get(other).and_then(|d| d.mains.first()) {
            Some(m) => (format!("{rel} {}", m.reference_from(prj, page_i)), Some(m.page)),
            None => (format!("{rel} ?"), None),
        }
    }).collect()
}

/// The cross reference text of an interruption point: its own or the project's.
pub fn interruption_pattern<'a>(prj: &'a Project, symbol: &'a SymbolInst) -> std::borrow::Cow<'a, str> {
    let project = Some(prj.xref.interruption_text.as_str()).filter(|t| !t.trim().is_empty()).unwrap_or(DEFAULT_INTERRUPTION_TEXT);
    symbol.own(prj, TEXT_PROPERTY).filter(|t| !t.trim().is_empty()).unwrap_or(project.into())
}

/// The cross reference of an interruption point to one of its counterparts, as its
/// text sets it ([`interruption_pattern`]): `{ref}` the reference as for any
/// function, `{page}` and `{column}` of the counterpart, `{label}` its name,
/// `{device}` the tag of the device its conductor lands on ([`landing`]),
/// `{device.short}` that tag without the structure in effect at the point,
/// `{pin}` the connection point there (`A1`, `3@2:a` for a terminal). A text that
/// comes out empty shows the reference.
pub fn interruption_text(prj: &Project, idx: &Index, page_i: usize, symbol: &SymbolInst, loc: &Loc) -> String {
    let reference = || loc.reference_from(prj, page_i);
    let landed = OnceCell::new();
    let landed = || *landed.get_or_init(|| landing(prj, idx, loc));
    let device = || {
        let pin = landed()?;
        let s = &prj.pages[pin.page].symbols[pin.sym];
        Some(if s.tag.is_empty() { String::new() } else { crate::structure::complete_at(&prj.pages[pin.page], s.pos, &s.tag) })
    };
    let text = fill(&interruption_pattern(prj, symbol), |name| {
        Some(match name {
            "ref" => reference(),
            "page" => prj.pages[loc.page].name.clone(),
            "column" => crate::frame::column_at(prj, loc.page, loc.pos).unwrap_or_default(),
            "label" => prj.pages[loc.page].symbols.iter().find(|s| s.id == loc.sym_id).map(|s| s.label.clone()).unwrap_or_default(),
            "device" => device().map(|tag| prj.structures.notation.show(&tag)).unwrap_or_default(),
            "device.short" => device().map(|tag| prj.structures.notation.show(&crate::structure::relative_at(&prj.pages[page_i], symbol.pos, &tag))).unwrap_or_default(),
            "pin" => landed().map(|pin| pin_text(prj, pin)).unwrap_or_default(),
            _ => return None,
        })
    });
    if text.is_empty() { reference() } else { text }
}

/// The device connection point the conductor of an interruption point lands on: the
/// first one reached along the wires of its page ([`crate::netlist::landings`], worked
/// out once per page and index).
pub fn landing(prj: &Project, idx: &Index, loc: &Loc) -> Option<PinRef> {
    let mut cache = idx.landings.0.lock().unwrap_or_else(|e| e.into_inner());
    let page = cache.entry(loc.page).or_insert_with(|| crate::netlist::landings(prj, loc.page).into_iter().map(|(id, p)| (id, (p.sym, p.pin))).collect());
    page.get(&loc.sym_id).map(|&(sym, pin)| PinRef { page: loc.page, sym, pin })
}

/// The designation of a connection point as a cross reference shows it after the
/// device: the terminal (with its level), plug pin or PLC address, followed by the
/// connection point designation if it has one, or the connection point designation.
fn pin_text(prj: &Project, pin: PinRef) -> String {
    let s = &prj.pages[pin.page].symbols[pin.sym];
    let designation = s.pins.get(pin.pin).map(String::as_str).unwrap_or("");
    let point = match prj.symbol(&s.sym).map(|d| (s.func(&d), d.plc_channel.is_none() && d.plc_channels.is_empty())) {
        Some((Func::Terminal, _)) => prj.terminal_key(s),
        Some((Func::Plug(_), _)) | Some((Func::Plc, true)) => s.label.clone(),
        _ => return designation.to_string(),
    };
    if designation.is_empty() || point.is_empty() { format!("{point}{designation}") } else { format!("{point}:{designation}") }
}

/// Fills the placeholders of a text (`{name}`) with `value`; a name it does not know
/// (None) stays as written. An empty value drops the text between it and the next
/// placeholder (the one before it for the last), so that no separator stays without
/// its value: `{device}:{pin} {ref}` without device and pin is the reference alone.
pub fn fill(pattern: &str, mut value: impl FnMut(&str) -> Option<String>) -> String {
    // texts[i] comes before values[i], the last text after the last value.
    let (mut texts, mut values) = (vec![String::new()], Vec::new());
    let mut rest = pattern;
    while let Some(open) = rest.find('{') {
        let text = texts.last_mut().expect("a text");
        text.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            text.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let name = &after[..close];
        if name.contains('{') {
            text.push('{');
            rest = after;
            continue;
        }
        match value(name) {
            Some(v) => {
                values.push(v);
                texts.push(String::new());
            }
            None => text.push_str(&rest[open..open + close + 2]),
        }
        rest = &after[close + 1..];
    }
    texts.last_mut().expect("a text").push_str(rest);
    let mut keep = vec![true; texts.len()];
    for i in (0..values.len()).filter(|&i| values[i].is_empty()) {
        if i + 1 < values.len() {
            keep[i + 1] = false;
        } else if i > 0 {
            keep[i] = false;
        }
    }
    let mut out = String::new();
    for (i, text) in texts.iter().enumerate() {
        if keep[i] {
            out.push_str(text);
        }
        if let Some(v) = values.get(i) {
            out.push_str(v);
        }
    }
    out.trim().to_string()
}

/// Individual property queries; batch drawing/query callers reuse their index instead.
pub fn property(prj: &Project, page_i: usize, symbol: &SymbolInst) -> String {
    prj.symbol(&symbol.sym).map(|def| text(&of_symbol(prj, &Index::build(prj), page_i, &def, symbol))).unwrap_or_default()
}

#[cfg(test)]
mod tests;
