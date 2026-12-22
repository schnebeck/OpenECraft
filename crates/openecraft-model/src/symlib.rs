//! Project symbol library: user defined symbols (symbol editor). They are stored in
//! the project, shared as library files and placed like built-in symbols; placed
//! instances refer to them by key; a project's [`SymbolCache`] resolves them for
//! [`Project::symbol`](crate::model::Project::symbol).
//!
//! A placed user symbol can be drawn larger or smaller: its key then carries the
//! factor (`user:ema:x@0.5`, [`scaled_key`]), and the table resolves it to the symbol
//! with its graphics and connection points scaled and its texts at their size
//! ([`scale_def`]), so that imported symbols fit the drawing and their texts stay as
//! large as all others.

use openecraft_i18n::{tr, tr_fmt};
use crate::geom::{dist_to_segment, p, P, GRID};
use crate::model::standards::{Standards, GENERAL};
use crate::model::Project;
use crate::symbols::{self, Anchor, Category, FieldKind, Func, PinDef, Prim, SymbolDef, SymbolRef, SymbolDomain};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};
pub use crate::model::symlib::{order_cmp, UserPin, UserSymbol};
pub mod ema;
mod front_view;

/// The kind of library item of symbols.
const SYMBOL: &str = "symbol";
/// Keys of user symbols start with this prefix.
pub const PREFIX: &str = "user:";
/// Snap of graphics in the symbol editor (pins snap to the 4 mm grid).
pub const DRAW_SNAP: f32 = 0.5;
/// Separates the scale factor of a placed user symbol from its key.
const SCALE_MARK: char = '@';
/// Smallest and largest scale factor of a placed symbol.
pub const SCALE_RANGE: (f32, f32) = (0.1, 10.0);

/// The key of user symbol `key` drawn `factor` times its size (`user:x@0.5`): the key
/// itself for the factor 1 and for built-in symbols. The factor is limited to
/// [`SCALE_RANGE`] and kept to three decimals.
pub fn scaled_key(key: &str, factor: f32) -> String {
    let (base, _) = scale_of(key);
    let factor = if factor.is_finite() { factor.clamp(SCALE_RANGE.0, SCALE_RANGE.1) } else { 1.0 };
    let text = format!("{factor:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if !base.starts_with(PREFIX) || text == "1" {
        base.to_string()
    } else {
        format!("{base}{SCALE_MARK}{text}")
    }
}

/// The symbol a key refers to and its scale factor (1 for keys without one).
pub fn scale_of(key: &str) -> (&str, f32) {
    match key.rsplit_once(SCALE_MARK) {
        Some((base, f)) if base.starts_with(PREFIX) => match f.parse::<f32>() {
            Ok(f) if f.is_finite() && f > 0.0 => (base, f),
            _ => (key, 1.0),
        },
        _ => (key, 1.0),
    }
}

/// A symbol drawn `factor` times its size under the key `key`: the graphics, the
/// connection points and the places of its texts scale, the texts keep their size.
pub fn scale_def(def: &SymbolDef, factor: f32, key: &str) -> SymbolDef {
    let q = |v: P| v * factor;
    let prims: Vec<Prim> = def
        .prims
        .iter()
        .map(|prim| match prim {
            Prim::Image { name, data, corners } => Prim::Image { name: name.clone(), data: data.clone(), corners: corners.map(q) },
            Prim::PartPicture { source, name, data, corners } => Prim::PartPicture { source: *source, name: name.clone(), data: data.clone(), corners: corners.map(q) },
            Prim::Line { a, b, dashed } => Prim::Line { a: q(*a), b: q(*b), dashed: *dashed },
            Prim::Poly { pts, closed, fill } => Prim::Poly { pts: pts.iter().copied().map(q).collect(), closed: *closed, fill: *fill },
            Prim::Path { pts, closed, fill, color, width, dashed } => {
                Prim::Path { pts: pts.iter().copied().map(q).collect(), closed: *closed, fill: *fill, color: *color, width: *width, dashed: *dashed }
            }
            Prim::Circle { c, r, fill, color } => Prim::Circle { c: q(*c), r: r * factor, fill: *fill, color: *color },
            Prim::Text { pos, text, size, anchor, angle, color } => Prim::Text { pos: q(*pos), text: text.clone(), size: *size, anchor: *anchor, angle: *angle, color: *color },
            Prim::Field { kind, pos, size, anchor, angle } => Prim::Field { kind: *kind, pos: q(*pos), size: *size, anchor: *anchor, angle: *angle },
            Prim::PropertyBlock(block) => Prim::PropertyBlock(symbols::PropertyBlock { pos: q(block.pos), ..block.clone() }),
        })
        .collect();
    let pins: Vec<PinDef> = def.pins.iter().map(|x| PinDef { pos: q(x.pos), ..x.clone() }).collect();
    SymbolDef { key: intern(key), bounds: symbols::bounds_of(&prims, pins.iter().map(|x| x.pos)), prims, pins, ..def.clone() }
}

