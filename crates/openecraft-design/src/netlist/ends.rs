//! Source and target of a connection (roadmap F06.2). In this order, the first that
//! decides wins:
//!
//! 1. an exchange of the ends (`Layout::connection_sources`);
//! 2. a preset on a connection point (`SymbolInst::pin_ends`); two ends that preset the
//!    same role decide nothing;
//! 3. a source the drawing states: directed T-junctions, drawn wire targets and the
//!    source and target of a cable over a page with a cable per connection;
//! 4. the project option `WireSettings::source_by`: by placement (page, then left to
//!    right, top to bottom, as the connections are chained) or by tag order, the end
//!    whose device tag with its structure identifiers comes first ([`natural_cmp`]), then
//!    the connection point designation. Ends with equal designations or without a tag
//!    keep the placement order.

use super::{connections, pin_designation, Connection, Netlist, PinRef};
use crate::model::panel::ConnectionSource;
use crate::model::{natural_cmp, ConnectionEnd, Project, SourceBy};
use std::cmp::Ordering;

/// `pair` (in placement order) with its source first; `stated`: the drawing states its
/// source (rule 3).
pub fn orient(prj: &Project, pair: [PinRef; 2], stated: bool) -> [PinRef; 2] {
    let [a, b] = pair;
    let swapped = [b, a];
    let (da, db) = (pin_designation(prj, a), pin_designation(prj, b));
    if let Some(c) = prj.layout.connection_sources.iter().find(|c| c.joins(&da, &db)) {
        return if c.source == da { pair } else { swapped };
    }
    match (preset(prj, a), preset(prj, b)) {
        (Some(x), Some(y)) if x == y => {}
        (Some(ConnectionEnd::Source), _) | (_, Some(ConnectionEnd::Target)) => return pair,
        (Some(ConnectionEnd::Target), _) | (_, Some(ConnectionEnd::Source)) => return swapped,
        (None, None) => {}
    }
    if stated || prj.wire_settings.source_by == SourceBy::Placement {
        return pair;
    }
    let tag = |p: PinRef| prj.pages[p.page].symbols[p.sym].tag.as_str();
    let (ta, tb) = (tag(a), tag(b));
    if ta.is_empty() || tb.is_empty() {
        return pair;
    }
    match natural_cmp(ta, tb).then_with(|| natural_cmp(&da, &db)) {
        Ordering::Greater => swapped,
        _ => pair,
    }
}

/// The end the connection point `p` presets.
pub fn preset(prj: &Project, p: PinRef) -> Option<ConnectionEnd> {
    prj.pages[p.page].symbols[p.sym].pin_ends.get(&p.pin).copied()
}

/// The connection the wire `wire` of page `page` belongs to: of those running over it the
/// one with its ends at most ends of the wire, the first of equals.
pub fn of_wire<'a>(prj: &Project, conns: &'a [Connection], page: usize, wire: u64) -> Option<&'a Connection> {
    let w = prj.pages.get(page)?.wires.iter().find(|w| w.id == wire)?;
    let at = |p: PinRef| {
        let s = &prj.pages[p.page].symbols[p.sym];
        prj.symbol(&s.sym).map(|d| d.pin_world(p.pin, s.pos, s.rot, s.mirror))
    };
    let ends = |c: &Connection| [w.a, w.b].into_iter().filter(|e| [c.a, c.b].into_iter().any(|p| p.page == page && at(p).is_some_and(|q| q.same(*e)))).count();
    let on = conns.iter().filter(|c| c.wires.contains(&(page, wire)));
    // The most wire ends at its ends; the first of equals.
    on.rev().max_by_key(|c| ends(c))
}

