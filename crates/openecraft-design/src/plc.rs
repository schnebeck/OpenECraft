//! PLC overview: inputs / outputs per card, addressing from the card's start byte and
//! symbol table exchange with PLC programming tools (CSV: name, data type, address,
//! comment; IEC 61131-3 global variables; Siemens TIA Portal tag tables; Rockwell
//! Studio 5000 tags). The hardware (stations, racks, buses) is in `plc_hw`.

use crate::charset::{Changed, Charset, Names};
use crate::model::*;
use crate::netlist::{pin_designation, Netlist};
use crate::symbols::Func;
use std::collections::{BTreeMap, HashMap, HashSet};

/// A PLC input or output placed in the schematic.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub page: usize,
    pub sym: usize,
    pub id: u64,
    pub card: String,
    pub address: String,
    pub input: bool,
    pub analog_type: Option<String>,
    pub data_type: String,
    pub channel: String,
    pub terminal: String,
    pub function_text: String,
    /// Devices connected to the point.
    pub connected: String,
    pub location: String,
    /// Channel within a complete module symbol; absent for legacy single points.
    pub channel_index: Option<usize>,
    pub symbolic: String,
    pub direction: Option<bool>,
}

impl Point {
    pub fn io_kind(&self) -> &'static str {
        if self.direction.is_none() { return "IO"; }
        match (self.analog_type.is_some(), self.input) {
            (true, true) => "AI", (true, false) => "AO",
            (false, true) => "DI", (false, false) => "DO",
        }
    }
}

pub(crate) fn is_plc(symbols: &crate::symlib::Symbols, s: &SymbolInst) -> bool {
    symbols.get(&s.sym).is_some_and(|d|s.func(&d)==Func::Plc || !d.plc_channels.is_empty() && !matches!(s.func(&d),Func::Overview|Func::Graphic))
}

/// Prefix, byte and bit of an address.
pub type AddressKey = (String, u32, u32);

/// Address sort key: prefix, byte, bit (`I1.7` → ('I', 1, 7)). Rockwell addresses
/// keep module and direction in the prefix (`Local:3:I.Data.5` → ("LOCAL:3:I", 0, 5)).
pub fn address_key(addr: &str) -> AddressKey {
    let a = addr.trim().trim_start_matches('%').to_uppercase();
    if let Some(r) = crate::plc_hw::parse_address(&a).filter(|r| r.slot.is_some()) {
        let prefix = a.split('.').next().unwrap_or_default().to_string();
        return (prefix, r.byte, r.bit);
    }
    let prefix: String = a.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let rest = &a[prefix.len()..];
    let (byte, bit) = rest.split_once('.').unwrap_or((rest, "0"));
    match (byte.parse(), bit.parse()) {
        (Ok(byte), Ok(bit)) => (prefix, byte, bit),
        // Not a byte.bit address: only the same text is the same address.
        _ => (a, u32::MAX, 0),
    }
}

/// Tags of all PLC cards.
pub fn cards(prj: &Project) -> Vec<String> {
    let symbols = prj.symbol_table();
    let mut v: Vec<String> =
        prj.pages.iter().flat_map(|p| p.symbols.iter()).filter(|s| is_plc(&symbols, s) && !s.tag.is_empty()).map(|s| s.tag.clone()).collect();
    v.extend(prj.plc_cards.keys().cloned());
    v.sort_by(|a, b| natural_cmp(a, b));
    v.dedup();
    v
}

/// Page and symbol index of a pin.
type PinAt = (usize, usize);

/// Targets listed per PLC point; further ones are counted.
const MAX_TARGETS: usize = 20;

/// Logical PLC points, preferring their electrical representation.
pub fn points(prj:&Project,nl:&Netlist)->Vec<Point> {
    channels::logical_points(prj,representations(prj,nl))
}

