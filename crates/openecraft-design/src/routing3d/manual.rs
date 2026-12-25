//! Routes laid by hand ([`RouteControl`]): through control points that lie on a surface
//! of the enclosure, or beside another route.
//!
//! From one control point to the next a route runs in right angles with two bends at
//! most, or straight at any angle ([`ControlPoint::slant`]); it is worked out from the
//! points and the solids themselves, not on the grid of the automatic routing
//! ([`super::grid`]). Where a stretch finds no way like that, the automatic routing lays
//! this stretch only and the routing says so. A route that follows another one
//! ([`RouteControl::follow`]) goes over to it, runs beside it on a lane of its own and
//! leaves it near its own end, or from and to where control points of its own say
//! ([`ControlPoint::joint`]); it is laid after it, so that it goes along when the other
//! one changes. Where the route followed is gone, the control points it had lead the
//! first of the routes that followed it, and the others follow that one.
//!
//! Control points that all lie free in space and ask for nothing else are led as before
//! ([`super::controls::route_through`]).

use super::grid::{self, Request, Space, Way, PASSED};
use super::over_door::{DoorLine, Way as Part};
use super::{RoutedItem, RouteKind, Routing, RoutingRules};
use crate::issue::Issue;
use crate::model::routing3d::{Beside as BesideRoute, ControlPoint, Joint, MarkedPoint, RouteControl, Surface};
use crate::model::{Layout, Project};
use crate::netlist::Connection;
use crate::panel::{OpenWire, RoutedWire};
use crate::panel::{self, Enclosure, EnclosureExt, Face, ItemKind, PanelItem};
use crate::parts::vec3::{add, cross, dist, dot, length, norm, scale, sub, V3};
use openecraft_i18n::{tr, tr_fmt};
use std::collections::{BTreeMap, BTreeSet};

/// Air (mm) between a route and the surface or the route it is laid along.
pub const LAID_GAP: f32 = 1.0;
/// What a right-angled bend costs, as so many mm of way.
const BEND_COST: f32 = 30.0;
/// What a stretch costs that runs through others in a cable duct, and each cell of the way
/// out of a connection point of another route it runs through.
const SHARED_COST: f32 = 60.0;
const WAY_OUT_COST: f32 = 8.0;
/// What a bend costs that has no room for its radius: no more than this is gone round.
const TIGHT_COST: f32 = 400.0;
/// What a way of the automatic routing costs more that does not keep the rules here yet.
const UNFIT_COST: f32 = 1e6;
/// How much farther (mm) than needed a route may run straight out of its ends to get past
/// what is beside it.
const FARTHER_OUT: [f32; 5] = [0.0, 6.0, 14.0, 25.0, 40.0];
/// How far a stretch in right angles may lean (aside per length) to make up for an offset
/// too small for two bends.
const MOST_LEAN: f32 = 0.6;
/// How many lanes out from the route followed a place is looked for, and how many places
/// to join it.
const RINGS: usize = 4;
const JOINS: usize = 8;
/// How many of these lanes are compared at most.
const LANES: usize = 6;
/// What each lane farther out costs, each mm it does not run beside the route followed
/// though it could, and leaving right angles to join it.
const FARTHER_COST: f32 = 40.0;
const APART_COST: f32 = 2.0;
const SLANT_COST: f32 = 40.0;
/// What each mm of a loop of the route followed costs that a route beside it leaves out.
const LOOP_COST: f32 = 1.5;
/// Pieces (mm) the lane beside a route followed is checked in.
const PIECE: f32 = 25.0;

// ---------------------------------------------------------------------- what is asked for

/// How a route is laid by hand, worked out from its [`RouteControl`] and those of the
/// routes it follows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hand {
    pub points: Vec<ControlPoint>,
    pub slant_end: bool,
    pub auto_end: bool,
    /// The routes it runs beside: one all its way without `points`, otherwise each between two
    /// of those with a joint.
    pub beside: Vec<Follow>,
    /// The points are those of a route that is gone ([`RouteControl::follow`]).
    pub inherited: bool,
}

/// A stretch of a route laid by hand beside the route `leader`: between the control points of
/// these numbers, from its start and up to its end without.
#[derive(Clone, Debug, PartialEq)]
pub struct Follow {
    pub leader: String,
    pub from: Option<usize>,
    pub to: Option<usize>,
}

impl Follow {
    fn whole(leader: String) -> Follow {
        Follow { leader, from: None, to: None }
    }

    /// The control point of this number is where it goes over to the other route or leaves it.
    pub fn joins(&self, number: usize) -> bool {
        [self.from, self.to].contains(&Some(number))
    }

    /// [`Self::joins`], and it is no joint of the stretch before or after this one that this one
    /// ends or begins at.
    pub fn owns(&self, points: &[ControlPoint], number: usize) -> bool {
        let joint = points.get(number).and_then(|p| p.joint);
        joint == Some(Joint::From) && self.from == Some(number) || joint == Some(Joint::To) && self.to == Some(number)
    }

    /// For a route that starts or ends (`door`) at a device on the door: it follows the other
    /// one in the cabinet, not on the door only.
    pub fn inside(&self, points: &[ControlPoint], door: [bool; 2]) -> bool {
        let on_door = |n: Option<usize>| n.and_then(|n| points.get(n)).is_some_and(ControlPoint::on_door);
        !(door[0] && on_door(self.to) || door[1] && on_door(self.from))
    }
}

impl Hand {
    /// The points alone are led by the automatic routing, as control points free in space
    /// always were.
    fn is_free(&self) -> bool {
        self.beside.is_empty() && !self.inherited && !self.slant_end && self.points.iter().all(|p| p.on.is_none() && !p.slant)
    }
}

pub fn control<'a>(layout: &'a Layout, key: &str) -> Option<&'a RouteControl> {
    layout.controls.iter().find(|c| c.key == key)
}

/// The route `key` is led through the space by control points (those on a door lead it
/// along the door only): its own, or those of the routes it follows (one that follows a wire
/// laid along the cable ducts takes the same ducts, [`follow_ducts`]).
pub fn in_space(layout: &Layout, key: &str) -> bool {
    in_cabinet(layout, key, [false; 2])
}

/// [`in_space`] for a wire that starts or ends (`door`) at a device on the door.
pub(super) fn in_cabinet(layout: &Layout, key: &str, door: [bool; 2]) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    let mut next: Vec<&RouteControl> = control(layout, key).into_iter().collect();
    while let Some(c) = next.pop().filter(|c| !seen.contains(&c.key.as_str())) {
        if c.points.iter().any(|p| !p.on_door()) {
            return true;
        }
        let first = seen.is_empty();
        seen.push(c.key.as_str());
        next.extend(follows(c).into_iter().filter(|f| !first || f.inside(&c.points, door)).filter_map(|f| control(layout, &f.leader)));
    }
    false
}

/// The stretches a route is to run beside another one on.
fn follows(c: &RouteControl) -> Vec<Follow> {
    c.beside().into_iter().map(|b| Follow { leader: b.route.to_string(), from: b.from, to: b.to }).collect()
}

/// It follows a route in the cabinet, not on the door only.
fn follows_inside(c: &RouteControl, door: [bool; 2]) -> bool {
    follows(c).iter().any(|f| f.inside(&c.points, door))
}

/// What is set by hand for the wire leads it in the cabinet or along its cable ducts, not on the
/// door only: routing rules that lead it take the place of that.
fn leads_inside(layout: &Layout, w: &RoutedWire) -> bool {
    let (key, door) = (super::wire_key(w), [w.door.0.is_some(), w.door.1.is_some()]);
    in_cabinet(layout, &key, door) || control(layout, &key).is_some_and(|c| follows_inside(c, door))
}

/// The problems of the routing rules ([`panel::route_rules::problems`]).
pub fn rule_problems(prj: &Project, wiring: &[RoutedWire], routing: &super::Routing) -> Vec<Issue> {
    let cables: Vec<_> = routing.items.iter().filter(|i| i.kind == super::RouteKind::Cable).map(|i| panel::route_rules::RuledCable { tag: &i.key, class: i.class, enclosures: &i.enclosures, ruled: &i.ruled }).collect();
    panel::route_rules::problems(prj, wiring, &cables, &|w| leads_inside(&prj.layout, w))
}

/// How the routes of `layout` with something set by hand are laid; `exists`: there is a
/// route of this key.
pub fn hands(layout: &Layout, exists: &dyn Fn(&str) -> bool) -> BTreeMap<String, Hand> {
    let mut out: BTreeMap<String, Hand> = BTreeMap::new();
    // The routes that take over the points of one that is gone, by its key.
    let mut heirs: BTreeMap<&str, String> = BTreeMap::new();
    let mut controls: Vec<&RouteControl> = layout.controls.iter().filter(|c| exists(&c.key)).collect();
    controls.sort_by(|a, b| a.key.cmp(&b.key));
    for c in controls {
        let mut seen = vec![c.key.as_str()];
        let mut at = c;
        let mut hand = Hand::default();
        let own = Hand { points: c.points.clone(), slant_end: c.slant_end, auto_end: c.auto_end, ..Default::default() };
        loop {
            // Between its own points: they lead it also where the other route is gone.
            if c.joined() {
                let beside: Vec<Follow> = follows(c).into_iter().filter(|f| exists(&f.leader) && f.leader != c.key.as_str()).collect();
                hand = Hand { inherited: beside.is_empty(), beside, ..own.clone() };
                break;
            }
            let Some(f) = at.follow.as_ref().filter(|f| !seen.contains(&f.as_str())) else {
                // The end of the chain: the points of a route that is gone, or its own.
                if at.key != c.key && !at.points.is_empty() {
                    match heirs.get(at.key.as_str()) {
                        Some(heir) => hand.beside = vec![Follow::whole(heir.clone())],
                        None => {
                            heirs.insert(at.key.as_str(), c.key.to_string());
                            hand = Hand { points: at.points.clone(), slant_end: at.slant_end, auto_end: at.auto_end, beside: Vec::new(), inherited: true };
                        }
                    }
                } else {
                    hand = Hand { inherited: c.follow.is_some(), ..own.clone() };
                }
                break;
            };
            if exists(f) {
                hand.beside = vec![Follow::whole(f.to_string())];
                break;
            }
            seen.push(f.as_str());
            match control(layout, f) {
                Some(next) => at = next,
                None => {
                    hand = Hand { inherited: true, ..own.clone() };
                    break;
                }
            }
        }
        if !hand.beside.is_empty() || !hand.points.is_empty() {
            out.insert(c.key.to_string(), hand);
        }
    }
    // Routes that follow each other in a circle are led by their own points.
    let keys: Vec<String> = out.keys().cloned().collect();
    for k in keys {
        let round: Vec<String> = out[&k].beside.iter().map(|f| f.leader.clone()).filter(|l| comes_after(&out, l, &k)).collect();
        if let Some(h) = out.get_mut(&k).filter(|_| !round.is_empty()) {
            h.beside.retain(|f| !round.contains(&f.leader));
            if let Some(c) = control(layout, &k) {
                (h.points, h.slant_end, h.auto_end) = (c.points.clone(), c.slant_end, c.auto_end);
            }
        }
    }
    out.retain(|_, h| !h.beside.is_empty() || !h.points.is_empty());
    out
}

/// The route `key` is `leader` or follows it, if only by others between them.
fn comes_after(hands: &BTreeMap<String, Hand>, key: &str, leader: &str) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    let mut next = vec![key];
    while let Some(k) = next.pop() {
        if k == leader {
            return true;
        }
        if !seen.contains(&k) {
            seen.push(k);
            next.extend(hands.get(k).into_iter().flat_map(|h| &h.beside).map(|f| f.leader.as_str()));
        }
    }
    false
}

/// The routes laid by the rules of this module (not those led through points free in space).
pub fn by_hand(hands: &BTreeMap<String, Hand>) -> impl Iterator<Item = (&String, &Hand)> {
    hands.iter().filter(|(_, h)| !h.is_free())
}

/// The order `keys` are laid in: those laid by hand first, so that the others keep clear
/// of them, and each after the routes it follows; otherwise as given.
pub fn order(keys: &[&str], hands: &BTreeMap<String, Hand>) -> Vec<usize> {
    let mine: BTreeMap<&str, &Hand> = by_hand(hands).map(|(k, h)| (k.as_str(), h)).collect();
    let mut followers: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut waits: BTreeMap<usize, usize> = BTreeMap::new();
    // (Parallel wires have one key: the first of them is followed.)
    let mut first_of: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, k) in keys.iter().enumerate() {
        first_of.entry(k).or_insert(i);
    }
    for (i, k) in keys.iter().enumerate() {
        let leaders: BTreeSet<&str> = mine.get(k).into_iter().flat_map(|h| &h.beside).map(|f| f.leader.as_str()).filter(|l| first_of.contains_key(l)).collect();
        for l in leaders {
            followers.entry(l).or_default().push(i);
            *waits.entry(i).or_default() += 1;
        }
    }
    let first = (0..keys.len()).filter(|&i| mine.contains_key(keys[i]));
    let rest = (0..keys.len()).filter(|&i| !mine.contains_key(keys[i]));
    let mut out = Vec::with_capacity(keys.len());
    let roots: Vec<usize> = first.chain(rest).filter(|i| !waits.contains_key(i)).collect();
    for i in roots {
        let mut next = vec![i];
        while let Some(i) = next.pop() {
            out.push(i);
            // Those that follow no other one that is still to come.
            for &f in followers.get(keys[i]).filter(|_| first_of[keys[i]] == i).into_iter().flatten().rev() {
                let left = waits.entry(f).or_default();
                *left -= 1;
                if *left == 0 {
                    next.push(f);
                }
            }
        }
    }
    out
}

/// What a stretch of a cable duct costs a wire that follows another one through other ducts
/// ([`follow_ducts`]).
const OTHER_DUCT: f32 = 6.0;

/// The wires that follow another one laid along the cable ducts of the plate
/// (`RouteControl::follow`) take the ducts it takes, as far as they lead them on. A wire
/// that follows one which follows another comes after it; one led by routing rules keeps to them.
pub fn follow_ducts(prj: &Project, routed: &mut [RoutedWire], ends: &[(panel::WireEnd, panel::WireEnd)]) {
    let layout = &prj.layout;
    if layout.controls.iter().all(|c| c.follow.is_none()) {
        return;
    }
    let keys: Vec<String> = routed.iter().map(super::wire_key).collect();
    let hands = hands(layout, &|k| keys.iter().any(|x| x == k));
    let order = order(&keys.iter().map(String::as_str).collect::<Vec<_>>(), &hands);
    let on_plate = |w: &RoutedWire| !w.on_door() && w.legs.is_empty() && !super::wire_in_3d(layout, w);
    for i in order {
        let Some(h) = hands.get(&keys[i]).filter(|_| !routed[i].ruled.led && on_plate(&routed[i])) else { continue };
        // Of several those it follows in the cabinet.
        let door = [routed[i].door.0.is_some(), routed[i].door.1.is_some()];
        let leaders = h.beside.iter().filter(|f| h.beside.len() == 1 || f.inside(&h.points, door)).filter_map(|f| keys.iter().position(|k| *k == f.leader));
        let leaders: Vec<usize> = leaders.filter(|&l| on_plate(&routed[l]) && routed[i].enclosure == routed[l].enclosure).collect();
        if leaders.is_empty() {
            continue;
        }
        let taken: Vec<panel::DuctRun> = leaders.into_iter().flat_map(|l| routed[l].route.runs.clone()).collect();
        let cost = |duct: u64, s: f32, t: f32| if taken.iter().any(|r| r.duct == duct && r.from < t + 1.0 && r.to > s - 1.0) { 1.0 } else { OTHER_DUCT };
        let r = panel::route_weighted(&layout.enclosures[routed[i].enclosure], ends[i].0, ends[i].1, &cost);
        let w = &mut routed[i];
        w.length += r.plate_length - w.route.plate_length;
        w.route = r;
    }
}

/// The wires that follow another one along the same leaf of a door run beside it there, from
/// and to where their joints say, each on a lane of its own (`wired`: the wiring of `conns`,
/// [`panel::wire_connections`]).
pub fn follow_doors(prj: &Project, conns: &[Connection], wired: &mut panel::Wired) {
    let layout = &prj.layout;
    if layout.controls.iter().all(|c| c.follow.is_none()) {
        return;
    }
    let keys: Vec<String> = wired.routed.iter().map(super::wire_key).collect();
    let hands = hands(layout, &|k| keys.iter().any(|x| x == k));
    let order = order(&keys.iter().map(String::as_str).collect::<Vec<_>>(), &hands);
    let mut lanes: BTreeMap<(Option<usize>, bool), usize> = BTreeMap::new();
    for i in order {
        let Some(h) = hands.get(&keys[i]) else { continue };
        let at = |leader: &str| keys.iter().position(|k| k == leader);
        let Some(control) = beside_on_door(layout, &DoorLine::of_wire(&wired.routed[i]), &|l| at(l).map(|l| DoorLine::of_wire(&wired.routed[l])), h, &mut |l, other_side| {
            let n = lanes.entry((at(l), other_side)).or_default();
            *n += 1;
            *n
        }) else {
            continue;
        };
        let panel::Wired { mut routed, mut ends, .. } = panel::wire_led(prj, &conns[wired.routed_at[i]], &control);
        if let (Some(w), Some(e)) = (routed.pop(), ends.pop()) {
            (wired.routed[i], wired.ends[i]) = (w, e);
        }
    }
}

/// The control points that lead the wire or cable `w` along the door beside the routes it follows
/// there (`line_of`: what of them runs along a door; `hand`: how it follows them; `lane`: which
/// lane beside one of them it takes there on one side of it or the other). `None`: it follows
/// none on the door.
pub(super) fn beside_on_door<'l>(layout: &Layout, w: &DoorLine, line_of: &dyn Fn(&str) -> Option<DoorLine<'l>>, hand: &Hand, lane: &mut dyn FnMut(&str, bool) -> usize) -> Option<RouteControl> {
    // Seen from its device on the door on.
    let last = w.ends[0].1.is_none();
    let mut own = RouteControl { points: hand.points.clone(), slant_end: hand.slant_end, auto_end: hand.auto_end, ..Default::default() };
    let mut beside = hand.beside.clone();
    if last {
        own.turn();
        let turned = |n: Option<usize>| n.map(|n| own.points.len() - 1 - n);
        beside = beside.into_iter().rev().map(|f| Follow { from: turned(f.to), to: turned(f.from), ..f }).collect();
    }
    let (k, at, route) = w.ends[usize::from(last)];
    let (at, route) = (at?, route?);
    let e = &layout.enclosures[k];
    let leaf = panel::doors::leaf_index(e, at[0]);
    let flat = |r: &panel::Route| grid::simplify(r.points.iter().map(|q| [q.x, q.y, 0.0]).collect());
    let mine = flat(route);
    let (first, end) = (*mine.first()?, *mine.last()?);
    let place = |p: &ControlPoint| [p.at[0], p.at[1], 0.0];
    let on_door = |n: usize| own.points[n].on_door();
    let on_face = |q: &V3| ControlPoint { enclosure: e.id, at: [q[0].clamp(0.0, e.width), q[1].clamp(0.0, e.height), 0.0], on: Some(Surface::Face(Face::Door)), ..Default::default() };
    let mut c = RouteControl::default();
    let mut next = 0;
    let mut found = false;
    // It leaves the last one it runs beside on the door.
    let mut left = false;
    for f in &beside {
        // Joined to it in the cabinet only.
        if f.from.is_some_and(|n| !on_door(n)) {
            break;
        }
        let from = f.from.unwrap_or(next).max(next);
        c.points.extend(own.points[next..from].iter().filter(|p| p.on_door()));
        next = f.to.map_or(own.points.len(), |n| n + 1);
        left = f.to.is_some_and(on_door);
        let start = c.points.last().map_or(first, place);
        // The way of the other one along this leaf, from there on.
        let along = line_of(&f.leader).and_then(|lead| {
            let line = lead.ends.into_iter().find_map(|(n, q, r)| r.filter(|_| n == k && q.is_some_and(|q| panel::doors::leaf_index(e, q[0]) == leaf)))?;
            let line = Some(flat(line)).filter(|l| l.len() > 1)?;
            let s0 = nearest_along(&line, f.from.map_or(start, |n| place(&own.points[n])));
            let s1 = match f.to.filter(|n| on_door(*n)) {
                Some(n) => nearest_along(&line, place(&own.points[n])),
                // To the hinge with it.
                None if !w.whole && !lead.whole => grid::length(&line),
                None => nearest_along(&line, end),
            };
            let mut piece = between(&line, s0.min(s1), s0.max(s1));
            if s1 < s0 {
                piece.reverse();
            }
            Some((piece, w.half + lead.half + LAID_GAP)).filter(|p| p.0.len() > 1)
        });
        let Some((piece, pitch)) = along else {
            // Not beside it here: through the points themselves.
            c.points.extend(own.points[from..next].iter().filter(|p| p.on_door()).map(|p| ControlPoint { joint: None, ..*p }));
            continue;
        };
        let side = cross(norm(sub(piece[1], piece[0])), [0.0, 0.0, 1.0]);
        let other_side = dot(sub(start, piece[0]), side) < 0.0;
        let pitch = pitch * lane(&f.leader, other_side) as f32;
        let beside = offset(&piece, scale(side, if other_side { -pitch } else { pitch })).unwrap_or(piece);
        let auto = f.from.is_some_and(|n| own.points[n].auto);
        c.points.extend(beside.iter().enumerate().map(|(n, q)| ControlPoint { slant: n > 0, auto: auto && n == 0, ..on_face(q) }));
        found = true;
    }
    if !found {
        return None;
    }
    let after: Vec<ControlPoint> = own.points[next..].iter().filter(|p| p.on_door()).copied().collect();
    if left || !after.is_empty() {
        // On from the last one on the door: along it to its end, or to the hinge.
        let on = own.points.iter().rposition(ControlPoint::on_door).map_or(0, |n| n + 1);
        (c.slant_end, c.auto_end) = own.points.get(on).map_or((own.slant_end, own.auto_end), |p| (false, p.auto));
        c.points.extend(after);
    }
    if last {
        c.turn();
    }
    Some(c)
}

