//! Connectivity analysis: builds electrical nets (potentials) from wires, connection
//! points, terminals, potential connection points and interruption points. Wires
//! between the ports of fluid power and process symbols form fluid nets (hoses,
//! pipes) that are kept apart from the electrical ones.

pub mod ends;
pub mod junctions;
pub mod paths;
pub use paths::LocalRoutes;
mod contacts;
pub mod queries;
pub use queries::NetQueries;
pub mod landing;
pub use landing::landings;

use crate::geom::P;
use crate::device_boxes;
use crate::model::{Page, Project, SymbolInst};
pub use crate::model::connection::ConnectionKey;
use crate::symbols::{Func, SymbolDef};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

/// The function property naming the connection points of a symbol left free on purpose
/// (designations separated by spaces): they are not reported as open.
pub const UNUSED_PINS: &str = "function.unused_pins";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PinRef {
    pub page: usize,
    /// Index into `page.symbols`.
    pub sym: usize,
    pub pin: usize,
}

impl PinRef {
    /// World position of the connection point in `prj`; `None` where `prj` has no such page,
    /// symbol or pin any more. Only a guard against a netlist older than `prj`: after a deletion
    /// the index can name another symbol, whose connection point is returned then.
    pub fn world(self, prj: &Project) -> Option<crate::geom::P> {
        let s = prj.pages.get(self.page)?.symbols.get(self.sym)?;
        let d = prj.symbol(&s.sym)?;
        let pin = d.pins.get(self.pin)?;
        Some(s.pos + pin.pos.transform(s.rot, s.mirror))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    pub name: String,
    /// True if the name comes from a potential or interruption point.
    pub named: bool,
    pub pins: Vec<PinRef>,
    /// Connection points shown again on pin views: electrically the points they show,
    /// not connection points of the net of their own.
    pub view_pins: Vec<PinRef>,
    /// (page index, wire id)
    pub wires: Vec<(usize, u64)>,
    /// Connects ports of fluid symbols (hose / pipe).
    pub fluid: bool,
    /// Connects fluid ports with electrical connection points (an error).
    pub mixed: bool,
}

#[derive(Clone, Default, PartialEq)]
pub struct Netlist {
    pub nets: Vec<Net>,
    pub wire_net: HashMap<u64, usize>,
    /// (symbol id, pin index) -> net
    pub pin_net: HashMap<(u64, usize), usize>,
    /// All connection points on a net, including junction and internal bridge pins.
    /// These are attachment points, not additional device endpoints.
    pub connection_point_net: HashMap<(u64, usize), usize>,
    /// (symbol id, pin index) of pins that touch nothing else.
    pub unconnected: Vec<(usize, u64, usize)>,
}

struct Uf {
    parent: Vec<usize>,
}

impl Uf {
    fn add(&mut self) -> usize {
        self.parent.push(self.parent.len());
        self.parent.len() - 1
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }
    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

/// What one schematic page contributes to a netlist: its connection points joined by
/// wires and by the bridges inside symbols. It depends only on the page and the symbol
/// definitions, so the `page_scan` query keeps it while both stay the same.
/// A connection point on a pin view.
#[derive(Clone, PartialEq)]
struct ShownPin {
    /// (device, designation)
    key: (String, String),
    sym: usize,
    id: u64,
    pin: usize,
    node: usize,
    /// A wire ends here.
    wired: bool,
}

/// (device, designation) of a connection point a pin view can show.
fn device_pin_key(def: &SymbolDef, s: &SymbolInst, pin: usize) -> Option<(String, String)> {
    if s.tag.is_empty() || !device_boxes::names_device_pins(def.func) {
        return None;
    }
    s.pins.get(pin).filter(|d| !d.is_empty()).map(|d| (s.tag.clone(), d.clone()))
}

/// A connection point on a pin view is the point it shows, on any page. Returns the
/// (device, designation) of those with a wire at a view.
fn join_views<'a>(uf: &mut Uf, offsets: &[(usize, &'a Arc<PageScan>, usize)]) -> HashSet<(&'a str, &'a str)> {
    let mut wired = HashSet::new();
    if offsets.iter().all(|(_, scan, _)| scan.shown.is_empty()) {
        return wired;
    }
    let mut shown: HashMap<&(String, String), usize> = HashMap::new();
    for (_, scan, first) in offsets {
        for (key, n) in &scan.device_pins {
            shown.entry(key).or_insert(first + n);
        }
    }
    for (_, scan, first) in offsets {
        for v in &scan.shown {
            if let Some(&node) = shown.get(&v.key) {
                uf.union(node, first + v.node);
                if v.wired {
                    wired.insert((v.key.0.as_str(), v.key.1.as_str()));
                }
            }
        }
    }
    wired
}

/// What the pin views of a net show.
fn shown_keys<'a>(prj: &Project, views: impl Iterator<Item = &'a PinRef>) -> HashSet<(String, String)> {
    views.filter_map(|v| {
        let s = &prj.pages[v.page].symbols[v.sym];
        s.pins.get(v.pin).map(|d| (s.tag.clone(), d.clone()))
    }).collect()
}

/// Name joining a connection point with the pin views showing it.
fn shown_name(shown: &HashSet<(String, String)>, s: &SymbolInst, pin: usize) -> Option<String> {
    s.pins.get(pin).filter(|d| shown.contains(&(s.tag.clone(), (*d).clone()))).map(|d| format!("pin:{}\0{}", s.tag, d))
}

/// The tag and designation of the bottom terminal of every block of the project, by its symbol ID
/// ([`SymbolInst::block`]): the key of a terminal on an upper level ([`Project::terminal_key`])
/// names it, and a page is scanned alone, without the page the bottom terminal may be on.
pub type BlockBases = std::collections::BTreeMap<u64, (String, String)>;

/// Whether `s` stands on an upper level of the block of another symbol: its key
/// ([`crate::model::terminal_blocks::key`]) reads the bottom terminal of the block.
fn on_block(s: &SymbolInst) -> bool {
    s.block != 0 && s.block != s.id && s.own_level().is_some()
}