/// Every authored graphical representation, retaining its own stored fields.
pub fn representations(prj: &Project, nl: &Netlist) -> Vec<Point> {
    let symbols = prj.symbol_table();
    let mut v = Vec::new();
    // Designations of the pins of each net, built once (nets of potentials can have
    // thousands of pins on large projects).
    let mut by_net: HashMap<usize, Vec<(String, PinAt)>> = HashMap::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        if !prj.analysed(pg) {
            continue;
        }
        for (si, s) in pg.symbols.iter().enumerate() {
            let Some(def) = symbols.get(&s.sym).filter(|_|is_plc(&symbols,s)) else { continue };
            if !def.plc_channels.is_empty() {
                v.extend(channels::points(prj,nl,pi,si,&def,&mut by_net));
                continue;
            }
            let channel = def.plc_channel.as_ref();
            let analog = channel.and_then(|c| c.analog.as_ref());
            let signal_pin = channel.and_then(|c| c.signal_terminal()).and_then(|pin| def.pins.iter().position(|p| p.label == pin)).unwrap_or(0);
            let connected = nl
                .pin_net
                .get(&(s.id, signal_pin))
                .map(|&n| {
                    let list = by_net.entry(n).or_insert_with(|| {
                        let mut t: Vec<(String, PinAt)> = nl.nets[n].pins.iter().map(|p| (pin_designation(prj, *p), (p.page, p.sym))).collect();
                        t.sort_by(|a, b| natural_cmp(&a.0, &b.0));
                        t
                    });
                    let mut shown: Vec<&str> = Vec::new();
                    let mut more = 0;
                    let mut last = "";
                    for (d, _) in list.iter().filter(|(_, at)| *at != (pi, si)) {
                        if d == last {
                            continue;
                        }
                        last = d;
                        if shown.len() < MAX_TARGETS {
                            shown.push(d);
                        } else {
                            more += 1;
                        }
                    }
                    let mut text = shown.join(", ");
                    if more > 0 {
                        text.push_str(&format!(", … (+{more})"));
                    }
                    text
                })
                .unwrap_or_default();
            let analog_type = analog.map(|a| a.data_type.clone()).or_else(|| def.analog_input().map(|_| word_type(&s.label)));
            let input = channel.map(|c| c.input).or_else(|| def.digital_input()).or_else(|| def.analog_input()).unwrap_or(false);
            v.push(Point {
                page: pi,
                sym: si,
                id: s.id,
                card: s.tag.clone(),
                address: s.label.clone(),
                input,
                data_type: analog_type.clone().unwrap_or_else(|| "Bool".into()),
                analog_type,
                channel: def.plc_channel.as_ref().map(|c| c.designation.clone()).unwrap_or_default(),
                terminal: s.pins.get(signal_pin).cloned().unwrap_or_default(),
                function_text: crate::text::function_text(prj, pi, s).replace('\n', " "),
                connected,
                location: crate::frame::reference(prj, pi, s.pos),
                channel_index: None,
                symbolic: s.own(prj, "plc.symbolic").map(|v| v.into_owned()).unwrap_or_default(),
                direction: Some(input),
            });
        }
    }
    v.sort_by(|a, b| natural_cmp(&a.card, &b.card).then_with(|| address_key(&a.address).cmp(&address_key(&b.address))));
    v
}

/// Type of an analog point by the size of its address (`IW64`: Int, `AID0`: DInt).
pub fn word_type(address: &str) -> String {
    let width = crate::plc_hw::parse_word_address(address).map_or(2, |(prefix, _)| crate::plc_hw::word_width(&prefix));
    match width {
        1 => "Byte",
        4 => "DInt",
        8 => "LInt",
        _ => "Int",
    }
    .into()
}

/// A prefix of word addresses no scheme writes (`AIW`, `AID`, `PIW`): kept when the
/// card is readdressed; `IW` / `%QW` follow the scheme of the station.
fn own_prefix(prefix: &str) -> bool {
    !matches!(prefix.trim_start_matches('%').to_ascii_uppercase().as_str(), "IW" | "QW" | "EW" | "AW")
}

/// An analog address in the process image (`IW64`, `AID4`, `Local:3:I.Ch2Data`), not
/// the name of a channel (`U1`).
fn word_address(addr: &str) -> bool {
    crate::plc_hw::parse_word_address(addr).is_some() || rockwell_channel(addr).is_some()
}

/// Channel of a Rockwell analog address (`Local:3:I.Ch2Data` → 2).
pub(crate) fn rockwell_channel(addr: &str) -> Option<u32> {
    let a = addr.trim().to_ascii_uppercase();
    let rest = a.strip_prefix("LOCAL:")?.split_once(':')?.1;
    let digits: String = rest.get(1..)?.strip_prefix(".CH")?.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// Converts the word addresses of single analog points to the schemes of their stations
/// (same channel); addresses with a prefix of their own stay. Returns the number of
/// changed addresses.
pub(crate) fn convert_analog(prj: &mut Project) -> usize {
    let symbols = prj.symbol_table();
    let mut changes = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        for (si, s) in pg.symbols.iter().enumerate() {
            let Some(input) = symbols.get(&s.sym).filter(|d| d.plc_channels.is_empty()).and_then(|d| d.analog_input()) else { continue };
            let data = prj.plc_cards.get(&s.tag).cloned().unwrap_or_default();
            let start = if input { data.start_byte } else { data.output_byte.unwrap_or(data.start_byte) };
            let scheme = crate::plc_hw::scheme_of(prj, &s.tag);
            let new = match crate::plc_hw::parse_word_address(&s.label) {
                Some((prefix, _)) if own_prefix(&prefix) => continue,
                // Words keep their byte (odd ones too).
                Some((_, byte)) if scheme != crate::plc_hw::Scheme::Rockwell => scheme.format_word(input, byte, 0, 0),
                Some((_, byte)) => crate::plc_hw::card_word_address(prj, &s.tag, input, byte.saturating_sub(start) / 2, None),
                None => match rockwell_channel(&s.label) {
                    Some(n) => crate::plc_hw::card_word_address(prj, &s.tag, input, n, None),
                    None => continue,
                },
            };
            if new != s.label {
                changes.push((pi, si, new));
            }
        }
    }
    let n = changes.len();
    for (pi, si, a) in changes {
        prj.pages[pi].symbols[si].label = a;
    }
    n
}