/// Exchanges source and target of the connection between `a` and `b`; the new
/// (source, target). The data of each end (terminations, harness ends) stays with its
/// connection point, so it changes roles with it; the route of the wire in the panel
/// layout is turned round with it. Both ends are given with their connection point, and
/// they join one connection only; exchanges of ends that no longer join go.
pub fn exchange(prj: &mut Project, a: &str, b: &str) -> Result<[String; 2], String> {
    let (a, b) = (a.trim(), b.trim());
    if let Some(bare) = [a, b].into_iter().find(|d| !d.split_once(':').is_some_and(|(t, p)| !t.is_empty() && !p.is_empty())) {
        return Err(openecraft_i18n::tr_fmt!("{} is not a connection point, e.g. -K1:13", bare));
    }
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let ends = |prj: &Project| connections(prj, &nl, &open).iter().map(|c| [pin_designation(prj, c.a), pin_designation(prj, c.b)]).collect::<Vec<_>>();
    let all = ends(prj);
    let mut found = all.iter().filter(|[s, t]| (s == a && t == b) || (s == b && t == a));
    let [source, target] = found.next().cloned().ok_or_else(|| openecraft_i18n::tr_fmt!("No connection between {} and {}", a, b))?;
    if found.next().is_some() {
        return Err(openecraft_i18n::tr_fmt!("{} and {} join more than one connection", a, b));
    }
    prj.layout.connection_sources.retain(|c| !c.joins(a, b) && all.iter().any(|[s, t]| c.joins(s, t)));
    // The routes of the cores of a stripped cable are keyed by their end, whichever is the source.
    let cabled = connections(prj, &nl, &open).iter().any(|c| !c.cable.is_empty() && pin_designation(prj, c.a) == source && pin_designation(prj, c.b) == target);
    let (before, after) = (format!("{source}|{target}"), format!("{target}|{source}"));
    let wanted = [target, source];
    if !ends(prj).contains(&wanted) {
        let [source, target] = wanted.clone();
        prj.layout.connection_sources.push(ConnectionSource { source: source.into(), target: target.into() });
    }
    if !cabled {
        turn_route(&mut prj.layout, &before, &after);
    }
    Ok(wanted)
}

/// Keeps the panel layout data of every connection that turned round by another edit (the
/// source rule, a preset, a renamed device): data keyed `target|source` (see
/// `routing3d::wire_key`) moves to the key `source|target` of the connection now, its
/// points turned round. Data already under the key of the connection stays, and so does that of the
/// cores of a stripped cable: their keys end at the device the core runs to.
pub fn align_routes(prj: &mut Project) {
    let l = &prj.layout;
    if l.frozen.is_empty() && l.controls.is_empty() && l.laying.is_empty() {
        return;
    }
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let keys: Vec<[String; 2]> = connections(prj, &nl, &open).iter().filter(|c| c.cable.is_empty()).map(|c| {
        let (s, t) = (pin_designation(prj, c.a), pin_designation(prj, c.b));
        [format!("{s}|{t}"), format!("{t}|{s}")]
    }).collect();
    let now: std::collections::HashSet<&str> = keys.iter().map(|[k, _]| k.as_str()).collect();
    let held = |l: &crate::model::Layout, k: &str| l.frozen.iter().any(|f| f.key == k) || l.controls.iter().any(|c| c.key == k) || l.laying.contains_key(k);
    for [key, turned] in &keys {
        if now.contains(turned.as_str()) {
            continue;
        }
        if held(&prj.layout, turned) && !held(&prj.layout, key) {
            turn_route(&mut prj.layout, turned, key);
        }
        // Also of a route that has no data of its own but is followed by others.
        prj.layout.controls.iter_mut().flat_map(|c| c.leaders_mut()).filter(|f| **f == *turned).for_each(|f| *f = key.as_str().into());
    }
}

/// The panel layout data of the wire route keyed `before` (`source|target`, see
/// `routing3d::wire_key`) under the key `after` of the turned connection, its points
/// the other way round: frozen route, control points and laying.
fn turn_route(layout: &mut crate::model::Layout, before: &str, after: &str) {
    for f in layout.frozen.iter_mut().filter(|f| f.key == before) {
        f.key = after.into();
        f.points.reverse();
        f.legs.reverse();
        f.legs.iter_mut().for_each(|l| l.points.reverse());
    }
    for c in layout.controls.iter_mut().filter(|c| c.key == before) {
        c.key = after.into();
        c.turn();
    }
    layout.controls.iter_mut().flat_map(|c| c.leaders_mut()).filter(|f| **f == *before).for_each(|f| *f = after.into());
    if let Some(l) = layout.laying.remove(before) {
        layout.laying.insert(after.into(), l);
    }
}

#[cfg(test)]
mod tests;