impl Default for UserSymbol {
    fn default() -> Self {
        UserSymbol {
            key: String::new(),
            ema_revision: None,
            source_data: None,
            based_on: String::new(),
            plc_point: None,
            plc_channel: None,
            plc_channels: Vec::new(),
            name: "New symbol".into(),
            library: "User".into(),
            sort_key: String::new(),
            number: String::new(),
            letter: "A".into(),
            class: String::new(),
            func: Func::Main { mirror: false },
            domain: SymbolDomain::Electrical,
            single_line: false,
            default_label: String::new(),
            default_function_text: String::new(),
            default_values: Default::default(),
            auto_number: false,
            show_tag: true,
            show_pin_labels: true,
            prims: Vec::new(),
            pins: Vec::new(),
            fluid_ports: Default::default(),
            pin_directions: Default::default(),
            pin_label_sides: Default::default(),
            directed_junction: false,
            bridges: Vec::new(),
            category: None,
            function_kind: None,
            latching: false,
        }
    }
}

/// File format for exchanging symbols between projects.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SymbolLibrary {
    pub symbols: Vec<UserSymbol>,
}

impl SymbolLibrary {
    /// A symbol library file, or a file with a single symbol. (Every object would parse
    /// as an empty library because of the defaults, so the key decides.)
    pub fn from_json(text: &str) -> Result<SymbolLibrary, String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if value.get("symbols").is_some() {
            serde_json::from_value(value).map_err(|e| e.to_string())
        } else {
            serde_json::from_value::<UserSymbol>(value).map(|u| SymbolLibrary { symbols: vec![u] }).map_err(|e| e.to_string())
        }
    }
}

/// Interned copy of a string: user symbols need `&'static str` like the built-in
/// definitions; equal strings share one allocation, so editing leaks nothing new.
fn intern(s: &str) -> &'static str {
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut names = NAMES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    match names.get(s) {
        Some(n) => n,
        None => {
            let n: &'static str = Box::leak(s.to_string().into_boxed_str());
            names.insert(n);
            n
        }
    }
}

/// Definition of a user symbol as the editor and the netlist see it.
pub fn to_def(u: &UserSymbol) -> SymbolDef {
    SymbolDef {
        key: intern(&u.key),
        name: intern(&u.name),
        category: u.category.unwrap_or(match u.domain {
            SymbolDomain::Electrical if u.single_line => Category::SingleLine,
            SymbolDomain::Electrical => Category::User,
            SymbolDomain::Fluid => Category::Fluid,
            SymbolDomain::Process => Category::Process,
        }),
        library: intern(&u.library),
        letter: intern(&u.letter),
        func: u.func,
        plc_point: u.plc_point.filter(|_| u.func == Func::Plc),
        plc_channel: u.plc_channel.clone(),
        plc_channels: u.plc_channels.clone(),
        prims: u.prims.clone(),
        pins: u.pins.iter().map(|x| PinDef { pos: x.pos, label: intern(&x.label), internal: x.internal }).collect(),
        fluid_ports: u.fluid_ports.iter().filter(|(i, _)| **i < u.pins.len()).map(|(i, kind)| (*i, *kind)).collect(),
        pin_directions: u.pin_directions.iter().filter(|(i,_)|**i<u.pins.len()).map(|(i,mask)|(*i,*mask&15)).collect(),
        pin_label_sides: u.pin_label_sides.iter().filter(|(i, _)| **i < u.pins.len()).map(|(i, side)| (*i, *side)).collect(),
        directed_junction: u.directed_junction && u.func == Func::Junction,
        bridges: u.bridges.iter().copied().filter(|(a, b)| *a < u.pins.len() && *b < u.pins.len()).collect(),
        default_label: intern(&u.default_label),
        auto_number: u.auto_number,
        show_tag: u.show_tag && u.func.has_tag(),
        show_pin_labels: u.show_pin_labels,
        bounds: symbols::bounds_of(&u.prims, u.pins.iter().map(|x| x.pos)),
    }
}

fn hash_point(q: P, h: &mut impl Hasher) {
    q.x.to_bits().hash(h);
    q.y.to_bits().hash(h);
}