/// Single (not module) PLC points of a card, digital or analog, in one direction.
pub(crate) fn single_points(prj: &Project, symbols: &crate::symlib::Symbols, card: &str, input: bool, analog: bool) -> Vec<(usize, usize)> {
    let mut list = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        for (si, s) in pg.symbols.iter().enumerate().filter(|(_, s)| s.tag == card) {
            let Some(def) = symbols.get(&s.sym).filter(|d| d.plc_channels.is_empty()) else { continue };
            if (if analog { def.analog_input() } else { def.digital_input() }) == Some(input) {
                list.push((pi, si));
            }
        }
    }
    list
}

/// Stores the settings of a card; a new start byte (or slot, for Rockwell addresses
/// that name it) readdresses it. Returns the number of changed addresses.
pub fn set_card(prj: &mut Project, card: &str, data: PlcCard) -> usize {
    let old = prj.plc_cards.get(card).cloned().unwrap_or_default();
    let mut data = data;
    if data.areas == old.areas {
        data.follow_starts(&old);
    }
    prj.plc_cards.insert(card.into(), data.clone());
    let rockwell = crate::plc_hw::scheme_of(prj, card) == crate::plc_hw::Scheme::Rockwell;
    let moved = (old.start_byte, old.output_byte) != (data.start_byte, data.output_byte) || (rockwell && old.slot != data.slot);
    if moved { readdress(prj, card) } else { 0 }
}

/// Gives the points of a card consecutive addresses from its start byte (inputs and
/// outputs separately, in schematic order) in the address scheme of its station. Analog
/// points get words; next to digital points of the same direction they keep theirs.
/// Returns the number of changed addresses.
pub fn readdress(prj: &mut Project, card: &str) -> usize {
    let symbols = prj.symbol_table();
    let mut changed = channels::readdress(prj,card);
    for (input, analog) in [(true, false), (false, false), (true, true), (false, true)] {
        let mut list = single_points(prj, &symbols, card, input, analog);
        if analog {
            if !single_points(prj, &symbols, card, input, false).is_empty() {
                continue;
            }
            // Channel names (`U1`) are no addresses to renumber.
            list.retain(|&(pi, si)| {
                let label = &prj.pages[pi].symbols[si].label;
                label.trim().is_empty() || word_address(label)
            });
        }
        list.sort_by(|a, b| {
            let (sa, sb) = (&prj.pages[a.0].symbols[a.1], &prj.pages[b.0].symbols[b.1]);
            a.0.cmp(&b.0).then(sa.pos.x.total_cmp(&sb.pos.x)).then(sa.pos.y.total_cmp(&sb.pos.y))
        });
        let reserved: HashSet<_> = list.iter().filter_map(|&(pi, si)| {
            let def = symbols.get(&prj.pages[pi].symbols[si].sym)?;
            def.plc_channel.as_ref().map(|c| u32::from(c.index))
        }).collect();
        let mut next = (0..).filter(|n| !reserved.contains(n));
        let prefix = list.iter().find_map(|&(pi, si)| crate::plc_hw::parse_word_address(&prj.pages[pi].symbols[si].label)).map(|(p, _)| p).filter(|p| own_prefix(p));
        for (pi, si) in list {
            let def = symbols.get(&prj.pages[pi].symbols[si].sym);
            let ordinal = def.as_ref().and_then(|d| d.plc_channel.as_ref()).map_or_else(|| next.next().unwrap(), |c| u32::from(c.index));
            let addr = if analog {
                crate::plc_hw::card_word_address(prj, card, input, ordinal, prefix.as_deref())
            } else {
                crate::plc_hw::card_address(prj, card, input, ordinal)
            };
            let s = &mut prj.pages[pi].symbols[si];
            if s.label != addr {
                s.label = addr;
                changed += 1;
            }
        }
    }
    changed
}

/// The characters of PLC tag names: identifiers of IEC 61131-3 (letters, digits and
/// single underscores, not starting with a digit), which every PLC tool takes.
pub fn identifier() -> Charset {
    Charset::iec_identifier()
}

/// Tag names of Siemens TIA Portal: at most 128 characters.
pub fn tia_charset() -> Charset {
    identifier().with_max_len(128)
}

/// Tag names of Rockwell Studio 5000: at most 40 characters.
pub fn rockwell_charset() -> Charset {
    identifier().with_max_len(40)
}

/// Symbols of Siemens STEP 7 classic: at most 24 characters.
pub fn step7_charset() -> Charset {
    identifier().with_max_len(24)
}

/// Variables of Schneider Electric Control Expert: at most 32 characters.
pub fn schneider_charset() -> Charset {
    identifier().with_max_len(32)
}

/// PLC points with unique tag names: identifiers of IEC 61131-3.
pub fn tags(prj: &Project, nl: &Netlist) -> Vec<(String, Point)> {
    tags_in(prj, nl, &identifier()).0
}