/// The virtual wiring ([`panel::virtual_wiring`]) with the wires that follow another one.
pub fn wiring(prj: &Project, conns: &[Connection]) -> (Vec<RoutedWire>, Vec<OpenWire>) {
    let mut wired = panel::wire_connections(prj, conns);
    follow_doors(prj, conns, &mut wired);
    let panel::Wired { mut routed, ends, open, .. } = wired;
    panel::reroute_overfull(prj, &mut routed, &ends);
    follow_ducts(prj, &mut routed, &ends);
    (routed, open)
}

// ---------------------------------------------------------------------- where a point lies

/// How far (mm) the middle of a route of half thickness `half` lies in front of the face
/// at the face point `x`, `y`: on the surface, on the floor of a cable duct there, in
/// front of a device or a rail there.
pub fn rest_depth(e: &Enclosure, face: Face, x: f32, y: f32, half: f32, clearance: f32) -> f32 {
    if face == Face::Door {
        let in_duct = e.items.iter().any(|i| i.kind == ItemKind::Duct && i.face == face && x > i.x && x < i.x + i.w && y > i.y && y < i.y + i.h);
        return e.depth - panel::door_bundle(e, in_duct);
    }
    let over = |i: &&panel::PanelItem, by: f32| i.face == face && x > i.x - by && x < i.x + i.w + by && y > i.y - by && y < i.y + i.h + by;
    if e.routes_in_ducts_of(face) {
        if let Some(d) = e.items.iter().filter(|i| i.kind == ItemKind::Duct).find(|i| over(i, 0.0)) {
            let (_, top, base) = panel::duct_walls(d);
            return d.z + (base + half + LAID_GAP).min(top - half).max(base + half);
        }
    }
    let by = half + clearance;
    let front = e.items.iter().filter(|i| matches!(i.kind, ItemKind::Device | ItemKind::Rail | ItemKind::Busbar | ItemKind::Accessory)).filter(|i| over(i, by)).map(|i| i.z + i.d + clearance).fold(0.0, f32::max);
    front + half + LAID_GAP
}

/// The device or what else stands on the face at the control point `p`, in front of which a
/// route of half thickness `half` passes it instead of on the face.
pub fn stands_at<'a>(e: &'a Enclosure, p: &ControlPoint, half: f32, clearance: f32) -> Option<&'a panel::PanelItem> {
    let Some(Surface::Face(face)) = p.on.filter(|_| p.at[2] <= 0.0) else { return None };
    let bare = half + LAID_GAP;
    let [x, y, _] = p.at;
    if face == Face::Door || rest_depth(e, face, x, y, half, clearance) <= bare {
        return None;
    }
    let by = half + clearance;
    let over = |i: &&panel::PanelItem| i.face == face && x > i.x - by && x < i.x + i.w + by && y > i.y - by && y < i.y + i.h + by;
    e.items.iter().filter(|i| matches!(i.kind, ItemKind::Device | ItemKind::Busbar | ItemKind::Accessory)).filter(over).max_by(|a, b| (a.z + a.d).total_cmp(&(b.z + b.d)))
}

/// Where the duct marker `at` (along the duct, height above its base) on the side wall
/// `side` of the duct lies on the duct's face: face x, y and z.
fn on_duct_wall(d: &panel::PanelItem, side: u8, at: V3) -> V3 {
    let along = at[0].clamp(0.0, d.w.max(d.h));
    let across = if side == 0 { 0.0 } else { d.w.min(d.h) };
    let (x, y) = if d.w >= d.h { (along, across) } else { (across, along) };
    [d.x + x, d.y + y, d.z + at[1]]
}

/// The face exists on the enclosure.
fn has_face(e: &Enclosure, face: Face) -> bool {
    match face {
        Face::Plane(..) => panel::plane_of(e, face).is_some(),
        Face::Wall(_) | Face::Inner(..) | Face::Outside(_) | Face::RoofTop => e.is_room(),
        Face::Door => !e.is_room(),
        _ => true,
    }
}

/// Where the middle of a route of half thickness `half` passes the control point
/// (enclosure coordinates); `None` where what it lies on is gone.
pub fn place(e: &Enclosure, p: &ControlPoint, half: f32, clearance: f32) -> Option<V3> {
    match p.on {
        None => Some(p.at),
        Some(Surface::Face(face)) => {
            let z = rest_depth(e, face, p.at[0], p.at[1], half, clearance) + p.at[2];
            has_face(e, face).then(|| panel::face_point(e, face, [p.at[0], p.at[1], z]))
        }
        Some(Surface::Duct(id, side)) => {
            let d = e.item(id).filter(|i| i.kind == ItemKind::Duct)?;
            let (rim, top, _) = panel::duct_walls(d);
            let height = p.at[1].min(top - half).max(rim + half);
            Some(panel::face_point(e, d.face, on_duct_wall(d, side, [p.at[0], height, 0.0])))
        }
    }
}

/// The faces of an enclosure control points lie on.
pub fn faces(e: &Enclosure) -> Vec<Face> {
    if e.is_room() {
        return panel::room_faces(e).into_iter().filter(|f| !panel::rooms::is_outside(*f)).collect();
    }
    let own = if e.no_implicit_plate { Face::Rear } else { Face::Plate };
    [own, Face::Left, Face::Right, Face::Roof, Face::Bottom].into_iter().chain(panel::plane_faces(e)).chain([Face::Door]).collect()
}

/// The control point on the surface of the enclosure `e` nearest to `q` (enclosure
/// coordinates): on the side wall of a cable duct where it lies on one between its rim and
/// its cover (at the slot there), otherwise on a face, in front of which it lies as deep as
/// the program works out.
pub fn on_surface(e: &Enclosure, q: V3) -> ControlPoint {
    let mut best: Option<(f32, ControlPoint)> = None;
    for d in e.items.iter().filter(|i| i.kind == ItemKind::Duct && e.routes_in_ducts_of(i.face) && !e.is_room()) {
        let v = panel::point_on_face(e, d.face, q);
        let (along, across) = if d.w >= d.h { (v[0] - d.x, v[1] - d.y) } else { (v[1] - d.y, v[0] - d.x) };
        let (rim, top, _) = panel::duct_walls(d);
        let (len, width, height) = (d.w.max(d.h), d.w.min(d.h), v[2] - d.z);
        if along < 0.0 || along > len || height < rim || height > top {
            continue;
        }
        for (side, wall) in [(0u8, 0.0), (1, width)] {
            let off = (across - wall).abs();
            if off <= DUCT_WALL && best.as_ref().is_none_or(|b| off < b.0) {
                best = Some((off, ControlPoint { enclosure: e.id, at: [slot_near(len, along), height, 0.0], on: Some(Surface::Duct(d.id, side)), ..Default::default() }));
            }
        }
    }
    if let Some((_, p)) = best {
        return p;
    }
    let near = faces(e).into_iter().filter(|f| *f != Face::Door).map(|f| (f, panel::point_on_face(e, f, q))).filter(|(f, v)| v[2] > -1.0 && on_sheet(e, *f, *v)).min_by(|a, b| in_front(e, a).total_cmp(&in_front(e, b)));
    match near {
        Some((f, v)) => ControlPoint { enclosure: e.id, at: [v[0], v[1], 0.0], on: Some(Surface::Face(f)), ..Default::default() },
        None => ControlPoint { enclosure: e.id, at: q, ..Default::default() },
    }
}

/// How near (mm) to where it would lie on its surface a control point moved lies on it.
pub const ON_SURFACE: f32 = 2.5;
/// How near (mm) to the wall of a cable duct a point lies on it.
const DUCT_WALL: f32 = 4.0;

/// How far in front of the face (or of what stands on it there) the point `v` of it lies.
fn in_front(e: &Enclosure, (f, v): &(Face, V3)) -> f32 {
    (v[2] - rest_depth(e, *f, v[0], v[1], 0.0, 0.0)).max(0.0).min(v[2])
}

/// The point lies on the sheet of a mounting plane (every other face takes any point).
fn on_sheet(e: &Enclosure, face: Face, v: V3) -> bool {
    panel::plane_of(e, face).is_none() || {
        let (w, h) = e.face_size(face);
        v[0] >= 0.0 && v[1] >= 0.0 && v[0] <= w && v[1] <= h
    }
}

/// The middle of the slot between two fingers of the side wall of a cable duct `len` mm
/// long nearest to `along` ([`panel::duct_boxes`]).
pub fn slot_near(len: f32, along: f32) -> f32 {
    let (finger, step) = panel::duct_fingers(len);
    if step <= 0.0 {
        return along.clamp(0.0, len);
    }
    let slots = ((len - finger) / step).round().max(1.0);
    let k = ((along - finger - (step - finger) / 2.0) / step).round().clamp(0.0, slots - 1.0);
    k * step + finger + (step - finger) / 2.0
}

// ---------------------------------------------------------------------- laying a route

/// A control point on a leg: its number along the route, where the route passes it, and
/// whether the stretch to it runs slanted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub number: usize,
    pub at: V3,
    pub slant: bool,
    /// The automatic routing lays the stretch to it.
    pub auto: bool,
}

/// A route a leg runs beside.
#[derive(Clone, Debug)]
pub struct Beside {
    /// Which of the stretches beside another route this is ([`Hand::beside`]).
    pub number: usize,
    pub line: Vec<V3>,
    pub half: f32,
    /// The control points of the leg from this number on come after the stretch beside it.
    pub before: usize,
    /// Where it goes over to it and where it leaves it (nearest to the ends of the stretch
    /// without).
    pub from: Option<V3>,
    pub to: Option<V3>,
    /// The automatic routing brings it there, and leads it on from there.
    pub auto: [bool; 2],
}

impl Beside {
    /// How a leg with the control points `stops` runs beside the route `lead` on the stretch
    /// `number` of `hand`. `legs`: whether it follows it from the start of the leg on, and up to
    /// its end, without a joint on it.
    pub fn of(lead: &Laid, hand: &Hand, number: usize, stops: &[Stop], legs: [bool; 2]) -> Option<Beside> {
        let f = hand.beside.get(number)?;
        let at = |n: Option<usize>| n.and_then(|n| stops.iter().find(|s| s.number == n)).map(|s| nearest_on(&lead.points, s.at));
        let joint = |n: Option<usize>| n.and_then(|n| hand.points.get(n)).and_then(|p| p.joint);
        // With control points of its own between the two: where the stretch before it ends, not
        // where it begins, beside it only after those; not ended, as far as it leads on to them.
        let own = f.from.is_some_and(|n| hand.points.get(n + 1).is_some_and(|p| p.joint.is_none()));
        let late = own && joint(f.from) == Some(Joint::To);
        let open = own && !late;
        let (start, end) = (f.from.filter(|_| !late), f.to.filter(|_| !open));
        let (from, to) = (at(start), at(end));
        if (from.is_none() && !legs[0] && !(late && to.is_some())) || (to.is_none() && !legs[1] && !(open && from.is_some())) {
            return None;
        }
        let on = end.or(start.filter(|_| open)).map(|n| hand.points.get(n + 1).map_or(hand.auto_end, |p| p.auto));
        let auto = [start.is_some_and(|n| hand.points[n].auto), on.unwrap_or(false)];
        Some(Beside { number, line: lead.points.clone(), half: lead.half, before: end.or(start).map_or(0, |n| n + 1), from, to, auto })
    }

    /// How long the way from `a` along the routes `besides`, one after the other, and on to `b`
    /// is at least.
    fn length(besides: &[Beside], a: V3, b: V3) -> f32 {
        let mut at = a;
        let mut total = 0.0;
        for (i, l) in besides.iter().enumerate() {
            let (from, to) = (l.from.unwrap_or(at), l.to.unwrap_or_else(|| besides.get(i + 1).and_then(|n| n.from).unwrap_or(b)));
            total += square(at, nearest_on(&l.line, from)) + (nearest_along(&l.line, to) - nearest_along(&l.line, from)).abs();
            at = nearest_on(&l.line, to);
        }
        total + square(at, b)
    }
}

/// How far it is from `p` to `q` in right angles.
fn square(p: V3, q: V3) -> f32 {
    sub(q, p).iter().map(|v| v.abs()).sum()
}

/// Which of the `legs` (their line-ups) a route follows another one on, by the line-ups its
/// joints lie in (`from`, `to`): whether it does so from the start of each leg and up to its end
/// where no joint lies on it.
pub fn followed_legs(legs: &[usize], from: Option<usize>, to: Option<usize>) -> Vec<[bool; 2]> {
    let leg = |lineup: Option<usize>| lineup.and_then(|l| legs.iter().position(|x| *x == l));
    let (from, to) = (leg(from), leg(to));
    (0..legs.len()).map(|i| [from.is_none_or(|n| i > n) && to.is_none_or(|n| i <= n), to.is_none_or(|n| i < n) && from.is_none_or(|n| i >= n)]).collect()
}

/// A route laid already that one laid by hand keeps apart from: its middle line, half its
/// thickness.
#[derive(Clone, Debug)]
pub struct Laid {
    pub points: Vec<V3>,
    pub half: f32,
}

/// A leg laid by hand.
#[derive(Clone, Debug)]
pub struct Led {
    pub way: Way,
    /// The stretches (each by the control point it leads to, the number after the last one
    /// for the stretch to the end) the automatic routing had to lay though none asked for that.
    pub automatic: Vec<usize>,
    /// The control points that lie in something: the route leaves them out.
    pub missed: Vec<usize>,
    /// The control points where it has no room for its bend radius.
    pub tight: Vec<usize>,
    /// The stretches ([`Beside::number`]) on which it runs beside the other route.
    pub beside: Vec<usize>,
    /// One of its stretches goes a long way round, or turns back on the spot: its bends have no
    /// room on the short one.
    pub round: bool,
    /// The stretches (as in `automatic`) that go a long way round though there is a short one:
    /// the bends at their control points have no room on that.
    pub detours: Vec<usize>,
}

/// The directions a stretch leaves and arrives in, whether it has room for a right-angled bend at
/// each end, and whether it runs along an axis there (in a cable duct).
type StretchClass = ([i8; 2], [bool; 2], [bool; 2]);

/// The free part of a lane beside a route: its line and length, and how much (mm) of the
/// way along the route is not free.
struct Lane {
    shared: Vec<V3>,
    free: f32,
    apart: f32,
}

impl Lane {
    /// What a way from `a` to `b` on it costs at least.
    fn at_least(&self, a: V3, b: V3) -> f32 {
        let off = |q: V3| self.shared.windows(2).map(|s| grid::dist_to_segment(q, s[0], s[1])).fold(f32::INFINITY, f32::min);
        self.free + APART_COST * self.apart + off(a) + off(b)
    }
}

/// What a leg is laid with: the space, what is laid, its bend radius and the routes it
/// keeps apart from.
pub struct Laying<'a> {
    pub space: &'a Space,
    pub req: &'a Request<'a>,
    pub radius: f32,
    pub rules: &'a RoutingRules,
    pub others: &'a [Laid],
}

/// The shares of its bend radius a route is laid with, one after the other, where its control
/// points leave no room for bends of the whole radius: laid and told rather than not laid.
pub const TIGHTER: [f32; 3] = [0.75, 0.5, 0.25];
/// How many times as long as the way of the automatic routing one with two bends may be.
const DETOUR: f32 = 1.5;
/// How far (mm) a route goes over to the one it follows outside of the cable ducts at most
/// where they lead there too, and how much longer the way through them, with that
/// beside the other route, may be.
const FAR_OUTSIDE: f32 = 150.0;
const LONGER_IN_DUCTS: f32 = 1.25;
/// What a way from one place in a cable duct to another costs more outside of it, by its length.
const OUTSIDE_COST: f32 = 0.5;

/// A way from one stop to the next.
#[derive(Clone, Debug)]
struct Stretch {
    points: Vec<V3>,
    cost: f32,
    automatic: bool,
}

impl Stretch {
    /// The direction it arrives in, where that is along an axis; zero otherwise.
    fn arrival(&self) -> V3 {
        let n = self.points.len();
        let d = norm(sub(self.points[n - 1], self.points[n - 2]));
        grid::Space::axis_of(d).map_or([0.0; 3], |_| d)
    }

    /// Both, one after the other.
    fn with(self, next: Stretch) -> Stretch {
        Stretch { points: grid::simplify(self.points.into_iter().chain(next.points).collect()), cost: self.cost + next.cost, automatic: false }
    }
}

/// How a stretch comes onto a lane beside another route and leaves it.
struct Onto<'a> {
    /// The stretch it goes on from.
    before: Option<&'a Stretch>,
    /// It ends where it leaves the lane.
    open: bool,
    /// The automatic routing brings it there, and leads it on from there.
    auto: [bool; 2],
}

/// Which way `d` mostly goes: the axis (1 to 3), negative against it.
fn heading(d: V3) -> i8 {
    let k = (0..3).max_by(|a, b| d[*a].abs().total_cmp(&d[*b].abs())).unwrap_or(0);
    (k as i8 + 1) * if d[k] < 0.0 { -1 } else { 1 }
}

/// How far the polyline turns, in right angles.
fn bends(points: &[V3]) -> f32 {
    points.windows(3).map(|w| angle(sub(w[1], w[0]), sub(w[2], w[1]))).sum::<f32>() / std::f32::consts::FRAC_PI_2
}

/// How the angle (radians) between two directions turns.
fn angle(u: V3, v: V3) -> f32 {
    dot(norm(u), norm(v)).clamp(-1.0, 1.0).acos()
}

/// How far (mm) a route bent with `radius` or tighter ([`TIGHTER`]) runs straight out of an end
/// at least.
pub fn least_out(radius: f32) -> f32 {
    (radius * TIGHTER[TIGHTER.len() - 1]).max(5.0) + 0.1
}

/// The place `q` lies too near the end `i` of a route bent with `radius` to come to from its
/// way out.
pub fn beside_end(req: &Request, i: usize, radius: f32, q: V3) -> bool {
    let (d, out) = (sub(q, req.at[i]), req.leave[i]);
    let along = dot(d, out);
    out != [0.0; 3] && length(d) < req.straight[i] + radius && !(along > 0.0 && length(sub(d, scale(out, along))) < 1.0)
}