fn hash_prim(prim: &Prim, h: &mut impl Hasher) {
    std::mem::discriminant(prim).hash(h);
    match prim {
        Prim::Image { name, data, corners } => {
            for q in corners { hash_point(*q, h); }
            name.hash(h);
            data.as_str().hash(h);
        }
        Prim::PartPicture { source, name, data, corners } => {
            for q in corners { hash_point(*q, h); }
            source.hash(h);
            name.hash(h);
            data.as_str().hash(h);
        }
        Prim::Line { a, b, dashed } => {
            hash_point(*a, h);
            hash_point(*b, h);
            dashed.hash(h);
        }
        Prim::Poly { pts, closed, fill } => {
            for q in pts {
                hash_point(*q, h);
            }
            (closed, fill).hash(h);
        }
        Prim::Circle { c, r, fill, color } => {
            color.hash(h);
            hash_point(*c, h);
            r.to_bits().hash(h);
            fill.hash(h);
        }
        Prim::Path {pts,closed,fill,color,width,dashed} => {
            for point in pts {hash_point(*point,h);}
            (closed,fill,color,width.to_bits(),dashed).hash(h);
        }
        Prim::Text { pos, text, size, anchor, angle, color } => {
            color.hash(h);
            angle.map(f32::to_bits).hash(h);
            hash_point(*pos, h);
            text.hash(h);
            size.to_bits().hash(h);
            std::mem::discriminant(anchor).hash(h);
        }
        Prim::Field { pos, size, anchor, kind, angle } => {
            angle.map(f32::to_bits).hash(h);
            hash_point(*pos, h);
            size.to_bits().hash(h);
            std::mem::discriminant(anchor).hash(h);
            kind.hash(h);
        }
        Prim::PropertyBlock(block) => {
            block.rows.hash(h);
            hash_point(block.pos, h);
            hash_point(block.step, h);
            (block.size.to_bits(), std::mem::discriminant(&block.anchor), block.angle.to_bits(), block.align, block.color).hash(h);
        }
    }
}

/// Fingerprint of a symbol list: changes whenever a symbol is added, removed or
/// edited (so that a project's symbol table is rebuilt exactly then).
pub fn fingerprint(list: &[UserSymbol]) -> u64 {
    hash_symbols(list, std::collections::hash_map::DefaultHasher::new())
}

// Reproduce pre-v1 revisions saved on the other supported pointer width.
pub fn legacy_revision(symbol: &UserSymbol, width: u32) -> u64 {
    struct LegacyHasher(std::collections::hash_map::DefaultHasher, u32);
    impl Hasher for LegacyHasher {
        fn finish(&self) -> u64 { self.0.finish() }
        fn write(&mut self, bytes: &[u8]) { self.0.write(bytes); }
        fn write_usize(&mut self, n: usize) {
            if self.1 == 32 { self.0.write_u32(n as u32); } else { self.0.write_u64(n as u64); }
        }
        fn write_isize(&mut self, n: isize) {
            if self.1 == 32 { self.0.write_i32(n as i32); } else { self.0.write_i64(n as i64); }
        }
    }
    hash_symbols(std::slice::from_ref(symbol), LegacyHasher(Default::default(), width))
}

fn hash_symbols(list: &[UserSymbol], mut h: impl Hasher) -> u64 {
    list.len().hash(&mut h);
    for u in list {
        (&u.key, &u.name, &u.library, &u.letter, &u.default_label, u.auto_number, u.show_tag, u.show_pin_labels).hash(&mut h);
        if !u.default_function_text.is_empty() { ("default_function_text", &u.default_function_text).hash(&mut h); }
        if !u.default_values.is_empty() { ("default_values", &u.default_values).hash(&mut h); }
        if !u.plc_channels.is_empty() { ("plc_channels",&u.plc_channels).hash(&mut h); }
        if let Some(point) = u.plc_point { ("plc_point", point).hash(&mut h); }
        format!("{:?}", u.func).hash(&mut h);
        std::mem::discriminant(&u.domain).hash(&mut h);
        if let Some(channel) = &u.plc_channel {
            // Keep revisions of digital definitions imported by earlier versions.
            (&channel.family, channel.input, channel.index, &channel.designation, &channel.address, &channel.function_text).hash(&mut h);
            if let Some(pin) = &channel.digital_terminal { pin.hash(&mut h); }
            if let Some(signal) = &channel.analog {
                signal.hash(&mut h);
            }
        }
        for p in &u.prims {
            hash_prim(p, &mut h);
        }
        for pin in &u.pins {
            hash_point(pin.pos, &mut h);
            pin.label.hash(&mut h);
            if pin.internal { true.hash(&mut h); }
        }
        u.bridges.hash(&mut h);
        if !u.fluid_ports.is_empty() {
            ("fluid_ports", &u.fluid_ports).hash(&mut h);
        }
        if !u.pin_directions.is_empty() {("pin_directions",&u.pin_directions).hash(&mut h);}
        if !u.pin_label_sides.is_empty() {
            ("pin_label_sides", &u.pin_label_sides).hash(&mut h);
        }
        if u.directed_junction { "directed_junction".hash(&mut h); }
        if let Some(category) = u.category { ("category", format!("{category:?}")).hash(&mut h); }
        if let Some(kind) = u.function_kind { ("function_kind", kind).hash(&mut h); }
        if u.latching { "latching".hash(&mut h); }
    }
    h.finish()
}

/// User symbol definitions by key.
type Defs = Arc<HashMap<String, Arc<SymbolDef>>>;

/// Finds the 2D front view of a part.
pub type FrontViews = Box<dyn Fn(&openecraft_parts::Part) -> Option<openecraft_parts::Shared<openecraft_parts::Model2d>>>;

/// [`SymbolCache::front_view`] for views that show parts without a project (the part
/// editor, the data portal).
pub fn front_views() -> FrontViews {
    let cache = SymbolCache::default();
    Box::new(move |part| cache.front_view(part))
}

