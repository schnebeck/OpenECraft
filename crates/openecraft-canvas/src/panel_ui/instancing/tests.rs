use super::*;
use egui::Color32;

/// A model of `n` triangles, none in a plane, some with their own colour.
fn model(n: usize) -> Vec<(Tri, Option<[u8; 3]>)> {
    (0..n)
        .map(|i| {
            let f = i as f32;
            let t = [[f, 0.5 * f, 1.0], [f + 2.0, 1.0, 0.3 * f], [f, 3.0 + f, 2.0 + 0.1 * f]];
            (t, (i % 3 == 0).then_some([200, 10, 10]))
        })
        .collect()
}

/// `m` applied to every corner of `tris`.
fn mapped(m: &Affine, tris: &[(Tri, Option<[u8; 3]>)]) -> Vec<(Tri, Option<[u8; 3]>)> {
    tris.iter().map(|(t, c)| (t.map(|q| apply(m, q)), *c)).collect()
}

/// Turned about z by 90°, mirrored in y, stretched along x and moved far out.
const MAP: Affine = [[0.0, -1.0, 0.0, 30_000.0], [-1.5, 0.0, 0.0, 120.0], [0.0, 0.0, 1.0, -800.0]];

#[test]
fn an_affine_map_is_found_from_the_corners() {
    let a: Vec<Tri> = model(30).into_iter().map(|t| t.0).collect();
    let b: Vec<Tri> = mapped(&MAP, &model(30)).into_iter().map(|t| t.0).collect();
    let m = fit(&a, &b).expect("a map");
    for (p, q) in a.iter().flatten().zip(b.iter().flatten()) {
        assert!(apply(&m, *p).iter().zip(q).all(|(x, y)| (x - y).abs() < 0.02), "{p:?} {q:?}");
    }
    // Not for corners another map does not reach, flat ones or another number of them.
    let mut bent = b.clone();
    bent[7][1][2] += 1.0;
    assert!(fit(&a, &bent).is_none());
    let flat: Vec<Tri> = a.iter().map(|t| t.map(|q| [q[0], q[1], 0.0])).collect();
    assert!(fit(&flat, &flat).is_none());
    assert!(fit(&a, &b[1..]).is_none());
    // Nor is a model missed whose sampled corners lie flat and the others do not.
    let mut plate: Vec<Tri> = (0..100).map(|i| {
        let f = i as f32;
        [[f, (i * 7 % 13) as f32, 0.0], [f + 2.0, 1.0, 0.0], [f, 3.0 + (i % 5) as f32, 0.0]]
    }).collect();
    plate[1][1][2] = 50.0;
    assert_eq!(plate.iter().flatten().step_by(300 / SAMPLE).filter(|q| q[2] != 0.0).count(), 0);
    let moved: Vec<Tri> = plate.iter().map(|t| t.map(|q| apply(&MAP, q))).collect();
    assert!(fit(&plate, &moved).is_some());
}

#[test]
fn a_mapped_normal_points_as_the_normal_of_the_mapped_triangle() {
    for (t, _) in model(30) {
        let n = tri_normal(&t);
        let world = t.map(|q| apply(&MAP, q));
        let expected = tri_normal(&world);
        let got = norm(normal(&MAP, n));
        assert!(got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-4), "{got:?} {expected:?}");
    }
}

#[test]
fn models_of_one_shape_share_a_mesh() {
    let mut i = Instancer::default();
    let base = Color32::from_rgb(170, 186, 210);
    let add = |i: &mut Instancer, m: &[(Tri, Option<[u8; 3]>)], base: Color32, all: bool, tint: u32, obj: Option<usize>| {
        let (tris, colors): (Vec<Tri>, Vec<Option<[u8; 3]>>) = m.iter().copied().unzip();
        i.add(&tris, &colors, base, all, tint, obj)
    };
    let identity: Affine = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
    assert!(add(&mut i, &model(30), base, false, 0, Some(0)));
    assert!(add(&mut i, &mapped(&MAP, &model(30)), Color32::RED, true, 1, Some(1)));
    // Another shape: a mesh of its own, drawn once only and so left out at the end.
    assert!(add(&mut i, &mapped(&identity, &model(40)), base, false, 2, None));
    // Too small to be worth a draw call.
    assert!(!add(&mut i, &model(MIN_TRIANGLES - 1), base, false, 3, None));
    let out = i.finish();
    assert_eq!(out.meshes.len(), 1);
    assert_eq!(out.instances.iter().map(|i| (i.mesh, i.tint, i.all, i.obj)).collect::<Vec<_>>(), vec![(0, 0, false, Some(0)), (0, 1, true, Some(1))]);
    // Each instance draws its triangles where they were, with their own colours.
    for (inst, placed) in out.instances.iter().zip([model(30), mapped(&MAP, &model(30))]) {
        let mesh: Vec<(Tri, Option<[u8; 3]>)> = out.meshes[0].tris.iter().copied().zip(out.meshes[0].colors.iter().copied()).collect();
        let drawn = mapped(&inst.map, &mesh);
        for ((a, ca), (b, cb)) in drawn.iter().zip(&placed) {
            assert_eq!(ca, cb);
            assert!(a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| (x - y).abs() < 0.05), "{a:?} {b:?}");
        }
    }
}

#[test]
fn shapes_alike_that_no_map_joins_stop_after_a_few_meshes() {
    let mut i = Instancer::default();
    for k in 0..MAX_TRIES + 2 {
        let mut m = model(30);
        m[5].0[2][1] += k as f32 * 3.7;
        m[9].0[0][2] -= k as f32 * 1.3;
        let (tris, colors): (Vec<Tri>, Vec<Option<[u8; 3]>>) = m.into_iter().unzip();
        assert_eq!(i.add(&tris, &colors, Color32::GRAY, false, k as u32, None), k < MAX_TRIES, "{k}");
    }
    assert!(i.finish().meshes.is_empty(), "each drawn once");
}

#[test]
fn a_model_in_other_colours_is_not_an_instance() {
    let mut i = Instancer::default();
    let (tris, colors): (Vec<Tri>, Vec<Option<[u8; 3]>>) = model(100).into_iter().unzip();
    assert!(i.add(&tris, &colors, Color32::GRAY, false, 0, None));
    // A colour the key's sample skips.
    let mut other = colors.clone();
    other[1] = Some([0, 0, 255]);
    assert!(i.add(&tris, &other, Color32::GRAY, false, 1, None));
    assert!(i.finish().meshes.is_empty(), "each drawn once");
}