impl Laying<'_> {
    /// How far (mm) the route can run straight out of its end `i` where that is not far enough
    /// to bend with its radius after it; `None` where it is.
    pub fn no_way_out(&self, i: usize) -> Option<f32> {
        let (q, leave) = (self.req.at[i], self.req.leave[i]);
        let need = self.req.straight[i] + self.radius;
        let clear = |far: f32| self.space.line_clear(&[q, add(q, scale(leave, far))], [true, false], self.req);
        if leave == [0.0; 3] || clear(need) {
            return None;
        }
        Some((1..need.ceil() as usize).map(|mm| mm as f32).take_while(|mm| clear(*mm)).last().unwrap_or(0.0))
    }

    /// The way of the automatic routing where those `found` from `p` to `q` are a long way
    /// round beside it (two bends have no room on the short one).
    fn shorter(&self, p: V3, q: V3, ends: [bool; 2], found: &[Stretch]) -> Option<Stretch> {
        let least = found.iter().map(|s| grid::length(&s.points)).fold(f32::INFINITY, f32::min);
        let direct = square(p, q);
        if least <= DETOUR * (direct + 4.0 * self.radius) {
            return None;
        }
        self.automatic(p, q, ends).filter(|s| least > DETOUR * grid::length(&s.points))
    }

    /// How much of the polyline runs outside of the cable ducts and routing paths.
    fn bare(&self, points: &[V3]) -> f32 {
        self.space.way_along(points.to_vec(), self.req).free
    }

    /// The length of the straight pieces a bend by `turn` takes on both of its sides.
    fn tangent(&self, turn: f32) -> f32 {
        self.radius * (turn / 2.0).tan()
    }

    /// The bends of the polyline and whether each has room for its radius (`straight`: how
    /// far it runs straight out of its start and its end, `None` at a control point).
    fn bends_fit(&self, points: &[V3], straight: [Option<f32>; 2]) -> bool {
        let n = points.len();
        let turns: Vec<f32> = (1..n - 1).map(|i| angle(sub(points[i], points[i - 1]), sub(points[i + 1], points[i]))).collect();
        if turns.iter().any(|t| *t > 2.36) {
            return false;
        }
        (0..n - 1).all(|i| {
            let before = if i == 0 { straight[0].unwrap_or(0.0) } else { self.tangent(turns[i - 1]) };
            let after = if i == n - 2 { straight[1].unwrap_or(0.0) } else { self.tangent(turns[i]) };
            before + after <= dist(points[i], points[i + 1]) + 0.1
        })
    }

    fn cost(&self, points: &[V3]) -> f32 {
        let along: f32 = points.windows(2).map(|s| sub(s[1], s[0]).iter().map(|v| v.abs()).sum::<f32>()).sum();
        along + BEND_COST * bends(points)
    }

    /// What it costs to run where the others are: nothing apart from them, a little beside
    /// them in a cable duct; `None` where it runs into one. Where both come up to their
    /// ends they converge.
    fn beside(&self, points: &[V3]) -> Option<f32> {
        let zone = self.space.end_zone(self.req);
        let mut shared = 0.0;
        for o in self.others {
            let (Some(first), Some(last)) = (o.points.first(), o.points.last()) else { continue };
            for s in points.windows(2) {
                for t in o.points.windows(2) {
                    let (gap, at, _) = grid::segment_gap(s[0], s[1], t[0], t[1]);
                    if gap >= self.req.half + o.half - 0.05 {
                        continue;
                    }
                    let q = add(s[0], scale(sub(s[1], s[0]), at));
                    let mine = self.req.at.iter().any(|e| dist(*e, q) <= zone);
                    if mine && (dist(q, *first) <= zone || dist(q, *last) <= zone) {
                        continue;
                    }
                    if !self.space.in_channel(q, self.req) {
                        return None;
                    }
                    shared = SHARED_COST;
                }
            }
        }
        Some(shared)
    }

    /// The stretch keeps clear of everything and leaves the ends of the route it has the way
    /// their connection points go, 60° aside at most.
    fn clear(&self, points: &[V3], ends: [bool; 2]) -> bool {
        let n = points.len();
        let out = |i: usize, from: V3, to: V3| !ends[i] || self.req.leave[i] == [0.0; 3] || dot(norm(sub(to, from)), self.req.leave[i]) >= 0.49;
        out(0, points[0], points[1]) && out(1, points[n - 1], points[n - 2]) && self.space.line_clear(points, ends, self.req)
    }

    /// The stretch along `points` where it keeps its bends and clear of everything.
    fn checked(&self, points: Vec<V3>, ends: [bool; 2]) -> Option<Stretch> {
        let points = grid::simplify(points);
        if points.len() < 2 {
            return None;
        }
        let straight = [0, 1].map(|i| ends[i].then_some(self.req.straight[i]));
        if !self.bends_fit(&points, straight) || !self.clear(&points, ends) {
            return None;
        }
        let shared = self.beside(&points)?;
        let in_duct = |q: V3| self.space.in_channel(q, self.req);
        let outside = if in_duct(points[0]) && in_duct(points[points.len() - 1]) { OUTSIDE_COST * self.space.way_along(points.clone(), self.req).free } else { 0.0 };
        let outside = outside + APART_COST * self.space.along_duct(&points);
        let cost = self.cost(&points) + shared + outside + WAY_OUT_COST * self.space.in_ways_out(&points, self.req) as f32;
        Some(Stretch { points, cost, automatic: false })
    }

    /// Where a stretch out of the end `i` at `q` towards `to` may begin after it ran
    /// straight out of it: the points it runs through first.
    fn leads(&self, i: usize, q: V3, to: V3, slant: bool) -> Vec<Vec<V3>> {
        let leave = self.req.leave[i];
        if leave == [0.0; 3] {
            return vec![vec![q]];
        }
        let least = self.req.straight[i] + self.radius.max(5.0) + 0.1;
        let mut v: Vec<Vec<V3>> = FARTHER_OUT.iter().map(|by| vec![q, add(q, scale(leave, least + by))]).collect();
        // Slanted into a connection point: from in front of it, as far as 60° aside.
        if slant && dot(norm(sub(to, q)), leave) >= 0.5 {
            v.insert(0, vec![q]);
        }
        v
    }

    /// The ways from `p` to `q`; `ends`: they are the start and the end of the route.
    fn stretches(&self, p: V3, q: V3, slant: bool, ends: [bool; 2]) -> Vec<Stretch> {
        let starts = if ends[0] { self.leads(0, p, q, slant) } else { vec![vec![p]] };
        let goals = if ends[1] { self.leads(1, q, p, slant) } else { vec![vec![q]] };
        // Straight to it, or over what is in the way: the cheapest first.
        let mut ways: Vec<(f32, Vec<V3>)> = Vec::new();
        for a in &starts {
            for b in &goals {
                let (from, to) = (a[a.len() - 1], b[b.len() - 1]);
                let flat = if slant { vec![Vec::new()] } else { corners(from, to, self.radius) };
                let whole = |way: Vec<V3>| grid::simplify(a.iter().copied().chain(way).chain(b.iter().rev().copied()).collect());
                // A slanted one is straight where it can be.
                let over = if slant && self.checked(whole(Vec::new()), ends).is_some() { Vec::new() } else { self.lifted(from, to, &flat) };
                for points in over.into_iter().chain(flat).map(whole) {
                    ways.push((self.cost(&points), points));
                }
            }
        }
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        ways.dedup();
        // The best ones of every direction it can leave and arrive in, for the bends at the
        // control points.
        let mut found: BTreeMap<StretchClass, usize> = BTreeMap::new();
        let in_duct = self.space.in_one_duct(p, q);
        let mut out: Vec<Stretch> = Vec::new();
        for (_, points) in ways.into_iter().filter(|w| w.1.len() >= 2) {
            let n = points.len();
            // Apart from those with room for a right-angled bend there, and in a cable duct those
            // in a right angle.
            let ends_with = [sub(points[1], points[0]), sub(points[n - 1], points[n - 2])];
            let room = ends_with.map(|d| length(d) >= 2.0 * self.radius);
            let square = ends_with.map(|d| in_duct && d.iter().filter(|v| v.abs() > 0.05 * length(d)).count() == 1);
            let class = (ends_with.map(heading), room, square);
            if found.get(&class).is_some_and(|n| *n >= 2) {
                continue;
            }
            if let Some(s) = self.checked(points, ends) {
                *found.entry(class).or_default() += 1;
                out.push(s);
            }
        }
        out
    }

    /// The ways from `p` to `q` with the corners `ways`, lifted over what stands between
    /// them: up to a level ([`Space::levels`]) in a slant or straight up, and down again.
    fn lifted(&self, p: V3, q: V3, ways: &[Vec<V3>]) -> Vec<Vec<V3>> {
        let mut out = Vec::new();
        for axis in 0..3 {
            let mut flat: Vec<Vec<V3>> = Vec::new();
            for w in ways {
                // The corners aside from the level, the same for ways that differ in it only.
                let mut line: Vec<V3> = std::iter::once(p).chain(w.iter().copied()).chain([q]).collect();
                line.iter_mut().for_each(|c| c[axis] = 0.0);
                let line = grid::simplify(line);
                if line.len() >= 2 && !flat.contains(&line) {
                    flat.push(line);
                }
            }
            // Out to a level past both of them only where they lie on a level: not there and
            // back again beside a stretch that goes that way.
            let level_with = (p[axis] - q[axis]).abs() < 2.0 * self.radius + 1.0;
            let between = p[axis].min(q[axis])..=p[axis].max(q[axis]);
            let levels = self.space.levels(p, q, axis, self.req.half).into_iter().filter(|l| level_with || between.contains(l));
            // Level with one of its ends, down or up to the other at last.
            let own = [p[axis], q[axis]].into_iter().filter(|_| level_with);
            for level in own.chain(levels) {
                // How far along a stretch the slant up to the level reaches.
                let run = |from: V3| {
                    let h = (level - from[axis]).abs();
                    h.max(1.1 * (h * self.radius).sqrt())
                };
                for line in &flat {
                    let n = line.len();
                    let line: Vec<V3> = line.iter().map(|c| { let mut c = *c; c[axis] = level; c }).collect();
                    let toward = |a: V3, b: V3, by: f32| (dist(a, b) > by).then(|| add(a, scale(norm(sub(b, a)), by)));
                    let ups = [toward(line[0], line[1], run(p)), Some(line[0])];
                    let downs = [toward(line[n - 1], line[n - 2], run(q)), Some(line[n - 1])];
                    for up in ups.iter().flatten() {
                        for down in downs.iter().flatten() {
                            out.push(std::iter::once(*up).chain(line[1..n - 1].iter().copied()).chain([*down]).collect());
                        }
                    }
                }
            }
        }
        out
    }

    /// The stretch along `points` the automatic routing found in its cells, straightened:
    /// parts of it replaced by ways of this module where they are clear.
    fn straightened(&self, points: Vec<V3>, ends: [bool; 2]) -> Stretch {
        const ROUNDS: usize = 8;
        let cost = |points: &[V3]| self.cost(points) + UNFIT_COST;
        // It stays in the cable ducts it runs through.
        let bare = self.bare(&points) + 2.0 * self.space.cell;
        let mut best = Stretch { cost: cost(&points), points, automatic: true };
        for _ in 0..ROUNDS {
            let n = best.points.len();
            let mut better: Option<Stretch> = None;
            for i in 0..n - 1 {
                for j in i + 1..n {
                    for way in corners(best.points[i], best.points[j], self.radius) {
                        let points = grid::simplify(best.points[..=i].iter().copied().chain(way).chain(best.points[j..].iter().copied()).collect());
                        let at_most = better.as_ref().map_or(best.cost, |b| b.cost);
                        if self.cost(&points) >= at_most - 0.5 {
                            continue;
                        }
                        let new = self.checked(points.clone(), ends).map(|s| Stretch { automatic: true, ..s });
                        // Not all of it keeps its bends yet: better where this part is clear.
                        let new = new.or_else(|| (cost(&points) < at_most - 0.5 && points.len() >= 2 && self.clear(&points, ends) && self.beside(&points).is_some()).then(|| Stretch { cost: cost(&points), points, automatic: true }));
                        if let Some(s) = new.filter(|s| s.cost < at_most - 0.5 && self.bare(&s.points) <= bare) {
                            better = Some(s);
                        }
                    }
                }
            }
            match better {
                Some(b) => best = b,
                None => break,
            }
        }
        // As good as one laid by hand: the bend out of an end of the route does not count.
        let most = 2.05 + ends.iter().filter(|e| **e).count() as f32;
        if best.cost < UNFIT_COST && bends(&best.points) <= most {
            best.automatic = false;
        }
        best
    }

    /// The stretch from `p` to `q` laid by the automatic routing.
    fn automatic(&self, p: V3, q: V3, ends: [bool; 2]) -> Option<Stretch> {
        self.automatic_on(p, q, ends, [[0.0; 3]; 2])
    }

    /// [`Laying::automatic`] that goes straight on from the stretches before and after it:
    /// `leave`, the directions it leaves `p` and `q` in (along an axis; zero: any).
    fn automatic_on(&self, p: V3, q: V3, ends: [bool; 2], leave: [V3; 2]) -> Option<Stretch> {
        let r = self.req;
        let pick = |i: usize, own: V3, none: V3| if ends[i] { own } else { none };
        let part = Request {
            at: [pick(0, r.at[0], PASSED), pick(1, r.at[1], PASSED)],
            leave: [pick(0, r.leave[0], leave[0]), pick(1, r.leave[1], leave[1])],
            out: [0, 1].map(|i| if ends[i] { r.out[i] } else { 0.0 }),
            straight: [0, 1].map(|i| if ends[i] { r.straight[i] } else { 0.0 }),
            ..*r
        };
        let way = self.space.route_with(p, q, &part, self.rules, None).0?;
        let mut points = way.points;
        // From the points themselves, not from the middle of their cells.
        if points.first().is_some_and(|x| dist(*x, p) > 1e-3) {
            points.insert(0, p);
        }
        if points.last().is_some_and(|x| dist(*x, q) > 1e-3) {
            points.push(q);
        }
        Some(self.straightened(points, ends))
    }

    /// What going on from the stretch `a` into `b` costs: the bend at the control point,
    /// much where it has no room; and how much of each of them that bend takes. `taken`: what
    /// the bend at its other end takes of `a` where that is straight; `None`: not known, half
    /// of each straight one is left to that.
    fn joint(&self, a: &Stretch, b: &Stretch, taken: Option<f32>) -> (f32, f32) {
        if a.automatic || b.automatic {
            return (0.0, 0.0);
        }
        let (pa, pb) = (&a.points, &b.points);
        let n = pa.len();
        let (u, v) = (sub(pa[n - 1], pa[n - 2]), sub(pb[1], pb[0]));
        let turn = angle(u, v);
        let need = self.tangent(turn.min(2.8));
        // A straight stretch is shared by the bends at both of its ends.
        let room = |points: &[V3], at_end: bool| {
            let m = points.len();
            if m == 2 {
                let all = dist(points[0], points[1]);
                return taken.map_or(all / 2.0, |taken| if at_end { all - taken } else { all });
            }
            let (x, y, z) = if at_end { (points[m - 3], points[m - 2], points[m - 1]) } else { (points[2], points[1], points[0]) };
            dist(y, z) - self.tangent(angle(sub(y, x), sub(z, y)))
        };
        let tight = turn > 2.36 || need > room(pa, true).min(room(pb, false)) + 0.1;
        (BEND_COST * turn / std::f32::consts::FRAC_PI_2 + if tight { TIGHT_COST } else { 0.0 }, need)
    }

    /// The cheapest way through one stretch of each of `ways`, with the bends at the control
    /// points between them: the number of the stretch, and whether the bend it begins with has
    /// no room.
    fn cheapest(&self, ways: &[Vec<Stretch>]) -> Vec<(usize, bool)> {
        struct Step {
            stretch: usize,
            from: usize,
            cost: f32,
            tight: bool,
            taken: f32,
        }
        let start = self.req.straight[0];
        let mut steps: Vec<Vec<Step>> = vec![ways[0].iter().enumerate().map(|(k, s)| Step { stretch: k, from: 0, cost: s.cost, tight: false, taken: start }).collect()];
        for i in 1..ways.len() {
            let mut row = Vec::new();
            for (k, s) in ways[i].iter().enumerate() {
                let onto = steps[i - 1].iter().enumerate().map(|(from, t)| {
                    let (joint, taken) = self.joint(&ways[i - 1][t.stretch], s, Some(t.taken));
                    Step { stretch: k, from, cost: t.cost + joint + s.cost, tight: joint >= TIGHT_COST, taken }
                });
                // How much the next bend may take of a straight one depends on where it comes from.
                if s.points.len() == 2 {
                    row.extend(onto);
                } else {
                    row.extend(onto.min_by(|x, y| x.cost.total_cmp(&y.cost)));
                }
            }
            steps.push(row);
        }
        let mut at = steps.last().and_then(|row| (0..row.len()).min_by(|&x, &y| row[x].cost.total_cmp(&row[y].cost))).unwrap_or(0);
        let mut chosen = Vec::with_capacity(ways.len());
        for row in steps.iter().rev() {
            chosen.push((row[at].stretch, row[at].tight));
            at = row[at].from;
        }
        chosen.reverse();
        chosen
    }

    /// [`Laying::through`] and the bend radius it is laid with: a tighter one where there is no
    /// way with its own, or only one a long way round, as a whole or from one point to the next.
    pub fn best_through(&self, a: V3, b: V3, stops: &[Stop], end: [bool; 2], besides: &[Beside]) -> Option<(Led, f32)> {
        let full = self.through(a, b, stops, end, besides);
        if full.is_none() && stops.is_empty() && !besides.is_empty() {
            return None;
        }
        let line: Vec<V3> = std::iter::once(a).chain(stops.iter().map(|s| s.at)).chain([b]).collect();
        let direct: f32 = line.windows(2).map(|s| square(s[0], s[1])).sum();
        // The way beside other routes is as long as those are.
        let direct = if besides.is_empty() { direct } else { Beside::length(besides, a, b).max(direct) } + 4.0 * self.radius;
        // What the automatic routing lays may be as long as it takes.
        let automatic = end[1] || stops.iter().any(|s| s.auto) || besides.iter().any(|l| l.auto != [false; 2]);
        let most = full.as_ref().map(|l| grid::length(&l.way.points));
        let round = full.as_ref().is_some_and(|l| l.round);
        if !round && most.is_some_and(|l| automatic || l <= DETOUR * direct) {
            return full.map(|l| (l, self.radius));
        }
        let tighter = TIGHTER.iter().find_map(|share| {
            let radius = self.radius * share;
            let req = Request { turn: (self.space.cell * 0.5).max(radius), ..*self.req };
            let led = Laying { req: &req, radius, ..*self }.through(a, b, stops, end, besides)?;
            let better = most.map_or(stops.is_empty() || led.missed.len() < stops.len(), |l| l > DETOUR * grid::length(&led.way.points));
            let direct = |f: &Led| round && !led.round && led.missed.len() <= f.missed.len() && grid::length(&led.way.points) < grid::length(&f.way.points);
            (better || full.as_ref().is_some_and(direct)).then_some((led, radius))
        });
        tighter.or_else(|| full.map(|l| (l, self.radius)))
    }

    /// [`Laying::core`], or that of the request `free` (its first end without a direction) where
    /// there is none or it is a long way round against that.
    pub fn core_or(&self, a: V3, b: V3, free: Option<&Request>) -> Option<(Led, f32)> {
        let straight = self.core(a, b);
        let Some(req) = free else { return straight };
        let long = |s: &(Led, f32), f: &(Led, f32)| grid::length(&s.0.way.points) > DETOUR * grid::length(&f.0.way.points) + 4.0 * self.radius;
        match (straight, Laying { req, ..*self }.core(a, b)) {
            (Some(s), Some(f)) if long(&s, &f) => Some(f),
            (s, f) => s.or(f),
        }
    }

    /// The way of a core from the end of its sheath at `a` to its connection point `b`, and the
    /// bend radius it is laid with. So short a one is bent tighter before the automatic
    /// routing leads it a long way round.
    pub fn core(&self, a: V3, b: V3) -> Option<(Led, f32)> {
        let slanted = super::grid::Space::axis_of(self.req.leave[0]).is_none();
        let mut least: Option<(Stretch, f32)> = None;
        for share in std::iter::once(1.0).chain(TIGHTER) {
            let radius = self.radius * share;
            let req = Request { turn: (self.space.cell * 0.5).max(radius), ..*self.req };
            let laying = Laying { req: &req, radius, ..*self };
            let mut ways = laying.stretches(a, b, false, [true; 2]);
            if slanted {
                ways.extend(laying.stretches(a, b, true, [true; 2]));
            }
            let Some(way) = ways.into_iter().min_by(|x, y| x.cost.total_cmp(&y.cost)) else { continue };
            // Tighter only where that is much shorter.
            let length = grid::length(&way.points);
            if least.as_ref().is_none_or(|l| grid::length(&l.0.points) > DETOUR * length) {
                least = Some((way, radius));
            }
            if length <= DETOUR * (square(a, b) + 4.0 * self.radius) {
                break;
            }
        }
        let Some((way, radius)) = least else { return self.best_through(a, b, &[], [false; 2], &[]) };
        // (The automatic routing leaves an end along the axes only.)
        let short = if slanted { None } else { self.shorter(a, b, [true; 2], std::slice::from_ref(&way)) };
        let (way, radius) = short.map_or((way, radius), |s| (s, self.radius));
        Some((Led { way: self.space.way_along(way.points, self.req), automatic: Vec::new(), missed: Vec::new(), tight: Vec::new(), beside: Vec::new(), round: false, detours: Vec::new() }, radius))
    }

    /// The ways from `p` to a point `q` between the walls of a cable duct, or from such a one,
    /// that run in the duct from the slot next to the other end.
    fn through_duct(&self, p: V3, q: V3, ends: [bool; 2]) -> Vec<Stretch> {
        let mut out = Vec::new();
        for (from, to, back) in [(p, q, false), (q, p, true)] {
            for ([before, behind], level) in self.space.duct_entries(from, to, self.req.half) {
                let ways = if back { self.stretches(before, from, false, [false, ends[1]]) } else { self.stretches(from, before, false, [ends[0], false]) };
                for way in ways {
                    for on in corners(behind, to, self.radius) {
                        let mut points = way.points.clone();
                        if back {
                            points.reverse();
                        }
                        points.push(behind);
                        points.extend(on);
                        points.push(to);
                        if back {
                            points.reverse();
                        }
                        // Along a wall of it only for the room of a bend.
                        let more = if level { 0.0 } else { SLANT_COST };
                        out.extend(self.checked(points, ends).map(|s| Stretch { cost: s.cost + more, ..s }));
                    }
                }
            }
        }
        out
    }

    /// The leg from `a` to `b` through its control points and beside the routes `besides`, one
    /// after the other; the automatic routing lays the stretches that ask for it and those that
    /// find no way (`end`: whether the last one runs slanted and whether that lays it). `None`
    /// where that finds none either, or where it has no control points and finds no place beside
    /// the other routes.
    pub fn through(&self, a: V3, b: V3, stops: &[Stop], end: [bool; 2], besides: &[Beside]) -> Option<Led> {
        // Points that lie in something are left out, and those too near an end of the route
        // to come to from its way out.
        let free = |s: &&Stop| self.space.line_clear(&[s.at, add(s.at, [0.02, 0.02, 0.02])], [false; 2], self.req);
        let clear_of = |i: usize, s: &Stop| !beside_end(self.req, i, self.radius, s.at);
        let mut kept: Vec<Stop> = stops.iter().filter(free).filter(|s| clear_of(0, s) && clear_of(1, s)).copied().collect();
        let mut ways: Vec<Vec<Stretch>> = Vec::with_capacity(kept.len() + 1);
        let mut found_beside: Vec<Vec<usize>> = Vec::new();
        while ways.len() <= kept.len() {
            let i = ways.len();
            let last = i == kept.len();
            let p = if i == 0 { a } else { kept[i - 1].at };
            let (q, [slant, auto]) = kept.get(i).map_or((b, end), |s| (s.at, [s.slant, s.auto]));
            let ends = [i == 0, last];
            let here: Vec<&Beside> = besides.iter().filter(|b| i == kept.iter().filter(|s| s.number < b.before).count()).collect();
            let along = if here.is_empty() { None } else { self.beside_routes(p, q, ends, &here) };
            if along.is_none() && !here.is_empty() && stops.is_empty() {
                return None;
            }
            let (along, numbers) = along.unzip();
            // Asked for: laid by the automatic routing.
            let along = along.or_else(|| if auto { self.automatic(p, q, ends) } else { None });
            let alone = along.is_none();
            let mut found = along.map_or_else(|| self.stretches(p, q, slant, ends), |way| vec![way]);
            // Where one would run close beside the duct its point lies in: in that, too.
            if !slant && alone && found.iter().any(|s| self.space.along_duct(&s.points) > 0.0) {
                found.extend(self.through_duct(p, q, ends));
            }
            if found.is_empty() {
                found.extend(self.automatic(p, q, ends));
            } else if alone {
                if let Some(short) = self.shorter(p, q, ends, &found) {
                    found = vec![short];
                }
            }
            if !found.is_empty() {
                ways.push(found);
                found_beside.push(numbers.unwrap_or_default());
            } else if last {
                // No way on from the last one: without it.
                kept.pop()?;
                ways.pop();
                found_beside.pop();
            } else {
                kept.remove(i);
            }
        }
        let missed: Vec<usize> = stops.iter().filter(|s| !kept.iter().any(|k| k.number == s.number)).map(|s| s.number).collect();
        // Asked for, and not beside another route.
        let asked = |i: usize| found_beside[i].is_empty() && kept.get(i).map_or(end[1], |s| s.auto);
        self.smooth(&mut ways, &asked);
        let steps = self.cheapest(&ways);
        let chosen: Vec<&Stretch> = ways.iter().zip(&steps).map(|(w, s)| &w[s.0]).collect();
        let number = |i: usize| kept.get(i).map_or_else(|| stops.last().map_or(0, |s| s.number + 1), |s| s.number);
        let automatic = chosen.iter().enumerate().filter(|(i, s)| s.automatic && !asked(*i)).map(|(i, _)| number(i)).collect();
        let tight = (1..chosen.len()).filter(|&i| steps[i].1).map(|i| kept[i - 1].number).collect();
        let points = grid::simplify(chosen.iter().flat_map(|s| s.points.iter().copied()).collect());
        let far = |s: &Stretch| grid::length(&s.points) > DETOUR * (square(s.points[0], s.points[s.points.len() - 1]) + 4.0 * self.radius);
        // Or one of the automatic routing that turns back on the spot.
        let back = |s: &Stretch| s.automatic && s.points.windows(3).any(|p| angle(sub(p[1], p[0]), sub(p[2], p[1])) > 2.36);
        let round = chosen.iter().enumerate().any(|(i, s)| found_beside[i].is_empty() && !asked(i) && (far(s) || back(s)));
        // A short way there is, if only without the room its bends take.
        let short = |i: usize| {
            let (p, q) = (if i == 0 { a } else { kept[i - 1].at }, kept.get(i).map_or(b, |s| s.at));
            let slant = kept.get(i).map_or(end[0], |s| s.slant);
            let sharp = Laying { radius: 1.0, ..*self };
            ways[i].iter().any(|s| !s.automatic && !far(s)) || sharp.stretches(p, q, slant, [i == 0, i == kept.len()]).iter().any(|s| !far(s))
        };
        let round_about = |i: &usize| found_beside[*i].is_empty() && !asked(*i) && !chosen[*i].automatic && far(chosen[*i]) && short(*i);
        let detours = (0..chosen.len()).filter(round_about).map(number).collect();
        Some(Led { way: self.space.way_along(points, self.req), automatic, missed, tight, beside: found_beside.concat(), round, detours })
    }

    /// The stretches `asked` for of the automatic routing leave the control points between them and
    /// the others, and come to them, in every direction they find a way in: which one their bends
    /// have room for there depends on the others ([`Laying::cheapest`]).
    fn smooth(&self, ways: &mut [Vec<Stretch>], asked: &dyn Fn(usize) -> bool) {
        let count = ways.len();
        for i in (0..count).filter(|&i| count > 1 && asked(i)) {
            let ends = [i == 0, i + 1 == count];
            let mut found = std::mem::take(&mut ways[i]);
            let points = &found[0].points;
            let (p, q) = (points[0], points[points.len() - 1]);
            let long = DETOUR * (grid::length(points) + 4.0 * self.radius);
            let axes = (0..6).map(|k| std::array::from_fn(|a| if a == k / 2 { 1.0 - 2.0 * (k % 2) as f32 } else { 0.0 }));
            let ways_out = axes.flat_map(|d: V3| [(ends[0], [d, [0.0; 3]]), (ends[1], [[0.0; 3], d])]).filter(|w| !w.0);
            found.extend(ways_out.filter_map(|w| self.automatic_on(p, q, ends, w.1)).filter(|s| grid::length(&s.points) <= long).collect::<Vec<_>>());
            // Where it takes no cable duct, one with two bends that is no longer is as good.
            if found.iter().all(|s| self.bare(&s.points) > 0.9 * grid::length(&s.points)) {
                let shortest = found.iter().map(|s| grid::length(&s.points)).fold(f32::INFINITY, f32::min);
                found.extend(self.stretches(p, q, false, ends).into_iter().filter(|s| grid::length(&s.points) <= shortest + 4.0 * self.radius));
            }
            found.extend(found.iter().flat_map(|s| self.ramped(s, ends)).collect::<Vec<_>>());
            // (Its bends at the control points count as those of the others do.)
            found.iter_mut().for_each(|s| s.automatic = false);
            found.dedup_by(|x, y| x.points == y.points);
            ways[i] = found;
        }
    }

    /// The stretch `s` with a slant up to its level, or down from it, at the control points it
    /// begins and ends at (not at `ends`, those of the leg), where the bends on both sides of a
    /// step there may have no room.
    fn ramped(&self, s: &Stretch, ends: [bool; 2]) -> Vec<Stretch> {
        let ramp = |points: &[V3]| {
            let (p, q, next) = (points[0], *points.get(1)?, *points.get(2)?);
            let (h, on) = (dist(p, q), dist(q, next));
            let run = h.max(1.1 * (h * self.radius).sqrt());
            let to = add(q, scale(sub(next, q), (run / on).min(1.0)));
            (h < 4.0 * self.radius && on > 1e-3).then(|| grid::simplify([p, to].into_iter().chain(points[2..].iter().copied()).collect()))
        };
        let at_start = |points: &[V3]| if ends[0] { None } else { ramp(points) };
        let at_end = |points: &[V3]| {
            let back: Vec<V3> = points.iter().rev().copied().collect();
            let on = if ends[1] { None } else { ramp(&back) };
            on.map(|v| v.into_iter().rev().collect::<Vec<V3>>())
        };
        let one = at_start(&s.points);
        let both = one.as_ref().and_then(|p| at_end(p));
        [one, at_end(&s.points), both].into_iter().flatten().filter(|p| p.len() > 1).filter_map(|p| self.checked(p, ends)).collect()
    }

    /// The stretch from `a` to `b` beside the routes `leaders`, one after the other, and which of
    /// them ([`Beside::number`]) it finds a place beside. `None` where it finds none.
    fn beside_routes(&self, a: V3, b: V3, ends: [bool; 2], leaders: &[&Beside]) -> Option<(Stretch, Vec<usize>)> {
        let mut found: Vec<usize> = Vec::new();
        // Its way so far, up to where it leaves the one before.
        let mut way: Option<Stretch> = None;
        for (i, leader) in leaders.iter().enumerate() {
            let next = leaders.get(i + 1);
            let goal = next.map_or(b, |n| n.from.map_or_else(|| nearest_on(&n.line, b), |q| nearest_on(&n.line, q)));
            let at = way.as_ref().map_or(a, |w| w.points[w.points.len() - 1]);
            let Some(on) = self.beside_route(at, goal, [ends[0] && way.is_none(), ends[1] && next.is_none()], leader, way.as_ref(), next.is_some()) else { continue };
            found.push(leader.number);
            way = Some(match way {
                Some(w) => w.with(on),
                None => on,
            });
        }
        let way = way?;
        if found.last() == leaders.last().map(|l| &l.number) {
            return Some((way, found));
        }
        // No place beside the last one: on from where it leaves the one before.
        let at = way.points[way.points.len() - 1];
        let on = self.on_from(&way, b, ends[1], leaders[leaders.len() - 1].auto[1]).or_else(|| self.automatic(at, b, [false, ends[1]]))?;
        Some((way.with(on), found))
    }

    /// The best stretch from the end of `way` to `q` (`end`: the end of the leg); `auto`: that of
    /// the automatic routing, where it finds one.
    fn on_from(&self, way: &Stretch, q: V3, end: bool, auto: bool) -> Option<Stretch> {
        let at = way.points[way.points.len() - 1];
        let laid = || self.stretches(at, q, false, [false, end]).into_iter().map(|s| (s.cost + self.joint(way, &s, None).0, s)).min_by(|x, y| x.0.total_cmp(&y.0)).map(|s| s.1);
        if auto { self.automatic_on(at, q, [false, end], [way.arrival(), [0.0; 3]]).or_else(laid) } else { laid() }
    }

    /// The stretch from `a` to `b` (`ends`: these are the ends of the leg) beside the route
    /// `leader`: over to it, along it on the nearest lane that is free, and off it. `None` where
    /// it finds no stretch to run along. `before`: the stretch it goes on from at `a`; `open`: it
    /// ends where it leaves the lane, on its way to `b`.
    fn beside_route(&self, a: V3, b: V3, ends: [bool; 2], leader: &Beside, before: Option<&Stretch>, open: bool) -> Option<Stretch> {
        let half = leader.half;
        let mut line = grid::simplify(leader.line.clone());
        if line.len() < 2 {
            return None;
        }
        let out = |i: usize, q: V3| if ends[i] { self.leads(i, q, q, false)[0].last().copied().unwrap_or(q) } else { q };
        let (from, to) = (leader.from.unwrap_or_else(|| out(0, a)), leader.to.unwrap_or_else(|| out(1, b)));
        if nearest_along(&line, from) > nearest_along(&line, to) {
            line.reverse();
        }
        // Over to it where it runs nearest, or farther on where that is no way back.
        let places = |set: Option<V3>, q: V3, ahead: bool| -> Vec<(V3, f32)> { std::iter::once((q, 0.0)).chain(self.goes_over(&line, q, ahead).filter(|_| set.is_none()).map(|(d, left)| (d, left.max(FARTHER_COST)))).collect() };
        let (starts, goals) = (places(leader.from, from, true), places(leader.to, to, false));
        let first = norm(sub(line[1], line[0]));
        // Aside along the surface the route runs along, and away from it.
        let away = if first[2].abs() < 0.7 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let away = norm(sub(away, scale(first, dot(away, first))));
        let side = cross(first, away);
        let pitch = half + self.req.half + LAID_GAP;
        let mut lanes: Vec<(f32, f32, usize, Lane)> = Vec::new();
        // The places it goes over at and leaves at, each with each: on the other route itself,
        // a lane may come nearer to an end of this one where that comes past it again.
        let on = |(q, more): (V3, f32)| (nearest_on(&line, q), more);
        let places: Vec<_> = starts.iter().flat_map(|s| goals.iter().map(move |g| (on(*s), on(*g)))).collect();
        for ring in 1..=RINGS {
            for (u, v, more) in [(1.0, 0.0, 0.0), (-1.0, 0.0, 0.0), (0.0, 1.0, 1.0), (1.0, 1.0, 2.0), (-1.0, 1.0, 2.0), (0.0, -1.0, 3.0), (1.0, -1.0, 4.0), (-1.0, -1.0, 4.0)] {
                let aside = scale(add(scale(side, u), scale(away, v)), pitch * ring as f32);
                for (n, &((from, x), (to, y))) in places.iter().enumerate() {
                    if let Some(lane) = self.lane((from, to), &line, aside) {
                        let more = more + FARTHER_COST * ring as f32 + x + y;
                        lanes.push((more + lane.at_least(a, b), more, n, lane));
                    }
                }
            }
        }
        let ask = Onto { before, open, auto: leader.auto };
        // The most promising first, until none left can be better or enough are compared:
        // some for each of the places, a short lane may look better than it is.
        lanes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Option<(f32, Vec<V3>)> = None;
        let mut found = vec![0; places.len()];
        for (least, more, n, lane) in &lanes {
            if best.as_ref().is_some_and(|b| *least >= b.0) {
                break;
            }
            if found[*n] == LANES {
                continue;
            }
            if let Some((cost, points)) = self.on_lane((a, b), ends, lane, &ask) {
                found[*n] += 1;
                if best.as_ref().is_none_or(|b| cost + more < b.0) {
                    best = Some((cost + more, points));
                }
            }
        }
        // In a cable duct with no lane left: with the others in it.
        let best = best.or_else(|| self.lane((nearest_on(&line, from), nearest_on(&line, to)), &line, [0.0; 3]).and_then(|l| self.on_lane((a, b), ends, &l, &ask)));
        best.map(|(cost, points)| Stretch { points, cost, automatic: false })
    }

    /// Where a route from `q` goes over to `line` best: no way back along it to where it runs
    /// nearest to `q`; and what it costs to leave out the loop it makes up to there, if it does.
    /// `ahead`: it runs along it from there to the end of `line`, otherwise it comes along it
    /// from the start of `line`.
    fn goes_over(&self, line: &[V3], q: V3, ahead: bool) -> Option<(V3, f32)> {
        let total = grid::length(line);
        let n = (total / PIECE).ceil().max(1.0) as usize;
        let (nearest, own) = (nearest_on(line, q), nearest_along(line, q));
        let cost = |k: usize| {
            let s = total * k as f32 / n as f32;
            let at = between(line, s, total).first().copied()?;
            let left = LOOP_COST * ((s - own).abs() - dist(nearest, at)).max(0.0);
            Some((APART_COST * dist(at, q) + left + if ahead { total - s } else { s }, at, left))
        };
        (0..n).filter_map(cost).min_by(|a, b| a.0.total_cmp(&b.0)).map(|c| (c.1, c.2))
    }

    /// The lane `aside` of `line` where it is free, for a route that leaves its ends
    /// through `out`.
    fn lane(&self, out: (V3, V3), line: &[V3], aside: V3) -> Option<Lane> {
        let lane = offset(line, aside)?;
        // The longest stretch of the lane that is free between where both ends lie nearest.
        // (Looked for there only: the route may come past them again farther on, nearer to the
        // lane than it is there.)
        let (total, whole) = (grid::length(&lane), grid::length(line));
        let near = |q: V3| {
            let (s, reach) = (nearest_along(line, q) / whole * total, (total - whole).abs() + 4.0 * length(aside) + PIECE);
            let start = (s - reach).max(0.0);
            start + nearest_along(&between(&lane, start, (s + reach).min(total)), q)
        };
        let (s0, s1) = (near(out.0), near(out.1));
        let n = (total / PIECE).ceil().max(1.0) as usize;
        let step = total / n as f32;
        let mut run: Option<(f32, f32)> = None;
        let mut open: Option<f32> = None;
        for k in 0..=n {
            let s = k as f32 * step;
            let piece = (k < n && s + step > s0 && s < s1).then(|| between(&lane, s, s + step));
            let clear = piece.is_some_and(|p| self.space.line_clear(&p, [false; 2], self.req) && self.beside(&p).is_some());
            match (clear, open) {
                (true, None) => open = Some(s.max(s0)),
                (false, Some(o)) => {
                    let end = s.min(s1);
                    if run.is_none_or(|(x, y)| end - o > y - x) {
                        run = Some((o, end));
                    }
                    open = None;
                }
                _ => {}
            }
        }
        let wanted = s1 - s0;
        let (s0, s1) = run?;
        (s1 - s0 >= 2.0 * self.radius + 10.0).then(|| Lane { shared: between(&lane, s0, s1), free: s1 - s0, apart: (wanted - (s1 - s0)).max(0.0) })
    }

    /// The way from `a` to `b` on the lane, with its cost.
    fn on_lane(&self, (a, b): (V3, V3), ends: [bool; 2], lane: &Lane, ask: &Onto) -> Option<(f32, Vec<V3>)> {
        let Lane { shared, free, apart } = lane;
        let room = free - 2.0 * self.radius - 10.0;
        let (cost_in, start, cut_in) = self.join(0, a, ends[0], shared, room, ask)?;
        let back: Vec<V3> = shared.iter().rev().copied().collect();
        let (cost_out, end, cut_out) = if ask.open { (dist(back[0], b), Vec::new(), 0.0) } else { self.join(1, b, ends[1], &back, room - cut_in, ask)? };
        let middle = between(shared, cut_in, free - cut_out);
        let points = grid::simplify(start.into_iter().chain(middle).chain(end.into_iter().rev()).collect());
        let shared_cost = self.beside(&points)?;
        // Inside the corners of the other one the lane has less room for bends than that.
        let tight = if self.bends_fit(&points, [None; 2]) { 0.0 } else { TIGHT_COST };
        Some((cost_in + cost_out + free + shared_cost + tight + APART_COST * (apart + cut_in + cut_out), points))
    }

    /// From the end `i` of the stretch at `q` (`end`: the end of the leg) onto `lane` (which
    /// leads on from there): the way, its cost, and how far along the lane it joins it (at
    /// most `room`).
    fn join(&self, i: usize, q: V3, end: bool, lane: &[V3], room: f32, ask: &Onto) -> Option<(f32, Vec<V3>, f32)> {
        // Where it goes on from a stretch before: with room for the bend there.
        let before = ask.before.filter(|_| i == 0);
        let turn = |way: &Stretch| before.map_or(0.0, |b| self.joint(b, way, None).0);
        let step = (self.radius * 0.75).max(8.0);
        let mut best: Option<(f32, Vec<V3>, f32)> = None;
        for k in 0..JOINS {
            let cut = step * k as f32;
            if cut > room.max(0.0) {
                break;
            }
            let at = between(lane, cut, grid::length(lane));
            let on = Stretch { points: at.clone(), cost: 0.0, automatic: false };
            for slant in [false, true] {
                // (The automatic routing lays none slanted.)
                if slant && ask.auto[i] && best.is_some() {
                    continue;
                }
                let least = dist(q, at[0]) + APART_COST * cut + if slant { SLANT_COST } else { 0.0 };
                if best.as_ref().is_some_and(|b| least >= b.0 + APART_COST * b.2) {
                    continue;
                }
                let ways = if i == 0 { self.stretches(q, at[0], slant, [end, false]) } else { self.stretches(at[0], q, slant, [false, end]) };
                for mut way in ways {
                    if i == 1 {
                        way.points.reverse();
                    }
                    let joint = self.joint(&way, &on, None).0.max(turn(&way));
                    let cost = way.cost + joint + if slant { SLANT_COST } else { 0.0 };
                    let better = |b: &(f32, Vec<V3>, f32)| cost + APART_COST * cut < b.0 + APART_COST * b.2;
                    if joint < TIGHT_COST && best.as_ref().is_none_or(better) {
                        best = Some((cost, way.points, cut));
                    }
                }
            }
        }
        // No way in right angles or slanted, or a long one in front of the devices though
        // there is a cable duct: the automatic routing brings it there.
        let bare = best.as_ref().map_or(f32::INFINITY, |b| self.bare(&b.1));
        // (Or that is asked for, and it is not just beside it.)
        let auto = ask.auto[i] && dist(q, lane[0]) > FAR_OUTSIDE;
        if bare <= FAR_OUTSIDE && !auto {
            return best;
        }
        let beside = grid::length(lane);
        // Onto it as every other way: with room for the bend there, not out to it and back
        // again beside itself.
        let onto = |cut: f32| {
            let on = Stretch { points: between(lane, cut, beside), cost: 0.0, automatic: false };
            let mut way = if i == 0 { self.automatic_on(q, on.points[0], [end, false], [before.map_or([0.0; 3], Stretch::arrival), [0.0; 3]]) } else { self.automatic(on.points[0], q, [false, end]) }?;
            if i == 1 {
                way.points.reverse();
            }
            way.automatic = false;
            let joint = self.joint(&way, &on, None).0;
            Some(((way.cost + joint, way.points, cut), joint < TIGHT_COST))
        };
        // Where the lane begins, or where it comes into the cable ducts; farther on where
        // there is no room at either.
        let turns_back = |w: &(f32, Vec<V3>, f32)| {
            let (on, n) = (between(lane, w.2, beside), w.1.len());
            angle(sub(w.1[n - 1], w.1[n - 2]), sub(on[1], on[0])) > 2.36
        };
        // (What it leaves out of the lane it need not run.)
        let cheaper = |x: &(f32, Vec<V3>, f32), y: &(f32, Vec<V3>, f32)| (x.0 + (APART_COST - 1.0) * x.2).total_cmp(&(y.0 + (APART_COST - 1.0) * y.2));
        let (fit, tight): (Vec<_>, Vec<_>) = std::iter::once(0.0).chain(self.duct_starts(lane)).filter(|cut| *cut <= room.clamp(0.0, step * JOINS as f32)).filter_map(onto).partition(|w| w.1);
        let on = (1..JOINS).map(|k| step * k as f32).take_while(|cut| *cut <= room);
        let way = fit.into_iter().map(|w| w.0).min_by(cheaper);
        let way = way.or_else(|| on.filter_map(onto).find(|w| w.1).map(|w| w.0));
        let way = way.or_else(|| tight.into_iter().map(|w| w.0).filter(|w| best.is_none() || !turns_back(w)).min_by(cheaper));
        let as_short = |w: &(f32, Vec<V3>, f32)| best.as_ref().is_none_or(|b| 2.0 * self.bare(&w.1) < bare && grid::length(&w.1) + beside - w.2 < LONGER_IN_DUCTS * (grid::length(&b.1) + beside));
        let way = way.filter(|w| auto || as_short(w)).map(|(cost, points, cut)| (cost + if best.is_none() { TIGHT_COST } else { 0.0 }, points, cut));
        way.or(best)
    }

    /// How far along `lane`, which begins outside of the cable ducts, it comes into one, and
    /// where it runs along that behind its next corner.
    fn duct_starts(&self, lane: &[V3]) -> Vec<f32> {
        let inside = |s: f32| between(lane, s, s).first().is_some_and(|q| self.space.in_channel(*q, self.req));
        let n = (grid::length(lane) / PIECE) as usize;
        let Some(into) = (1..=n).map(|k| k as f32 * PIECE).find(|s| inside(*s)).filter(|_| !inside(0.0)) else { return Vec::new() };
        let corners = lane.windows(2).scan(0.0, |s, p| {
            *s += dist(p[0], p[1]);
            Some(*s)
        });
        let along = corners.filter(|s| *s > into).map(|s| s + self.radius);
        std::iter::once(into).chain(along.take(2)).collect()
    }
}