/// The user symbols of one project by key, rebuilt when the list changes. A
/// [`Project`] carries one; clones of a project share it until their symbols differ.
#[derive(Clone, Default)]
pub struct SymbolCache(Arc<Mutex<Option<(crate::model::symlib::SymbolList, Defs, Scaled)>>>, front_view::FrontCache, Arc<Mutex<Option<Arc<SymbolStandards>>>>);

/// Most scaled symbols kept: dragging a factor looks up a new one in every frame.
pub const MAX_SCALED: usize = 64;

/// Scaled user symbols by their key, made when they are first looked up.
type Scaled = Arc<Mutex<HashMap<String, Arc<SymbolDef>>>>;

impl SymbolCache {
    /// The 2D front view of a part: its own, else the mounting panel drawing of its
    /// EPLAN macro (or its overview) fitted to the size of the part.
    pub fn front_view(&self, part: &openecraft_parts::Part) -> Option<openecraft_parts::Shared<openecraft_parts::Model2d>> {
        part.model_2d.clone().or_else(|| self.1.get(part))
    }
    /// The symbols of a project with the user symbols `list` and the standards `standards`,
    /// as a snapshot.
    pub fn table(&self, list: &crate::model::symlib::SymbolList, standards: &Standards) -> Symbols {
        let standards = self.standards(standards);
        if list.is_empty() {
            return Symbols { standards, ..Symbols::default() };
        }
        let mut cache = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if cache.as_ref().is_none_or(|(have, _, _)| !have.same_snapshot(list)) {
            let defs = list.iter().map(|u| (u.key.clone(), Arc::new(to_def(u)))).collect();
            *cache = Some((list.clone(), Arc::new(defs), Scaled::default()));
        }
        Symbols { user: cache.as_ref().map(|(_, defs, _)| defs.clone()), scaled: cache.as_ref().map(|(_, _, s)| s.clone()).unwrap_or_default(), standards }
    }

    /// The list of standards of `standards` for symbols, kept while it stays the same.
    fn standards(&self, standards: &Standards) -> Option<Arc<SymbolStandards>> {
        if SymbolStandards::is_default(standards) {
            return None;
        }
        let mut cache = self.2.lock().unwrap_or_else(|e| e.into_inner());
        if cache.as_ref().is_none_or(|have| !have.is_of(standards)) {
            *cache = Some(Arc::new(SymbolStandards::of(standards)));
        }
        cache.clone()
    }
}

/// A project's list of standards for symbols and its pins of symbols (roadmap 3.32): a key
/// resolves from the standard it is pinned to, else from the first standard of the list
/// with a drawing of it, else as without a list ([`symbols::builtin`]). The standards other
/// than General are the shipped ones ([`symbols::drawing`]); an alias draws as its
/// standard, whatever the list ([`symbols::alias`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SymbolStandards {
    /// The list of symbols, General last ([`Standards::list`]).
    pub list: Vec<String>,
    /// The pins of symbols to a standard of the list, by key.
    pub pins: std::collections::BTreeMap<String, String>,
}

impl SymbolStandards {
    /// Whether `standards` resolve every symbol as a project without a list does.
    pub fn is_default(standards: &Standards) -> bool {
        Self::listed(standards).all(|s| s == GENERAL) && standards.pins.get(SYMBOL).is_none_or(|p| p.is_empty())
    }

    /// The list of symbols of `standards` ([`Standards::list`]) without a new vector: every
    /// lookup of a symbol asks.
    fn listed(standards: &Standards) -> impl Iterator<Item = &str> {
        let own = standards.kinds.get(SYMBOL).unwrap_or(&standards.order);
        own.iter().enumerate().filter(move |(i, s)| *s != GENERAL && !own[..*i].contains(*s)).map(|(_, s)| s.as_str()).chain(std::iter::once(GENERAL))
    }

    fn pins_of<'a>(standards: &'a Standards, list: &'a [String]) -> impl Iterator<Item = (&'a String, &'a String)> {
        standards.pins.get(SYMBOL).into_iter().flatten().filter(move |(_, s)| list.contains(*s))
    }

    pub fn of(standards: &Standards) -> SymbolStandards {
        let list: Vec<String> = Self::listed(standards).map(str::to_string).collect();
        let pins = Self::pins_of(standards, &list).map(|(k, s)| (k.clone(), s.clone())).collect();
        SymbolStandards { list, pins }
    }

    fn is_of(&self, standards: &Standards) -> bool {
        self.list.iter().map(String::as_str).eq(Self::listed(standards)) && self.pins.iter().eq(Self::pins_of(standards, &self.list))
    }

    /// The standard the shipped symbol `key` resolves from, its drawing and whether it is
    /// pinned there; `None` for a key no standard of the list draws (and for a user symbol).
    pub fn resolve(&self, key: &str) -> Option<(&'static str, &'static SymbolDef, bool)> {
        if let Some((standard, _)) = symbols::alias(key) {
            return symbols::builtin(key).map(|d| (standard, d, true));
        }
        if let Some((standard, def)) = self.pins.get(key).and_then(|s| symbols::drawing(s, key)) {
            return Some((standard, def, true));
        }
        self.list.iter().find_map(|s| symbols::drawing(s, key)).map(|(standard, def)| (standard, def, false))
    }
}