/// PLC points with unique tag names in the characters of a PLC tool, and the symbolic
/// names it had to change. A point without a symbolic name is named after its function
/// text, else its card and address; such a generated name is not listed.
pub fn tags_in(prj: &Project, nl: &Netlist, charset: &Charset) -> (Vec<(String, Point)>, Vec<Changed>) {
    let mut names = Names::new(charset.clone());
    let mut v = Vec::new();
    for p in points(prj, nl) {
        if p.direction.is_none() || p.address.is_empty() {continue;}
        let fallback = format!("{}_{}", p.card, p.address);
        let name = if !p.symbolic.trim().is_empty() {
            names.name(p.symbolic.trim(), &fallback, true)
        } else if !p.function_text.trim().is_empty() {
            names.name(&p.function_text, &fallback, false)
        } else {
            names.name(&fallback, &fallback, false)
        };
        v.push((name, p));
    }
    (v, names.into_changed())
}

/// The symbolic names an export in `charset` changes.
pub fn changed_tags(prj: &Project, nl: &Netlist, charset: &Charset) -> Vec<Changed> {
    tags_in(prj, nl, charset).1
}

/// Comment of a tag: card and function text.
pub fn tag_comment(p: &Point) -> String {
    format!("{} {}", p.card, p.function_text).trim().to_string()
}

/// Symbol table for PLC programming tools: `Name;Data Type;Logical Address;Comment`.
pub fn symbol_table(prj: &Project, nl: &Netlist) -> String {
    symbol_table_in(prj, nl, &identifier())
}

/// [`symbol_table`] with the tag names in `charset` (an export profile).
pub fn symbol_table_in(prj: &Project, nl: &Netlist, charset: &Charset) -> String {
    let mut out = String::from("Name;Data Type;Logical Address;Comment\n");
    for (name, p) in tags_in(prj, nl, charset).0 {
        let comment = tag_comment(&p).replace(';', ",");
        if let Some(ty) = &p.analog_type {
            out.push_str(&format!("{name};{ty};{};{comment}\n", iec_word(&p.address).unwrap_or_else(|| p.address.clone())));
        } else {
            out.push_str(&format!("{name};Bool;%{};{comment}\n", p.address.trim_start_matches('%')));
        }
    }
    out
}

/// IEC 61131-3 global variable list (CODESYS, TwinCAT, …): one `VAR_GLOBAL` block per
/// address space with direct addresses (`%IX0.0`).
pub fn global_variables(prj: &Project, nl: &Netlist) -> String {
    global_variables_in(prj, nl, &identifier())
}

/// [`global_variables`] with the tag names in `charset` (an export profile).
pub fn global_variables_in(prj: &Project, nl: &Netlist, charset: &Charset) -> String {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, p) in tags_in(prj, nl, charset).0 {
        if let Some(ty) = &p.analog_type {
            if !ty.is_empty() {
                let at = iec_word(&p.address).map(|a| format!(" AT {a}")).unwrap_or_default();
                groups.entry(crate::plc_hw::card_domain(prj, &p.card)).or_default().push(format!("    {name}{at} : {ty};"));
            }
            continue;
        }
        let Some((input, byte, bit)) = absolute(prj, &p) else { continue };
        let comment = tag_comment(&p).replace("*)", "* )");
        let dir = if input { 'I' } else { 'Q' };
        let line = format!("    {name} AT %{dir}X{byte}.{bit} : BOOL; (* {comment} *)");
        groups.entry(crate::plc_hw::card_domain(prj, &p.card)).or_default().push(line);
    }
    let mut out = String::new();
    for (station, lines) in groups {
        if !station.is_empty() {
            out.push_str(&format!("(* {station} *)\n"));
        }
        out.push_str("VAR_GLOBAL\n");
        for l in lines {
            out.push_str(&l);
            out.push('\n');
        }
        out.push_str("END_VAR\n\n");
    }
    out
}

/// Direction, byte and bit of a point in the process image: module relative
/// addresses (Rockwell) are placed at the card's start byte.
pub fn absolute(prj: &Project, p: &Point) -> Option<(bool, u32, u32)> {
    if p.analog_type.is_some() { return None; }
    let a = crate::plc_hw::parse_address(&p.address)?;
    let data = prj.plc_cards.get(&p.card).cloned().unwrap_or_default();
    let byte = match a.slot {
        Some(_) => a.byte + if a.input { data.start_byte } else { data.output_byte.unwrap_or(data.start_byte) },
        None => a.byte,
    };
    Some((a.input, byte, a.bit))
}

/// Rows of a Siemens TIA Portal PLC tag table (sheet `PLC Tags`, header first):
/// name, path (tag table), data type, logical address (`%I0.0`), comment and the HMI
/// flags.
pub fn tia_tags(prj: &Project, nl: &Netlist) -> Vec<Vec<String>> {
    tia_tags_in(prj, nl, &tia_charset())
}