/// The corners of the ways from `p` to `q` in right angles with two bends at most. An
/// offset too small for two bends of `radius` leans one of the other stretches.
fn corners(p: V3, q: V3, radius: f32) -> Vec<Vec<V3>> {
    let d = sub(q, p);
    let axes: Vec<usize> = (0..3).filter(|&k| d[k].abs() > 0.05).collect();
    let step = |from: V3, ks: &[usize], share: f32| {
        let mut v = from;
        for &k in ks {
            v[k] += d[k] * share;
        }
        v
    };
    let mut out: Vec<Vec<V3>> = Vec::new();
    // Every order of the stretches, each of them along the axes of its group.
    let mut groups: Vec<Vec<Vec<usize>>> = Vec::new();
    match axes[..] {
        [] | [_] => groups.push(vec![axes.clone()]),
        [a, b] => groups.extend([vec![vec![a], vec![b]], vec![vec![b], vec![a]]]),
        [a, b, c] => groups.extend([[a, b, c], [a, c, b], [b, a, c], [b, c, a], [c, a, b], [c, b, a]].map(|o| o.iter().map(|&k| vec![k]).collect())),
        _ => {}
    }
    let small = |k: usize| d[k].abs() < 2.0 * radius + 1.0;
    for &k in axes.iter().filter(|&&k| small(k)) {
        let rest: Vec<usize> = axes.iter().copied().filter(|&x| x != k).collect();
        let leans = |on: &[usize]| length(on.iter().fold([0.0; 3], |mut v, &x| { v[x] = d[x]; v })) * MOST_LEAN >= d[k].abs();
        match rest[..] {
            [a] if leans(&[a]) => groups.push(vec![vec![a, k]]),
            [a, b] => {
                for (first, second) in [(a, b), (b, a)] {
                    if leans(&[first]) {
                        groups.push(vec![vec![first, k], vec![second]]);
                    }
                    if leans(&[second]) {
                        groups.push(vec![vec![first], vec![second, k]]);
                    }
                    if small(second) && leans(&[first]) && d[first].abs() * MOST_LEAN >= d[second].abs() {
                        groups.push(vec![vec![first, second, k]]);
                    }
                }
            }
            _ => {}
        }
    }
    for g in groups {
        let mut at = p;
        let mut way = Vec::new();
        for ks in &g[..g.len() - 1] {
            at = step(at, ks, 1.0);
            way.push(at);
        }
        if !out.contains(&way) {
            out.push(way);
        }
    }
    // Part of the way, across, and on: past something in the way of both corners. A third
    // offset too small for bends leans the stretch across.
    let mut across: Vec<(usize, Vec<usize>)> = Vec::new();
    match axes[..] {
        [a, b] => across.extend([(a, vec![b]), (b, vec![a])]),
        [a, b, c] => {
            for (along, over, k) in [(a, b, c), (a, c, b), (b, a, c), (b, c, a), (c, a, b), (c, b, a)] {
                if small(k) && d[over].abs() * MOST_LEAN >= d[k].abs() {
                    across.push((along, vec![over, k]));
                }
            }
        }
        _ => {}
    }
    for (along, over) in across {
        for share in 1..8 {
            let first = step(p, &[along], share as f32 / 8.0);
            out.push(vec![first, step(first, &over, 1.0)]);
        }
    }
    out
}