/// The standard the shipped symbol `key` resolves from with the list `standards` (`None`:
/// without a list), whether it is pinned there and its drawing.
pub fn resolve(standards: Option<&SymbolStandards>, key: &str) -> Option<(&'static str, &'static SymbolDef, bool)> {
    if key.starts_with(PREFIX) {
        return None;
    }
    if let Some(found) = standards.and_then(|s| s.resolve(key)) {
        return Some(found);
    }
    let def = symbols::builtin(key)?;
    let standard = match symbols::alias(key) {
        Some((standard, _)) => standard,
        None => symbols::standards_of(key).first().copied().unwrap_or(GENERAL),
    };
    Some((standard, def, symbols::alias(key).is_some()))
}

/// The symbols a project can place: the built-in ones and its user symbols. A cheap
/// snapshot without a borrow of the project (for loops that change the project).
#[derive(Clone, Default)]
pub struct Symbols {
    pub user: Option<Defs>,
    pub scaled: Scaled,
    /// The project's list of standards for symbols; `None`: without a list.
    pub standards: Option<Arc<SymbolStandards>>,
}

impl Symbols {
    /// Whether both tables share the same immutable definition snapshot.
    pub fn same_snapshot(&self, other: &Self) -> bool {
        let user = match (&self.user, &other.user) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        let standards = match (&self.standards, &other.standards) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        user && standards
    }

    pub fn get(&self, key: &str) -> Option<SymbolRef> {
        if let Some(d) = self.standards.as_deref().and_then(|s| s.resolve(key)) {
            return Some(SymbolRef::Builtin(d.1));
        }
        if let Some(d) = symbols::builtin(key) {
            return Some(SymbolRef::Builtin(d));
        }
        if !key.starts_with(PREFIX) {
            return None;
        }
        let user = self.user.as_ref()?;
        if let Some(d) = user.get(key) {
            return Some(SymbolRef::User(d.clone()));
        }
        let (base, factor) = scale_of(key);
        let def = user.get(base)?;
        let mut scaled = self.scaled.lock().unwrap_or_else(|e| e.into_inner());
        if scaled.len() >= MAX_SCALED && !scaled.contains_key(key) {
            scaled.clear();
        }
        let d = scaled.entry(key.to_string()).or_insert_with(|| Arc::new(scale_def(def, factor, key)));
        Some(SymbolRef::User(d.clone()))
    }
}

impl PartialEq for SymbolCache {
    /// Caches never make projects differ.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for SymbolCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SymbolCache")
    }
}

/// `name`, or with the first free number after it (`Heater (copy) 2`) when a symbol of the library `library` has it
/// already: the names of the symbols of a library stay apart in the lists, as their keys do.
pub fn unique_name(existing: &[UserSymbol], library: &str, name: &str) -> String {
    let name = name.trim();
    let taken = |n: &str| existing.iter().any(|u| u.library.trim() == library.trim() && u.name.trim() == n);
    if !taken(name) {
        return name.to_string();
    }
    (2..).map(|n| format!("{name} {n}")).find(|n| !taken(n)).unwrap_or_default()
}

/// A new unique key for a symbol name, e.g. `user:motor_starter_2`.
pub fn new_key(existing: &[UserSymbol], name: &str) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    let base = format!("{PREFIX}{}", if slug.is_empty() { "symbol" } else { &slug });
    let mut key = base.clone();
    let mut n = 2;
    while existing.iter().any(|u| u.key == key) {
        key = format!("{base}_{n}");
        n += 1;
    }
    key
}

/// Editable copy of a built-in (or other) symbol.
pub fn from_def(def: &SymbolDef, existing: &[UserSymbol]) -> UserSymbol {
    let name = unique_name(existing, "User", &format!("{} (copy)", def.name));
    UserSymbol {
        key: new_key(existing, &name),
        ema_revision: None,
        source_data: None,
        based_on: def.key.to_string(),
        name,
        library: "User".into(),
        sort_key: String::new(),
        number: String::new(),
        letter: def.letter.into(),
        class: existing.iter().find(|u| u.key == def.key).map(|u| u.class.clone()).unwrap_or_default(),
        func: def.func,
        single_line: def.category == Category::SingleLine,
        domain: match def.category {
            Category::Fluid => SymbolDomain::Fluid,
            Category::Process => SymbolDomain::Process,
            _ => SymbolDomain::Electrical,
        },
        plc_point: def.plc_point,
        plc_channel: def.plc_channel.clone(),
        plc_channels: def.plc_channels.clone(),
        default_label: def.default_label.into(),
        default_function_text: existing.iter().find(|u| u.key == def.key).map(|u| u.default_function_text.clone()).unwrap_or_default(),
        default_values: existing.iter().find(|u| u.key == def.key).map(|u| u.default_values.clone()).unwrap_or_default(),
        auto_number: def.auto_number,
        show_tag: def.show_tag,
        show_pin_labels: def.show_pin_labels,
        prims: def.prims.clone(),
        pins: def.pins.iter().map(|x| UserPin { pos: x.pos, label: x.label.into(), internal: x.internal }).collect(),
        fluid_ports: def.fluid_ports.clone(),
        pin_directions: def.pin_directions.clone(),
        pin_label_sides: def.pin_label_sides.clone(),
        directed_junction: def.directed_junction,
        bridges: def.bridges.clone(),
        category: None,
        function_kind: None,
        latching: false,
    }
}