/// The [`BlockBases`] of `prj`.
pub fn block_bases(prj: &Project) -> BlockBases {
    let symbols = || prj.pages.iter().flat_map(|pg| pg.symbols.iter());
    let blocks: std::collections::BTreeSet<u64> = symbols().filter(|s| on_block(s)).map(|s| s.block).collect();
    if blocks.is_empty() {
        return BlockBases::new();
    }
    let mut out = BlockBases::new();
    for b in symbols().filter(|b| blocks.contains(&b.id)) {
        out.entry(b.id).or_insert_with(|| (b.tag.clone(), b.label.clone()));
    }
    out
}

#[derive(Clone, Default, PartialEq)]
struct PageScan {
    /// Groups of connected points on the page (local nodes `0..nodes`).
    nodes: usize,
    /// (symbol index, symbol id, pin, node, fluid port, touches nothing else)
    pins: Vec<(usize, u64, usize, usize, bool, bool)>,
    connection_points: Vec<(u64, usize, usize)>,
    /// (wire id, node)
    wires: Vec<(u64, usize)>,
    /// (strip, terminal designation) -> node
    terminals: Vec<((String, String), usize)>,
    /// (plug, pin designation) -> node
    plug_pins: Vec<((String, String), usize)>,
    /// `pot:` / `int:` names -> node
    named: Vec<(String, usize)>,
    /// Connection points on pin views.
    shown: Vec<ShownPin>,
    /// (device, designation) -> node of the connection points a pin view can show.
    device_pins: Vec<((String, String), usize)>,
}

impl PageScan {
    fn new(prj: &Project, page: &Page, bridge_terminals: bool, bases: &BlockBases) -> PageScan {
        if contacts::enabled(prj,page) {
            return contacts::scan(prj,page,bridge_terminals,bases);
        }
        let mut uf = Uf { parent: Vec::new() };
        let mut points: HashMap<(i64, i64), usize> = HashMap::new();
        let mut point = |uf: &mut Uf, q: P| *points.entry(q.key()).or_insert_with(|| uf.add());
        // Number of things touching each point (to find unconnected pins).
        let mut degree: HashMap<usize, usize> = HashMap::new();
        let mut pins = Vec::new();
        let mut wires = Vec::new();
        let mut scan = PageScan::default();
        let mut ends = wire_ends(page);
        // Crossings and bridges connect the wires passing through their point.
        for j in page.junctions.iter().filter(|j| j.connects()) {
            ends.entry(j.pos.key()).or_insert((j.pos, 0)).1 += 1;
        }
        // An internal attachment point joins a conductor passing through it (e.g. a
        // terminal jumper rail); other pins need a wire end.
        for s in &page.symbols {
            let Some(def) = prj.symbol(&s.sym) else { continue };
            if matches!(s.func(&def), Func::Overview | Func::Graphic) {
                continue;
            }
            for i in (0..def.pins.len()).filter(|&i| def.pins[i].internal) {
                let q = def.pin_world(i, s.pos, s.rot, s.mirror);
                ends.entry(q.key()).or_insert((q, 0));
            }
        }
        let pins_only = device_points(prj, page);
        for w in &page.wires {
            let na = point(&mut uf, w.a);
            let nb = point(&mut uf, w.b);
            uf.union(na, nb);
            *degree.entry(na).or_default() += 1;
            *degree.entry(nb).or_default() += 1;
            for (q, _) in ends.values() {
                if w.contact_inside(*q) && !pins_only.contains(&q.key()) {
                    let nq = point(&mut uf, *q);
                    uf.union(na, nq);
                    *degree.entry(nq).or_default() += 2;
                }
            }
            wires.push((w.id, na));
        }
        for (si, s) in page.symbols.iter().enumerate() {
            let Some(def) = prj.symbol(&s.sym) else { continue };
            if matches!(s.func(&def), Func::Overview | Func::Graphic) {
                continue;
            }
            let mut nodes = Vec::new();
            let view = device_boxes::is_view_point(prj, page, s);
            for i in 0..def.pins.len() {
                let q = def.pin_world(i, s.pos, s.rot, s.mirror);
                let n = point(&mut uf, q);
                *degree.entry(n).or_default() += 1;
                nodes.push(n);
                scan.connection_points.push((s.id, i, n));
                if def.func != Func::Junction && !def.pins[i].internal {
                    match device_pin_key(&def, s, i) {
                        Some(key) if view => scan.shown.push(ShownPin { key, sym: si, id: s.id, pin: i, node: n, wired: false }),
                        key => {
                            scan.device_pins.extend(key.map(|key| (key, n)));
                            pins.push((si, s.id, i, n, def.is_fluid()));
                        }
                    }
                }
            }
            if bridge_terminals || !def.func.is_feedthrough() {
                for &(x, y) in &def.bridges {
                    uf.union(nodes[x], nodes[y]);
                }
            }
            if def.func == Func::Terminal && !nodes.is_empty() {
                let base = bases.get(&s.block).filter(|(tag, _)| s.block != s.id && *tag == s.tag).map(|(_, label)| label.as_str());
                scan.terminals.push(((s.tag.clone(), crate::model::terminal_blocks::key(s, base)), nodes[0]));
            }
            if matches!(def.func, Func::Plug(_)) && !nodes.is_empty() && !s.tag.is_empty() {
                scan.plug_pins.push(((s.tag.clone(), s.label.clone()), nodes[0]));
            }
            // A user symbol may have no pin at all.
            match (def.func, nodes.first()) {
                (Func::Potential, Some(&n)) if !s.label.is_empty() => scan.named.push((format!("pot:{}", s.label), n)),
                (Func::Interruption, Some(&n)) if !s.label.is_empty() => scan.named.push((format!("int:{}", s.interruption_key()), n)),
                _ => {}
            }
        }
        // Local nodes: one per group of connected points.
        let mut local: HashMap<usize, usize> = HashMap::new();
        let mut node = |uf: &mut Uf, n: usize| {
            let r = uf.find(n);
            let next = local.len();
            *local.entry(r).or_insert(next)
        };
        scan.pins = pins.into_iter().map(|(si, id, i, n, fluid)| (si, id, i, node(&mut uf, n), fluid, degree.get(&n).copied().unwrap_or(0) <= 1)).collect();
        scan.wires = wires.into_iter().map(|(id, n)| (id, node(&mut uf, n))).collect();
        for (_, _, n) in &mut scan.connection_points {
            *n = node(&mut uf, *n);
        }
        for n in scan.terminals.iter_mut().chain(&mut scan.plug_pins).chain(&mut scan.device_pins).map(|(_, n)| n).chain(scan.named.iter_mut().map(|(_, n)| n)) {
            *n = node(&mut uf, *n);
        }
        for v in &mut scan.shown {
            v.wired = degree.get(&v.node).copied().unwrap_or(0) > 1;
            v.node = node(&mut uf, v.node);
        }
        scan.nodes = local.len();
        scan
    }
}