/// The point of the polyline nearest to `q`.
pub(super) fn nearest_on(line: &[V3], q: V3) -> V3 {
    let s = nearest_along(line, q);
    between(line, s, s).first().copied().unwrap_or(q)
}

/// How far along the polyline it comes nearest to `q`.
fn nearest_along(line: &[V3], q: V3) -> f32 {
    let mut best = (f32::INFINITY, 0.0);
    let mut before = 0.0;
    for s in line.windows(2) {
        let ab = sub(s[1], s[0]);
        let l2 = dot(ab, ab);
        let t = if l2 <= f32::EPSILON { 0.0 } else { (dot(sub(q, s[0]), ab) / l2).clamp(0.0, 1.0) };
        let d = dist(q, add(s[0], scale(ab, t)));
        if d < best.0 - 1e-3 {
            best = (d, before + t * l2.sqrt());
        }
        before += l2.sqrt();
    }
    best.1
}

/// The part of the polyline from `s0` to `s1` along it.
fn between(line: &[V3], s0: f32, s1: f32) -> Vec<V3> {
    let mut out: Vec<V3> = Vec::new();
    let mut before = 0.0;
    for s in line.windows(2) {
        let l = dist(s[0], s[1]);
        let (a, b) = ((s0 - before).max(0.0), (s1 - before).min(l));
        if l > 1e-6 && a <= b {
            let at = |x: f32| add(s[0], scale(sub(s[1], s[0]), x / l));
            for q in [at(a), at(b)] {
                if out.last().is_none_or(|p| dist(*p, q) > 1e-3) {
                    out.push(q);
                }
            }
        }
        before += l;
    }
    if out.len() == 1 {
        out.push(out[0]);
    }
    out
}

/// The polyline beside `line`: `aside` of its first stretch, turned with it round its
/// corners so that it stays as far from it. `None` where it turns back in itself.
fn offset(line: &[V3], aside: V3) -> Option<Vec<V3>> {
    let mut o = aside;
    let mut out = vec![add(line[0], o)];
    for w in line.windows(3) {
        let (u, v) = (norm(sub(w[1], w[0])), norm(sub(w[2], w[1])));
        let n = cross(u, v);
        if length(n) < 1e-3 {
            out.push(add(w[1], o));
            continue;
        }
        if dot(u, v) < -0.8 {
            return None;
        }
        let n = norm(n);
        let (l1, l2) = (cross(n, u), cross(n, v));
        let (a, c) = (dot(o, l1), dot(o, n));
        let corner = add(scale(add(l1, l2), a / (1.0 + dot(l1, l2))), scale(n, c));
        out.push(add(w[1], corner));
        o = add(scale(l2, a), scale(n, c));
    }
    out.push(add(line[line.len() - 1], o));
    // Inside a corner with short stretches the lane would run back: cut short there.
    let mut lane = vec![out[0]];
    for (k, q) in out.iter().enumerate().skip(1) {
        if dot(sub(*q, out[k - 1]), sub(line[k], line[k - 1])) > 0.0 {
            lane.push(*q);
        }
    }
    (lane.len() >= 2).then_some(lane)
}

// ---------------------------------------------------------------------- editing

/// How the route `key` of `routing` is laid by hand; `None`: by the automatic routing.
pub fn hand_of(prj: &Project, routing: &Routing, key: &str) -> Option<Hand> {
    if prj.layout.controls.is_empty() {
        return None;
    }
    hands(&prj.layout, &|k| routing.item(k).is_some()).remove(key)
}

/// The control point where a route passes `q` (layout coordinates): on the surface nearest
/// to it, lifted off it as far as `q` lies in front of where the route would lie there
/// (`half` thick; no farther than `snap` from there: it lies on it).
pub fn point_at(prj: &Project, k: usize, q: V3, half: f32, snap: f32) -> ControlPoint {
    let e = &prj.layout.enclosures[k];
    let q = sub(q, panel::positions(&prj.layout)[k]);
    let mut p = on_surface(e, q);
    if let Some(Surface::Face(face)) = p.on {
        let v = panel::point_on_face(e, face, q);
        let lift = v[2] - rest_depth(e, face, v[0], v[1], half, prj.layout.routing.clearance.max(0.0));
        p.at[2] = if lift <= snap { 0.0 } else { lift };
    }
    p
}

/// The route `key`: one that has a way, or one between two places in the layout the automatic
/// routing found none for.
fn known<'a>(routing: &'a Routing, key: &str) -> Result<&'a RoutedItem, String> {
    let placed = |i: &&RoutedItem| if i.routed() { laid(i) } else { i.ends.iter().all(|e| e.point.is_some()) };
    routing.item(key).filter(placed).ok_or_else(|| tr_fmt!("No routed wire, cable or tube {}", key))
}

/// [`known`], and it has a way.
fn routed<'a>(routing: &'a Routing, key: &str) -> Result<&'a RoutedItem, String> {
    routing.item(key).filter(|i| i.routed() && !i.points.is_empty()).ok_or_else(|| tr_fmt!("No routed wire, cable or tube {}", key))
}

/// It has a way, if only on a door.
fn laid(it: &RoutedItem) -> bool {
    !it.points.is_empty() || it.ends[0].door.as_ref().is_some_and(|d| d.stays)
}

/// The route can be led through `point`: one between two devices on one leaf of a door stays on
/// that.
fn takes(it: &RoutedItem, point: &ControlPoint) -> Result<(), String> {
    if it.ends[0].door.as_ref().is_some_and(|d| d.stays) && !point.on_door() {
        return Err(tr_fmt!("{} stays on the door: set its control points there", it.label));
    }
    Ok(())
}

/// [`routed`], or a wire between two devices on one leaf of a door.
pub(super) fn led<'a>(routing: &'a Routing, key: &str) -> Result<&'a RoutedItem, String> {
    routing.item(key).filter(|i| i.routed() && laid(i)).ok_or_else(|| tr_fmt!("No routed wire, cable or tube {}", key))
}

/// The record of the route `key`, new where it has none.
fn record<'a>(prj: &'a mut Project, key: &str) -> &'a mut RouteControl {
    let controls = &mut prj.layout.controls;
    let i = controls.iter().position(|c| c.key == key).unwrap_or_else(|| {
        let i = controls.partition_point(|c| c.key.as_str() < key);
        controls.insert(i, RouteControl { key: key.into(), ..Default::default() });
        i
    });
    &mut controls[i]
}

/// Where a route is to lie in the cable ducts ([`stack`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// Under all others, over all others.
    Bottom,
    Top,
    /// Under or over the route of this key.
    Under(String),
    Over(String),
    /// With all routes nothing is set for.
    Automatic,
}

/// The layer of the route `key` in the cable ducts ([`RouteControl::layer`]).
pub fn layer(layout: &Layout, key: &str) -> i32 {
    control(layout, key).map_or(0, |c| c.layer)
}

/// Puts the route `key` where it is to lie in the cable ducts and returns its layer.
pub fn stack(prj: &mut Project, routing: &Routing, key: &str, place: &Place) -> Result<i32, String> {
    routed(routing, key)?;
    if *place != Place::Automatic && in_space(&prj.layout, key) {
        return Err(tr_fmt!("{} is laid by hand: its control points say where it lies in the cable ducts", key));
    }
    let others = || prj.layout.controls.iter().filter(|c| c.key != key).map(|c| c.layer).chain([0]);
    let beside = |other: &str| match routed(routing, other) {
        Ok(_) if other == key => Err(tr("A route cannot lie under or over itself").to_string()),
        Ok(_) => Ok(layer(&prj.layout, other)),
        Err(e) => Err(e),
    };
    let to = match place {
        Place::Bottom => others().min().unwrap_or(0) - 1,
        Place::Top => others().max().unwrap_or(0) + 1,
        Place::Under(other) => beside(other)? - 1,
        Place::Over(other) => beside(other)? + 1,
        Place::Automatic => 0,
    };
    if to != 0 {
        record(prj, key).layer = to;
    } else if let Some(i) = prj.layout.controls.iter().position(|c| c.key == key) {
        prj.layout.controls[i].layer = 0;
        if prj.layout.controls[i].is_idle() {
            prj.layout.controls.remove(i);
        }
    }
    Ok(to)
}

/// The corners of the polyline that make its shape: without them it would run more than
/// `off` mm elsewhere.
fn main_corners(line: &[V3], off: f32) -> Vec<V3> {
    let (Some(a), Some(b)) = (line.first(), line.last()) else { return Vec::new() };
    let far = |q: V3| grid::dist_to_segment(q, *a, *b);
    match (1..line.len().saturating_sub(1)).max_by(|i, j| far(line[*i]).total_cmp(&far(line[*j]))) {
        Some(i) if far(line[i]) > off => {
            let mut v = main_corners(&line[..=i], off);
            v.pop();
            v.extend(main_corners(&line[i..], off));
            v
        }
        _ => vec![*a, *b],
    }
}

/// The control points that lead a route the way `it` runs: at its corners, but those of the
/// ways out of its ends and those it bends round at anyway (over the wall of a cable duct).
fn points_along(prj: &Project, it: &RoutedItem) -> (Vec<ControlPoint>, bool) {
    let pos = panel::positions(&prj.layout);
    let mut out: Vec<ControlPoint> = Vec::new();
    let mut slant = false;
    let ends = it.whole_ends(&prj.layout, &pos);
    let near = 1.5 * it.bend_radius + 10.0;
    for way in it.ways(&prj.layout, &pos) {
        let Some(first) = way.leg.or(it.enclosures.first().copied()).or(way.door.map(|d| d.0)) else { continue };
        let points = main_corners(&way.points, 1.25 * it.bend_radius + 2.0);
        for (i, q) in points.iter().enumerate() {
            if i > 0 {
                let d = sub(*q, points[i - 1]);
                slant |= (0..3).filter(|&k| d[k].abs() > 0.5).count() > 1;
            }
            // (Where it comes to the hinge of a door up or down says how high it crosses it.)
            let tip = i == 0 || i + 1 == points.len();
            let beside = if i == 0 { points.get(1) } else { points.get(i - 1) };
            let crosses = way.door.is_some() && beside.is_some_and(|b| (b[1] - q[1]).abs() > 2.0 * near);
            if tip && !crosses || ends.iter().flatten().any(|e| dist(*e, *q) < near) {
                continue;
            }
            let point = match way.door {
                Some((k, _)) => on_door(&prj.layout.enclosures[k], sub(*q, pos[k])),
                None => passing(prj, super::controls::enclosure_at(prj, &pos, first, *q), *q, it.diameter / 2.0),
            };
            out.push(ControlPoint { slant, ..point });
            slant = false;
        }
    }
    (out, slant)
}

/// The control point on the door of `e` in front of or behind `q` (enclosure coordinates, door
/// closed).
fn on_door(e: &Enclosure, q: V3) -> ControlPoint {
    let v = panel::point_on_face(e, Face::Door, q);
    ControlPoint { enclosure: e.id, at: [v[0], v[1], 0.0], on: Some(Surface::Face(Face::Door)), ..Default::default() }
}

/// The control point in the slot of the wall `side` (0 or 1) of the cable duct `d` on the door
/// of `e`, `along` mm from its start: a route is led along the door by points on it.
pub fn in_door_duct(e: &Enclosure, d: &PanelItem, side: u8, along: f32) -> ControlPoint {
    let along = slot_near(d.w.max(d.h), along);
    let across = if side == 0 { 0.0 } else { d.w.min(d.h) };
    let (x, y) = if d.w >= d.h { (along, across) } else { (across, along) };
    ControlPoint { enclosure: e.id, at: [d.x + x, d.y + y, 0.0], on: Some(Surface::Face(Face::Door)), ..Default::default() }
}

/// The control point on the door of the enclosure `k` at `q` (layout coordinates, door closed):
/// in the slot of a cable duct where it lies at one of its walls, otherwise on the grid.
pub fn door_point(prj: &Project, k: usize, q: V3) -> ControlPoint {
    let e = &prj.layout.enclosures[k];
    let p = on_door(e, sub(q, panel::positions(&prj.layout)[k]));
    let ducts = e.items.iter().filter(|i| i.kind == ItemKind::Duct && i.face == Face::Door && !e.is_room());
    let walls = ducts.flat_map(|d| {
        let (along, across) = if d.w >= d.h { (p.at[0] - d.x, p.at[1] - d.y) } else { (p.at[1] - d.y, p.at[0] - d.x) };
        [(0u8, 0.0), (1, d.w.min(d.h))].into_iter().filter(move |_| (0.0..=d.w.max(d.h)).contains(&along)).map(move |(side, wall)| ((across - wall).abs(), d, side, along))
    });
    match walls.filter(|w| w.0 <= DUCT_WALL).min_by(|a, b| a.0.total_cmp(&b.0)) {
        Some((_, d, side, along)) => in_door_duct(e, d, side, along),
        None => on_grid(prj, p, [true; 2]),
    }
}

/// Makes the points that lead the route now its own: those it took over from a route that
/// is gone, or, where it follows another one, points along the way it runs. The routes that
/// took them over with it follow it. Returns whether anything changed.
pub fn settle(prj: &mut Project, routing: &Routing, key: &str) -> bool {
    let Some(hand) = hand_of(prj, routing, key) else { return false };
    if hand.beside.is_empty() && !hand.inherited {
        return false;
    }
    let (points, ends) = match (hand.beside.is_empty(), routing.item(key).filter(|i| i.routed())) {
        (false, Some(it)) => {
            let (points, slant_end) = points_along(prj, it);
            (points, [slant_end, false])
        }
        _ => (hand.points.clone(), [hand.slant_end, hand.auto_end]),
    };
    if hand.inherited {
        let with: Vec<String> = hands(&prj.layout, &|k| routing.item(k).is_some()).into_iter().filter(|(_, h)| h.beside.iter().any(|f| f.leader == key)).map(|(k, _)| k).collect();
        for k in with {
            let c = record(prj, &k);
            // (One that follows it between joints does so already.)
            if !c.joined() {
                c.follow = Some(key.into());
            }
        }
    }
    // Beside others on some stretches only: the other ones stay as they are.
    let part = control(&prj.layout, key).is_some_and(RouteControl::joined);
    if part && routing.item(key).is_some_and(|i| i.routed()) {
        while let Some(at) = control(&prj.layout, key).and_then(|c| c.beside().first().map(|b| *places_on(c, b).start())) {
            if !own_section(prj, routing, key, at) {
                break;
            }
        }
    }
    let c = record(prj, key);
    if c.follow.is_some() || !part {
        (c.points, [c.slant_end, c.auto_end]) = (without_joints(points), ends);
        (c.follow, c.further) = (None, Vec::new());
    }
    true
}

fn without_joints(mut points: Vec<ControlPoint>) -> Vec<ControlPoint> {
    points.iter_mut().for_each(|p| p.joint = None);
    points
}

/// The route `key` follows others only between control points of its own: a new one before
/// number `index` lies on none of those stretches.
pub fn beside_joints(layout: &Layout, key: &str, index: usize) -> bool {
    control(layout, key).filter(|c| c.joined()).is_some_and(|c| section_at(c, index).is_none())
}

