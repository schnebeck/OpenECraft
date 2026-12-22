//! Models drawn many times by the graphics card ([`super::gpu3d`]): the triangles of an
//! item's model that another item already has in the same shape, turned, mirrored,
//! stretched or moved (an affine map of them), are not sent again; the item is an instance
//! of the first one's mesh with that map. The processor's faces of the scene stay as they
//! are (painting, picking).

use openecraft_core::parts::vec3::{cross, norm, sub, Tri, V3};
use std::collections::HashMap;

/// An affine map in rows: `x' = r · [x, y, z, 1]` for each row `r`.
pub(super) type Affine = [[f32; 4]; 3];

/// Most meshes tried for one shape (triangles and colours alike) before an item is drawn on
/// its own.
const MAX_TRIES: usize = 4;
/// Fewest triangles of a model drawn as an instance: fewer cost more as a draw call.
const MIN_TRIANGLES: usize = 24;

/// The triangles of a model about its middle, with their own colours where the model has
/// them (the item's colour otherwise).
#[derive(Debug, Default, PartialEq)]
pub(super) struct Mesh {
    pub tris: Vec<Tri>,
    pub colors: Vec<Option<[u8; 3]>>,
}

/// An item drawn with a mesh: where (`map` of the mesh's points), in which colour
/// (`base`: for triangles without their own, for all of them when `all`), its tint
/// ([`super::scene3d::Tint`]) and its object (for the culling; none: always drawn).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Instance {
    pub mesh: usize,
    pub map: Affine,
    pub base: egui::Color32,
    pub all: bool,
    pub tint: u32,
    pub obj: Option<usize>,
}

/// The meshes and instances of a scene.
#[derive(Default)]
pub(super) struct Instances {
    pub meshes: Vec<Mesh>,
    pub instances: Vec<Instance>,
}

/// Builds the [`Instances`] of a scene item by item.
#[derive(Default)]
pub(super) struct Instancer {
    out: Instances,
    /// The meshes of each shape: number of triangles and their colours.
    shapes: HashMap<(usize, u64), Vec<usize>>,
}

/// The point `p` mapped by `m`.
pub(super) fn apply(m: &Affine, p: V3) -> V3 {
    std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
}

/// The direction of the normal of a face with the normal `n` mapped by `m` (not of unit
/// length): the columns' cofactors, which keep the side the face is seen from. The graphics
/// card does the same (`INSTANCE_VERTEX` of [`super::gpu3d`]).
#[cfg(test)]
pub(super) fn normal(m: &Affine, n: V3) -> V3 {
    let col = |j: usize| [m[0][j], m[1][j], m[2][j]];
    let (c0, c1, c2) = (col(0), col(1), col(2));
    let (a, b, c) = (cross(c1, c2), cross(c2, c0), cross(c0, c1));
    std::array::from_fn(|i| a[i] * n[0] + b[i] * n[1] + c[i] * n[2])
}

/// The normal of a triangle (unit length; zero for none).
pub(super) fn tri_normal(t: &Tri) -> V3 {
    norm(cross(sub(t[1], t[0]), sub(t[2], t[0])))
}

/// The affine map that takes the corners of `from` to those of `to` (the same number of
/// triangles), by least squares over a sample of them; `None` when the corners are flat or
/// the map misses one by more than a hundredth of a millimetre and a millionth of its
/// coordinates.
pub(super) fn fit(from: &[Tri], to: &[Tri]) -> Option<Affine> {
    if from.len() * 3 < 4 || from.len() != to.len() {
        return None;
    }
    let pts = || from.iter().flatten().zip(to.iter().flatten());
    // A sample suffices for a map that has to hit every corner; all of them when it is flat.
    let map = solve(pts().step_by((from.len() * 3 / SAMPLE).max(1))).or_else(|| solve(pts()))?;
    pts().all(|(p, q)| {
        let tolerance = 0.01 + 1e-6 * q.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        apply(&map, *p).iter().zip(q).all(|(a, b)| (a - b).abs() <= tolerance)
    }).then_some(map)
}

/// Corners [`fit`] solves its map from.
const SAMPLE: usize = 48;