/// End points of all wires on a page plus the number of wires ending at each point.
pub fn wire_ends(page: &Page) -> HashMap<(i64, i64), (P, usize)> {
    let mut ends: HashMap<(i64, i64), (P, usize)> = HashMap::new();
    for w in &page.wires {
        for e in [w.a, w.b] {
            ends.entry(e.key()).or_insert((e, 0)).1 += 1;
        }
    }
    ends
}

/// Positions where a connection dot must be drawn (three or more connections; the
/// point of a crossing or bridge counts as one), in the order of their grid keys, so that
/// an export draws them in the same order every time.
pub fn junctions(prj: &Project, page: &Page) -> Vec<P> {
    let mut dots: Vec<((i64, i64), P)> = end_counts(prj, page).into_iter().filter(|(_, (_, n))| *n >= 3).map(|(key, (q, _))| (key, q)).collect();
    dots.sort_unstable_by_key(|(key, _)| *key);
    dots.into_iter().map(|(_, q)| q).collect()
}

/// Wire ends that touch nothing: no other wire, no connection point (wire id, end).
pub fn open_wire_ends(prj: &Project, page: &Page) -> Vec<(u64, P)> {
    if contacts::enabled(prj,page) {return contacts::open_wire_ends(prj,page);}
    let counts = end_counts(prj, page);
    let mut open: Vec<(u64, P)> = Vec::new();
    for w in &page.wires {
        for e in [w.a, w.b] {
            if counts.get(&e.key()).is_some_and(|(_, n)| *n == 1) {
                open.push((w.id, e));
            }
        }
    }
    open
}

/// Connection points of devices where a wire running across does not branch off: a
/// wire ending there belongs to the connection point, so a wire drawn from a terminal
/// is not joined to a wire that only passes over the terminal's point. A connection
/// symbol or an internal attachment point there still joins them.
fn device_points(prj: &Project, page: &Page) -> HashSet<(i64, i64)> {
    let mut joining: HashSet<(i64, i64)> = page.junctions.iter().filter(|j| j.connects()).map(|j| j.pos.key()).collect();
    let mut points = HashSet::new();
    for s in &page.symbols {
        let Some(def) = prj.symbol(&s.sym) else { continue };
        if matches!(s.func(&def), Func::Overview) || !def.func.has_tag() {
            continue;
        }
        for (i, pin) in def.pins.iter().enumerate() {
            let q = def.pin_world(i, s.pos, s.rot, s.mirror).key();
            if pin.internal {
                joining.insert(q);
            } else {
                points.insert(q);
            }
        }
    }
    points.retain(|q| !joining.contains(q));
    points
}

/// Wire ends with the number of connections there: wires ending or passing, pins.
fn end_counts(prj: &Project, page: &Page) -> HashMap<(i64, i64), (P, usize)> {
    if contacts::enabled(prj,page) {return contacts::counts(prj,page);}
    let mut ends = wire_ends(page);
    for j in page.junctions.iter().filter(|j| j.connects()) {
        ends.entry(j.pos.key()).or_insert((j.pos, 0)).1 += 1;
    }
    let mut count: HashMap<(i64, i64), (P, usize)> = ends.clone();
    // Ends by their x and y key: a horizontal or vertical wire (the usual case) only
    // passes through ends in its own row or column (±1 key for the 0.01 mm tolerance
    // of `on_segment_interior`), so only those are tested against it.
    let mut by_x: HashMap<i64, Vec<(i64, i64)>> = HashMap::new();
    let mut by_y: HashMap<i64, Vec<(i64, i64)>> = HashMap::new();
    for k in ends.keys() {
        by_x.entry(k.0).or_default().push(*k);
        by_y.entry(k.1).or_default().push(*k);
    }
    let all: Vec<(i64, i64)> = ends.keys().copied().collect();
    let pins_only = device_points(prj, page);
    let near =|by: &HashMap<i64, Vec<(i64, i64)>>, c: i64| (c - 1..=c + 1).flat_map(|c| by.get(&c).into_iter().flatten().copied()).collect::<Vec<_>>();
    for w in &page.wires {
        let (a, b) = (w.a.key(), w.b.key());
        let candidates = if a.0 == b.0 {
            near(&by_x, a.0)
        } else if a.1 == b.1 {
            near(&by_y, a.1)
        } else {
            all.clone()
        };
        for k in candidates {
            if w.contact_inside(ends[&k].0) && !pins_only.contains(&k) {
                count.get_mut(&k).unwrap().1 += 2;
            }
        }
    }
    for s in &page.symbols {
        if let Some(def) = prj.symbol(&s.sym) {
            for i in 0..def.pins.len() {
                let q = def.pin_world(i, s.pos, s.rot, s.mirror);
                if let Some(c) = count.get_mut(&q.key()) {
                    c.1 += 1;
                }
            }
        }
    }
    count
}