/// The places on the stretch `b` of `c` beside another route: before the control points of these
/// numbers, up to its first control point of its own where it is not ended before that.
fn places_on(c: &RouteControl, b: &BesideRoute) -> std::ops::RangeInclusive<usize> {
    let own = |p: &ControlPoint| p.joint.is_none();
    let end = b.to.unwrap_or(c.points.len());
    // (It begins where the one before ends, after those of its own between.)
    let late = b.from.is_some_and(|n| c.points[n].joint == Some(Joint::To));
    match b.from {
        Some(n) if late => c.points[n + 1..end].iter().rposition(own).map_or(n, |k| n + 1 + k) + 1..=end,
        Some(n) => n + 1..=c.points[n + 1..end].iter().position(own).map_or(end, |k| n + 1 + k),
        None if c.joined() => c.points[..end].iter().rposition(own).map_or(0, |k| k + 1)..=end,
        None => 0..=end,
    }
}

/// The route `key` runs beside along the stretch to control point `index` (the number of its
/// points: the one to its end), where it follows others between control points of its own.
pub fn followed_at(layout: &Layout, key: &str, index: usize) -> Option<String> {
    let c = control(layout, key).filter(|c| c.joined())?;
    section_at(c, index).map(|n| c.beside()[n].route.to_string())
}

/// No two stretches of `c` run beside the same part of another route: it would have to go back.
fn no_stretch_twice(prj: &Project, routing: &Routing, c: &RouteControl) -> Result<(), String> {
    let pos = panel::positions(&prj.layout);
    let sections = c.beside();
    let spans = sections.iter().filter_map(|b| {
        let (way, _) = routing.item(&b.route.to_string()).filter(|i| i.routed())?.whole_way(&prj.layout, &pos);
        let at = |n: Option<usize>| shown_at(prj, &c.points[n?], 0.0).map(|q| nearest_along(&way, q));
        let (from, to) = (at(b.from), at(b.to));
        let (from, to) = (from.or(to)?, to.or(from)?);
        Some((b.route.to_string(), from.min(to), from.max(to)))
    });
    let spans: Vec<_> = spans.collect();
    for (i, a) in spans.iter().enumerate() {
        // (An end that is not told is one point: inside the other one, not at its end.)
        if spans[..i].iter().any(|b| a.0 == b.0 && a.1.max(b.1) + 1.0 < a.2.min(b.2) || a.0 == b.0 && [(a, b), (b, a)].iter().any(|(p, q)| p.2 - p.1 < 1e-3 && q.1 + 1.0 < p.1 && p.1 + 1.0 < q.2)) {
            return Err(tr_fmt!("{} runs beside {} there already: move the control points of that stretch, or take it out first", c.key, a.0));
        }
    }
    Ok(())
}

/// Which of the stretches beside another route the place before control point `index` lies on.
fn section_at(c: &RouteControl, index: usize) -> Option<usize> {
    c.beside().iter().position(|b| places_on(c, b).contains(&index))
}

/// Whether the control point stretch `n` of `sections` begins at ends the one before it, too, and
/// whether the one it ends at begins the next one.
fn shared(sections: &[Follow], n: usize) -> [bool; 2] {
    let s = &sections[n];
    let before = n.checked_sub(1).is_some_and(|b| sections[b].to == s.from);
    [s.from.is_some() && before, s.to.is_some() && sections.get(n + 1).is_some_and(|x| x.from == s.to)]
}

/// The record as seen from the end of the route a place `joint` is told from: turned round for
/// [`Joint::To`], which then begins there too. With the number of the control point the place
/// before `index` lies before.
fn seen(c: &mut RouteControl, joint: Joint, index: usize) -> usize {
    let index = index.min(c.points.len());
    if joint == Joint::From {
        return index;
    }
    c.turn();
    c.points.len() - index
}

/// Which stretch beside another route begins at a place before control point `index` where
/// none is named ([`follow_from`]): the one it lies on, else the next one.
fn begins_at(c: &RouteControl, index: usize) -> Option<usize> {
    section_at(c, index).or_else(|| c.beside().iter().position(|b| b.from.is_some_and(|n| index <= n)))
}

/// The route [`follow_from`] lets the route `it` run beside where none is named.
pub fn leader_from(prj: &Project, it: &RoutedItem, joint: Joint, at: V3) -> Option<String> {
    let mut c = control(&prj.layout, &it.key)?.clone();
    let index = if c.joined() { super::controls::place_on(prj, it, at).ok()?.index } else { 0 };
    let index = seen(&mut c, joint, index);
    let sections = c.beside();
    let n = begins_at(&c, index).or(sections.len().checked_sub(1))?;
    Some(sections[n].route.to_string())
}

/// The route `key` runs beside another one from the place nearest to `at` on, or up to there
/// (`joint`; `at`: layout coordinates). Any number of such stretches follow each other along it,
/// each beside its own route; the automatic routing lays what is between two of them.
///
/// Without a `leader` the stretch the place lies on, or the next one that way, begins there. With
/// one, and where there is no such stretch, a new one does: as far as the stretch the place lies
/// on went, else up to its next control point, else to the end. `leader`: with the place on that
/// route where it goes over to it or leaves it, or the one it is nearest to at `at`.
pub fn follow_from(prj: &mut Project, routing: &Routing, wiring: &[RoutedWire], key: &str, leader: Option<(&str, V3)>, joint: Joint, at: V3) -> Result<(), String> {
    let it = led(routing, key)?;
    let (leader, on_leader) = leader.map_or((None, at), |l| (Some(l.0), l.1));
    if let Some(l) = leader {
        may_follow(prj, routing, wiring, key, l)?;
    }
    let mut c = control(&prj.layout, key).cloned().unwrap_or(RouteControl { key: key.into(), ..Default::default() });
    if c.follow.is_some() && !c.joined() {
        // What led it where the other route is gone.
        (c.points, c.slant_end, c.auto_end) = (Vec::new(), false, false);
    }
    let index = if c.points.is_empty() { 0 } else { super::controls::place_on(prj, it, at)?.index };
    let i = seen(&mut c, joint, index);
    let sections: Vec<Follow> = follows(&c);
    let (on, begins) = (section_at(&c, i), begins_at(&c, i));
    let route = leader.map(str::to_string).or_else(|| begins.or(sections.len().checked_sub(1)).map(|n| sections[n].leader.clone())).ok_or_else(|| tr_fmt!("{} follows no other route", key))?;
    let half = it.diameter / 2.0;
    let place = |p: &ControlPoint| shown_at(prj, p, half).unwrap_or(at);
    let mark = |route: &str, joint: Joint, at: V3| Ok::<MarkedPoint, String>((ControlPoint { joint: Some(joint), ..joint_at(prj, routing, route, at)? }, Some(route.into())));
    let mut new = vec![mark(&route, Joint::From, on_leader)?];
    // The control points these take the place of, and the one where the stretch ends now.
    let mut gone = i..i;
    let mut end: Option<(usize, MarkedPoint)> = None;
    match (on, begins.filter(|n| leader.is_none_or(|_| on == Some(*n) && sections[*n].leader == route))) {
        // It begins elsewhere: on the stretch, or before it. The one before still ends there.
        (Some(_), Some(n)) if shared(&sections, n)[0] => {
            let from = sections[n].from.unwrap_or(i);
            gone = from + 1..i;
            if c.points[from].joint == Some(Joint::From) {
                gone = from..i;
                new.insert(0, mark(&sections[n - 1].leader, Joint::To, place(&c.points[from]))?);
            }
        }
        (Some(_), Some(n)) => gone = sections[n].from.unwrap_or(i)..i,
        (None, Some(n)) => gone = i..sections[n].from.map_or(i, |f| f + 1),
        // The rest of it runs beside the new route.
        (Some(n), None) => {
            new.insert(0, mark(&sections[n].leader, Joint::To, at)?);
            // (Where the next one begins it ends without.)
            let to = sections[n].to.filter(|&e| c.points[e].joint == Some(Joint::To));
            end = to.map(|e| Ok::<_, String>((e, mark(&route, Joint::To, place(&c.points[e]))?))).transpose()?;
        }
        (None, None) => {
            let from = place(&new[0].0);
            for (n, p) in c.points.iter().enumerate().skip(i) {
                let to = mark(&route, Joint::To, place(p))?;
                // (Not one it does not come any further to.)
                if p.joint.is_some() || dist(place(&to.0), from) > FAR_OUTSIDE {
                    gone = i..n;
                    new.push(to);
                    break;
                }
                gone = i..n + 1;
            }
        }
    }
    let run = c.points.get(gone.start).map_or((c.slant_end, c.auto_end), |p| (p.slant, p.auto));
    (new[0].0.slant, new[0].0.auto) = run;
    let to_end = gone.end == c.points.len() && new[new.len() - 1].0.joint == Some(Joint::From);
    let touched = gone.start..=gone.start + new.len();
    c.edit_points(|points| {
        if let Some((e, (p, route))) = end {
            points[e] = (ControlPoint { slant: points[e].0.slant, auto: points[e].0.auto, ..p }, route);
        }
        points.splice(gone, new);
        let count = points.len();
        for n in touched.filter(|n| (1..count).contains(n)) {
            let (p, q) = (points[n - 1].0, points[n].0);
            if (p.joint, q.joint) == (Some(Joint::To), Some(Joint::From)) {
                points[n].0.auto = dist(place(&p), place(&q)) > FAR_OUTSIDE;
            }
        }
    });
    if to_end {
        (c.slant_end, c.auto_end) = (false, false);
    }
    if joint == Joint::To {
        c.turn();
    }
    no_stretch_twice(prj, routing, &c)?;
    *record(prj, key) = c;
    prj.layout.frozen.retain(|f| f.key != key);
    Ok(())
}

/// The stretch beside another route that lies before control point `index` of `c`: its control
/// points taken out and `own` ones put there. One it shares with the stretch before it or the next
/// one ([`shared`]) stays as the end or the begin of that. Returns the number of the first of `own`.
fn take_out(c: &mut RouteControl, index: usize, own: Vec<ControlPoint>) -> Option<usize> {
    let sections = follows(c);
    let n = section_at(c, index)?;
    let (first, last) = places_on(c, &c.beside()[n]).into_inner();
    let [before, after] = shared(&sections, n);
    // Its own two joints go, not the control points of the route before and after it.
    let start = sections[n].from.map_or(first, |f| f + usize::from(before));
    let end = if sections[n].to == Some(last) && !after { last + 1 } else { last };
    let other = |k: Option<usize>, joint: Joint| Some(((ControlPoint { joint: Some(joint), ..c.points[k?] }), Some(sections[if joint == Joint::To { n - 1 } else { n + 1 }].leader.as_str().into())));
    let ends = if before { other(sections[n].from, Joint::To) } else { None };
    let begins = if after { other(sections[n].to, Joint::From) } else { None };
    c.edit_points(|points| {
        if let Some((k, p)) = sections[n].to.zip(begins) {
            points[k] = p;
        }
        if let Some((k, p)) = sections[n].from.zip(ends) {
            points[k] = p;
        }
        points.splice(start..end, own.into_iter().map(|p| (p, None)));
        Some(start)
    })
}

/// The route `key` no longer runs beside another one on the stretch that lies before its control
/// point `index`; the automatic routing lays that. Returns whether it did.
pub fn unfollow(prj: &mut Project, key: &str, index: usize) -> bool {
    let Some(c) = record_of(prj, key).filter(|c| c.joined()) else { return false };
    let Some(at) = take_out(c, index, Vec::new()) else { return false };
    let alone = c.points.is_empty();
    match c.points.get_mut(at) {
        Some(p) => (p.slant, p.auto) = (false, true),
        None => (c.slant_end, c.auto_end) = (false, !alone),
    }
    if !c.joined() {
        (c.follow, c.further) = (None, Vec::new());
    }
    prj.layout.controls.retain(|c| c.key != key || !c.is_idle());
    prj.layout.frozen.retain(|f| f.key != key);
    true
}

/// Makes the way of the route `key` before its control point `index` its own where it runs beside
/// another one there: all of it ([`settle`]), or only the stretch it lies on where it runs beside
/// others on several. Returns whether anything changed.
pub(super) fn make_own(prj: &mut Project, routing: &Routing, key: &str, index: usize) -> bool {
    let several = control(&prj.layout, key).is_some_and(|c| c.beside().len() > 1) && routing.item(key).is_some_and(|i| i.routed());
    if several { own_section(prj, routing, key, index) } else { settle(prj, routing, key) }
}

/// Makes the way of the route `key` its own on the stretch beside another one that its control
/// point `index` lies on or ends.
fn own_section(prj: &mut Project, routing: &Routing, key: &str, index: usize) -> bool {
    let (Some(mut c), Some(it)) = (control(&prj.layout, key).cloned(), routing.item(key).filter(|i| i.routed())) else { return false };
    let Some(n) = section_at(&c, index) else { return false };
    let sections = follows(&c);
    let (first, last) = places_on(&c, &c.beside()[n]).into_inner();
    let b = &sections[n];
    let pos = panel::positions(&prj.layout);
    let (way, _) = it.whole_way(&prj.layout, &pos);
    let half = it.diameter / 2.0;
    let along = |p: &ControlPoint| shown_at(prj, p, half).map(|q| nearest_along(&way, q));
    // Where it goes over to the other one and leaves it, on its own way.
    let place = |n: Option<usize>| {
        let p = &c.points[n?];
        let s = along(p)?;
        let q = between(&way, s, s).first().copied()?;
        let k = prj.layout.enclosures.iter().position(|e| e.id == p.enclosure)?;
        let on = if p.on_door() { on_door(&prj.layout.enclosures[k], sub(q, pos[k])) } else { passing(prj, k, q, half) };
        Some((s, ControlPoint { slant: p.slant, auto: p.auto, ..on }))
    };
    let (from, to) = (place(first.checked_sub(1)), place(Some(last).filter(|n| *n < c.points.len())));
    let room = 2.0 * it.bend_radius;
    let on = from.map_or(0.0, |f| f.0 + room)..to.map_or(f32::INFINITY, |t| t.0 - room);
    let corners = points_along(prj, it).0.into_iter().filter(|p| along(p).is_some_and(|s| on.contains(&s)));
    // (Those that stay where they are are there already.)
    let [before, after] = shared(&sections, n);
    let start = from.filter(|_| b.from.is_some() && !before).map(|f| f.1);
    let end = to.filter(|_| b.to == Some(last) && !after).map(|t| ControlPoint { slant: false, auto: false, ..t.1 });
    let own: Vec<ControlPoint> = start.into_iter().chain(corners).chain(end).collect();
    if take_out(&mut c, index, own).is_none() {
        return false;
    }
    if !c.joined() {
        (c.follow, c.further) = (None, Vec::new());
    }
    *record(prj, key) = c;
    true
}

/// The route `key` runs beside the route `leader` from `from` up to `to` as well: beside the
/// stretches it runs beside others on and its own control points, where that is the shortest way
/// round.
pub fn follow_between(prj: &mut Project, routing: &Routing, wiring: &[RoutedWire], key: &str, leader: &str, [from, to]: [ControlPoint; 2]) -> Result<(), String> {
    let it = led(routing, key)?;
    may_follow(prj, routing, wiring, key, leader)?;
    let mut c = control(&prj.layout, key).cloned().unwrap_or(RouteControl { key: key.into(), ..Default::default() });
    if c.follow.is_some() && !c.joined() {
        return Err(tr_fmt!("{} follows another route all its way: say from and to where first", key));
    }
    let place = |p: &ControlPoint| shown_at(prj, p, it.diameter / 2.0);
    let ends = it.whole_ends(&prj.layout, &panel::positions(&prj.layout));
    let (Some([first, last]), Some(a), Some(b)) = (ends, place(&from), place(&to)) else { return Err(tr_fmt!("No routed wire, cable or tube {}", key)) };
    let line: Vec<V3> = std::iter::once(first).chain(c.points.iter().map(|p| place(p).unwrap_or(first))).chain([last]).collect();
    let round = |i: usize, q: V3| dist(line[i], q) + dist(q, line[i + 1]) - dist(line[i], line[i + 1]);
    // Both on one stretch no other route leads it on; its own points between the two go.
    let free: Vec<bool> = (0..=c.points.len()).map(|i| section_at(&c, i).is_none()).collect();
    let pairs = (0..free.len()).flat_map(|i| (i..free.len()).take_while(|&j| free[j]).map(move |j| (i, j)));
    let (i, j) = pairs.min_by(|x, y| (round(x.0, a) + round(x.1, b)).total_cmp(&(round(y.0, a) + round(y.1, b)))).ok_or_else(|| tr_fmt!("{} follows another route all its way: say from and to where first", key))?;
    let auto = c.points.get(i).map_or(c.auto_end, |p| p.auto);
    c.edit_points(|points| {
        let mark = |joint: Joint, auto: bool, p: ControlPoint| (ControlPoint { joint: Some(joint), slant: false, auto, ..p }, Some(leader.into()));
        points.splice(i..j, [mark(Joint::From, auto, from), mark(Joint::To, false, to)]);
        // The automatic routing lays what is between two of them.
        for n in [i, i + 2] {
            if n > 0 && points.get(n).is_some_and(|p| p.0.joint == Some(Joint::From)) && points[n - 1].0.joint == Some(Joint::To) {
                points[n].0.auto = true;
            }
        }
    });
    no_stretch_twice(prj, routing, &c)?;
    *record(prj, key) = c;
    prj.layout.frozen.retain(|f| f.key != key);
    Ok(())
}

/// Lets the route `key` go over to the route it follows (`joint`: or leave it) where that one
/// comes nearest to `point`; without one at the place nearest to its own end. The control
/// points before and after are its own. `leader`: the route followed that is meant where it
/// follows several, otherwise the first one.
pub fn join(prj: &mut Project, routing: &Routing, key: &str, leader: Option<&str>, joint: Joint, point: Option<ControlPoint>) -> Result<(), String> {
    led(routing, key)?;
    let c = record_of(prj, key).filter(|c| c.follow.is_some()).ok_or_else(|| tr_fmt!("{} follows no other route", key))?;
    if !c.joined() {
        // What led it where the other route is gone.
        c.points.clear();
        (c.slant_end, c.auto_end) = (false, false);
    }
    let sections = follows(c);
    let s = leader.and_then(|l| sections.iter().find(|s| s.leader == l)).unwrap_or(&sections[0]).clone();
    // Its joint there, not one of the stretch beside it that it ends or begins at.
    let at = if joint == Joint::From { s.from } else { s.to }.filter(|&n| c.points[n].joint == Some(joint));
    match (point, at) {
        (Some(p), at) => {
            let p = ControlPoint { joint: Some(joint), slant: false, auto: false, ..p };
            let route = Some(s.leader.as_str().into());
            c.edit_points(|points| match (at, joint) {
                (Some(n), _) => points[n].0 = p,
                (None, Joint::From) => points.insert(s.from.map_or(s.to.unwrap_or(0), |n| n + 1), (p, route)),
                (None, Joint::To) => points.insert(s.from.map_or(0, |n| n + 1), (p, route)),
            });
        }
        (None, Some(n)) => {
            super::controls::remove_control(prj, key, Some(n))?;
        }
        (None, None) => {}
    }
    prj.layout.frozen.retain(|f| f.key != key);
    Ok(())
}

/// The control points of its own the route `key` had (`own`) before it was let follow another
/// one between two places: those before the one where it goes over to it and after the one
/// where it leaves it lead it there and on again.
pub fn keep_own(prj: &mut Project, routing: &Routing, key: &str, own: &RouteControl) {
    let Some(c) = control(&prj.layout, key).filter(|c| c.joined()).cloned() else { return };
    let Some([first, last]) = routing.item(key).filter(|i| i.routed()).and_then(|i| i.whole_ends(&prj.layout, &panel::positions(&prj.layout))) else { return };
    let kept: Vec<(&ControlPoint, V3)> = own.points.iter().filter(|p| p.joint.is_none()).filter_map(|p| Some((p, shown_at(prj, p, 0.0)?))).collect();
    let line: Vec<V3> = std::iter::once(first).chain(kept.iter().map(|k| k.1)).chain([last]).collect();
    // Between the two of them it makes the shortest way round to.
    let place = |joint: Joint, least: usize| {
        let p = &c.points[c.joint(joint)?];
        let q = shown_at(prj, p, 0.0)?;
        let round = |i: &usize| dist(line[*i], q) + dist(q, line[*i + 1]) - dist(line[*i], line[*i + 1]);
        (least..=kept.len()).min_by(|a, b| round(a).total_cmp(&round(b))).map(|i| (i, *p))
    };
    let from = place(Joint::From, 0);
    let to = place(Joint::To, from.map_or(0, |f| f.0));
    let mut points: Vec<ControlPoint> = Vec::new();
    if let Some((n, p)) = from {
        points.extend(kept[..n].iter().map(|k| *k.0));
        points.push(ControlPoint { auto: kept.get(n).map_or(own.auto_end, |k| k.0.auto), ..p });
    }
    if let Some((n, p)) = to {
        points.push(p);
        points.extend(kept[n..].iter().map(|k| *k.0));
    }
    let ends = [own.slant_end, own.auto_end].map(|on| on && to.is_some());
    let c = record(prj, key);
    (c.points, [c.slant_end, c.auto_end]) = (points, ends);
}