/// Number of placed instances of a symbol, at any scale.
pub fn usage(prj: &Project, key: &str) -> usize {
    prj.pages.iter().flat_map(|pg| pg.symbols.iter()).filter(|s| scale_of(&s.sym).0 == key).count()
}

/// The number of placed instances of every symbol the pages use, at any scale ([`usage`] of all of them in one
/// pass): the keys of user and built-in symbols alike.
pub fn usage_counts(prj: &Project) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for s in prj.pages.iter().flat_map(|pg| pg.symbols.iter()) {
        *counts.entry(scale_of(&s.sym).0.to_string()).or_insert(0) += 1;
    }
    counts
}

/// The key of the user symbol of `prj` that a symbol selected on page `page` is placed
/// with, if any: the first selected symbol of the page decides, and a placed key with a
/// scale (`user:di@0.5`) gives the key of its definition. A built-in symbol and a user
/// symbol that is gone from the project give `None`.
pub fn selected(prj: &Project, page: usize, selection: &BTreeSet<u64>) -> Option<String> {
    let s = prj.pages.get(page)?.symbols.iter().find(|s| selection.contains(&s.id))?;
    let key = scale_of(&s.sym).0;
    prj.symbols.iter().any(|u| u.key == key).then(|| key.to_string())
}

/// Adds or replaces symbols of a library file; returns (added, replaced). A library `list` has
/// keeps its manual order, the new symbols follow by name; a new library brings its own order.
pub fn merge(list: &mut Vec<UserSymbol>, lib: SymbolLibrary) -> (usize, usize) {
    let (mut added, mut replaced) = (0, 0);
    let own: HashSet<String> = list.iter().map(|u| u.library.clone()).collect();
    for mut u in lib.symbols {
        if own.contains(&u.library) {
            u.sort_key.clear();
        }
        if !u.key.starts_with(PREFIX) {
            u.key = new_key(list, &u.name);
        }
        match list.iter_mut().find(|x| x.key == u.key) {
            Some(x) => {
                x.replace_with(u);
                replaced += 1;
            }
            None => {
                list.push(u);
                added += 1;
            }
        }
    }
    (added, replaced)
}

/// Problems that make a symbol unusable or awkward to connect.
pub fn problems(u: &UserSymbol) -> Vec<String> {
    let mut v = Vec::new();
    if u.name.trim().is_empty() {
        v.push(tr("The symbol has no name.").into());
    }
    if u.pins.is_empty() && !matches!(u.func, Func::Overview | Func::Graphic) {
        v.push(tr("The symbol has no connection points.").into());
    }
    for (i, a) in u.pins.iter().enumerate() {
        if a.pos.x % GRID != 0.0 || a.pos.y % GRID != 0.0 {
            v.push(tr_fmt!("Connection point {} is not on the {} mm grid.", i + 1, GRID));
        }
        if u.pins[..i].iter().any(|b| b.pos.same(a.pos)) {
            v.push(tr_fmt!("Connection point {} lies on another one.", i + 1));
        }
    }
    if u.func.has_tag() && u.letter.trim().is_empty() {
        v.push(tr("No identifying letter for the device tag.").into());
    }
    v
}

/// Item of a symbol under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Prim(usize),
    Pin(usize),
}