impl Netlist {
    /// Builds the netlist. With `bridge_terminals == false` the two sides of a terminal
    /// are kept as separate nets (used for terminal diagrams and wire numbers); with
    /// `true` the jumpers of terminal strips connect their terminals as well.
    pub fn build(prj: &Project, bridge_terminals: bool) -> Netlist {
        let bases = block_bases(prj);
        let pages: Vec<(usize, Arc<PageScan>)> =
            prj.pages.iter().enumerate().filter(|(_, p)| prj.analysed(p)).map(|(pi, p)| (pi, Arc::new(PageScan::new(prj, p, bridge_terminals, &bases)))).collect();
        let jumpers = if bridge_terminals { crate::strips::jumper_groups(prj) } else { Vec::new() };
        let rails = if bridge_terminals { crate::strips::rail_groups(prj) } else { Vec::new() };
        let mates = if bridge_terminals { crate::model::plugs::coupled(prj) } else { Vec::new() };
        Netlist::assemble(bridge_terminals, &pages, &|pi| &prj.pages[pi], &jumpers, &rails, &mates)
    }

    /// Joins the scans of the schematic pages (page index, scan) into the netlist.
    /// `page_at` gives the page of an index, `jumpers` the terminals of each strip that
    /// are bridged (empty when the sides are kept apart), `mates` the plugs coupled to a
    /// counterpart ([`crate::model::plugs::coupled`]), whose pins of one designation mate.
    fn assemble<'p>(bridge_terminals: bool, pages: &[(usize, Arc<PageScan>)], page_at: &dyn Fn(usize) -> &'p Page, jumpers: &[(String, Vec<String>)], rails: &[Vec<(String, String)>], mates: &[(String, String)]) -> Netlist {
        let mut uf = Uf { parent: Vec::new() };
        let mut named: HashMap<String, usize> = HashMap::new();
        // (page index, scan, first node of the page)
        let mut offsets = Vec::with_capacity(pages.len());
        // (strip, terminal designation) -> node, for jumpers
        let mut terminals: HashMap<(String, String), usize> = HashMap::new();
        // (plug, pin designation) -> nodes of its pins (male and female are mated)
        let mut plug_pins: HashMap<(String, String), Vec<usize>> = HashMap::new();
        for (pi, scan) in pages {
            let first = uf.parent.len();
            for _ in 0..scan.nodes {
                uf.add();
            }
            for (key, n) in &scan.terminals {
                terminals.insert(key.clone(), first + n);
            }
            for ((plug, pin), n) in &scan.plug_pins {
                // A counterpart's pins are kept under the tag of the plug it is coupled to.
                let plug = mates.iter().find(|(_, b)| b == plug).map_or(plug, |(a, _)| a);
                plug_pins.entry((plug.clone(), pin.clone())).or_default().push(first + n);
            }
            for (name, n) in &scan.named {
                let node = match named.get(name) {
                    Some(&node) => node,
                    None => {
                        let node = uf.add();
                        named.insert(name.clone(), node);
                        node
                    }
                };
                uf.union(node, first + n);
            }
            offsets.push((*pi, scan, first));
        }

        if bridge_terminals {
            for nodes in plug_pins.values() {
                for w in nodes.windows(2) {
                    uf.union(w[0], w[1]);
                }
            }
            for (strip, labels) in jumpers {
                let nodes: Vec<usize> = labels.iter().filter_map(|l| terminals.get(&(strip.clone(), l.clone())).copied()).collect();
                for w in nodes.windows(2) {
                    uf.union(w[0], w[1]);
                }
            }
            // PE terminals on the mounting rail of a board.
            for group in rails {
                let nodes: Vec<usize> = group.iter().filter_map(|k| terminals.get(k).copied()).collect();
                for w in nodes.windows(2) {
                    uf.union(w[0], w[1]);
                }
            }
        }

        let wired_views = join_views(&mut uf, &offsets);

        let mut nl = Netlist::default();
        let mut root_net: HashMap<usize, usize> = HashMap::new();
        let mut net_for = |uf: &mut Uf, nets: &mut Vec<Net>, node: usize| -> usize {
            let r = uf.find(node);
            *root_net.entry(r).or_insert_with(|| {
                nets.push(Net::default());
                nets.len() - 1
            })
        };
        let mut electric = vec![];
        for (pi, scan, first) in &offsets {
            for &(si, sym_id, pin, node, fluid, unconnected) in &scan.pins {
                let ni = net_for(&mut uf, &mut nl.nets, first + node);
                nl.nets[ni].pins.push(PinRef { page: *pi, sym: si, pin });
                electric.resize(nl.nets.len(), false);
                if fluid {
                    nl.nets[ni].fluid = true;
                } else {
                    electric[ni] = true;
                }
                nl.pin_net.insert((sym_id, pin), ni);
                let s = &page_at(*pi).symbols[si];
                // Connection points left free on purpose (`function.unused_pins`, the
                // spare traveller of a two-way switch) are not open.
                let unused = s.pins.get(pin).is_some_and(|d| s.values.get(UNUSED_PINS).is_some_and(|v| v.split_whitespace().any(|u| u == d)));
                if unconnected && !unused && !s.pins.get(pin).is_some_and(|d| wired_views.contains(&(s.tag.as_str(), d.as_str()))) {
                    nl.unconnected.push((*pi, sym_id, pin));
                }
            }
        }
        for (pi, scan, first) in &offsets {
            for v in &scan.shown {
                let ni = net_for(&mut uf, &mut nl.nets, first + v.node);
                nl.nets[ni].view_pins.push(PinRef { page: *pi, sym: v.sym, pin: v.pin });
                nl.pin_net.insert((v.id, v.pin), ni);
            }
        }
        for (pi, scan, first) in &offsets {
            for &(wid, node) in &scan.wires {
                let ni = net_for(&mut uf, &mut nl.nets, first + node);
                nl.nets[ni].wires.push((*pi, wid));
                nl.wire_net.insert(wid, ni);
            }
        }
        for (_, scan, first) in &offsets {
            for &(symbol, pin, node) in &scan.connection_points {
                if let Some(&net) = root_net.get(&uf.find(first + node)) {
                    nl.connection_point_net.insert((symbol, pin), net);
                }
            }
        }
        for (ni, net) in nl.nets.iter_mut().enumerate() {
            net.mixed = net.fluid && electric.get(ni).copied().unwrap_or(false);
        }
        // Names: potentials win over interruption points. Two different potentials in
        // one net stay visible as "A / B" (short circuit).
        let mut pots: HashMap<usize, Vec<String>> = HashMap::new();
        let mut ints: HashMap<usize, Vec<String>> = HashMap::new();
        for (name, node) in &named {
            let r = uf.find(*node);
            if let Some(&ni) = root_net.get(&r) {
                match name.split_once(':') {
                    Some(("pot", n)) => pots.entry(ni).or_default().push(n.to_string()),
                    Some((_, n)) => {
                        let label = n.strip_prefix('\0').and_then(|n| n.split_once('\0')).map_or(n, |(_, label)| label);
                        ints.entry(ni).or_default().push(label.to_string());
                    }
                    None => {}
                }
            }
        }
        for (ni, net) in nl.nets.iter_mut().enumerate() {
            if let Some(v) = pots.get_mut(&ni) {
                v.sort();
                net.name = v.join(" / ");
                net.named = true;
            } else if let Some(v) = ints.get_mut(&ni) {
                v.sort();
                net.name = v[0].clone();
                net.named = true;
            }
        }
        let (mut counter, mut fluid) = (0, 0);
        for net in &mut nl.nets {
            if net.named {
            } else if net.fluid && !net.mixed {
                fluid += 1;
                net.name = format!("F{fluid}");
            } else {
                counter += 1;
                net.name = format!("N{counter}");
            }
        }
        nl
    }

    pub fn net_of_wire(&self, id: u64) -> Option<&Net> {
        self.wire_net.get(&id).map(|&i| &self.nets[i])
    }
}