/// The affine map that takes the first of the pairs of points to the second by least squares.
fn solve<'a>(pts: impl Iterator<Item = (&'a V3, &'a V3)> + Clone) -> Option<Affine> {
    // About the middles of both, in f64: the coordinates of a large layout are far from 0.
    let (mut a0, mut b0, mut n) = ([0.0f64; 3], [0.0f64; 3], 0.0);
    for (p, q) in pts.clone() {
        for k in 0..3 {
            a0[k] += p[k] as f64;
            b0[k] += q[k] as f64;
        }
        n += 1.0;
    }
    let (a0, b0) = (a0.map(|v| v / n), b0.map(|v| v / n));
    // Normal equations: (X^T X) M^T = X^T Y with X the centred points of `from`.
    let (mut xx, mut xy) = ([[0.0f64; 3]; 3], [[0.0f64; 3]; 3]);
    for (p, q) in pts {
        let x: [f64; 3] = std::array::from_fn(|k| p[k] as f64 - a0[k]);
        let y: [f64; 3] = std::array::from_fn(|k| q[k] as f64 - b0[k]);
        for i in 0..3 {
            for j in 0..3 {
                xx[i][j] += x[i] * x[j];
                xy[i][j] += x[i] * y[j];
            }
        }
    }
    let inv = invert(xx)?;
    // Row i of the map: the coefficients of y_i.
    let lin: [[f64; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| inv[j][k] * xy[k][i]).sum()));
    Some(std::array::from_fn(|i| {
        let t = b0[i] - (0..3).map(|j| lin[i][j] * a0[j]).sum::<f64>();
        [lin[i][0] as f32, lin[i][1] as f32, lin[i][2] as f32, t as f32]
    }))
}

/// The inverse of a 3 × 3 matrix; `None` when it is (nearly) singular.
fn invert(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let cof = |i: usize, j: usize| {
        let (r0, r1) = ((i + 1) % 3, (i + 2) % 3);
        let (c0, c1) = ((j + 1) % 3, (j + 2) % 3);
        m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0]
    };
    let det = m[0][0] * cof(0, 0) + m[0][1] * cof(0, 1) + m[0][2] * cof(0, 2);
    let scale = m.iter().flatten().fold(0.0f64, |a, v| a.max(v.abs()));
    if scale == 0.0 || det.abs() <= 1e-9 * scale.powi(3) {
        return None;
    }
    Some(std::array::from_fn(|i| std::array::from_fn(|j| cof(j, i) / det)))
}

impl Instancer {
    /// An item's model as it is drawn (`tris` in view coordinates, and their own `colors`),
    /// its colour (`base`, for all triangles when `all`), tint and
    /// object: an instance of a mesh of the same shape, or the first of a new mesh.
    /// `false` when it is drawn on its own (too few triangles, or too many shapes alike).
    pub fn add(&mut self, tris: &[Tri], colors: &[Option<[u8; 3]>], base: egui::Color32, all: bool, tint: u32, obj: Option<usize>) -> bool {
        if tris.len() < MIN_TRIANGLES || colors.len() != tris.len() {
            return false;
        }
        // Models alike have as many triangles and the same colours; a sample of them keys.
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            colors.iter().step_by((colors.len() / SAMPLE).max(1)).for_each(|c| c.hash(&mut h));
            (tris.len(), h.finish())
        };
        let tries = self.shapes.entry(key).or_default();
        for &mesh in tries.iter() {
            let m = &self.out.meshes[mesh];
            if let Some(map) = (m.colors == colors).then(|| fit(&m.tris, tris)).flatten() {
                self.out.instances.push(Instance { mesh, map, base, all, tint, obj });
                return true;
            }
        }
        if tries.len() >= MAX_TRIES {
            return false;
        }
        // A new mesh about the middle of the model; the instance moves it back.
        let n = (tris.len() * 3) as f64;
        let mid: [f64; 3] = std::array::from_fn(|k| tris.iter().flatten().map(|q| q[k] as f64).sum::<f64>() / n);
        let mid = mid.map(|v| v as f32);
        let mesh = self.out.meshes.len();
        self.out.meshes.push(Mesh { tris: tris.iter().map(|t| t.map(|q| sub(q, mid))).collect(), colors: colors.to_vec() });
        tries.push(mesh);
        let map = [[1.0, 0.0, 0.0, mid[0]], [0.0, 1.0, 0.0, mid[1]], [0.0, 0.0, 1.0, mid[2]]];
        self.out.instances.push(Instance { mesh, map, base, all, tint, obj });
        true
    }

    /// The meshes drawn more than once and their instances; the tints of the items drawn on
    /// their own after all (their mesh has one instance only) are left out.
    pub fn finish(self) -> Instances {
        let Instances { meshes, instances } = self.out;
        let mut uses = vec![0usize; meshes.len()];
        instances.iter().for_each(|i| uses[i.mesh] += 1);
        let mut index = vec![usize::MAX; meshes.len()];
        let mut kept = Vec::new();
        for (m, mesh) in meshes.into_iter().enumerate() {
            if uses[m] > 1 {
                index[m] = kept.len();
                kept.push(mesh);
            }
        }
        let instances = instances.into_iter().filter(|i| uses[i.mesh] > 1).map(|i| Instance { mesh: index[i.mesh], ..i }).collect();
        Instances { meshes: kept, instances }
    }
}

#[cfg(test)]
mod tests;