/// [`tia_tags`] with the tag names in `charset` (an export profile).
pub fn tia_tags_in(prj: &Project, nl: &Netlist, charset: &Charset) -> Vec<Vec<String>> {
    let header = ["Name", "Path", "Data Type", "Logical Address", "Comment", "Hmi Visible", "Hmi Accessible", "Hmi Writeable", "Typeobject ID", "Version ID"];
    let mut rows = vec![header.iter().map(|h| h.to_string()).collect::<Vec<_>>()];
    for (name, p) in tags_in(prj, nl, charset).0 {
        let (ty, addr) = match (&p.analog_type, absolute(prj, &p)) {
            (Some(ty), _) => match iec_word(&p.address) {
                Some(addr) => (ty.clone(), addr),
                None => continue,
            },
            (None, Some((input, byte, bit))) => ("Bool".into(), format!("%{}{byte}.{bit}", if input { 'I' } else { 'Q' })),
            (None, None) => continue,
        };
        let station = crate::plc_hw::card_domain(prj, &p.card);
        let path = if station.is_empty() { "Default tag table".to_string() } else { station };
        rows.push([name, path, ty, addr, tag_comment(&p), "True".into(), "True".into(), "True".into(), String::new(), String::new()].to_vec());
    }
    rows
}

/// Analog address as an IEC 61131-3 direct address (`IW64`, `EW64` → `%IW64`); `None`
/// for addresses of other forms (`AIW0`, channel names).
fn iec_word(addr: &str) -> Option<String> {
    let (prefix, byte) = crate::plc_hw::parse_word_address(addr)?;
    let prefix = prefix.trim_start_matches('%').to_ascii_uppercase();
    let (dir, size) = match prefix.as_bytes() {
        [b'I' | b'E', size] => ('I', *size as char),
        [b'Q' | b'A', size] => ('Q', *size as char),
        _ => return None,
    };
    Some(format!("%{dir}{size}{byte}"))
}

/// Input or output, slot of the card (otherwise 1) and channel on the card of a point
/// with a byte / bit address.
fn channel(prj: &Project, p: &Point) -> Option<(bool, u32, u32)> {
    if p.analog_type.is_some() { return None; }
    let a = crate::plc_hw::parse_address(&p.address)?;
    let data = prj.plc_cards.get(&p.card).cloned().unwrap_or_default();
    let start = if a.input { data.start_byte } else { data.output_byte.unwrap_or(data.start_byte) };
    let slot: u32 = data.slot.trim().parse().unwrap_or(1);
    Some((a.input, slot, a.byte.saturating_sub(start) * 8 + a.bit))
}

/// Rockwell Studio 5000 tag import (CSV): every point as an alias of its module
/// channel (`Local:3:I.Data.5`; the slot from the card, otherwise 1).
pub fn rockwell_tags(prj: &Project, nl: &Netlist) -> String {
    rockwell_tags_in(prj, nl, &rockwell_charset())
}

/// [`rockwell_tags`] with the tag names in `charset` (an export profile).
pub fn rockwell_tags_in(prj: &Project, nl: &Netlist, charset: &Charset) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("remark,\"CSV-Import-Export\"\nremark,\"Generated by OpenECraft\"\n0.3\nTYPE,SCOPE,NAME,DESCRIPTION,DATATYPE,SPECIFIER,ATTRIBUTES\n");
    for (name, p) in tags_in(prj, nl, charset).0 {
        let Some(a) = crate::plc_hw::parse_address(&p.address) else { continue };
        let specifier = if a.slot.is_some() {
            p.address.trim().trim_start_matches('%').to_string()
        } else {
            let Some((input, slot, channel)) = channel(prj, &p) else { continue };
            format!("Local:{slot}:{}.Data.{channel}", if input { 'I' } else { 'O' })
        };
        out.push_str(&format!("ALIAS,,{},{},,{},{}\n", q(&name), q(&tag_comment(&p)), q(&specifier), q("(RADIX := Decimal, ExternalAccess := Read/Write)")));
    }
    out
}

/// Siemens STEP 7 (classic) symbol table to import into the symbol editor (`.sdf`):
/// per point the quoted, blank padded fields symbol (24), address (12), data type (10)
/// and comment (80).
pub fn step7_sdf(prj: &Project, nl: &Netlist) -> String {
    step7_sdf_in(prj, nl, &step7_charset())
}

/// [`step7_sdf`] with the tag names in `charset` (an export profile).
pub fn step7_sdf_in(prj: &Project, nl: &Netlist, charset: &Charset) -> String {
    let field = |s: &str, w: usize| {
        let t: String = s.replace('"', "'").chars().take(w).collect();
        format!("\"{t:<w$}\"")
    };
    let mut out = String::new();
    for (name, p) in tags_in(prj, nl, charset).0 {
        let Some((input, byte, bit)) = absolute(prj, &p) else { continue };
        let addr = format!("{:<4}{byte:>4}.{bit}", if input { "I" } else { "Q" });
        out.push_str(&[field(&name, 24), field(&addr, 12), field("BOOL", 10), field(&tag_comment(&p), 80)].join(","));
        out.push_str("\r\n");
    }
    out
}

