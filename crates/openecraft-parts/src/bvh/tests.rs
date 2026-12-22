use super::*;
use std::time::Instant;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn v3(&mut self, scale: f32) -> V3 {
        [self.next() * scale, self.next() * scale, self.next() * scale]
    }
}

/// `n` boxes of a few to 200 mm on a floor of `side` mm.
fn scene(rng: &mut Rng, n: usize, side: f32) -> Vec<Aabb> {
    (0..n)
        .map(|_| {
            let lo = [rng.next() * side, rng.next() * side / 10.0, rng.next() * side];
            let size = [3.0 + rng.next() * 200.0, 3.0 + rng.next() * 200.0, 3.0 + rng.next() * 200.0];
            (lo, [lo[0] + size[0], lo[1] + size[1], lo[2] + size[2]])
        })
        .collect()
}

fn brute(boxes: &[Aabb], origin: V3, dir: V3, accept: impl Fn(usize) -> bool) -> Option<(usize, f32)> {
    let mut best: Option<(usize, f32)> = None;
    for (i, b) in boxes.iter().enumerate() {
        if let Some(t) = ray_box(origin, dir, b) {
            if best.is_none_or(|x| t < x.1) && accept(i) {
                best = Some((i, t));
            }
        }
    }
    best
}

#[test]
fn ray_pick_equals_brute_force() {
    let mut rng = Rng(7);
    for n in [0, 1, 3, 5, 50, 700] {
        let boxes = scene(&mut rng, n, 3000.0);
        let bvh = Bvh::build(&boxes);
        for k in 0..300 {
            let origin = rng.v3(4000.0);
            let mut dir = [rng.next() - 0.5, rng.next() - 0.5, rng.next() - 0.5];
            if k % 7 == 0 {
                dir[1] = 0.0;
            }
            if dir == [0.0; 3] {
                continue;
            }
            let accept = |i: usize| k % 3 != 0 || i.is_multiple_of(2);
            assert_eq!(bvh.ray(origin, dir, accept), brute(&boxes, origin, dir, accept), "n {n} ray {k}");
        }
    }
}

#[test]
fn ray_inside_and_beside_a_box() {
    let bvh = Bvh::build(&[([0.0; 3], [10.0; 3])]);
    assert_eq!(bvh.ray([5.0; 3], [1.0, 0.0, 0.0], |_| true), Some((0, 0.0)));
    assert_eq!(bvh.ray([-5.0, 5.0, 5.0], [1.0, 0.0, 0.0], |_| true), Some((0, 5.0)));
    assert_eq!(bvh.ray([-5.0, 20.0, 5.0], [1.0, 0.0, 0.0], |_| true), None);
    assert_eq!(bvh.ray([5.0; 3], [1.0, 0.0, 0.0], |_| false), None);
}

/// Looking along +z from the origin, `half` wide and high at depth one, from depth 10.
fn view(half: f32) -> Frustum {
    Frustum(vec![([1.0, 0.0, half], 0.0), ([-1.0, 0.0, half], 0.0), ([0.0, 1.0, half], 0.0), ([0.0, -1.0, half], 0.0), ([0.0, 0.0, 1.0], -10.0)])
}

#[test]
fn cull_keeps_every_visible_box() {
    let mut rng = Rng(11);
    let boxes: Vec<Aabb> = scene(&mut rng, 500, 3000.0).into_iter().map(|(lo, hi)| ([lo[0] - 1500.0, lo[1] - 150.0, lo[2]], [hi[0] - 1500.0, hi[1] - 150.0, hi[2]])).collect();
    let bvh = Bvh::build(&boxes);
    let frustum = view(0.5);
    let mut seen = Vec::new();
    bvh.cull(&frustum, &mut seen);
    for (i, b) in boxes.iter().enumerate() {
        assert_eq!(seen[i], frustum.may_contain(b), "box {i}");
    }
    let inside = seen.iter().filter(|&&s| s).count();
    assert!(inside > 0 && inside < boxes.len(), "{inside} of {}", boxes.len());
    // A point of a box that lies in the view proves it is kept.
    assert!(boxes.iter().zip(&seen).all(|(b, &s)| s || !(b.0[2] > 10.0 && b.0[0].abs() < b.0[2] * 0.5 && b.0[1].abs() < b.0[2] * 0.5)));
}

#[test]
fn inside_lists_what_cull_keeps() {
    let mut rng = Rng(12);
    let boxes: Vec<Aabb> = scene(&mut rng, 2000, 3000.0).into_iter().map(|(lo, hi)| ([lo[0] - 1500.0, lo[1] - 150.0, lo[2]], [hi[0] - 1500.0, hi[1] - 150.0, hi[2]])).collect();
    let bvh = Bvh::build(&boxes);
    let (mut seen, mut out) = (Vec::new(), vec![7]);
    for half in [0.01, 0.1, 0.5] {
        bvh.cull(&view(half), &mut seen);
        bvh.inside(&view(half), &mut out);
        let kept: Vec<usize> = (0..boxes.len()).filter(|&i| seen[i]).collect();
        assert_eq!(out, kept, "half {half}");
    }
    assert!(!out.is_empty());
    Bvh::build(&[]).inside(&view(0.5), &mut out);
    assert!(out.is_empty());
}

