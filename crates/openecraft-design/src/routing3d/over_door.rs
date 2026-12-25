//! Cables from and to a device on the door: along the door and over its hinge, as the wires
//! run there ([`panel::wire_connections`]). What is routed through the space is their way from
//! behind the hinge on; between two places on one leaf they stay on the door.

use super::{add, grid, manual, sub, End, Job, RouteKind, RoutedWire, V3};
use crate::model::routing3d::RouteControl;
use crate::model::Project;
use crate::netlist::{Connection, Netlist};
use crate::panel::{self, doors, Enclosure, Face, Layout, Route};
use std::collections::BTreeMap;

/// An end of a cable, or of a core of one, on the door.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DoorWay {
    /// Where it ends there (enclosure coordinates, door closed).
    pub at: V3,
    /// The direction it leaves its connection points in.
    pub axis: Option<V3>,
    /// Its way along the door, from there to the hinge or to its other end.
    pub route: Route,
    /// It runs on this leaf to its other end and turns with it, instead of over the hinge.
    pub stays: bool,
}

impl End {
    /// Where it ends (layout coordinates): on the door there, not where it comes into the cabinet.
    pub fn place(&self, pos: &[V3]) -> Option<V3> {
        match self.enclosure.zip(self.door.as_ref()) {
            Some((k, d)) => Some(add(d.at, pos[k])),
            None => self.point,
        }
    }
}

impl DoorWay {
    /// Its way on the door from its end there to the hinge (enclosure coordinates, door closed);
    /// empty where it stays on the leaf.
    pub fn to_hinge(&self, e: &Enclosure) -> Vec<V3> {
        if self.stays {
            return Vec::new();
        }
        panel::door_path(e, self.at, self.axis, &self.route, [0.0; 3]).into_iter().take_while(|q| q.1 > 0.5).map(|q| q.0).collect()
    }
}

impl super::RoutedItem {
    /// Its way with its parts on the door (layout coordinates, door closed), first end first, and
    /// how many points at its start and at its end lie on the door.
    pub fn whole_way(&self, layout: &Layout, pos: &[V3]) -> (Vec<V3>, [usize; 2]) {
        let [a, b] = [0, 1].map(|i| self.on_door(layout, pos, i));
        let counts = [a.len(), b.len()];
        (a.into_iter().chain(self.points.iter().copied()).chain(b.into_iter().rev()).collect(), counts)
    }

    /// The part of its way at its end `i` that lies on the door before it crosses the hinge
    /// (layout coordinates, door closed), from that end on.
    pub fn on_door(&self, layout: &Layout, pos: &[V3], i: usize) -> Vec<V3> {
        let end = &self.ends[i];
        let Some((k, d)) = end.enclosure.zip(end.door.as_ref()) else { return Vec::new() };
        d.to_hinge(&layout.enclosures[k]).into_iter().map(|q| add(q, pos[k])).collect()
    }
}

/// A stretch of the whole way of a route, its parts on a door with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// The enclosure it starts in, as [`super::RoutedItem::stretches`] has it.
    pub leg: Option<usize>,
    /// It lies on a door and turns with it: the enclosure and its leaf.
    pub door: Option<(usize, usize)>,
    /// Layout coordinates, door closed.
    pub points: Vec<V3>,
}

impl super::RoutedItem {
    /// It is routed from the second end of its wire to the first one: the control points go from
    /// the first one on.
    pub(super) fn turned_round(&self) -> bool {
        let tag = |at: &str| crate::model::device_ref::point_tag(at).to_string();
        let Some((from, _)) = self.key.split_once('|').filter(|_| self.wire.is_some()) else { return false };
        tag(from) != tag(&self.ends[0].tag) && tag(from) == tag(&self.ends[1].tag)
    }