/// Mitsubishi GX Works device comments (CSV): inputs `X` and outputs `Y` numbered in
/// octal (byte · 8 + bit), the comment from card and function text.
pub fn mitsubishi_comments(prj: &Project, nl: &Netlist) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("\"Device Name\",\"Comment\"\r\n");
    for (_, p) in tags(prj, nl) {
        let Some((input, byte, bit)) = absolute(prj, &p) else { continue };
        let device = format!("{}{:o}", if input { 'X' } else { 'Y' }, byte * 8 + bit);
        let comment: String = tag_comment(&p).chars().take(32).collect();
        out.push_str(&format!("{},{}\r\n", q(&device), q(&comment)));
    }
    out
}

/// Beckhoff TwinCAT 3 global variable list (`.TcGVL`): the points as `AT %I*` /
/// `AT %Q*` variables, linked to the terminals in the I/O configuration.
pub fn twincat_gvl(prj: &Project, nl: &Netlist) -> String {
    twincat_gvl_in(prj, nl, &identifier())
}

/// [`twincat_gvl`] with the tag names in `charset` (an export profile).
pub fn twincat_gvl_in(prj: &Project, nl: &Netlist, charset: &Charset) -> String {
    let mut decl = String::from("{attribute 'qualified_only'}\nVAR_GLOBAL\n");
    for (name, p) in tags_in(prj, nl, charset).0 {
        if p.analog_type.is_none() && absolute(prj, &p).is_none() { continue; }
        let comment = tag_comment(&p).replace('\n', " ");
        let ty = p.analog_type.as_deref().unwrap_or("BOOL");
        if ty.is_empty() { continue; }
        decl.push_str(&format!("    {name} AT %{}* : {ty}; // {comment}\n", if p.input { 'I' } else { 'Q' }));
    }
    decl.push_str("END_VAR\n");
    let decl = decl.replace("]]>", "]] >");
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<TcPlcObject Version=\"1.1.0.1\" ProductVersion=\"3.1.4024.0\">\n  <GVL Name=\"GVL_IO\">\n    <Declaration><![CDATA[{decl}]]></Declaration>\n  </GVL>\n</TcPlcObject>\n"
    )
}

fn xml_attr(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Schneider Electric Control Expert (Unity Pro) variables (`.xsy`): `EBOOL` variables
/// with the topological address `%I0.<slot>.<channel>` of their card.
pub fn schneider_xsy(prj: &Project, nl: &Netlist) -> String {
    schneider_xsy_in(prj, nl, &schneider_charset())
}

/// [`schneider_xsy`] with the tag names in `charset` (an export profile).
pub fn schneider_xsy_in(prj: &Project, nl: &Netlist, charset: &Charset) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<VariablesExchangeFile>\n");
    out.push_str("<fileHeader company=\"OpenECraft\" product=\"OpenECraft\" content=\"Variable source file\" DTDVersion=\"41\"></fileHeader>\n");
    out.push_str(&format!("<contentHeader name=\"{}\" version=\"0.0.000\"></contentHeader>\n<dataBlock>\n", xml_attr(&prj.info.name)));
    for (name, p) in tags_in(prj, nl, charset).0 {
        let Some((input, slot, ch)) = channel(prj, &p) else { continue };
        out.push_str(&format!(
            "<variables name=\"{}\" typeName=\"EBOOL\" topologicalAddress=\"%{}0.{slot}.{ch}\"><comment>{}</comment></variables>\n",
            xml_attr(&name),
            if input { 'I' } else { 'Q' },
            xml_attr(&tag_comment(&p))
        ));
    }
    out.push_str("</dataBlock>\n</VariablesExchangeFile>\n");
    out
}

/// Phoenix Contact PLCnext Engineer: the points as global variables of a PLCopen XML
/// file (IEC 61131-10, `tc6_0201`), which PLCnext Engineer imports into a project.
/// Written from the public PLCopen schema; one `globalVars` block per address space
/// (station), digital points are `BOOL` with `%IX` / `%QX`, analog ones their data type
/// with the word address.
pub fn plcnext_xml(prj: &Project, nl: &Netlist) -> String {
    plcnext_xml_in(prj, nl, &identifier())
}