/// The sheath of the cable `key` ends at `point` at its end `end` (0 or 1) from now on: its
/// cores run on one by one. `None`: they part at the device again.
pub fn strip(prj: &mut Project, routing: &Routing, key: &str, end: usize, point: Option<ControlPoint>) -> Result<(), String> {
    let it = known(routing, key)?;
    if it.kind != RouteKind::Cable {
        return Err(tr_fmt!("{} is no cable: only cables have a sheath", key));
    }
    let set = control(&prj.layout, key).is_some_and(|c| c.strip[end].is_some());
    if point.is_some() && !set && !parts_at(it, end) {
        return Err(tr_fmt!("The cores of {} do not part at a device at this end", key));
    }
    if point.is_none() && !set {
        return Ok(());
    }
    if let Some(at) = point.as_ref().and_then(|p| shown_at(prj, p, it.diameter / 2.0)) {
        // (A place in front of the closed door would lead the cable out through that.)
        let home = point.as_ref().and_then(|p| prj.layout.enclosures.iter().position(|e| e.id == p.enclosure));
        if let Some((e, stands)) = home.map(|k| (&prj.layout.enclosures[k], panel::positions(&prj.layout)[k])) {
            let inside = (0..3).all(|i| (-0.5..=[e.width, e.height, e.depth][i] + 0.5).contains(&(at[i] - stands[i])));
            if !inside {
                return Err(tr_fmt!("The sheath of {} would end outside of {}: set the place where it ends inside of it", key, e.name));
            }
        }
        // Room for the cores to leave their connection points straight and to bend.
        let section = prj.cables.iter().find(|c| c.tag == key).map_or("", |c| c.cross_section.as_str());
        let rules = &prj.layout.routing;
        let need = rules.grid + rules.bend_radius(RouteKind::Wire, crate::harness::outer_diameter(section));
        let pos = panel::positions(&prj.layout);
        let tag = &it.ends[end].tag;
        let device = panel::locate(prj, tag).map(|(k, i)| add(panel::face_point(&prj.layout.enclosures[k], i.face, [i.x + i.w / 2.0, i.y + i.h / 2.0, i.z]), pos[k]));
        let cores: Vec<V3> = routing.items.iter().filter(|i| i.core.as_ref().is_some_and(|c| c.cable == key && c.end == end)).filter_map(|i| i.ends[1].place(&pos)).chain(it.ends[end].cores.iter().copied()).collect();
        let near = cores.iter().chain(device.iter().filter(|_| cores.is_empty())).map(|q| dist(*q, at)).fold(f32::INFINITY, f32::min);
        if near < need {
            return Err(tr_fmt!("The sheath of {} ends {} mm before {}: its cores need {} mm to bend to their connection points", key, format!("{near:.0}"), tag, format!("{need:.0}")));
        }
    }
    record(prj, key).strip[end] = point.map(|p| ControlPoint { slant: false, auto: false, joint: None, ..p });
    // Its cores begin elsewhere now, or are no routes of their own any more.
    let gone = |k: &str| routing.item(k).and_then(|i| i.core.as_ref()).is_some_and(|c| c.cable == key && c.end == end);
    prj.layout.controls.retain(|c| (c.key != key || !c.is_idle()) && (point.is_some() || !gone(&c.key)));
    prj.layout.frozen.retain(|f| f.key != key && !gone(&f.key));
    Ok(())
}

/// Whether the cores of the cable `it` part at a device at its end `end` (0 or 1).
pub fn parts_at(it: &RoutedItem, end: usize) -> bool {
    !it.ends[end].cores.is_empty() || !it.ends[end].apart.is_empty()
}

/// Whether a route is laid through the slot of a cable duct by hand ([`go_along`]).
pub fn through_slots(layout: &Layout) -> bool {
    layout.controls.iter().flat_map(|c| &c.points).any(|p| p.on_door() || matches!(p.on, Some(Surface::Duct(..))))
}

/// How the items of an enclosure stood and the routes were laid by hand before something was
/// moved ([`go_along`]).
#[derive(Clone)]
pub struct Before {
    enclosure: u64,
    items: Vec<PanelItem>,
    controls: Vec<RouteControl>,
}

impl Before {
    /// `None`: no route is laid through a slot, nothing can go along.
    pub fn of(prj: &Project, ei: usize) -> Option<Before> {
        let e = prj.layout.enclosures.get(ei).filter(|_| through_slots(&prj.layout))?;
        Some(Before { enclosure: e.id, items: e.items.clone(), controls: prj.layout.controls.clone() })
    }

    /// Whether an item stands elsewhere now or has another size.
    pub fn moved(&self, prj: &Project) -> bool {
        let e = prj.layout.enclosures.iter().find(|e| e.id == self.enclosure);
        e.is_some_and(|e| self.items.iter().any(|o| e.item(o.id).is_some_and(|n| [n.x, n.y, n.w, n.h] != [o.x, o.y, o.w, o.h])))
    }
}

/// The routes laid by hand go along with the devices moved since `before`: the slot a route
/// enters the cable duct through next to the device it ends at is as far along the duct from
/// where it was then as the device is. `routing`: the routes before or after that. Returns how
/// many control points this moves.
pub fn go_along(prj: &mut Project, routing: &Routing, before: &Before) -> usize {
    let Some(e) = prj.layout.enclosures.iter().find(|e| e.id == before.enclosure) else { return 0 };
    let was = |id: u64| before.items.iter().find(|i| i.id == id);
    let middle = |i: &PanelItem| [i.x + i.w / 2.0, i.y + i.h / 2.0];
    let mut moves: Vec<(String, usize, f32)> = Vec::new();
    let mut on_door: BTreeMap<(String, usize), (u64, u8)> = BTreeMap::new();
    for c in before.controls.iter().filter(|c| !c.points.is_empty()) {
        // Those in the wall of a cable duct on the door lie on the door, and go along with it.
        for (n, p) in c.points.iter().enumerate().filter(|(_, p)| p.on_door() && p.enclosure == e.id) {
            if let Some((id, side, along)) = in_door_wall(&before.items, p) {
                on_door.insert((c.key.to_string(), n), (id, side));
                moves.push((c.key.to_string(), n, along));
            }
        }
        let Some(it) = routing.item(&c.key) else { continue };
        // At the end of its sheath a cable and its cores end at no device.
        let device = |end: usize| it.ends[end].item.filter(|_| c.strip[end].is_none() && (it.core.is_none() || end == 1));
        let last = c.points.len() - 1;
        let first = usize::from(it.turned_round());
        for (end, n) in [(first, 0), (1 - first, last)] {
            let door = in_door_wall(&before.items, &c.points[n]);
            let id = match c.points[n].on.filter(|_| c.points[n].enclosure == e.id) {
                Some(Surface::Duct(id, _)) => id,
                Some(_) if door.is_some() => door.map_or(0, |d| d.0),
                _ => continue,
            };
            let (Some(duct), Some(stood)) = (e.item(id), was(id)) else { continue };
            let axis = usize::from(duct.h > duct.w);
            let along = door.map_or(c.points[n].at[0], |d| d.2);
            let at = [stood.x, stood.y][axis] + along;
            let off = |end: usize| device(end).and_then(was).map_or(f32::INFINITY, |i| (middle(i)[axis] - at).abs());
            // A single point belongs to the device nearer to it.
            if last == 0 && (off(end) > off(1 - end) || end != first && off(1) == off(0)) {
                continue;
            }
            let Some((now, then)) = device(end).and_then(|id| Some((e.item(id)?, was(id)?))).filter(|(now, then)| now.face == duct.face && then.face == now.face) else { continue };
            let went = middle(now)[axis] - middle(then)[axis];
            let by = went - [duct.x - stood.x, duct.y - stood.y][axis];
            let to = || {
                let lands = lands_at(prj, now, &it.key, end, &it.ends[end].tag).map(|q| q[axis] - [duct.x, duct.y][axis]);
                slot_beside(duct.w.max(duct.h), along + by, lands)
            };
            moves.push((c.key.to_string(), n, if went.abs() > 0.01 && by.abs() > 0.01 { to() } else { along }));
        }
    }
    let mut changed = 0;
    let encs = &prj.layout.enclosures;
    let walls: BTreeMap<(String, usize), V3> = moves
        .iter()
        .filter_map(|(key, n, along)| {
            let &(id, side) = on_door.get(&(key.clone(), *n))?;
            let e = encs.iter().find(|e| e.id == before.enclosure)?;
            Some(((key.clone(), *n), in_door_duct(e, e.item(id)?, side, *along).at))
        })
        .collect();
    for (key, n, along) in moves {
        if on_door.contains_key(&(key.clone(), n)) {
            continue;
        }
        if let Some(p) = prj.layout.controls.iter_mut().find(|c| c.key == key).and_then(|c| c.points.get_mut(n)).filter(|p| p.at[0] != along) {
            p.at[0] = along;
            changed += 1;
        }
    }
    for ((key, n), at) in walls {
        if let Some(p) = prj.layout.controls.iter_mut().find(|c| c.key == key).and_then(|c| c.points.get_mut(n)).filter(|p| dist(p.at, at) > 0.01) {
            *p = ControlPoint { at, ..*p };
            changed += 1;
        }
    }
    changed
}

/// The cable duct on the door in whose wall the control point `p` lies ([`in_door_duct`]), which
/// of its walls and how far along it.
fn in_door_wall(items: &[PanelItem], p: &ControlPoint) -> Option<(u64, u8, f32)> {
    items.iter().filter(|i| p.on_door() && i.kind == ItemKind::Duct && i.face == Face::Door).find_map(|d| {
        let (along, across) = if d.w >= d.h { (p.at[0] - d.x, p.at[1] - d.y) } else { (p.at[1] - d.y, p.at[0] - d.x) };
        let side = [0.0, d.w.min(d.h)].iter().position(|wall| (across - wall).abs() < 0.5)?;
        (0.0..=d.w.max(d.h)).contains(&along).then_some((d.id, side as u8, along))
    })
}

/// Where the wire `key` lands with its end `end` (`tag`: the device, or its connection point) on
/// the device that stands as `item` (coordinates of its face).
fn lands_at(prj: &Project, item: &PanelItem, key: &str, end: usize, tag: &str) -> Option<V3> {
    let mut pins = key.split('|').filter(|e| e.strip_prefix(tag).is_some_and(|rest| rest.is_empty() || rest.starts_with(':')));
    let first = pins.next()?;
    // (A link within a device ends at it twice.)
    let pin = pins.next().filter(|_| end == 1).unwrap_or(first);
    let pin = pin.strip_prefix(item.tag.as_str()).and_then(|p| p.strip_prefix(':')).or_else(|| Some(pin.rsplit_once(':')?.1))?;
    // A terminal may have its level (`3@2`) or a designation of the connection point (`3:a`) with it.
    let terminal = |t: &str| pin.strip_prefix(t).is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '@']));
    panel::device_points(prj, item).into_iter().find(|p| if p.terminal.is_empty() { p.pin == pin } else { terminal(&p.terminal) }).map(|p| p.pos)
}

/// The slot nearest to `along` ([`slot_near`]); where that lies about in the middle of two, the
/// one clearly nearer to the connection point the wire comes to (`lands`, along the duct).
fn slot_beside(len: f32, along: f32, lands: Option<f32>) -> f32 {
    let (near, step) = (slot_near(len, along), panel::duct_fingers(len).1);
    let Some(lands) = lands.filter(|_| (along - near).abs() > 0.25 * step) else { return near };
    let other = slot_near(len, near + step * (along - near).signum());
    if (other - lands).abs() + 0.25 * step < (near - lands).abs() { other } else { near }
}

/// The end (0 or 1) of the route `it` nearest to `at` along it.
pub fn end_near(prj: &Project, it: &RoutedItem, at: V3) -> usize {
    let (way, _) = it.whole_way(&prj.layout, &panel::positions(&prj.layout));
    usize::from(nearest_along(&way, at) > grid::length(&way) / 2.0)
}

/// The control point that keeps the way of a route (`half` thick) where it passes `q` (layout
/// coordinates): [`point_at`], but in a slot of a cable duct only where it runs through that one, not
/// where it runs along the wall.
fn passing(prj: &Project, k: usize, q: V3, half: f32) -> ControlPoint {
    let p = point_at(prj, k, q, half, 0.0);
    let e = &prj.layout.enclosures[k];
    let Some(Surface::Duct(id, _)) = p.on else { return p };
    let Some(duct) = e.items.iter().find(|i| i.id == id).filter(|_| shown_at(prj, &p, half).is_none_or(|s| dist(s, q) > 2.0)) else { return p };
    let v = panel::point_on_face(e, duct.face, sub(q, panel::positions(&prj.layout)[k]));
    let lift = v[2] - rest_depth(e, duct.face, v[0], v[1], half, prj.layout.routing.clearance.max(0.0));
    ControlPoint { enclosure: e.id, at: [v[0], v[1], lift], on: Some(Surface::Face(duct.face)), ..Default::default() }
}

/// The place on the route `leader` nearest to `at` (layout coordinates), for [`join`].
pub fn joint_at(prj: &Project, routing: &Routing, leader: &str, at: V3) -> Result<ControlPoint, String> {
    let it = led(routing, leader)?;
    let pos = panel::positions(&prj.layout);
    let ways = it.ways(&prj.layout, &pos);
    let on = ways.iter().filter(|w| w.points.len() > 1).map(|w| (w, nearest_on(&w.points, at)));
    let (way, q) = on.min_by(|a, b| dist(a.1, at).total_cmp(&dist(b.1, at))).ok_or_else(|| tr_fmt!("No routed wire, cable or tube {}", leader))?;
    if let Some((k, _)) = way.door {
        return Ok(on_door(&prj.layout.enclosures[k], sub(q, pos[k])));
    }
    let first = way.leg.or(it.enclosures.first().copied()).unwrap_or(0);
    let k = super::controls::enclosure_at(prj, &pos, first, q);
    Ok(point_at(prj, k, q, it.diameter / 2.0, ON_SURFACE))
}

fn record_of<'a>(prj: &'a mut Project, key: &str) -> Option<&'a mut RouteControl> {
    prj.layout.controls.iter_mut().find(|c| c.key == key)
}

/// Puts a control point into the route `key` before the one of number `index`, at the end
/// where there is none. Returns its number. The route is no longer frozen and stops
/// following another one ([`settle`]) where the point lies on the stretch beside it.
pub fn insert(prj: &mut Project, routing: &Routing, key: &str, index: usize, point: ControlPoint) -> Result<usize, String> {
    takes(known(routing, key)?, &point)?;
    let count = control(&prj.layout, key).map_or(0, |c| c.points.len());
    let made = !beside_joints(&prj.layout, key, index.min(count)) && make_own(prj, routing, key, index.min(count));
    let index = if made { nearest_place(prj, routing, key, &point).unwrap_or(index) } else { index };
    let c = record(prj, key);
    let index = index.min(c.points.len());
    // The new point divides a stretch: both of its parts run as it did.
    let (slant, auto) = c.points.get(index).map_or((c.slant_end, c.auto_end), |p| (p.slant, p.auto));
    c.points.insert(index, ControlPoint { slant: point.slant || slant, auto: point.auto || auto, ..point });
    prj.layout.frozen.retain(|f| f.key != key);
    Ok(index)
}

/// Lays the route `key` through `points` alone, in this order; those it had go and it
/// follows no other route.
pub fn lay(prj: &mut Project, routing: &Routing, key: &str, points: Vec<ControlPoint>, slant_end: bool) -> Result<(), String> {
    let it = known(routing, key)?;
    points.iter().try_for_each(|p| takes(it, p))?;
    let c = record(prj, key);
    (c.points, c.slant_end, c.auto_end) = (points, slant_end, false);
    (c.follow, c.further) = (None, Vec::new());
    prj.layout.frozen.retain(|f| f.key != key);
    Ok(())
}

/// The corners of the route `it` from end to end, each as the control point that lies there
/// (its ends, at the connection points, as points in space) and where it is in the enclosure
/// of it.
pub fn way(prj: &Project, it: &RoutedItem) -> Vec<(ControlPoint, V3)> {
    let pos = panel::positions(&prj.layout);
    let first = it.enclosures.first().copied().unwrap_or(0);
    let corners = it.stretches().into_iter().flat_map(|(leg, points)| points.iter().map(move |q| (leg.unwrap_or(first), *q)));
    let last = corners.clone().count().saturating_sub(1);
    corners
        .enumerate()
        .map(|(n, (k, q))| {
            let k = if prj.layout.enclosures[k].is_room() { k } else { super::controls::enclosure_at(prj, &pos, k, q) };
            let at = sub(q, pos[k]);
            let point = if n == 0 || n == last { ControlPoint { enclosure: prj.layout.enclosures[k].id, at, ..Default::default() } } else { point_at(prj, k, q, it.diameter / 2.0, ON_SURFACE) };
            (point, at)
        })
        .collect()
}

/// Adds a control point where the route `key` runs nearest to `at` (layout coordinates), on
/// the surface there. Returns its number.
pub fn insert_near(prj: &mut Project, routing: &Routing, key: &str, at: V3) -> Result<usize, String> {
    let it = led(routing, key)?;
    let mut place = super::controls::place_on(prj, it, at)?;
    if !beside_joints(&prj.layout, key, place.index) && make_own(prj, routing, key, place.index) {
        place = super::controls::place_on(prj, it, at)?;
    }
    if place.door {
        let point = match it.follows {
            Some(_) => on_door(&prj.layout.enclosures[place.enclosure], sub(place.at, panel::positions(&prj.layout)[place.enclosure])),
            None => door_point(prj, place.enclosure, place.at),
        };
        return insert(prj, routing, key, place.index, point);
    }
    // Beside the route it followed it stays where it is, not down on the surface.
    let snap = if it.follows.is_some() { 0.0 } else { f32::INFINITY };
    let half = it.diameter / 2.0;
    let mut point = point_at(prj, place.enclosure, place.at, half, snap);
    if it.follows.is_none() {
        // On the grid, but in line with the points beside it: no jog between them.
        let points = control(&prj.layout, key).map_or(&[][..], |c| &c.points);
        let beside = |n: Option<usize>, end: Option<&V3>| n.and_then(|n| points.get(n)).map_or(end.copied(), |p| shown_at(prj, p, half));
        let near = [beside(place.index.checked_sub(1), it.points.first()), beside(Some(place.index), it.points.last())];
        let (e, pos) = (&prj.layout.enclosures[place.enclosure], panel::positions(&prj.layout)[place.enclosure]);
        if let Some(Surface::Face(face)) = point.on {
            let near = near.map(|q| q.map(|q| panel::point_on_face(e, face, sub(q, pos))));
            let axes = [0, 1].map(|k| near.iter().flatten().all(|v| (v[k] - point.at[k]).abs() > (prj.layout.routing.point_grid / 2.0).max(0.5)));
            point = on_grid(prj, point, axes);
        }
    }
    insert(prj, routing, key, place.index, point)
}

/// Moves control point `index` of the route `key` to `point` (its stretch runs as it did).
pub fn put(prj: &mut Project, routing: &Routing, key: &str, index: usize, point: ControlPoint) -> Result<(), String> {
    if let Some(it) = routing.item(key) {
        takes(it, &point)?;
    }
    if !control(&prj.layout, key).is_some_and(RouteControl::joined) {
        settle(prj, routing, key);
    }
    let p = prj.layout.controls.iter_mut().find(|c| c.key == key).and_then(|c| c.points.get_mut(index)).ok_or_else(|| tr_fmt!("Route {} has no control point {}", key, index + 1))?;
    *p = ControlPoint { slant: p.slant, auto: p.auto, joint: p.joint, ..point };
    Ok(())
}

/// Lets the stretch `n` of the route `key` (the one to control point `n`, from 0; the number
/// of its points: the one to its end) run slanted, or in right angles.
pub fn set_slant(prj: &mut Project, routing: &Routing, key: &str, n: usize, slant: bool) -> Result<(), String> {
    let run = run_to(prj, routing, key, n)?;
    *run.0 = slant;
    if slant {
        *run.1 = false;
    }
    Ok(())
}

/// Lets the automatic routing lay the stretch `n` of the route `key` (as [`set_slant`] counts
/// them) between those laid by hand, or lays it by hand again.
pub fn set_auto(prj: &mut Project, routing: &Routing, key: &str, n: usize, auto: bool) -> Result<(), String> {
    if let Some(leader) = followed_at(&prj.layout, key, n).filter(|_| auto) {
        return Err(tr_fmt!("{} runs beside {} there: let it not follow that one on this stretch first", key, leader));
    }
    let run = run_to(prj, routing, key, n)?;
    *run.1 = auto;
    if auto {
        *run.0 = false;
    }
    Ok(())
}