    /// Its whole way, on the doors too, in the order of its control points.
    pub fn ways(&self, layout: &Layout, pos: &[V3]) -> Vec<Way> {
        let leaf = |i: usize| {
            let (k, d) = self.ends[i].enclosure.zip(self.ends[i].door.as_ref())?;
            Some((k, doors::leaf_index(layout.enclosures.get(k)?, d.at[0]), d))
        };
        let on = [leaf(0), leaf(1)];
        let mut out: Vec<Way> = match on {
            [Some((k, l, a)), Some((_, _, b))] if a.stays => {
                let points = match self.points.is_empty() {
                    true => panel::door_jumper_path(&layout.enclosures[k], a.at, b.at, (a.axis, b.axis), &a.route).into_iter().map(|q| add(q, pos[k])).collect(),
                    false => self.points.clone(),
                };
                vec![Way { leg: None, door: Some((k, l)), points }]
            }
            _ => {
                let door = |i: usize| on[i].map(|(k, l, _)| Way { leg: None, door: Some((k, l)), points: self.on_door(layout, pos, i) });
                let last = door(1).map(|mut w| {
                    w.points.reverse();
                    w
                });
                let inside = self.stretches().into_iter().map(|(leg, points)| Way { leg, door: None, points: points.to_vec() });
                door(0).into_iter().chain(inside).chain(last).collect()
            }
        };
        out.retain(|w| !w.points.is_empty());
        if self.turned_round() {
            out.reverse();
            out.iter_mut().for_each(|w| w.points.reverse());
        }
        out
    }

    /// Where its whole way begins and ends, in the order of its control points.
    pub fn whole_ends(&self, layout: &Layout, pos: &[V3]) -> Option<[V3; 2]> {
        let ways = self.ways(layout, pos);
        Some([*ways.first()?.points.first()?, *ways.last()?.points.last()?])
    }
}

/// The ways on the door of the wire `w` for the ends of its route.
pub(super) fn of_wire(w: &RoutedWire, ends: &mut [End; 2]) {
    let stays = w.on_door();
    let way = |at: Option<V3>, axis, route: &Option<Route>| Some(Box::new(DoorWay { at: at?, axis, route: route.clone()?, stays }));
    let mut doors = [way(w.door.0, w.axes.0, &w.door_routes.0), way(w.door.1, w.axes.1, &w.door_routes.1)];
    if stays {
        // (Its way is that of its first end.)
        doors[1] = doors[0].as_ref().zip(w.door.1).map(|(d, at)| Box::new(DoorWay { at, axis: w.axes.1, ..(**d).clone() }));
    }
    let tag = |at: &str| crate::model::device_ref::point_tag(at).to_string();
    if tag(&ends[0].tag) != tag(&w.from) && tag(&ends[1].tag) == tag(&w.from) {
        doors.reverse();
    }
    for (end, door) in ends.iter_mut().zip(doors) {
        end.door = door;
    }
}