/// Real numbers of picking and culling in a large layout (200 000 boxes); run with
/// `cargo test --release -p openecraft-parts bench_pick -- --ignored --nocapture`.
#[test]
#[ignore]
fn bench_pick() {
    let mut rng = Rng(3);
    let boxes = scene(&mut rng, 200_000, 100_000.0);
    let t = Instant::now();
    let bvh = Bvh::build(&boxes);
    let build = t.elapsed();
    let rays: Vec<(V3, V3)> = (0..2000).map(|_| ([rng.next() * 100_000.0, 20_000.0, rng.next() * 100_000.0], [rng.next() - 0.5, -1.0, rng.next() - 0.5])).collect();
    let mut worst = std::time::Duration::ZERO;
    let t = Instant::now();
    for &(o, d) in &rays {
        let one = Instant::now();
        std::hint::black_box(bvh.ray(o, d, |_| true));
        worst = worst.max(one.elapsed());
    }
    let pick = t.elapsed() / rays.len() as u32;
    let t = Instant::now();
    for &(o, d) in &rays[..20] {
        std::hint::black_box(brute(&boxes, o, d, |_| true));
    }
    let brute_time = t.elapsed() / 20;
    let mut seen = Vec::new();
    let frustum = view(0.5);
    let t = Instant::now();
    for _ in 0..100 {
        bvh.cull(&frustum, &mut seen);
    }
    let cull = t.elapsed() / 100;
    println!("200000 boxes: build {build:?}, pick {pick:?} mean / {worst:?} worst (brute force {brute_time:?}), cull {cull:?}");
    assert!(worst.as_micros() < 1000, "picking takes {worst:?}");
}

#[test]
fn overlapping_boxes_equal_brute_force() {
    let mut rng = Rng(11);
    let boxes = scene(&mut rng, 3000, 20_000.0);
    let bvh = Bvh::build(&boxes);
    let mut out = Vec::new();
    for _ in 0..300 {
        let lo = rng.v3(20_000.0);
        let query = (lo, [lo[0] + rng.next() * 900.0, lo[1] + rng.next() * 900.0, lo[2] + rng.next() * 900.0]);
        bvh.overlapping(&query, &mut out);
        let expect: Vec<usize> = (0..boxes.len()).filter(|&i| (0..3).all(|k| boxes[i].0[k] <= query.1[k] && boxes[i].1[k] >= query.0[k])).collect();
        assert_eq!(out, expect);
    }
    // A box touching the query only at a face counts.
    let touching = Bvh::build(&[([0.0; 3], [1.0; 3]), ([2.0, 0.0, 0.0], [3.0, 1.0, 1.0])]);
    touching.overlapping(&([1.0, 0.5, 0.5], [1.5, 0.5, 0.5]), &mut out);
    assert_eq!(out, vec![0]);
    Bvh::default().overlapping(&([0.0; 3], [1.0; 3]), &mut out);
    assert!(out.is_empty());
}

#[test]
fn ray_each_visits_what_the_ray_enters_before_the_limit() {
    let mut rng = Rng(5);
    let boxes = scene(&mut rng, 2000, 10_000.0);
    let bvh = Bvh::build(&boxes);
    for _ in 0..200 {
        let origin = [rng.next() * 10_000.0, 500.0 + rng.next() * 1000.0, -2000.0];
        let dir = [rng.next() - 0.5, -0.2 * rng.next(), 1.0];
        // A fixed limit: every box entered before it, once.
        let limit = 3000.0 + rng.next() * 6000.0;
        let mut seen = Vec::new();
        bvh.ray_each(origin, dir, limit, |i, t| {
            assert_eq!(ray_box(origin, dir, &boxes[i]), Some(t));
            seen.push(i);
            limit
        });
        seen.sort_unstable();
        let expect: Vec<usize> = (0..boxes.len()).filter(|&i| ray_box(origin, dir, &boxes[i]).is_some_and(|t| t < limit)).collect();
        assert_eq!(seen, expect);
        // The limit lowered to each hit: the nearest box, as `ray` finds it.
        let mut nearest: Option<(usize, f32)> = None;
        bvh.ray_each(origin, dir, f32::INFINITY, |i, t| {
            if nearest.is_none_or(|b| t < b.1 || (t == b.1 && i < b.0)) {
                nearest = Some((i, t));
            }
            nearest.map_or(f32::INFINITY, |b| b.1)
        });
        assert_eq!(nearest.map(|b| b.1), bvh.ray(origin, dir, |_| true).map(|b| b.1));
    }
}
