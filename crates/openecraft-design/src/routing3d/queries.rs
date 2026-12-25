//! The 3D routing as queries of the engine (`openecraft-query`, roadmap 2.4 PR B4,
//! `docs/architecture/queries.md` "Routing"), on today's grid router.
//!
//! The router lays its routes one after the other in shared spaces (a line-up, a room),
//! so a route depends on the routes before it in the same spaces, not on every other
//! one. Routes that share no line-up and no room are independent: the jobs fall into
//! components (line-ups joined by bays, rooms by wall links, cabinets with their room,
//! the ends of every route), and a component is the unit of a query:
//!
//! - input `component(k)`: the jobs of the component, the wires they lay, the layout as
//!   the component reads it (the enclosures of other components without their items, the
//!   control points and frozen routes of its own routes) and the reach every route keeps
//!   from the others, the thickest of all. `k` is the least enclosure of the component.
//! - `routing_component(k)`: the router run on those jobs only.
//! - `route(k, key)`: the routed item of one connection, cable or tube; `route_length`
//!   its length, which stops what reads only lengths from running when a neighbour moved
//!   (early cut-off).
//!
//! Moving a part in one cabinet changes the input of its component only: the others find
//! their input equal and keep their result. Ties of the search are broken by the index of
//! the cell, which is the same wherever a space is built, so a result is the same on every
//! build and in every order of the jobs of other components.
//!
//! Where a component cannot route a route, the straight ways out of the ends are given up
//! ([`super::route_straight_out_reach`]) by the jobs of that component only: independent
//! components do not lose them for a failure elsewhere, so the other components keep
//! them, where [`super::route_straight_out`] takes them from the jobs of the whole project.
//!
//! The merge of the components is the routing of the project. With several components the
//! order of bundles and problems is by component, not by job as in [`super::route_straight_out`],
//! which stays the oracle of the equality tests.

use super::{panel, Job, Project, Routing, RoutedItem, RoutedWire, RouteKind, ROUTING_THREADS};
use openecraft_query::{Db, Durability, Error, Query};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The component of the jobs that are in no enclosure.
const UNPLACED: u64 = u64::MAX;