/// A point-to-point connection between two device connection points.
#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    /// Identity: the two connection points, whichever end is the source
    /// ([`connection_key`]). Parallel cable cores between them have the same key.
    pub key: ConnectionKey,
    /// Net (from the netlist with bridged terminals): the name of its potential, else a
    /// generated one (`N14`).
    pub net: String,
    /// Potential as shown: [`Connection::net`], or the potential passed on to it through the
    /// poles of devices ([`crate::potentials::passed_potential`]).
    pub potential: String,
    /// The source of the connection ([`ends`]).
    pub a: PinRef,
    /// The target of the connection ([`ends`]).
    pub b: PinRef,
    pub color: String,
    pub cross_section: String,
    pub wire_type: String,
    pub number: String,
    /// Cable tag and core, if the wires are a cable core.
    pub cable: String,
    pub core: String,
    /// Harness the connection belongs to.
    pub harness: String,
    /// What joins its ends instead of a wire: the code of the jumper between two terminals
    /// ([`crate::model::JumperKind::code`], [`crate::model::JumperKind::RAIL`]); empty: a wire.
    pub joint: &'static str,
    /// Native wire segments on this physical route (page index, wire ID).
    pub wires: Vec<(usize,u64)>,
    pub route_traced: bool,
}

/// Point-to-point connections: the device connection points of each connection of
/// `open` (terminal sides apart) are chained in schematic order (potentials and
/// connectors are not physical wire ends). Devices placed in the same enclosure are
/// chained first, so the wiring stays inside the cabinet and one wire leaves for the
/// devices outside, those on the same busbar system one after the other after the
/// first of the others (its bars connect them, see [`crate::panel::virtual_wiring`]); connections assigned to a harness stay as they are
/// ([`crate::harness::keep_assigned`]). A connection with directed T-junctions takes
/// its wires from them instead ([`junctions::trace`]). Potential names come from `nl`.
/// Terminals on a jumper, a busbar or the mounting rail are connected already
/// ([`crate::strips::Joints`]): a connection between two of them is that jumper
/// ([`Connection::joint`]), and a chain takes no second wire to them.
/// Fluid nets are left out (see [`crate::fluid::hoses`]).
pub fn connections(prj: &Project, nl: &Netlist, open: &Netlist) -> Vec<Connection> {
    let mut out = Vec::new();
    let assigned = crate::harness::assigned(prj);
    let tees = junctions::Tees::new(prj);
    let paths = paths::Paths::new(prj, open);
    let pos = crate::panel::positions(&prj.layout);
    let points = crate::model::connection::Index::all(prj);
    let mut passed = HashMap::new();
    let joints = crate::strips::Joints::new(prj);
    for net in open.nets.iter().filter(|n| !n.fluid) {
        let on = tees.on_net(prj, net);
        let traced = paths.trace(prj, open, net, &on);
        let sourced = if traced.is_none() && on.is_empty() { sourced_pairs(prj, net) } else { None };
        let pairs: Vec<[PinRef; 2]> = if let Some(traced) = &traced {
            traced.pairs.clone()
        } else if let Some((pairs, _)) = &sourced {
            pairs.clone()
        } else if on.is_empty() {
            chained_order(prj, &assigned, net, &pos).windows(2).map(|w| [w[0], w[1]]).collect()
        } else {
            junctions::trace(prj, net, &on).pairs
        };
        if pairs.is_empty() {
            continue;
        }
        let values: HashMap<u64, crate::potentials::WireProps> = crate::potentials::net_values(prj, nl, net, &mut passed).into_iter().collect();
        // Traced routes, directed T-junctions and the cables of a page with a cable per
        // connection state the source of their pairs.
        let stated = traced.is_some() || sourced.is_some() || !on.is_empty();
        let first = pairs[0][0];
        let potential = nl
            .pin_net
            .get(&(prj.pages[first.page].symbols[first.sym].id, first.pin))
            .map(|&n| nl.nets[n].name.clone())
            .unwrap_or_else(|| net.name.clone());
        let own = match sourced {
            Some((_, own)) => Some(own),
            None if traced.is_none() => pair_cables(prj, net, &crate::wirenum::wires_of(prj, net), &pairs),
            None => None,
        };
        // Numbered per wire: the number of the wire between the pair as drawn.
        let parts = (traced.is_none() && prj.wire_numbering.per == crate::model::NumberPer::Wire).then(|| crate::wirenum::split(prj, net));
        // A traced route takes the points of the part that carries its number, as the
        // label, the tables and renumbering read it.
        let numbered = traced.is_some().then(|| crate::wirenum::units_of(prj, net));
        let mut reached = (!stated && !joints.is_empty()).then(|| crate::strips::Reached::new(prj, &joints, &pairs));
        for (i,pair) in pairs.iter().enumerate() {
            // A pair joined without a wire of its own keeps the properties of its net.
            let route = traced.as_ref().map(|t| &t.wire_routes[i]);
            let scoped = route.filter(|r| !r.is_empty()).map(|wires| Net {wires:wires.clone(),..Default::default()});
            let physical = scoped.as_ref().unwrap_or(net);
            let wires = crate::wirenum::wires_of(prj, physical);
            let at_pin = |p: PinRef| -> Option<String> {
                let s = &prj.pages[p.page].symbols[p.sym];
                let q = prj.symbol(&s.sym)?.pin_world(p.pin, s.pos, s.rot, s.mirror);
                prj.pages[p.page].wires.iter().find(|w| !w.cross_section.is_empty() && (w.a.same(q) || w.b.same(q)) && physical.wires.contains(&(p.page, w.id))).map(|w| w.cross_section.clone())
            };
            let core_wire=own.as_ref().map_or_else(||wires.iter().copied().find(|w|!w.cable.is_empty()),|v|v[i]).filter(|_|route.is_none_or(|r|!r.is_empty()));
            let (cable,core) = core_wire.map(|w| (w.cable.clone(),w.core.clone())).unwrap_or_default();
            // The values of the wire the pair runs on (#1059): its own core or that of its traced route, else the wire at an end, else the core of the connection.
            let at_end = |p: &PinRef| p.world(prj).and_then(|q| wires.iter().copied().find(|w| (w.a.same(q) || w.b.same(q) || w.contact_inside(q)) && physical.wires.contains(&(p.page, w.id))));
            let joint = if core_wire.is_none() { joints.between(prj, pair[0], pair[1]).unwrap_or_default() } else { "" };
            let first_way = reached.as_mut().is_none_or(|r| r.add(pair));
            let harness = crate::harness::of(prj, &pin_designation(prj, pair[0]), &pin_designation(prj, pair[1]));
            if !first_way && joint.is_empty() && core_wire.is_none() && harness.is_empty() {
                continue;
            }
            let props = own.as_ref().and_then(|v| v[i]).or(route.and(core_wire)).or_else(|| pair.iter().find_map(at_end)).or(core_wire).and_then(|w| values.get(&w.id).cloned()).unwrap_or_else(|| crate::potentials::props_of(prj, nl, physical));
            let shown = if props.passed { props.potential } else { potential.clone() };
            let (color,cross_section) = if joint.is_empty() { (props.color,props.cross_section) } else { Default::default() };
            let part = parts.as_ref().and_then(|v| v.iter().find(|u| u.pins.contains(&pair[0]) && u.pins.contains(&pair[1])));
            let unit = part.unwrap_or(physical);
            let number = crate::wirenum::wire_number(prj, unit);
            let held = numbered.as_ref().zip(scoped.as_ref()).and_then(|(units, s)| units.iter().find(|u| u.wires.contains(&s.wires[0])));
            let given = crate::model::connection::values_of(&crate::wirenum::points_in(prj, &points, held.map_or(unit, |u| &**u)));
            let number = crate::model::connection::effective(&given.number, number).text;
            let [a, b] = ends::orient(prj, *pair, stated);
            out.push(Connection {
                key: connection_key(prj, a, b),
                net: potential.clone(),
                potential: shown,
                a,
                b,
                color: color.clone(),
                cross_section: [pair[0], pair[1]].into_iter().filter(|_| joint.is_empty()).filter_map(at_pin).min_by(|a, b| crate::harness::outer_diameter(a).total_cmp(&crate::harness::outer_diameter(b))).unwrap_or_else(|| cross_section.clone()),
                wire_type: core_wire.filter(|w|!w.wire_type.is_empty()).map(|w|w.wire_type.as_str()).unwrap_or_else(||crate::potentials::wire_type_of(prj,&wires)).to_string(),
                number: number.clone(),
                cable: cable.clone(),
                core: core.clone(),
                harness,
                joint,
                wires: route.unwrap_or(&net.wires).clone(),
                route_traced: traced.is_some(),
            });
        }
    }
    out.extend(planned(prj, nl, &joints, &out));
    out
}