/// How the stretch `n` of the route `key` runs: slanted, laid by the automatic routing.
fn run_to<'a>(prj: &'a mut Project, routing: &Routing, key: &str, n: usize) -> Result<(&'a mut bool, &'a mut bool), String> {
    known(routing, key)?;
    if !control(&prj.layout, key).is_some_and(RouteControl::joined) {
        settle(prj, routing, key);
    }
    let count = control(&prj.layout, key).map_or(0, |c| c.points.len());
    if n > count || count == 0 {
        return Err(tr_fmt!("Route {} has no control point {}", key, n + 1));
    }
    prj.layout.frozen.retain(|f| f.key != key);
    let c = record(prj, key);
    Ok(match c.points.get_mut(n) {
        Some(p) => (&mut p.slant, &mut p.auto),
        None => (&mut c.slant_end, &mut c.auto_end),
    })
}

/// Which stretch of the route `it` (as [`set_slant`] counts them) comes nearest to `at`.
pub fn stretch_at(prj: &Project, it: &RoutedItem, at: V3) -> usize {
    super::controls::passed_before(prj, it, at)
}

/// The routes `key` and `leader`, where the first can follow the second.
fn may_follow<'a>(prj: &Project, routing: &'a Routing, wiring: &[RoutedWire], key: &str, leader: &str) -> Result<(&'a RoutedItem, &'a RoutedItem), String> {
    let it = led(routing, key)?;
    let lead = led(routing, leader)?;
    if key == leader {
        return Err(tr("A route cannot follow itself").to_string());
    }
    let wire = |i: &RoutedItem| i.wire.and_then(|wi| wiring.get(wi));
    if [it, lead].into_iter().filter_map(wire).any(|w| w.door != (None, None) && !w.legs.is_empty()) {
        return Err(tr("Wires from the door into another enclosure cannot follow a route or be followed").to_string());
    }
    if comes_after(&hands(&prj.layout, &|k| routing.item(k).is_some()), leader, key) {
        return Err(tr_fmt!("{} follows {} already: two routes cannot follow each other", leader, key));
    }
    Ok((it, lead))
}

/// The route `key` runs beside the route `leader` from now on. A wire that follows a wire
/// laid along the cable ducts takes the same ducts. Refused where they would follow each
/// other in a circle.
pub fn follow(prj: &mut Project, routing: &Routing, wiring: &[RoutedWire], key: &str, leader: &str) -> Result<(), String> {
    let (it, lead) = may_follow(prj, routing, wiring, key, leader)?;
    let wire = |i: &RoutedItem| i.wire.and_then(|wi| wiring.get(wi));
    let along_ducts = |i: &RoutedItem| wire(i).is_some_and(|w| !super::wire_in_3d(&prj.layout, w) && !super::door_to_plane(&prj.layout, w));
    // What leads it where the route it follows is gone.
    let (mut points, ends) = match control(&prj.layout, leader).filter(|c| !c.points.is_empty()) {
        Some(c) => (c.points.clone(), [c.slant_end, c.auto_end]),
        None if it.kind == RouteKind::Wire && along_ducts(lead) => Default::default(),
        None => {
            let (points, slant_end) = points_along(prj, lead);
            (points, [slant_end, false])
        }
    };
    // A straight one has no corners: the middle of it, so that the wire leaves the cable ducts.
    if points.is_empty() && it.kind == RouteKind::Wire && !along_ducts(lead) {
        let middle = grid::length(&lead.points) / 2.0;
        if let (Some(q), Some(first)) = (between(&lead.points, middle, middle).first().copied(), lead.enclosures.first().copied()) {
            let k = super::controls::enclosure_at(prj, &panel::positions(&prj.layout), first, q);
            points.push(passing(prj, k, q, lead.diameter / 2.0));
        }
    }
    let c = record(prj, key);
    (c.points, [c.slant_end, c.auto_end]) = (without_joints(points), ends);
    (c.follow, c.further) = (Some(leader.into()), Vec::new());
    prj.layout.frozen.retain(|f| f.key != key);
    Ok(())
}

// ---------------------------------------------------------------------- markers in the views

/// Where the coordinate along `axis` of a face with origin `o` starts on the grid of control
/// points: lines every [`RoutingRules::point_grid`] mm of the enclosure, the same for all of its faces. An
/// axis at an angle to the enclosure has its own lines, from the origin of the face.
fn grid_origin(o: V3, axis: V3) -> f32 {
    if axis.iter().any(|a| a.abs() > 0.9999) { dot(o, axis) } else { 0.0 }
}

fn snap(v: f32, grid: f32) -> f32 {
    if grid > 0.0 { (v / grid).round() * grid } else { v }
}

/// The face point `at` on the grid (its lines `grid` mm apart) of the enclosure, in the face
/// axes asked for.
pub fn face_grid(e: &Enclosure, face: Face, at: [f32; 2], grid: f32, axes: [bool; 2]) -> [f32; 2] {
    let [o, u, w, _] = panel::face_frame(e, face);
    let on = |v: f32, axis: V3, ask: bool| {
        let from = grid_origin(o, axis);
        if ask { snap(v + from, grid) - from } else { v }
    };
    [on(at[0], u, axes[0]), on(at[1], w, axes[1])]
}

/// The control point on the grid of its enclosure, in the axes of its face asked for; one in
/// the wall of a cable duct stays in its slot, at a depth on the grid.
pub fn on_grid(prj: &Project, p: ControlPoint, axes: [bool; 2]) -> ControlPoint {
    let Some(e) = prj.layout.enclosures.iter().find(|e| e.id == p.enclosure) else { return p };
    let grid = prj.layout.routing.point_grid;
    let at = match p.on {
        None => p.at.map(|v| snap(v, grid)),
        // In a slot of a cable duct there.
        Some(Surface::Face(Face::Door)) if in_door_wall(&e.items, &p).is_some() => p.at,
        Some(Surface::Face(face)) => {
            let [x, y] = face_grid(e, face, [p.at[0], p.at[1]], grid, axes);
            [x, y, p.at[2]]
        }
        Some(Surface::Duct(id, _)) => match e.item(id) {
            Some(d) => {
                let [o, _, _, n] = panel::face_frame(e, d.face);
                let from = grid_origin(o, n) + d.z;
                [p.at[0], snap(p.at[1] + from, grid) - from, p.at[2]]
            }
            None => p.at,
        },
    };
    ControlPoint { at, ..p }
}

/// `q` (layout coordinates) moved along `axis` onto the grid of the enclosure `k`.
pub fn axis_grid(prj: &Project, k: usize, mut q: V3, axis: usize) -> V3 {
    let from = panel::positions(&prj.layout)[k][axis];
    q[axis] = snap(q[axis] - from, prj.layout.routing.point_grid) + from;
    q
}

/// Where the control point lies (layout coordinates) for a route `half` thick; `None` where
/// its enclosure or what it lies on is gone.
pub fn shown_at(prj: &Project, p: &ControlPoint, half: f32) -> Option<V3> {
    let k = prj.layout.enclosures.iter().position(|e| e.id == p.enclosure)?;
    let q = place(&prj.layout.enclosures[k], p, half, prj.layout.routing.clearance.max(0.0))?;
    Some(add(q, panel::positions(&prj.layout)[k]))
}

/// The control point of a route (its half thickness `half`) on the surface of the enclosure `k`
/// at `q` (layout coordinates), on the grid: not lifted off it.
pub fn surface_point(prj: &Project, k: usize, half: f32, q: V3) -> ControlPoint {
    on_grid(prj, point_at(prj, k, q, half, f32::INFINITY), [true; 2])
}

/// The control point at `x`, `y` of the face shown of the enclosure `k` or of its
/// neighbour in the line-up there: in the slot of a cable duct where it is `reach` near one
/// of its side walls, otherwise on the face.
pub fn face_marker(prj: &Project, k: usize, face: Face, at: [f32; 2], reach: f32) -> ControlPoint {
    let pos = panel::positions(&prj.layout);
    let q = add(panel::face_point(&prj.layout.enclosures[k], face, [at[0], at[1], 0.0]), pos[k]);
    let k = if prj.layout.enclosures[k].is_room() { k } else { super::controls::enclosure_at(prj, &pos, k, q) };
    let e = &prj.layout.enclosures[k];
    let v = panel::point_on_face(e, face, sub(q, pos[k]));
    let ducts = e.items.iter().filter(|i| i.kind == ItemKind::Duct && i.face == face && e.routes_in_ducts_of(face));
    let walls = ducts.flat_map(|d| {
        let (along, across) = if d.w >= d.h { (v[0] - d.x, v[1] - d.y) } else { (v[1] - d.y, v[0] - d.x) };
        let len = d.w.max(d.h);
        [(0u8, 0.0), (1, d.w.min(d.h))].into_iter().filter(move |_| (0.0..=len).contains(&along)).map(move |(side, wall)| ((across - wall).abs(), d, side, along))
    });
    let wall = walls.filter(|w| w.0 <= reach.min(12.0)).min_by(|a, b| a.0.total_cmp(&b.0));
    match wall {
        Some((_, d, side, along)) => {
            let (rim, top, _) = panel::duct_walls(d);
            ControlPoint { enclosure: e.id, at: [slot_near(d.w.max(d.h), along), (rim + top) / 2.0, 0.0], on: Some(Surface::Duct(d.id, side)), ..Default::default() }
        }
        None => ControlPoint { enclosure: e.id, at: [v[0], v[1], 0.0], on: Some(Surface::Face(face)), ..Default::default() },
    }
}

/// The control point `p` moved to `q` (layout coordinates): it stays on its face, lifted
/// off it as far as `q` lies in front of where a route `half` thick would lie there.
pub fn moved_to(prj: &Project, p: &ControlPoint, q: V3, half: f32) -> ControlPoint {
    let Some(k) = prj.layout.enclosures.iter().position(|e| e.id == p.enclosure) else { return *p };
    let e = &prj.layout.enclosures[k];
    let local = sub(q, panel::positions(&prj.layout)[k]);
    match p.on {
        None => ControlPoint { at: local, ..*p },
        Some(Surface::Face(face)) => {
            let v = panel::point_on_face(e, face, local);
            let lift = v[2] - rest_depth(e, face, v[0], v[1], half, prj.layout.routing.clearance.max(0.0));
            ControlPoint { at: [v[0], v[1], if lift < ON_SURFACE || face == Face::Door { 0.0 } else { lift }], ..*p }
        }
        Some(Surface::Duct(..)) => ControlPoint { slant: p.slant, joint: p.joint, ..point_at(prj, k, q, half, 0.5) },
    }
}

/// The control point `p` as many `steps` of the grid (of 1 mm without one) to the right and
/// down on its face: one beside the grid goes to the next line first. In the wall of a cable
/// duct to the next slot, across the duct to its other wall.
pub fn nudged(prj: &Project, p: &ControlPoint, steps: [f32; 2]) -> ControlPoint {
    // In the wall of a cable duct on the door as in one in the cabinet.
    let e = prj.layout.enclosures.iter().find(|e| e.id == p.enclosure);
    if let Some((e, d, side, along)) = e.and_then(|e| in_door_wall(&e.items, p).and_then(|(id, side, along)| Some((e, e.item(id)?, side, along)))) {
        let in_wall = ControlPoint { at: [along, 0.0, 0.0], on: Some(Surface::Duct(d.id, side)), ..*p };
        let to = nudged(prj, &in_wall, steps);
        let side = if let Some(Surface::Duct(_, side)) = to.on { side } else { side };
        return ControlPoint { slant: p.slant, joint: p.joint, ..in_door_duct(e, d, side, to.at[0]) };
    }
    let mut p = *p;
    let grid = prj.layout.routing.point_grid;
    let by = steps.map(|s| s * if grid > 0.0 { grid } else { 1.0 });
    let duct = match p.on {
        Some(Surface::Duct(id, side)) => prj.layout.enclosures.iter().find(|e| e.id == p.enclosure).and_then(|e| e.item(id)).map(|d| (d.w, d.h, side)),
        _ => None,
    };
    match duct {
        Some((w, h, side)) => {
            let (len, along, across) = if w >= h { (w, by[0], by[1]) } else { (h, by[1], by[0]) };
            if along != 0.0 {
                let step = panel::duct_fingers(len).1.max(1.0);
                p.at[0] = slot_near(len, p.at[0] + along.signum() * along.abs().max(step));
            }
            let side = if across == 0.0 { side } else { u8::from(across > 0.0) };
            if let Some(Surface::Duct(_, s)) = &mut p.on {
                *s = side;
            }
        }
        None => {
            let e = prj.layout.enclosures.iter().find(|e| e.id == p.enclosure);
            let frame = match (p.on, e) {
                (Some(Surface::Face(face)), Some(e)) => panel::face_frame(e, face),
                _ => [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            };
            for k in (0..2).filter(|k| by[*k] != 0.0) {
                if grid <= 0.0 {
                    p.at[k] += by[k];
                    continue;
                }
                let from = grid_origin(frame[0], frame[k + 1]);
                let lines = (p.at[k] + from + by[k]) / grid;
                let line = if by[k] > 0.0 { (lines + 1e-2).floor() } else { (lines - 1e-2).ceil() };
                p.at[k] = line * grid - from;
            }
        }
    }
    p
}

/// Before which control point of the route `key` the stretch runs that comes nearest to `point`.
fn nearest_place(prj: &Project, routing: &Routing, key: &str, point: &ControlPoint) -> Option<usize> {
    let it = routing.item(key)?;
    let q = shown_at(prj, point, it.diameter / 2.0)?;
    super::controls::place_on(prj, it, q).ok().map(|p| p.index)
}

/// Puts a control point into the route `key`: next to the one of number `beside.0` (before
/// it where `beside.1`: the route is laid from its end), otherwise into the stretch that runs
/// nearest to it. Returns its number.
pub fn place_beside(prj: &mut Project, routing: &Routing, key: &str, point: ControlPoint, beside: Option<(usize, bool)>) -> Result<usize, String> {
    known(routing, key)?;
    let near = |prj: &Project| {
        let count = control(&prj.layout, key).map_or(0, |c| c.points.len());
        if count == 0 { 0 } else { nearest_place(prj, routing, key, &point).unwrap_or(count) }
    };
    if control(&prj.layout, key).is_some_and(RouteControl::joined) {
        let index = beside.map_or_else(|| near(prj), |(n, before)| n + usize::from(!before));
        if beside_joints(&prj.layout, key, index) {
            return insert(prj, routing, key, index, point);
        }
        if make_own(prj, routing, key, index) {
            let index = near(prj);
            return insert(prj, routing, key, index, point);
        }
    }
    let settled = settle(prj, routing, key);
    let count = control(&prj.layout, key).map_or(0, |c| c.points.len());
    let index = beside.filter(|b| !settled && b.0 < count).map_or_else(|| near(prj), |(n, before)| n + usize::from(!before));
    insert(prj, routing, key, index, point)
}

/// The parts of the way of `it` that the automatic routing laid though they are laid by hand
/// ([`RoutedItem::automatic`]).
pub fn automatic_ways(layout: &Layout, it: &RoutedItem) -> Vec<Part> {
    ways_to(layout, it, &it.automatic)
}

/// The parts of the way of `it` the automatic routing is to lay between those laid by hand.
pub fn asked_ways(layout: &Layout, it: &RoutedItem) -> Vec<Part> {
    // (One that follows another route all its way is not led by its own points.)
    let Some(c) = control(layout, &it.key).filter(|c| c.follow.is_none() || c.joined()) else { return Vec::new() };
    let runs = c.points.iter().map(|p| p.auto).chain([c.auto_end]).enumerate();
    ways_to(layout, it, &runs.filter(|r| r.1).map(|r| r.0).collect::<Vec<_>>())
}

/// How far (mm) beside a control point a route runs that follows another one there.
const BESIDE_REACH: f32 = 30.0;

/// How far along `line` it first comes by `q`: as near as anywhere on it, or `by` farther away.
fn first_near(line: &[V3], q: V3, by: f32) -> f32 {
    let least = dist(nearest_on(line, q), q) + by;
    let mut start = 0.0;
    let mut best: Option<(f32, f32)> = None;
    for s in line.windows(2) {
        let at = nearest_on(s, q);
        let d = dist(at, q);
        match best {
            Some(b) if d > b.0 => break,
            _ if d <= least => best = Some((d, start + dist(s[0], at))),
            _ => {}
        }
        start += dist(s[0], s[1]);
    }
    best.map_or(start, |b| b.1)
}

/// The parts of the way of `it`, on the doors too, that lead to the control points of these
/// `numbers` (that of their count: to its end).
fn ways_to(layout: &Layout, it: &RoutedItem, numbers: &[usize]) -> Vec<Part> {
    if numbers.is_empty() {
        return Vec::new();
    }
    let pos = panel::positions(layout);
    let ways = it.ways(layout, &pos);
    let line: Vec<V3> = ways.iter().flat_map(|w| w.points.iter().copied()).collect();
    if line.len() < 2 {
        return Vec::new();
    }
    let points = control(layout, &it.key).map_or(&[][..], |c| &c.points);
    let place = |p: &ControlPoint| {
        let k = layout.enclosures.iter().position(|e| e.id == p.enclosure)?;
        Some(add(place(&layout.enclosures[k], p, it.diameter / 2.0, layout.routing.clearance.max(0.0))?, pos[k]))
    };
    let total = grid::length(&line);
    let mut from = 0.0;
    let mut out = Vec::new();
    for n in 0..=points.len() {
        let at = points.get(n).map(place);
        if it.missed.contains(&n) || at == Some(None) {
            continue;
        }
        let at = at.flatten();
        // (Where it goes over to another route it runs beside its point, and on a door as deep as
        // its bundle there.)
        let beside = points.get(n).is_some_and(|p| p.joint.is_some() || p.on_door());
        if at.is_some_and(|q| !beside && dist(nearest_on(&line, q), q) > 1.0) {
            continue;
        }
        let to = match at {
            Some(q) => from + first_near(&between(&line, from, total), q, if beside { BESIDE_REACH } else { 1.0 }),
            None => total,
        };
        if numbers.contains(&n) {
            // Each part of it on its door or in the cabinet.
            let (mut start, mut last): (f32, Option<V3>) = (0.0, None);
            for w in &ways {
                start += last.map_or(0.0, |l| dist(l, w.points[0]));
                let end = start + grid::length(&w.points);
                if to.min(end) - from.max(start) > 0.1 {
                    out.push(Part { points: between(&line, from.max(start), to.min(end)), ..w.clone() });
                }
                (start, last) = (end, w.points.last().copied());
            }
        }
        from = to;
    }
    out
}

// ---------------------------------------------------------------------- messages

/// The message about stretch `n` (from 0, of `count` control points) that the automatic
/// routing had to lay.
pub fn automatic_message(kind: RouteKind, label: &str, n: usize, count: usize) -> String {
    if n >= count {
        return tr_fmt!("{} {}: the stretch to its end finds no free way with two bends at most: the automatic routing lays it. Add or move a control point, or let the stretch run slanted.", kind.title(), label);
    }
    tr_fmt!("{} {}: the stretch to control point {} finds no free way with two bends at most: the automatic routing lays it. Add or move a control point, or let the stretch run slanted.", kind.title(), label, n + 1)
}

/// What is told of a stretch that goes a long way round for its bends ([`Led::detours`]).
pub fn detour_message(kind: RouteKind, label: &str, n: usize, count: usize, radius: f32) -> String {
    let radius = format!("{radius:.0}");
    if n >= count {
        return tr_fmt!("{} {}: the stretch to its end goes a long way round: on the short one the bend at its control point has no room for the bend radius of {} mm. Move the control point or add one.", kind.title(), label, radius);
    }
    tr_fmt!("{} {}: the stretch to control point {} goes a long way round: on the short one the bends at its ends have no room for the bend radius of {} mm. Move the control point or add one.", kind.title(), label, n + 1, radius)
}

/// What is told of a control point where the route has no room for its bend radius.
pub fn tight_message(kind: RouteKind, label: &str, n: usize, radius: f32) -> String {
    tr_fmt!("{} {} has no room for its bend radius of {} mm at control point {}: move it or the control points beside it.", kind.title(), label, format!("{radius:.0}"), n + 1)
}

pub fn missed_message(kind: RouteKind, label: &str, n: usize) -> String {
    tr_fmt!("Control point {} of {} {} cannot be reached: it lies in something, too near an end of the route, or what it lay on is gone. The route leaves it out. Move or remove it.", n + 1, kind.title(), label)
}

pub fn tighter_message(kind: RouteKind, label: &str, r: f32, radius: f32) -> String {
    tr_fmt!("{} {} has no room for its bend radius of {} mm: it is laid with {} mm. Move its control points or its ends, or let a stretch run slanted.", kind.title(), label, format!("{radius:.0}"), format!("{r:.0}"))
}

pub fn blocked_message(kind: RouteKind, label: &str, end: &str, have: f32, need: f32) -> String {
    tr_fmt!("{} {} has {} mm to run straight out of {}, for its bend radius it needs {} mm. Make room in front of the connection points.", kind.title(), label, format!("{have:.0}"), end, format!("{need:.0}"))
}

pub fn alone_message(kind: RouteKind, label: &str, leader: &str) -> String {
    tr_fmt!("{} {} finds no free place beside {}: it is laid on its own. Make room beside it, or stop following it.", kind.title(), label, leader)
}

#[cfg(test)]
mod tests;
