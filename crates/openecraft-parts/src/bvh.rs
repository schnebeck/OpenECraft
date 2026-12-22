//! A bounding volume tree over axis aligned boxes: the nearest box a ray meets and the
//! boxes inside a view frustum, in O(log n) for the usual scene instead of one test per
//! box. Pure logic on [`V3`] boxes (min, max); the 3D view of the panel layout picks and
//! culls with it.

use crate::vec3::{dot, V3};

type Aabb = (V3, V3);

/// Leaves hold at most this many boxes.
const LEAF: usize = 4;

#[derive(Clone, Debug)]
struct Node {
    bounds: Aabb,
    /// Leaf: the range `first..first + count` of `order`; inner node: `count` is 0 and
    /// `first` is the right child (the left one follows the node).
    first: u32,
    count: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Bvh {
    nodes: Vec<Node>,
    order: Vec<u32>,
    boxes: Vec<Aabb>,
}

/// A convex region as planes `(normal, d)`; a point `q` is inside where
/// `dot(normal, q) + d >= 0` for every plane.
#[derive(Clone, Debug, Default)]
pub struct Frustum(pub Vec<(V3, f32)>);

impl Frustum {
    /// False when the box lies entirely outside one plane (a box near a corner may still
    /// be reported as inside: the test is conservative).
    pub fn may_contain(&self, (lo, hi): &Aabb) -> bool {
        self.0.iter().all(|(n, d)| {
            let far: V3 = std::array::from_fn(|k| if n[k] >= 0.0 { hi[k] } else { lo[k] });
            dot(*n, far) + d >= 0.0
        })
    }
}

fn union(a: &Aabb, b: &Aabb) -> Aabb {
    (std::array::from_fn(|k| a.0[k].min(b.0[k])), std::array::from_fn(|k| a.1[k].max(b.1[k])))
}

fn center(b: &Aabb, k: usize) -> f32 {
    b.0[k] + b.1[k]
}

/// Distance along the ray (`origin + t * dir`, `t >= 0`) where it enters the box, `None`
/// when it misses it. Works for a direction with zero components.
pub fn ray_box(origin: V3, dir: V3, (lo, hi): &Aabb) -> Option<f32> {
    let (mut t0, mut t1) = (0.0f32, f32::INFINITY);
    for k in 0..3 {
        if dir[k] == 0.0 {
            if origin[k] < lo[k] || origin[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo[k] - origin[k]) / dir[k], (hi[k] - origin[k]) / dir[k]);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

impl Bvh {
    /// The tree over `boxes`; indices in answers are positions in this slice.
    pub fn build(boxes: &[Aabb]) -> Self {
        let mut bvh = Bvh { nodes: Vec::with_capacity(boxes.len() / 2 + 1), order: (0..boxes.len() as u32).collect(), boxes: boxes.to_vec() };
        if !boxes.is_empty() {
            bvh.split(0, boxes.len());
        }
        bvh
    }

    fn split(&mut self, from: usize, to: usize) -> usize {
        let bounds = self.order[from..to].iter().map(|&i| self.boxes[i as usize]).reduce(|a, b| union(&a, &b)).unwrap_or_default();
        let at = self.nodes.len();
        self.nodes.push(Node { bounds, first: from as u32, count: (to - from) as u32 });
        if to - from > LEAF {
            let axis = (0..3).max_by(|&a, &b| (bounds.1[a] - bounds.0[a]).total_cmp(&(bounds.1[b] - bounds.0[b]))).unwrap_or(0);
            let boxes = &self.boxes;
            self.order[from..to].sort_unstable_by(|&a, &b| center(&boxes[a as usize], axis).total_cmp(&center(&boxes[b as usize], axis)));
            let mid = (from + to) / 2;
            self.split(from, mid);
            let right = self.split(mid, to);
            self.nodes[at].first = right as u32;
            self.nodes[at].count = 0;
        }
        at
    }

    pub fn len(&self) -> usize {
        self.boxes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }

    /// The box the ray meets first and where (`t` along `dir`), among those `accept`
    /// takes (for instance not the ducts); equal distances go to the lower index.
    pub fn ray(&self, origin: V3, dir: V3, accept: impl Fn(usize) -> bool) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        let mut stack = Vec::with_capacity(64);
        if !self.nodes.is_empty() {
            stack.push(0usize);
        }
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            match ray_box(origin, dir, &node.bounds) {
                Some(t) if best.is_none_or(|b| t <= b.1) => {}
                _ => continue,
            }
            if node.count == 0 {
                stack.push(node.first as usize);
                stack.push(n + 1);
                continue;
            }
            for &i in &self.order[node.first as usize..(node.first + node.count) as usize] {
                let i = i as usize;
                if let Some(t) = ray_box(origin, dir, &self.boxes[i]) {
                    if best.is_none_or(|b| t < b.1 || (t == b.1 && i < b.0)) && accept(i) {
                        best = Some((i, t));
                    }
                }
            }
        }
        best
    }

    /// Visits the boxes the ray enters before `limit` (along `dir`), in no particular
    /// order: `visit(i, t)` gets each with where the ray enters it and answers the limit
    /// from then on (the nearest hit found so far), which leaves out the rest of the tree
    /// beyond it.
    pub fn ray_each(&self, origin: V3, dir: V3, mut limit: f32, mut visit: impl FnMut(usize, f32) -> f32) {
        let mut stack = Vec::with_capacity(64);
        if !self.nodes.is_empty() {
            stack.push(0usize);
        }
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if !ray_box(origin, dir, &node.bounds).is_some_and(|t| t < limit) {
                continue;
            }
            if node.count == 0 {
                stack.push(node.first as usize);
                stack.push(n + 1);
                continue;
            }
            for &i in &self.order[node.first as usize..(node.first + node.count) as usize] {
                if let Some(t) = ray_box(origin, dir, &self.boxes[i as usize]).filter(|&t| t < limit) {
                    limit = visit(i as usize, t);
                }
            }
        }
    }

