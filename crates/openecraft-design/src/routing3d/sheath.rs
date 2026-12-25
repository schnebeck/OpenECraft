//! Where the sheath of a stripped cable ends ([`crate::model::routing3d::RouteControl::strip`]):
//! its cores run on the way the cable comes.

use super::grid::{self, Request, Space, Way};
use super::manual::Hand;
use super::Job;
use crate::parts::vec3::{add, dist, dot, norm, scale, sub, V3};
use std::collections::{BTreeMap, BTreeSet};

/// The direction (a unit vector) the cable runs in where its sheath ends at its end `end`,
/// without the short piece from the cells of the automatic routing to that point.
pub(super) fn direction(space: &Space, points: &[V3], end: usize) -> Option<V3> {
    let mut points = points.to_vec();
    if end == 0 {
        points.reverse();
    }
    let at = points.pop()?;
    let cell = |q: V3| points.len() > 1 && (0..3).all(|k| (q[k] - at[k]).abs() <= space.cell / 2.0 + 0.1) && space.is_centre(q);
    let to = points.last().copied().filter(|q| cell(*q)).unwrap_or(at);
    let before = points.iter().rev().find(|q| dist(**q, to) > 1.0)?;
    Some(norm(sub(to, *before)))
}

/// Where the cores of the cable `key` go from the place where its sheath ends at each of its ends:
/// the axis nearest to the way to their connection points and into them.
pub(super) fn aims(jobs: &[Job], key: &str) -> [Option<V3>; 2] {
    [0, 1].map(|end| {
        let cores = jobs.iter().filter(|j| j.core.as_ref().is_some_and(|c| c.cable == key && c.end == end));
        let to = cores.filter_map(|j| Some((j.ends[0].point?, j.ends[1].point?, j.ends[1].leave.unwrap_or_default())));
        let sum = to.map(|(at, q, leave)| sub(norm(sub(q, at)), leave)).reduce(add)?;
        let k = (0..3).max_by(|&x, &y| sum[x].abs().total_cmp(&sum[y].abs()))?;
        Some(std::array::from_fn(|i| if i == k { sum[k].signum() } else { 0.0 }))
    })
}

/// The way of a cable laid by the automatic routing led straight in to the places where its sheath
/// ends, instead of aslant from the middle of a cell: towards the connection points of its cores
/// ([`aims`]) or, where that is a long way round, as it comes; as it is where there is no room.
pub(super) fn straight_in(space: &Space, way: Way, aims: [Option<V3>; 2], req: &Request) -> Way {
    let mut points = way.points.clone();
    for (end, aim) in aims.into_iter().enumerate() {
        let (Some(aim), Some(d)) = (aim, direction(space, &points, end)) else { continue };
        if end == 0 {
            points.reverse();
        }
        let [aimed, on] = [aim, d].map(|d| led_in(space, &points, d, req));
        let near = |a: &(f32, Vec<V3>)| on.as_ref().is_none_or(|o| a.0 <= o.0 + 6.0 * req.turn);
        if let Some(led) = aimed.filter(near).or(on) {
            points = led.1;
        }
        if end == 0 {
            points.reverse();
        }
    }
    if points == way.points {
        return way;
    }
    space.way_along(grid::simplify(points), req)
}

/// `points` with a last stretch along `d`: the way with the least bends that has room, and what
/// it costs.
fn led_in(space: &Space, points: &[V3], d: V3, req: &Request) -> Option<(f32, Vec<V3>)> {
    let at = *points.last()?;
    // Longer than the piece from the middle of a cell (see [`direction`]).
    let least = space.cell / 2.0 + 1.0;
    let mut best: Option<(f32, Vec<V3>)> = None;
    let mut back = 0.0;
    for k in (0..points.len() - 1).rev() {
        let (from, to) = (points[k], points[k + 1]);
        let long = dist(from, to);
        // Off the way at its corner, or on the way there.
        for off in [0.0, 1.0, 2.0, 3.0, 4.0].map(|n| n * req.turn).into_iter().filter(|off| *off < long).chain([long]) {
            let leaves = add(from, scale(sub(to, from), 1.0 - off / long.max(1e-3)));
            let kept: Vec<V3> = points[..=k].iter().copied().chain([leaves]).collect();
            for last in [2.0 * req.turn, req.turn, 0.0].map(|l| l.max(least)) {
                let led = grid::simplify(kept.iter().copied().chain([sub(at, scale(d, last)), at]).collect());
                let turns: Vec<f32> = led.windows(3).map(|s| dot(norm(sub(s[1], s[0])), norm(sub(s[2], s[1]))).clamp(-1.0, 1.0).acos()).collect();
                if turns.iter().rev().take(2).any(|t| *t > 1.6) {
                    continue;
                }
                // How much its bends lack of the room they need.
                let need = |n: usize| if n == 0 || n > turns.len() { 0.0 } else { req.turn * (turns[n - 1] / 2.0).tan() };
                let lack: f32 = led.windows(2).enumerate().map(|(n, s)| (need(n) + need(n + 1) - dist(s[0], s[1])).max(0.0)).sum();
                let cost = grid::length(&led) + req.turn * turns.iter().sum::<f32>() + 10.0 * lack;
                let new = &led[led.len().saturating_sub(3)..];
                if best.as_ref().is_none_or(|b| cost < b.0) && space.line_clear(new, [new.len() == led.len(), true], req) {
                    best = Some((cost, led));
                }
            }
        }
        back += long;
        if back > 6.0 * req.turn {
            break;
        }
    }
    best
}

/// `order` (indices of `jobs`, [`super::manual::order`]) with each cable before its cores: what is
/// laid by hand first, as far as it waits for no cable the automatic routing lays, then the
/// cables of the cores laid by hand with those cores, then the others.
pub(super) fn cables_first(jobs: &[Job], order: &[usize], hands: &BTreeMap<String, Hand>) -> Vec<usize> {
    if jobs.iter().all(|j| j.core.is_none()) {
        return order.to_vec();
    }
    let at: BTreeMap<&str, usize> = jobs.iter().enumerate().map(|(i, j)| (j.key.as_str(), i)).collect();
    let by_hand: BTreeSet<&str> = super::manual::by_hand(hands).map(|(k, _)| k.as_str()).collect();
    let mine = |i: usize| by_hand.contains(jobs[i].key.as_str());
    let before = |i: usize| {
        let leaders = hands.get(&jobs[i].key).into_iter().flat_map(|h| &h.beside).map(|f| f.leader.as_str());
        leaders.chain(jobs[i].core.as_ref().map(|c| c.cable.as_str())).filter_map(|k| at.get(k).copied())
    };
    // A route with all it waits for, each after those it waits for itself.
    let with_those_before = |i: usize| {
        let mut waits: Vec<usize> = Vec::new();
        let mut seen = BTreeSet::new();
        let mut open = vec![(i, false)];
        while let Some((k, ready)) = open.pop() {
            if ready {
                waits.push(k);
                continue;
            }
            if seen.insert(k) {
                open.push((k, true));
                open.extend(before(k).map(|b| (b, false)));
            }
        }
        waits
    };
    let (first, rest): (Vec<Vec<usize>>, Vec<Vec<usize>>) = order.iter().map(|&i| with_those_before(i)).partition(|w| w.iter().all(|&k| mine(k)));
    let mut seen = BTreeSet::new();
    first.into_iter().chain(rest).flatten().filter(|&k| seen.insert(k)).collect()
}

#[cfg(test)]
mod tests;