/// Distance from `q` to a graphic primitive.
pub fn prim_distance(prim: &Prim, q: P) -> f32 {
    match prim {
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => {
            if inside(corners, q) { 0.0 } else {
                (0..4).map(|i| dist_to_segment(q, corners[i], corners[(i + 1) % 4])).fold(f32::INFINITY, f32::min)
            }
        }
        Prim::Line { a, b, .. } => dist_to_segment(q, *a, *b),
        Prim::Poly { pts, closed, fill } | Prim::Path {pts,closed,fill,..} => {
            let mut d = pts.windows(2).map(|s| dist_to_segment(q, s[0], s[1])).fold(f32::INFINITY, f32::min);
            if *closed && pts.len() > 2 {
                d = d.min(dist_to_segment(q, pts[pts.len() - 1], pts[0]));
                if *fill && inside(pts, q) {
                    d = 0.0;
                }
            }
            d
        }
        Prim::Circle { c, r, fill, .. } => {
            let d = (q.dist(*c) - r).abs();
            if *fill && q.dist(*c) <= *r { 0.0 } else { d }
        }
        Prim::Text { pos, text, size, anchor, angle, .. } => {
            let (s,c) = angle.unwrap_or_default().to_radians().sin_cos();
            let d = q - *pos;
            text_distance(*pos,text,*size,*anchor,*pos + p(c*d.x-s*d.y,s*d.x+c*d.y))
        }
        Prim::Field { pos, size, anchor, kind, angle } => {
            let sample = if matches!(kind, FieldKind::Tag | FieldKind::TagName | FieldKind::Product(_)) { "-K1" } else { "1" };
            let (s, c) = angle.unwrap_or_default().to_radians().sin_cos();
            let d = q - *pos;
            text_distance(*pos, sample, *size, *anchor, *pos + p(c * d.x - s * d.y, s * d.x + c * d.y))
        }
        Prim::PropertyBlock(block) => {
            let (sin, cos) = block.angle.to_radians().sin_cos();
            (0..block.rows.len()).map(|i| {
                let pos = block.row_pos(i, block.rows.len());
                let delta = q - pos;
                text_distance(pos, "…", block.size, block.anchor, pos + p(cos * delta.x - sin * delta.y, sin * delta.x + cos * delta.y))
            }).fold(f32::INFINITY, f32::min)
        }
    }
}

fn text_distance(pos: P, text: &str, size: f32, anchor: Anchor, q: P) -> f32 {
    let w = text.chars().count().max(1) as f32 * size * crate::text::LETTER;
    let x0 = match anchor {
        Anchor::Left => pos.x,
        Anchor::Center => pos.x - w / 2.0,
        Anchor::Right => pos.x - w,
    };
    let dx = (x0 - q.x).max(q.x - (x0 + w)).max(0.0);
    let dy = ((q.y - pos.y).abs() - size * 0.6).max(0.0);
    (dx * dx + dy * dy).sqrt()
}

fn inside(pts: &[P], q: P) -> bool {
    let mut c = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[j]);
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
            c = !c;
        }
        j = i;
    }
    c
}

/// Pins first (they are small), then the nearest graphic within `tol`.
pub fn hit(u: &UserSymbol, q: P, tol: f32) -> Option<Hit> {
    if let Some(i) = u.pins.iter().position(|x| x.pos.dist(q) <= tol.max(1.0)) {
        return Some(Hit::Pin(i));
    }
    u.prims
        .iter()
        .enumerate()
        .map(|(i, prim)| (i, prim_distance(prim, q)))
        .filter(|(_, d)| *d <= tol)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| Hit::Prim(i))
}

/// Moves a primitive by `d`.
pub fn translate(prim: &mut Prim, d: P) {
    match prim {
        Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => {
            for q in corners { *q = *q + d; }
        }
        Prim::Line { a, b, .. } => {
            *a = *a + d;
            *b = *b + d;
        }
        Prim::Poly { pts, .. } | Prim::Path {pts,..} => pts.iter_mut().for_each(|q| *q = *q + d),
        Prim::Circle { c, .. } => *c = *c + d,
        Prim::Text { pos, .. } | Prim::Field { pos, .. } => *pos = *pos + d,
        Prim::PropertyBlock(block) => block.pos = block.pos + d,
    }
}

/// Removes a pin and fixes the bridges that refer to pins after it.
pub fn remove_pin(u: &mut UserSymbol, i: usize) {
    if i >= u.pins.len() {
        return;
    }
    u.pins.remove(i);
    u.fluid_ports = u.fluid_ports.iter().filter(|(pin, _)| **pin != i).map(|(pin, kind)| (if *pin > i { *pin - 1 } else { *pin }, *kind)).collect();
    u.pin_directions = u.pin_directions.iter().filter(|(pin,_)|**pin!=i).map(|(pin,mask)|(if *pin>i {*pin-1}else{*pin},*mask)).collect();
    u.pin_label_sides = u.pin_label_sides.iter().filter(|(pin, _)| **pin != i).map(|(pin, side)| (if *pin > i { *pin - 1 } else { *pin }, *side)).collect();
    u.bridges.retain(|(a, b)| *a != i && *b != i);
    for (a, b) in &mut u.bridges {
        if *a > i {
            *a -= 1;
        }
        if *b > i {
            *b -= 1;
        }
    }
}

/// Next free numeric pin designation ("1", "2", …).
pub fn next_pin_label(u: &UserSymbol) -> String {
    let max = u.pins.iter().filter_map(|x| x.label.parse::<u32>().ok()).max().unwrap_or(0);
    (max + 1).to_string()
}

pub fn snap(q: P, step: f32) -> P {
    p((q.x / step).round() * step, (q.y / step).round() * step)
}