type Sink = (*const (dyn Fn(usize, usize) + 'static), usize, usize);

thread_local! {
    /// Where the routing being computed tells its progress, with the jobs done before the
    /// component and all jobs (a query is a plain function of the database, so the sink,
    /// which is no input, is handed over here).
    static PROGRESS: Cell<Option<Sink>> = const { Cell::new(None) };
}

/// What the router reads for one component.
#[derive(Clone, PartialEq)]
struct Input {
    lang: String,
    view: Project,
    jobs: Vec<Job>,
    /// The wires of the jobs, `Job::wire` indexing this list.
    wires: Vec<RoutedWire>,
    reach: f32,
}

/// The routing of a component, its items in the order of its jobs and `RoutedItem::wire`
/// indexing the wires of its input.
#[derive(Clone, Debug, PartialEq)]
struct Part {
    routing: Routing,
    wires: Vec<RoutedWire>,
}

const COMPONENT: Query<u64, Part> = Query { name: "routing_component", run: routing_component };
const ROUTE: Query<(u64, String), Option<RoutedItem>> = Query { name: "route", run: route };
pub const LENGTH: Query<(u64, String), Option<u32>> = Query { name: "route_length", run: route_length };

fn routing_component(db: &Db, k: u64) -> Result<Part, Error> {
    let input = db.input::<u64, Input>("component", &k)?;
    let Input { view, jobs, mut wires, reach, .. } = Input::clone(&input);
    let sink = PROGRESS.with(Cell::get);
    let progress = |n: usize, _: usize| {
        // SAFETY: `RouteQueries::routing` sets the sink from a reference that outlives its `db.get` and clears it after.
        if let Some((f, done, all)) = sink {
            unsafe { (*f)(done + n, all) }
        }
    };
    let routing = super::route_straight_out_reach(&view, &mut wires, jobs, &progress, crate::parallel::threads().min(ROUTING_THREADS), reach);
    Ok(Part { routing, wires })
}

fn route(db: &Db, (k, key): (u64, String)) -> Result<Option<RoutedItem>, Error> {
    Ok(db.get(&COMPONENT, k)?.routing.item(&key).cloned())
}

/// The length in tenths of a millimetre of a route laid.
fn route_length(db: &Db, arg: (u64, String)) -> Result<Option<u32>, Error> {
    Ok((*db.get(&ROUTE, arg)?).as_ref().filter(|i| i.routed()).map(|i| (i.length * 10.0).round() as u32))
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Joins two sets under the least enclosure of both.
fn join(parent: &mut [usize], a: usize, b: usize) {
    let (a, b) = (find(parent, a), find(parent, b));
    if a < b {
        parent[b] = a;
    } else {
        parent[a] = b;
    }
}

/// The component of every job, and of every enclosure (the least enclosure of its set).
pub fn components(prj: &Project, jobs: &[Job]) -> (Vec<u64>, Vec<u64>) {
    let layout = &prj.layout;
    let mut parent: Vec<usize> = (0..layout.enclosures.len()).collect();
    for lu in panel::lineups(layout) {
        lu.windows(2).for_each(|w| join(&mut parent, w[0], w[1]));
    }
    for ei in 0..layout.enclosures.len() {
        if let Some(room) = panel::room_of(layout, ei) {
            join(&mut parent, ei, room);
        }
    }
    for l in panel::wall_links(prj) {
        join(&mut parent, l.from, l.to);
    }
    let ends = |j: &Job| j.ends.iter().filter_map(|e| e.enclosure).collect::<Vec<_>>();
    for j in jobs {
        let e = ends(j);
        e.windows(2).for_each(|w| join(&mut parent, w[0], w[1]));
    }
    // A route is laid with the one it follows.
    for c in layout.controls.iter() {
        let first = |key: &str| jobs.iter().find(|j| j.key == key).and_then(|j| ends(j).first().copied());
        for f in c.leaders() {
            if let (Some(a), Some(b)) = (first(&c.key), first(f)) {
                join(&mut parent, a, b);
            }
        }
    }
    // One that follows a route that is gone may follow another one in its place.
    if layout.controls.iter().any(|c| c.follow.is_some()) {
        let first: HashMap<&str, usize> = jobs.iter().filter_map(|j| Some((j.key.as_str(), ends(j).first().copied()?))).collect();
        let known: BTreeSet<&str> = jobs.iter().map(|j| j.key.as_str()).collect();
        for (key, hand) in super::manual::hands(layout, &|k| known.contains(k)) {
            for l in &hand.beside {
                if let (Some(&a), Some(&b)) = (first.get(key.as_str()), first.get(l.leader.as_str())) {
                    join(&mut parent, a, b);
                }
            }
        }
    }
    let of_job = jobs.iter().map(|j| ends(j).first().map_or(UNPLACED, |&e| find(&mut parent, e) as u64)).collect();
    let of_enclosure = (0..parent.len()).map(|e| find(&mut parent, e) as u64).collect();
    (of_job, of_enclosure)
}

/// The project as the component `k` reads it.
fn view(prj: &Project, k: u64, of_enclosure: &[u64], keys: &BTreeSet<&str>) -> Project {
    let mut v = prj.without_pages();
    // The router reads the symbols of the pages through terminals and busbars, not where they stand.
    v.pages = prj
        .pages
        .iter()
        .map(|p| {
            let symbols = p.symbols.iter().map(|s| crate::model::SymbolInst { pos: Default::default(), rot: 0, mirror: false, size: None, label_place: None, xref_place: None, ..s.clone() }).collect();
            let mut pg = crate::model::Page::new(0, "1", "", p.kind);
            pg.type_key = p.type_key.clone();
            pg.symbols = symbols;
            pg
        })
        .collect();
    v.next_id = 0; // nothing the router reads, and every new object raises it
    for (e, &c) in v.layout.enclosures.iter_mut().zip(of_enclosure) {
        if c != k {
            e.items.clear();
            e.paths.clear();
            e.reservations.clear();
            e.door_crossings.clear();
        }
    }
    v.layout.route_rules.clear(); // followed by the wiring already, and in the jobs of the cables
    // The control points of its routes, and of those they follow (one that is gone leaves
    // them to its followers).
    let mut led: BTreeSet<String> = keys.iter().map(|k| k.to_string()).collect();
    loop {
        let before = led.len();
        let more: Vec<String> = prj.layout.controls.iter().filter(|c| led.contains(c.key.as_str())).flat_map(|c| c.leaders()).map(|f| f.to_string()).collect();
        led.extend(more);
        if led.len() == before {
            break;
        }
    }
    // (How they are stacked in the ducts changes no way.)
    v.layout.controls.iter_mut().for_each(|c| c.layer = 0);
    v.layout.controls.retain(|c| led.contains(c.key.as_str()) && c.leads());
    v.layout.frozen.retain(|f| keys.contains(f.key.as_str()));
    v
}

/// The results of the components, kept from routing to routing of the same project.
#[derive(Clone, Default)]
pub struct RouteQueries {
    pub db: Db,
    /// The component and the wires (global indices) of the routing last made.
    pub owner: HashMap<String, u64>,
    wires: HashMap<u64, Vec<usize>>,
}

impl RouteQueries {
    /// How often the query of this name ran its function.
    pub fn recomputed(&self, name: &str) -> usize {
        self.db.recomputed(name)
    }

    /// The routing of `jobs` (all of a project) with the components brought up to date;
    /// `wiring` gets the wires as routed. `progress` is told the routes done while
    /// the components that have to be routed are.
    pub fn routing(&mut self, prj: &Project, wiring: &mut [RoutedWire], jobs: Vec<Job>, progress: &dyn Fn(usize, usize)) -> Routing {
        let (of_job, of_enclosure) = components(prj, &jobs);
        let reach = jobs.iter().filter(|j| j.kind != RouteKind::Wire).map(|j| j.diameter / 2.0).fold(0.0, f32::max);
        let mut at: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
        for (n, &k) in of_job.iter().enumerate() {
            at.entry(k).or_default().push(n);
        }
        // Frozen routes without a job report their change in a component of their own.
        let named: BTreeSet<&str> = jobs.iter().map(|j| j.key.as_str()).collect();
        if prj.layout.frozen.iter().any(|f| !named.contains(f.key.as_str())) {
            at.entry(UNPLACED).or_default();
        }
        let lang = openecraft_i18n::lang().code().to_string();
        let ruled: BTreeSet<u64> = jobs.iter().flat_map(|j| &j.steps).map(|s| s.object).collect();
        let holder = |id: u64| prj.layout.enclosures.iter().position(|e| e.items.iter().any(|i| i.id == id) || e.paths.iter().any(|p| p.id == id));
        let steps_at: HashMap<u64, u64> = ruled.into_iter().filter_map(|id| Some((id, of_enclosure[holder(id)?]))).collect();
        // A component that is gone takes its input and the results read from it along.
        let gone: Vec<u64> = self.wires.keys().filter(|k| !at.contains_key(*k)).copied().collect();
        self.db.remove_inputs("component", &gone);
        self.owner.clear();
        self.wires.clear();
        for (&k, list) in &at {
            let mut keys: BTreeSet<&str> = list.iter().map(|&n| jobs[n].key.as_str()).collect();
            if k == UNPLACED {
                keys.extend(prj.layout.frozen.iter().map(|f| f.key.as_str()).filter(|f| !named.contains(f)));
            }
            // The wires in the order of their indices, not of the jobs, which a moved end can change.
            let mut ids: Vec<usize> = list.iter().filter_map(|&n| jobs[n].wire).collect();
            ids.sort_unstable();
            ids.dedup();
            let wires = ids.iter().map(|&wi| wiring[wi].clone()).collect();
            let mut mine: Vec<Job> = list.iter().map(|&n| jobs[n].clone()).collect();
            for j in &mut mine {
                // What the rules ask in other components changes nothing here.
                j.steps.retain(|s| steps_at.get(&s.object) == Some(&k));
                j.wire = j.wire.and_then(|wi| ids.binary_search(&wi).ok());
            }
            self.owner.extend(mine.iter().map(|j| (j.key.clone(), k)));
            self.wires.insert(k, ids);
            let view = view(prj, k, &of_enclosure, &keys);
            self.db.set_input("component", &k, Input { lang: lang.clone(), view, jobs: mine, wires, reach }, Durability::Low);
        }
        let mut parts = Vec::new();
        let mut done = 0;
        for (&k, list) in &at {
            // SAFETY: only the lifetime is erased; the sink is cleared before `progress` can end.
            let f = unsafe { std::mem::transmute::<&dyn Fn(usize, usize), *const (dyn Fn(usize, usize) + 'static)>(progress) };
            PROGRESS.with(|p| p.set(Some((f, done, jobs.len()))));
            let part = self.db.get(&COMPONENT, k);
            PROGRESS.with(|p| p.set(None));
            done += list.len();
            match part {
                Ok(part) => parts.push(part),
                // Cancelled or broken: the whole routing as before, from the wires as they were.
                Err(_) => return super::route_straight_out(prj, wiring, jobs, progress, crate::parallel::threads().min(ROUTING_THREADS)),
            }
        }
        let mut routing = Routing::default();
        let mut slots: Vec<Option<RoutedItem>> = vec![None; jobs.len()];
        for ((k, list), part) in at.iter().zip(&parts) {
            let ids = &self.wires[k];
            for (&n, item) in list.iter().zip(&part.routing.items) {
                let mut item = item.clone();
                item.wire = item.wire.map(|w| ids[w]);
                slots[n] = Some(item);
            }
            for (&wi, wire) in ids.iter().zip(&part.wires) {
                wiring[wi] = wire.clone();
            }
            // Indices into the items of the component become indices into the items of all.
            let bundles = routing.bundles.len();
            routing.bundles.extend(part.routing.bundles.iter().map(|b| {
                let mut b = b.clone();
                b.items.iter_mut().for_each(|i| *i = list[*i]);
                b
            }));
            routing.branches.extend(part.routing.branches.iter().map(|b| {
                let mut b = b.clone();
                b.bundles.iter_mut().for_each(|i| *i += bundles);
                b
            }));
            routing.shields.extend(part.routing.shields.iter().cloned());
            routing.paths.extend(part.routing.paths.iter().cloned());
            routing.changes.extend(part.routing.changes.iter().cloned());
            routing.problems.extend(part.routing.problems.iter().cloned());
        }
        routing.items = slots.into_iter().flatten().collect();
        routing.paths.sort_by(|a, b| a.enclosure.cmp(&b.enclosure).then(a.path.cmp(&b.path)));
        let frozen = |key: &str| prj.layout.frozen.iter().position(|f| f.key == key).unwrap_or(usize::MAX);
        routing.changes.sort_by_key(|c| frozen(&c.key));
        routing
    }

    /// The routed item of a connection, cable or tube of the routing last made (its wire index the one of the
    /// wiring).
    pub fn route(&self, key: &str) -> Option<RoutedItem> {
        let k = *self.owner.get(key)?;
        let mut item = (*self.db.get(&ROUTE, (k, key.to_string())).ok()?).clone()?;
        item.wire = item.wire.and_then(|w| self.wires.get(&k)?.get(w).copied());
        Some(item)
    }

    /// The length in tenths of a millimetre of the route of `key`, if it is routed.
    pub fn route_length(&self, key: &str) -> Option<u32> {
        let k = *self.owner.get(key)?;
        *self.db.get(&LENGTH, (k, key.to_string())).ok()?
    }
}

#[cfg(test)]
mod tests;