/// The connections not drawn yet that pre-planned definition points name (F06.8): no
/// wires, the values of the point. The first point of a connection names it.
// shortcut: a drawn connection does not take the values of a point planned for it; read them through the point once 2.20 is followed up.
fn planned(prj: &Project, nl: &Netlist, joints: &crate::strips::Joints, drawn: &[Connection]) -> Vec<Connection> {
    let mut seen: HashSet<ConnectionKey> = drawn.iter().map(|c| c.key).collect();
    let mut out = Vec::new();
    for cd in prj.pages.iter().flat_map(|pg| &pg.conn_defs) {
        let Some((from, to)) = cd.planned() else { continue };
        let at = |e: crate::model::connection::PinKey| crate::model::connection::locate(prj, e).map(|(page, sym)| PinRef { page, sym, pin: e.1 });
        let (Some(a), Some(b)) = (at(from), at(to)) else { continue };
        let key = connection_key(prj, a, b);
        if a == b || !seen.insert(key) {
            continue;
        }
        let net = nl.pin_net.get(&(from.0, from.1)).map(|&n| nl.nets[n].name.clone()).unwrap_or_default();
        out.push(Connection {
            key,
            potential: net.clone(),
            net,
            a,
            b,
            color: cd.color.clone(),
            cross_section: cd.cross_section.clone(),
            wire_type: String::new(),
            number: cd.number.clone(),
            cable: cd.cable.clone(),
            core: cd.core.clone(),
            harness: crate::harness::of(prj, &pin_designation(prj, a), &pin_designation(prj, b)),
            joint: joints.between(prj, a, b).unwrap_or_default(),
            wires: Vec::new(),
            route_traced: false,
        });
    }
    out
}