/// The symbol `key` of the project as a shipped symbol (roadmap 3.32), to be written by
/// `storage::library::shipped_symbol_file`: under the key `shipped_key` (none: [`shipped_key_of`]), without its
/// library, sort key and the built-in symbol it copies, in the category `category` (none: its own, else the one its
/// domain gives; never User symbols), of the function kind `function_kind` (none: its own, else that of the built-in
/// symbol it copies, whose class and latching it takes too when it has none). A key a shipped symbol has in another
/// standard than `standard` gives another drawing of it: with its connection points (designations and places), its
/// function kind and its class; General draws only keys no other standard has. Refused for a key `standard` draws already, an old key of a national set or of NFPA
/// ([`symbols::alias`]), one of a user symbol, a symbol with [`problems`] and a device symbol without a function kind.
pub fn shipped_symbol(prj: &Project, key: &str, shipped_key: Option<&str>, standard: &str, category: Option<Category>, function_kind: Option<openecraft_parts::FnKind>) -> Result<UserSymbol, String> {
    let mut symbol = prj.symbols.iter().find(|s| s.key == key).cloned().ok_or_else(|| tr_fmt!("No symbol {} in the project", key))?;
    let shipped_key = shipped_key.map(str::trim).filter(|k| !k.is_empty()).map_or_else(|| shipped_key_of(key), str::to_string);
    if !(shipped_key.starts_with(|c: char| c.is_ascii_lowercase()) && shipped_key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')) {
        return Err(tr_fmt!("{} is no key of a shipped symbol: lowercase letters, digits and _", shipped_key));
    }
    if symbols::alias(&shipped_key).is_some() {
        return Err(tr_fmt!("A shipped symbol has the key {} already", shipped_key));
    }
    if symbols::drawing(standard, &shipped_key).is_some() {
        return Err(tr_fmt!("The standard {} has a drawing of {} already", standard, shipped_key));
    }
    if standard == GENERAL && symbols::builtin(&shipped_key).is_some() {
        return Err(tr_fmt!("{} is drawn in {} already: General holds the symbols no other standard draws", shipped_key, symbols::standards_of(&shipped_key).join(", ")));
    }
    if let Some(problem) = problems(&symbol).into_iter().next() {
        return Err(problem);
    }
    // Another drawing of a shipped key: a project that changes its standard keeps its wires and its functions.
    let mut function_kind = function_kind;
    if let Some(shipped) = symbols::builtin(&shipped_key) {
        let same = symbol.pins.len() == shipped.pins.len() && symbol.pins.iter().zip(&shipped.pins).all(|(a, b)| a.pos == b.pos && a.label == b.label);
        if !same {
            return Err(tr_fmt!("Another drawing of {} needs its connection points: the same designations in the same places", shipped_key));
        }
        let given = function_kind.or(symbol.function_kind);
        if let (Some(kind), Some(given)) = (symbols::iec_kind(&shipped_key), given) {
            // Both as the connection points make them: a 4-pole main switch is written as a 3-pole one.
            let points: Vec<&str> = symbol.pins.iter().map(|p| p.label.as_str()).collect();
            if given.for_points(points.iter().copied()) != kind.for_points(points.iter().copied()) {
                return Err(tr_fmt!("{} has the function kind {} in every standard, not {}", shipped_key, tr(kind.title()), tr(given.title())));
            }
        }
        // The kind as its first drawing names it.
        function_kind = symbols::iec_kind(&shipped_key).or(given);
        symbol.function_kind = function_kind;
        if let Some(class) = symbols::shipped_class(&shipped_key) {
            symbol.class = class.to_string();
        }
    }
    let category = category.or(symbol.category).unwrap_or_else(|| to_def(&symbol).category);
    if category == Category::User {
        return Err(tr("A shipped symbol needs a category of the Insert center other than User symbols").to_string());
    }
    let base = Some(symbol.based_on.as_str()).filter(|b| !b.is_empty());
    symbol.function_kind = function_kind.or(symbol.function_kind).or_else(|| base.and_then(symbols::iec_kind));
    // Devices of these categories have a function definition (parts and function templates).
    let device = matches!(category, Category::Coils | Category::Contacts | Category::Switches | Category::Sensors | Category::Protection | Category::Loads | Category::Measuring | Category::Power);
    if device && symbol.function_kind.is_none() {
        return Err(tr_fmt!("A shipped symbol of the category {} needs a function kind", category.title()));
    }
    if let Some(base) = base {
        if symbol.class.is_empty() {
            symbol.class = symbols::shipped_class(base).unwrap_or_default().to_string();
        }
        symbol.latching |= symbols::latching(base);
    }
    symbol.category = Some(category);
    symbol.key = shipped_key;
    symbol.library.clear();
    symbol.sort_key.clear();
    // A shipped symbol has its number in `item_schemes/symbols.tsv`.
    symbol.number.clear();
    symbol.based_on.clear();
    Ok(symbol)
}

/// The key a symbol of the project `key` has as a shipped symbol by default: without [`PREFIX`], in lowercase,
/// every other character than a letter or digit a `_`.
pub fn shipped_key_of(key: &str) -> String {
    let key = key.strip_prefix(PREFIX).unwrap_or(key);
    key.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect()
}

#[cfg(test)]
mod tests;