    /// Sets `out` to the boxes that touch or overlap `query`, in ascending order.
    pub fn overlapping(&self, query: &Aabb, out: &mut Vec<usize>) {
        out.clear();
        let touches = |b: &Aabb| (0..3).all(|k| b.0[k] <= query.1[k] && b.1[k] >= query.0[k]);
        let mut stack = Vec::with_capacity(64);
        if !self.nodes.is_empty() {
            stack.push(0usize);
        }
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if !touches(&node.bounds) {
                continue;
            }
            if node.count == 0 {
                stack.push(node.first as usize);
                stack.push(n + 1);
            } else {
                out.extend(self.order[node.first as usize..(node.first + node.count) as usize].iter().map(|&i| i as usize).filter(|&i| touches(&self.boxes[i])));
            }
        }
        out.sort_unstable();
    }

    /// Sets `seen` (one entry per box) to which boxes may lie inside `frustum`.
    pub fn cull(&self, frustum: &Frustum, seen: &mut Vec<bool>) {
        seen.clear();
        seen.resize(self.boxes.len(), false);
        let mut stack = Vec::with_capacity(64);
        if !self.nodes.is_empty() {
            stack.push(0usize);
        }
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if !frustum.may_contain(&node.bounds) {
                continue;
            }
            if node.count == 0 {
                stack.push(node.first as usize);
                stack.push(n + 1);
            } else {
                for &i in &self.order[node.first as usize..(node.first + node.count) as usize] {
                    seen[i as usize] = frustum.may_contain(&self.boxes[i as usize]);
                }
            }
        }
    }

    /// Sets `out` to the boxes that may lie inside `frustum`, in ascending order: the few
    /// of a narrow frustum without a pass over all of them (see [`Bvh::cull`]).
    pub fn inside(&self, frustum: &Frustum, out: &mut Vec<usize>) {
        out.clear();
        let mut stack = Vec::with_capacity(64);
        if !self.nodes.is_empty() {
            stack.push(0usize);
        }
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if !frustum.may_contain(&node.bounds) {
                continue;
            }
            if node.count == 0 {
                stack.push(node.first as usize);
                stack.push(n + 1);
            } else {
                out.extend(self.order[node.first as usize..(node.first + node.count) as usize].iter().map(|&i| i as usize).filter(|&i| frustum.may_contain(&self.boxes[i])));
            }
        }
        out.sort_unstable();
    }
}

#[cfg(test)]
mod tests;