/// The key of the connection between two connection points, the same in either order.
pub fn connection_key(prj: &Project, from: PinRef, to: PinRef) -> ConnectionKey {
    let end = |p: PinRef| (prj.pages[p.page].symbols[p.sym].id, p.pin);
    ConnectionKey::new(end(from), end(to))
}

/// The cable wire of each connection `pairs` of a net whose wires belong to several
/// cables, or that runs over a page with *Cable of each connection at its connection
/// points* (`page.cable_per_connection`; a circuit looped from device to device, a cable
/// from one to the next): a wire of a cable at both its connection points, else at its
/// later one, else at its first, none if neither has one. `None` for other nets, nets of
/// one connection and nets whose cable wires end at none of its connection points: all
/// their connections take the first cable of the net.
fn pair_cables<'a>(prj: &Project, net: &Net, wires: &[&'a crate::model::Wire], pairs: &[[PinRef; 2]]) -> Option<Vec<Option<&'a crate::model::Wire>>> {
    let mut cables = wires.iter().filter(|w| !w.cable.is_empty()).map(|w| w.cable.as_str());
    let first = cables.next()?;
    let several = cables.any(|c| c != first);
    if pairs.len() < 2 || !(several || per_connection(prj, net)) {
        return None;
    }
    let at = |p: PinRef| cable_wires_at(prj, net, wires, p);
    let own: Vec<Option<&'a crate::model::Wire>> = pairs
        .iter()
        .map(|pair| {
            let (a, b) = (at(pair[0]), at(pair[1]));
            b.iter().copied().find(|w| a.iter().any(|x| x.cable == w.cable)).or(b.first().copied()).or(a.first().copied())
        })
        .collect();
    own.iter().any(Option::is_some).then_some(own)
}

/// The net runs over a page with *Cable of each connection at its connection points*
/// (`page.cable_per_connection`; a circuit looped from device to device, a cable from
/// one to the next).
fn per_connection(prj: &Project, net: &Net) -> bool {
    net.wires.iter().any(|(pg, _)| prj.pages[*pg].values.get("page.cable_per_connection").is_some_and(|v| v == "true"))
}

/// The source end of the connection `net` between its two connection points `pair`
/// (sorted by page, symbol and pin), as [`connections`] orients it: the source its cable
/// names, the first end of a traced route, else the first end in schematic order.
// shortcut: T-junctions on a net of two connection points are not looked at (it has none unless a bridge or crossing sits on it); trace them here if that turns up.
pub fn source_of(prj: &Project, net: &Net, pair: [PinRef; 2]) -> PinRef {
    if let Some(first) = sourced_pairs(prj, net).and_then(|(pairs, _)| pairs.first().copied()) {
        return ends::orient(prj, first, true)[0];
    }
    let traced = net.wires.iter().any(|&(pi, id)| {
        let pg = &prj.pages[pi];
        pg.values.get("page.use_drawn_wire_targets").is_some_and(|v| v == "true") || pg.wires.iter().any(|w| w.id == id && w.explicit_junctions == Some(true))
    });
    if traced {
        return ends::orient(prj, pair, true)[0];
    }
    let chained = chained_pins(prj, net);
    let ordered = if chained.len() == 2 && chained.contains(&pair[1]) && chained.contains(&pair[0]) { [chained[0], chained[1]] } else { pair };
    ends::orient(prj, ordered, false)[0]
}

/// Connections of a net with the cable wire of each (see [`sourced_pairs`]).
type Sourced<'a> = (Vec<[PinRef; 2]>, Vec<Option<&'a crate::model::Wire>>);

/// The connections of a net over a page with *Cable of each connection at its
/// connection points* whose cables name their source and target devices
/// (`cable.source`, `cable.target`, as the installation writes them), with the cable
/// wire of each: a cable from the connection point of its source in the net (of the
/// source's source while the source has none, as a switch has no neutral) to that of
/// its target. The connection points no cable runs to (a device wired on another page,
/// a target whose sources have no connection point in the net) are chained in
/// schematic order first, each connection with the cable at its later connection point.
/// `None` when a cable of the net names none.
fn sourced_pairs<'a>(prj: &'a Project, net: &Net) -> Option<Sourced<'a>> {
    if !per_connection(prj, net) {
        return None;
    }
    let wires = crate::wirenum::wires_of(prj, net);
    let mut tags: Vec<&str> = Vec::new();
    for w in &wires {
        if !w.cable.is_empty() && !tags.contains(&w.cable.as_str()) {
            tags.push(w.cable.as_str());
        }
    }
    if tags.is_empty() {
        return None;
    }
    let value = |c: &crate::model::Cable, k: &str| c.own(prj, k).map(|v| v.into_owned());
    let pins = chained_pins(prj, net);
    let pin_of = |tag: &str| pins.iter().copied().find(|p| prj.pages[p.page].symbols[p.sym].tag == tag);
    let (mut pairs, mut own) = (Vec::new(), Vec::new());
    for c in tags {
        let cable = prj.cables.iter().find(|x| x.tag == c)?;
        let (mut from, to) = (value(cable, "cable.source")?, value(cable, "cable.target")?);
        let Some(b) = pin_of(&to) else { continue };
        let mut a = pin_of(&from);
        for _ in 0..prj.cables.len() {
            if a.is_some() {
                break;
            }
            let Some(up) = prj.cables.iter().find(|x| value(x, "cable.target").as_ref() == Some(&from)).and_then(|x| value(x, "cable.source")) else { break };
            from = up;
            a = pin_of(&from);
        }
        let Some(a) = a.filter(|a| *a != b) else { continue };
        pairs.push([a, b]);
        own.push(wires.iter().copied().find(|w| w.cable == c));
    }
    let targets: Vec<PinRef> = pairs.iter().map(|p| p[1]).collect();
    let rest: Vec<PinRef> = pins.iter().copied().filter(|p| !targets.contains(p)).collect();
    let (mut all, mut cables): (Vec<[PinRef; 2]>, Vec<Option<&'a crate::model::Wire>>) = (Vec::new(), Vec::new());
    for w in rest.windows(2) {
        let (x, y) = (cable_wires_at(prj, net, &wires, w[0]), cable_wires_at(prj, net, &wires, w[1]));
        all.push([w[0], w[1]]);
        cables.push(y.first().or(x.first()).copied());
    }
    all.extend(pairs);
    cables.extend(own);
    Some((all, cables))
}