/// [`plcnext_xml`] with the tag names in `charset` (an export profile).
pub fn plcnext_xml_in(prj: &Project, nl: &Netlist, charset: &Charset) -> String {
    let mut groups: BTreeMap<String, String> = BTreeMap::new();
    for (name, p) in tags_in(prj, nl, charset).0 {
        let (ty, addr) = match &p.analog_type {
            Some(t) if t.is_empty() => continue,
            Some(t) => (plcopen_type(t), iec_word(&p.address)),
            None => {
                let Some((input, byte, bit)) = absolute(prj, &p) else { continue };
                ("<BOOL/>".to_string(), Some(format!("%{}X{byte}.{bit}", if input { 'I' } else { 'Q' })))
            }
        };
        let addr = addr.map(|a| format!(" address=\"{a}\"")).unwrap_or_default();
        let comment = tag_comment(&p);
        let doc = if comment.is_empty() { String::new() } else { format!("            <documentation><xhtml xmlns=\"http://www.w3.org/1999/xhtml\">{}</xhtml></documentation>
", xml_attr(&comment)) };
        groups.entry(crate::plc_hw::card_domain(prj, &p.card)).or_default().push_str(&format!(
            "          <variable name=\"{}\"{addr}>
            <type>{ty}</type>
{doc}          </variable>
", xml_attr(&name)));
    }
    let mut out = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>
<project xmlns=\"http://www.plcopen.org/xml/tc6_0201\">
  <fileHeader companyName=\"OpenECraft\" productName=\"OpenECraft\" productVersion=\"1\" creationDateTime=\"2000-01-01T00:00:00\"/>
  <contentHeader name=\"{}\">
    <coordinateInfo>
      <fbd><scaling x=\"1\" y=\"1\"/></fbd>
      <ld><scaling x=\"1\" y=\"1\"/></ld>
      <sfc><scaling x=\"1\" y=\"1\"/></sfc>
    </coordinateInfo>
  </contentHeader>
  <types>
    <dataTypes/>
    <pous/>
  </types>
  <instances>
    <configurations>
      <configuration name=\"Config\">
", xml_attr(&prj.info.name));
    for (station, vars) in groups {
        let name = if station.is_empty() { "GVL_IO".to_string() } else { xml_attr(&station) };
        out.push_str(&format!("        <globalVars name=\"{name}\">
{vars}        </globalVars>
"));
    }
    out.push_str("      </configuration>
    </configurations>
  </instances>
</project>
");
    out
}

/// The PLCopen XML element of a data type: an elementary type of `tc6_0201` (`<INT/>`,
/// `<string/>`), anything else a derived (user) type by its name.
pub fn plcopen_type(ty: &str) -> String {
    const ELEMENTARY: [&str; 19] = [
        "BOOL", "BYTE", "WORD", "DWORD", "LWORD", "SINT", "INT", "DINT", "LINT", "USINT", "UINT", "UDINT", "ULINT",
        "REAL", "LREAL", "TIME", "DATE", "DT", "TOD",
    ];
    let ty = ty.trim();
    let upper = ty.to_ascii_uppercase();
    let element = match upper.as_str() {
        "STRING" => "string",
        "WSTRING" => "wstring",
        "DATE_AND_TIME" => "DT",
        "TIME_OF_DAY" => "TOD",
        u => match ELEMENTARY.iter().find(|e| **e == u) {
            Some(e) => e,
            None => return format!("<derived name=\"{}\"/>", xml_attr(ty)),
        },
    };
    format!("<{element}/>")
}

/// Takes the comments (or names) of a PLC symbol table as function texts of the
/// points with the same address. Columns are found by their header (`Address` /
/// `Logical Address`, `Comment`, `Name`); `;`, `,` or tab separated. Returns the
/// number of updated points.
pub fn import_symbol_table(prj: &mut Project, text: &str) -> Result<usize, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or("empty file")?;
    let sep = [';', '\t', ','].into_iter().max_by_key(|c| header.matches(*c).count()).unwrap_or(';');
    let cols: Vec<String> = header.split(sep).map(|c| c.trim().trim_matches('"').to_lowercase()).collect();
    let find = |names: &[&str]| cols.iter().position(|c| names.contains(&c.as_str()));
    let addr_col = find(&["logical address", "address", "adresse"]).ok_or("no address column")?;
    let comment_col = find(&["comment", "kommentar"]);
    let name_col = find(&["name", "symbol"]);
    let mut texts = Vec::new();
    let mut channel_rows=Vec::new();
    for line in lines {
        let cells: Vec<&str> = line.split(sep).map(|c| c.trim().trim_matches('"')).collect();
        let Some(addr) = cells.get(addr_col).filter(|a| !a.is_empty()) else { continue };
        let comment = comment_col.and_then(|i| cells.get(i)).filter(|c| !c.is_empty());
        let text = comment.or(name_col.and_then(|i| cells.get(i))).map(|t| t.to_string()).unwrap_or_default();
        channel_rows.push((addr.to_string(),name_col.and_then(|i|cells.get(i)).map(|s|s.to_string()).unwrap_or_default(),comment.map(|s|s.to_string()).unwrap_or_default()));
        texts.push((addr.to_string(), text));
    }
    Ok(channels::import_rows(prj,&channel_rows)+apply_legacy_texts(prj,None,&texts))
}

/// Sets the function texts of the points by address (only on the cards of address
/// space `domain` if given). A leading card tag (as in exported comments) is dropped.
/// Returns the number of changed points.
pub fn apply_texts(prj: &mut Project, domain: Option<&str>, texts: &[(String, String)]) -> usize {
    channels::apply_texts(prj,domain,texts)+apply_legacy_texts(prj,domain,texts)
}

fn apply_legacy_texts(prj:&mut Project,domain:Option<&str>,texts:&[(String,String)])->usize {
    let symbols = prj.symbol_table();
    let cards: HashSet<_> = cards(prj).into_iter().filter(|c| domain.is_none_or(|d| crate::plc_hw::card_domain(prj, c) == d)).collect();
    let local_key = |addr: &str| addr.trim().trim_start_matches('%').to_ascii_uppercase();
    let analog = |s: &SymbolInst| symbols.get(&s.sym).is_some_and(|d| d.plc_channel.as_ref().is_some_and(|c| c.analog.is_some()));
    let mut owners = BTreeMap::<String, HashSet<String>>::new();
    for s in prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| cards.contains(&s.tag) && analog(s)) {
        owners.entry(local_key(&s.label)).or_default().insert(s.tag.clone());
    }
    let mut global = BTreeMap::new();
    let mut local = BTreeMap::new();
    for (address, text) in texts {
        let key = local_key(address);
        if let Some(tags) = owners.get(&key) {
            let (prefix, rest) = text.trim().split_once(' ').unwrap_or((text.trim(), ""));
            if tags.contains(prefix) {
                local.insert((key, prefix.to_owned()), rest);
            } else if tags.len() == 1 && !cards.contains(prefix) {
                local.insert((key, tags.iter().next().unwrap().clone()), text);
            }
        } else {
            global.insert(address_key(address), text.as_str());
        }
    }
    let mut n = 0;
    for s in prj.pages.iter_mut().flat_map(|p| &mut p.symbols).filter(|s| cards.contains(&s.tag) && is_plc(&symbols, s) && symbols.get(&s.sym).is_some_and(|d|d.plc_channels.is_empty())) {
        let text = if analog(s) {
            local.get(&(local_key(&s.label), s.tag.clone())).copied()
        } else {
            global.get(&address_key(&s.label)).map(|t| t.strip_prefix(&format!("{} ", s.tag)).unwrap_or(t))
        };
        if let Some(t) = text.map(str::trim).filter(|t| !t.is_empty() && *t != s.function_text) {
            s.function_text = t.to_owned();
            n += 1;
        }
    }
    n
}

/// Addresses used by more than one point (over all cards of an address space: a
/// controller with its remote I/O).
pub fn duplicate_addresses(prj: &Project, nl: &Netlist) -> Vec<(String, Vec<Point>)> {
    let mut by: BTreeMap<(String, AddressKey), Vec<Point>> = BTreeMap::new();
    for p in points(prj, nl) {
        // Analog channels named locally (`U1`) allocate no process-image address.
        if (p.analog_type.is_some() && !word_address(&p.address)) || p.direction.is_none() || p.address.trim().is_empty() { continue; }
        by.entry((crate::plc_hw::card_domain(prj, &p.card), address_key(&p.address))).or_default().push(p);
    }
    by.into_values().filter(|v| v.len() > 1).map(|v| (v[0].address.clone(), v)).collect()
}

/// Symbolic addresses used by more than one point of an address space (E-10-036), compared
/// without case as PLC tools do.
pub fn duplicate_symbols(prj: &Project, nl: &Netlist) -> Vec<(String, Vec<Point>)> {
    let mut by: BTreeMap<(String, String), Vec<Point>> = BTreeMap::new();
    for p in points(prj, nl).into_iter().filter(|p| !p.symbolic.trim().is_empty()) {
        by.entry((crate::plc_hw::card_domain(prj, &p.card), p.symbolic.trim().to_lowercase())).or_default().push(p);
    }
    by.into_values().filter(|v| v.len() > 1).map(|v| (v[0].symbolic.trim().to_string(), v)).collect()
}

/// Apply a PLC overview row without changing the other channels of its module.
pub fn edit_point(prj:&mut Project,point:&Point,address:&str,symbolic:&str,comment:&str)->Result<bool,String> {
    use openecraft_i18n::tr_fmt;
    if let Some(index)=point.channel_index {
        let mut changed=channels::set(prj,point.id,index,"address",address)?;
        changed|=channels::set(prj,point.id,index,"symbol",symbolic)?;
        changed|=channels::set(prj,point.id,index,"comment",comment)?;
        return Ok(changed);
    }
    let Some((pi,si))=prj.pages.iter().enumerate().find_map(|(pi,p)|p.symbols.iter().position(|s|s.id==point.id).map(|si|(pi,si))) else {
        return Err(tr_fmt!("No connection point {}",point.id));
    };
    if prj.pages[pi].locked {return Err(crate::model::released::Refusal::of(prj,[prj.pages[pi].id]).refuse());}
    let s=&prj.pages[pi].symbols[si];
    if !is_plc(&prj.symbol_table(),s) || prj.symbol(&s.sym).is_some_and(|d|!d.plc_channels.is_empty()) {
        return Err(tr_fmt!("No connection point {}",point.id));
    }
    let (id, own) = (s.id, s.own(prj, "plc.symbolic").map(|v| v.into_owned()).unwrap_or_default());
    let s=&mut prj.pages[pi].symbols[si];
    let changed=s.label!=address || s.function_text!=comment || own!=symbolic;
    s.label=address.into();s.function_text=comment.into();
    if own != symbolic {prj.put_function_value(id, "plc.symbolic", symbolic);}
    Ok(changed)
}

pub mod channels;