/// What runs along a door, for one that follows it there.
pub(super) struct DoorLine<'a> {
    /// Enclosure, place on the door and way there of both ends.
    pub ends: [(usize, Option<V3>, Option<&'a Route>); 2],
    /// It stays on the door.
    pub whole: bool,
    pub half: f32,
}

impl<'a> DoorLine<'a> {
    pub fn of_wire(w: &'a RoutedWire) -> Self {
        let ends = [(w.enclosure, w.door.0, w.door_routes.0.as_ref()), (w.last_enclosure(), w.door.1, w.door_routes.1.as_ref())];
        DoorLine { ends, whole: w.on_door(), half: crate::harness::outer_diameter(&w.cross_section) / 2.0 }
    }

    fn of_job(j: &'a Job) -> Self {
        let ends = j.ends.each_ref().map(|e| (e.enclosure.unwrap_or_default(), e.door.as_ref().map(|d| d.at), e.door.as_ref().map(|d| &d.route).filter(|r| !r.points.is_empty())));
        DoorLine { ends, whole: stays(j), half: j.diameter / 2.0 }
    }
}

/// The route stays on a leaf of the door.
pub(super) fn stays(j: &Job) -> bool {
    j.ends.iter().any(|e| e.door.as_ref().is_some_and(|d| d.stays))
}

/// The end of the job runs over the hinge of a door.
pub(super) fn over_hinge(end: &End) -> bool {
    end.door.as_ref().is_some_and(|d| !d.stays)
}

/// Where the ends of a route lie on a door: the enclosure and the place in it.
type OnDoor = [Option<(usize, V3)>; 2];

/// Where the ends of a job lie on the door of an enclosure (enclosure coordinates).
fn places(prj: &Project, pos: &[V3], j: &Job, stripped: [bool; 2]) -> OnDoor {
    [0, 1].map(|i| {
        let end = &j.ends[i];
        let k = end.enclosure.filter(|&k| !prj.layout.enclosures[k].is_room())?;
        // Where a sheath is stripped it ends at the place set for it, not at the device.
        let mark = match &j.core {
            Some(c) if i == 0 => Some((c.cable.as_str(), c.end)),
            None if stripped[i] => Some((j.key.as_str(), i)),
            _ => None,
        };
        let on_door = match mark {
            Some((cable, end)) => manual::control(&prj.layout, cable).and_then(|c| c.strip[end]).is_some_and(|m| m.on_door()),
            None => prj.layout.enclosures[k].item(end.item?).is_some_and(|it| it.face == Face::Door),
        };
        end.point.filter(|_| on_door).map(|q| (k, sub(q, pos[k])))
    })
}

/// Leads the ends of the job on the door along it.
fn lead(prj: &Project, pos: &[V3], j: &mut Job, on: OnDoor, control: Option<&RouteControl>) {
    let looped = prj.layout.routing.hinge_loop || control.is_some_and(|c| !c.points.is_empty() || c.follow.is_some());
    // Out of the connection points; from the end of a sheath the way its cores need not go.
    let axis = |j: &Job, i: usize| j.ends[i].leave;
    if let [Some((k, a)), Some((l, b))] = on {
        let e = &prj.layout.enclosures[k];
        if k == l && doors::leaf_index(e, a[0]) == doors::leaf_index(e, b[0]) {
            let axes = [axis(j, 0), axis(j, 1)];
            let mut route = Route { points: Vec::new(), plate_length: 0.0, via_ducts: false, runs: Vec::new(), space: Vec::new(), looped };
            if j.core.is_none() {
                route = panel::route_along_door(e, [(a, axes[0]), (b, axes[1])], control, looped);
                let way = panel::door_jumper_path(e, a, b, (axes[0], axes[1]), &route);
                j.fixed = Some(grid::simplify(way.into_iter().map(|q| add(q, pos[k])).collect()));
            }
            let none = Route { points: Vec::new(), runs: Vec::new(), ..route.clone() };
            j.ends[0].door = Some(Box::new(DoorWay { at: a, axis: axes[0], route, stays: true }));
            j.ends[1].door = Some(Box::new(DoorWay { at: b, axis: axes[1], route: none, stays: true }));
            return;
        }
    }
    for (i, place) in on.into_iter().enumerate() {
        let Some((k, at)) = place else { continue };
        let axis = axis(j, i);
        let (route, inside, length) = panel::cable_over_door(&prj.layout.enclosures[k], at, axis, control, i == 1, looped);
        j.extra += length;
        let end = &mut j.ends[i];
        (end.point, end.leave) = (Some(add(inside, pos[k])), None);
        end.door = Some(Box::new(DoorWay { at, axis, route, stays: false }));
    }
}

/// Leads the cables and their cores that end on a door along it and over its hinge, those that
/// follow another route there beside it.
pub(super) fn lead_jobs(prj: &Project, pos: &[V3], wiring: &[RoutedWire], jobs: &mut [Job]) {
    let stripped: Vec<(String, usize)> = jobs.iter().filter_map(|j| j.core.as_ref().map(|c| (c.cable.clone(), c.end))).collect();
    let mut plain: BTreeMap<usize, (Job, OnDoor)> = BTreeMap::new();
    for (n, j) in jobs.iter_mut().enumerate().filter(|(_, j)| j.kind == RouteKind::Cable || j.core.is_some()) {
        let on = places(prj, pos, j, [0, 1].map(|i| j.core.is_none() && stripped.contains(&(j.key.clone(), i))));
        if on != [None; 2] {
            plain.insert(n, (j.clone(), on));
            lead(prj, pos, j, on, manual::control(&prj.layout, &j.key));
        }
    }
    if plain.is_empty() || prj.layout.controls.iter().all(|c| c.follow.is_none()) {
        return;
    }
    let hands = manual::hands(&prj.layout, &|k| jobs.iter().any(|j| j.key == k));
    let order = manual::order(&jobs.iter().map(|j| j.key.as_str()).collect::<Vec<_>>(), &hands);
    let mut lanes: BTreeMap<(Option<usize>, bool), usize> = BTreeMap::new();
    for n in order {
        let (Some((job, on)), Some(h)) = (plain.get(&n), hands.get(&jobs[n].key)) else { continue };
        let at = |leader: &str| jobs.iter().position(|j| j.key == leader);
        // The wires that follow one have their lanes already.
        let wires = |leader: &str| hands.iter().filter(|(k, x)| x.beside.iter().any(|f| f.leader == leader) && jobs.iter().any(|j| j.key == **k && j.wire.is_some())).count();
        let line = |leader: &str| {
            let j = &jobs[at(leader)?];
            Some(match j.wire.and_then(|w| wiring.get(w)) {
                Some(w) => DoorLine::of_wire(w),
                None => DoorLine::of_job(j),
            })
        };
        let beside = manual::beside_on_door(&prj.layout, &DoorLine::of_job(&jobs[n]), &line, h, &mut |leader, other| {
            let lane = lanes.entry((at(leader), other)).or_insert_with(|| wires(leader));
            *lane += 1;
            *lane
        });
        if let Some(control) = beside {
            let mut again = job.clone();
            lead(prj, pos, &mut again, *on, Some(&control));
            jobs[n] = again;
        }
    }
}

/// The wires that follow a cable along a leaf of a door run beside it there, and those that
/// follow such a wire beside that one (the ones that follow wires only do already,
/// [`manual::follow_doors`]).
pub fn wires_beside_cables(prj: &Project, wiring: &mut [RoutedWire], conns: &[Connection], open: &Netlist) {
    let follows = |c: &RouteControl| c.leaders().any(|f| prj.cable(f).is_some());
    if !prj.layout.controls.iter().any(follows) {
        return;
    }
    let jobs = super::jobs(prj, wiring, conns, open);
    let hands = manual::hands(&prj.layout, &|k| jobs.iter().any(|j| j.key == k));
    let at = |key: &str| jobs.iter().position(|j| j.key == key);
    let mut moved: Vec<usize> = Vec::new();
    let mut lanes: BTreeMap<(Option<usize>, bool), usize> = BTreeMap::new();
    for n in manual::order(&jobs.iter().map(|j| j.key.as_str()).collect::<Vec<_>>(), &hands) {
        let Some((i, h)) = jobs[n].wire.zip(hands.get(&jobs[n].key)) else { continue };
        // Beside one that runs elsewhere now, or was not there for them.
        let new = |l: &usize| jobs[*l].wire.map_or(jobs[*l].kind == RouteKind::Cable, |w| moved.contains(&w));
        if !h.beside.iter().filter_map(|f| at(&f.leader)).any(|l| new(&l)) {
            continue;
        }
        let line = |leader: &str| {
            let j = &jobs[at(leader)?];
            Some(j.wire.map_or_else(|| DoorLine::of_job(j), |w| DoorLine::of_wire(&wiring[w])))
        };
        let Some(control) = manual::beside_on_door(&prj.layout, &DoorLine::of_wire(&wiring[i]), &line, h, &mut |leader, other| {
            // The followers of one that stayed where it was have their lanes already.
            let stays = at(leader).is_some_and(|l| !new(&l));
            let wires = || hands.iter().filter(|(k, x)| x.beside.iter().any(|f| f.leader == leader) && jobs.iter().any(|j| j.key == **k && j.wire.is_some())).count();
            let lane = lanes.entry((at(leader), other)).or_insert_with(|| if stays { wires() } else { 0 });
            *lane += 1;
            *lane
        }) else {
            continue;
        };
        let ends = (&wiring[i].from, &wiring[i].to);
        let name = |p| crate::netlist::pin_designation(prj, p);
        let Some(conn) = conns.iter().find(|c| name(c.a) == *ends.0 && name(c.b) == *ends.1) else { continue };
        if let Some(w) = panel::wire_led(prj, conn, &control).routed.pop() {
            wiring[i] = w;
            moved.push(i);
        }
    }
}