/// The wires of a cable in `net` at connection point `p`.
fn cable_wires_at<'a>(prj: &Project, net: &Net, wires: &[&'a crate::model::Wire], p: PinRef) -> Vec<&'a crate::model::Wire> {
    let s = &prj.pages[p.page].symbols[p.sym];
    let Some(q) = prj.symbol(&s.sym).map(|d| d.pin_world(p.pin, s.pos, s.rot, s.mirror)) else { return Vec::new() };
    let on_page: Vec<u64> = net.wires.iter().filter(|(pg, _)| *pg == p.page).map(|(_, id)| *id).collect();
    wires.iter().copied().filter(|w| !w.cable.is_empty() && on_page.contains(&w.id) && (w.a.same(q) || w.b.same(q))).collect()
}

/// The device connection points of a net in the order they are chained: schematic
/// order, devices of joined busbar systems across enclosures one after the other,
/// harness connections kept. A net over a page with a cable of each connection keeps
/// the schematic order (the cables run from device to device as drawn).
fn chained_order(prj: &Project, assigned: &std::collections::HashSet<[String; 2]>, net: &Net, pos: &[[f32; 3]]) -> Vec<PinRef> {
    let mut pins = chained_pins(prj, net);
    if per_connection(prj, net) {
        return crate::harness::keep_assigned(prj, assigned, pins);
    }
    let place = |p: &PinRef| match crate::panel::locate_symbol(prj, &prj.pages[p.page].symbols[p.sym]) {
        Some((e, it)) => match crate::panel::busbar_system(&prj.layout, pos, e, it) {
            Some((first, bar)) => (first, Some(bar)),
            None => (e, None),
        },
        None => (usize::MAX, None),
    };
    pins.sort_by_key(|p| place(p).0);
    // In an enclosure the devices on a busbar system one after the other, after the
    // first of the others.
    let mut start = 0;
    while start < pins.len() {
        let e = place(&pins[start]).0;
        let end = (start..pins.len()).find(|&j| place(&pins[j]).0 != e).unwrap_or(pins.len());
        let (mut on_bars, others): (Vec<PinRef>, Vec<PinRef>) = pins[start..end].iter().partition(|p| place(p).1.is_some());
        on_bars.sort_by_key(|p| place(p).1);
        let order: Vec<PinRef> = others.iter().take(1).chain(&on_bars).chain(others.iter().skip(1)).copied().collect();
        pins[start..end].copy_from_slice(&order);
        start = end;
    }
    crate::harness::keep_assigned(prj, assigned, pins)
}

/// Connection points of the devices in a net in schematic order (page, then left to
/// right, top to bottom); potentials and connectors are left out.
pub fn chained_pins(prj: &Project, net: &Net) -> Vec<PinRef> {
    let mut pins: Vec<PinRef> = net
        .pins
        .iter()
        .filter(|p| {
            let s = &prj.pages[p.page].symbols[p.sym];
            prj.symbol(&s.sym).map(|d| s.func(&d).has_tag()).unwrap_or(false)
        })
        .copied()
        .collect();
    let at = |p: &PinRef| {
        let s = &prj.pages[p.page].symbols[p.sym];
        prj.symbol(&s.sym).map(|d| d.pin_world(p.pin, s.pos, s.rot, s.mirror)).unwrap_or(s.pos)
    };
    // On pages with authored connectivity, several pin records can describe one
    // physical attachment. Keep all in the electrical net, without inventing a
    // zero-length wire inside the device.
    pins.sort_by_key(|p| (p.page,p.sym,p.pin));
    let mut attachments = std::collections::HashSet::new();
    pins.retain(|p| attachments.insert((p.page,p.sym,at(p).key())) || !authored_targets(prj,&prj.pages[p.page]));
    pins.sort_by(|a, b| {
        let (qa, qb) = (at(a), at(b));
        a.page.cmp(&b.page).then(qa.x.total_cmp(&qb.x)).then(qa.y.total_cmp(&qb.y))
    });
    pins
}

/// Whether a page states its physical connections instead of leaving them to geometry.
fn authored_targets(prj: &Project, page: &Page) -> bool {
    contacts::enabled(prj,page) || page.values.get("page.use_drawn_wire_targets").is_some_and(|v|v=="true")
}

/// Human readable designation of a pin: `-K1:A1`, `=L1`, `-X1:3`; a terminal's connection
/// point with a designation of its own adds it (`-X1:3:a`).
pub fn pin_designation(prj: &Project, pin: PinRef) -> String {
    let s = &prj.pages[pin.page].symbols[pin.sym];
    let Some(def) = prj.symbol(&s.sym) else { return "?".into() };
    match def.func {
        Func::Potential => format!("={}", s.label),
        Func::Interruption => format!("»{}", s.label),
        Func::Terminal => match s.pins.get(pin.pin).filter(|d| !d.is_empty()) {
            Some(d) => format!("{}:{}:{}", s.tag, prj.terminal_key(s), d),
            None => format!("{}:{}", s.tag, prj.terminal_key(s)),
        },
        Func::Plug(_) => format!("{}:{}", s.tag, s.label),
        Func::Plc if def.plc_channel.is_none() && def.plc_channels.is_empty() => format!("{}:{}", s.tag, s.label),
        _ => {
            let pl = s.pins.get(pin.pin).map(String::as_str).unwrap_or("");
            if pl.is_empty() {
                s.tag.clone()
            } else {
                format!("{}:{}", s.tag, pl)
            }
        }
    }
}
