use super::*;
use super::super::scene3d::{SceneFace, SceneWire, TubeFace};
use egui::vec2;
use openecraft_core::parts::vec3::Orbit;

fn camera() -> Camera {
    let orbit = Orbit { yaw: 0.55, pitch: 0.3, dist: 4000.0, target: [300.0, 900.0, 200.0] };
    let (eye, right, up, fwd) = orbit.basis();
    Camera { eye, right, up, fwd, f: 800.0 * 1.3 }
}

#[test]
fn the_matrix_projects_as_the_processor_does() {
    let cam = camera();
    let rect = Rect::from_min_size(Pos2::new(40.0, 60.0), egui::vec2(1200.0, 800.0));
    let m = cam.matrix(rect.size(), 50.0, 20000.0);
    for q in [[0.0, 0.0, 0.0], [600.0, 1800.0, 400.0], [-900.0, 300.0, 2500.0], [300.0, 900.0, 200.0]] {
        let clip: [f32; 4] = std::array::from_fn(|r| (0..4).map(|c| m[c * 4 + r] * [q[0], q[1], q[2], 1.0][c]).sum());
        let (screen, z) = cam.project(rect.center(), q).unwrap();
        let ndc = [clip[0] / clip[3], clip[1] / clip[3], clip[2] / clip[3]];
        let on_screen = rect.center() + egui::vec2(ndc[0] * rect.width() / 2.0, -ndc[1] * rect.height() / 2.0);
        assert!((on_screen - screen).length() < 0.05, "{q:?} {on_screen:?} {screen:?}");
        assert!((clip[3] - z).abs() < 0.01, "depth {} {z}", clip[3]);
        assert!(ndc[2] > -1.0 && ndc[2] < 1.0, "{q:?} {}", ndc[2]);
    }
}

#[test]
fn unprojecting_reverses_the_projection() {
    let cam = camera();
    for q in [[0.0, 0.0, 0.0], [600.0, 1800.0, 400.0], [-900.0, 300.0, 2500.0]] {
        let (screen, z) = cam.project(Pos2::ZERO, q).unwrap();
        let back = cam.unproject(screen.to_vec2(), z);
        assert!((0..3).all(|k| (back[k] - q[k]).abs() < 0.05), "{q:?} {back:?}");
    }
}

#[test]
fn the_depths_reach_from_the_scene_to_its_farthest_corner() {
    let bounds = ([0.0, 0.0, 0.0], [1000.0, 2000.0, 500.0]);
    let (near, far) = depth_range(bounds, [500.0, 1000.0, 3500.0]);
    assert!((near - 2700.0).abs() < 1.0, "{near}");
    let farthest = (500.0f32 * 500.0 + 1000.0 * 1000.0 + 3500.0 * 3500.0).sqrt();
    assert!(far > farthest && far < farthest * 1.05, "{far} {farthest}");
    // Inside a room: from the nearest depth drawn.
    assert_eq!(depth_range(bounds, [500.0, 1000.0, 250.0]).0, NEAR);
}

fn side(normal: V3, hideable: bool) -> SceneSide {
    SceneSide { normal, at: [0.0; 3], inside: 0, hideable, decal: false, glass: false }
}

#[test]
fn walls_seen_from_the_outside_are_translucent_or_left_out() {
    let (outside, inside) = ([0.0, 0.0, 1000.0], [0.0, 0.0, -1000.0]);
    let wall = side([0.0, 0.0, 1.0], true);
    assert_eq!(look(&wall, outside, false, 0.6), Look::Translucent);
    assert_eq!(look(&wall, outside, false, 1.0), Look::Opaque);
    assert_eq!(look(&wall, outside, false, 0.0), Look::Hidden);
    assert_eq!(look(&wall, outside, true, 0.6), Look::Hidden);
    assert_eq!(look(&wall, inside, true, 0.6), Look::Opaque);
    // A door is not one of the walls in front.
    assert_eq!(look(&side([0.0, 0.0, 1.0], false), outside, true, 0.6), Look::Translucent);
}

fn face(n: u8, side: Option<usize>, obj: Option<usize>, decal: bool) -> SceneFace {
    SceneFace { outline: n == 4, decal, ..SceneFace::new([[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]], n, [0.0, 0.0, 1.0], Color32::RED, 1).with_side(side).with_obj(obj) }
}

/// A face of a tube with the corners and colour of [`face`].
fn tube_face(n: u8) -> TubeFace {
    let f = face(n, None, None, false);
    TubeFace::new(f.pts, n, f.normal, Color32::RED)
}

fn line(stripe: Option<Color32>) -> SceneLine {
    SceneLine { a: [0.0; 3], b: [100.0, 0.0, 0.0], color: Color32::BLUE, stripe, least: 1.5, diameter: 2.4, ..Default::default() }
}

#[test]
fn the_scene_goes_to_the_graphics_card_in_parts() {
    let scene = Scene3d {
        faces: vec![face(4, None, None, false), face(3, Some(1), None, false), face(4, None, Some(0), false), face(3, None, None, true), face(3, None, Some(1), false)],
        sides: vec![side([0.0, 0.0, 1.0], true), side([0.0, 0.0, 1.0], true)],
        objects: vec![([0.0; 3], [1.0; 3]); 2],
        ducts: vec![true, false],
        wires: vec![SceneWire { line: line(None), inside: Some(0) }, SceneWire { line: line(Some(Color32::YELLOW)), inside: None }],
        lines: vec![line(None)],
        ..Default::default()
    };
    let g = geometry(&scene, true);
    let s = &g.spans;
    // Quads are two triangles; the device triangle stays with the base.
    assert_eq!((s.base.count, s.decal.count, s.ducts.count), (9, 3, 6));
    assert_eq!(s.sides, vec![Span { first: 18, count: 0 }, Span { first: 18, count: 3 }]);
    assert_eq!(g.faces.len(), 21 * FACE_STRIDE as usize);
    assert_eq!((s.wires.count, s.stripes.count, s.top.count), (12, 6, 6));
    assert_eq!((s.stripes.first, s.top.first), (12, 18));
    assert_eq!(g.lines.len(), 24 * LINE_STRIDE as usize);
    // Each vertex of a face: position, normal, colour with how bright it is lit, tint.
    let at = |i: usize| f32::from_ne_bytes(g.faces[i * 4..i * 4 + 4].try_into().unwrap());
    assert_eq!([at(0), at(1), at(2)], [0.0; 3]);
    assert_eq!(&g.faces[12..16], &[0, 0, 127, 0]);
    let lit = (shade([0.0, 0.0, 1.0]) * 255.0).round() as u8;
    assert_eq!(&g.faces[16..20], &[255, 0, 0, lit]);
    assert_eq!(at(5), -1.0, "no tint");
    assert_eq!([at(6), at(7), at(8)], [1.0, 0.0, 0.0], "the next vertex");
}

#[test]
fn a_tinted_face_carries_its_tint_and_the_texture_its_colour() {
    let mut f = face(3, None, None, false);
    f.tint = 2;
    let f2 = SceneFace { tint: 1500, ..face(3, None, None, false) };
    let g = geometry(&Scene3d { faces: vec![f, f2], ..Default::default() }, true);
    let tint = |v: usize| f32::from_ne_bytes(g.faces[v * 24 + 20..v * 24 + 24].try_into().unwrap());
    assert_eq!((tint(0), tint(2), tint(3)), (2.0, 2.0, 1500.0));
    // Tint 2 in a colour, the others none; the texture covers all tints of the scene.
    let ((w, h), texels) = tint_texels(&[None, None, Some(Color32::from_rgb(10, 20, 30))], 1501);
    assert_eq!((w, h), (TINT_ROW as i32, 2));
    assert_eq!(texels.len(), TINT_ROW * 2 * 4);
    assert_eq!(&texels[8..12], &[10, 20, 30, 255]);
    assert!(texels.iter().enumerate().all(|(i, &b)| (8..12).contains(&i) || b == 0));
    assert_eq!(tint_texels(&[], 0).0, (1, 1));
    // The shader finds a tint in the rows of the texture.
    assert!(FACE_VERTEX.contains(&format!("ivec2(t % {TINT_ROW}, t / {TINT_ROW})")));
    assert!(INSTANCE_VERTEX.contains(&format!("ivec2(t % {TINT_ROW}, t / {TINT_ROW})")));
}

#[test]
fn tubes_go_after_the_faces_of_no_object_as_faces_do() {
    // A tube face takes the bytes of a scene face of its corners and colour.
    let f = SceneFace { color: scene3d_lit(Color32::RED, [0.0, 0.0, 1.0]), ..face(4, None, None, false) };
    let as_face = geometry(&Scene3d { faces: vec![f], ..Default::default() }, true);
    let as_tube = geometry(&Scene3d { tubes: vec![tube_face(4)], ..Default::default() }, true);
    assert_eq!(as_face.faces, as_tube.faces);
    // In the base after the faces of no object and before those of the objects.
    let scene = Scene3d { faces: vec![face(3, None, Some(0), false), face(4, None, None, false)], tubes: vec![tube_face(3)], objects: vec![([0.0; 3], [1.0; 3])], ducts: vec![false], ..Default::default() };
    let g = geometry(&scene, true);
    let tint = |v: usize| f32::from_ne_bytes(g.faces[v * 24 + 20..v * 24 + 24].try_into().unwrap());
    let colour = |v: usize| g.faces[v * 24 + 16];
    assert_eq!(g.spans.base.count, 12);
    assert_eq!(g.spans.objects[0], vec![(0, Span { first: 9, count: 3 })]);
    assert_eq!((colour(0), colour(6), tint(6)), (255, lit_red(), -1.0), "the face of no object, then the tube");
}

fn scene3d_lit(c: Color32, n: V3) -> Color32 {
    super::super::scene3d::lit(c, n)
}

fn lit_red() -> u8 {
    scene3d_lit(Color32::RED, [0.0, 0.0, 1.0]).r()
}

#[test]
fn the_buffers_are_made_at_their_size() {
    for prj in [openecraft_core::sample::demo_project(), openecraft_core::sample::example("pump_room").unwrap()] {
        let an = openecraft_core::analysis::Analysis::build(&prj);
        let mut ui = super::super::PanelUi { show_wires: true, ..Default::default() };
        let shown = ui.shown_3d(&prj, 0);
        let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
        assert!(!scene.round_tubes.is_empty() && !scene.faces.is_empty());
        for instanced in [true, false] {
            let g = geometry(&scene, instanced);
            let lens = [g.faces.len(), g.lines.len(), g.meshes.len(), g.instances.len()];
            assert_eq!(sizes(&scene, &face_buckets(&scene, instanced), instanced), lens);
            assert_eq!(g.faces.capacity(), g.faces.len(), "no room to spare");
            assert_eq!(vertex_bytes(&scene, instanced), lens.iter().sum::<usize>());
        }
    }
}

#[test]
fn the_frustum_round_a_point_holds_what_is_seen_near_it() {
    let cam = camera();
    let size = vec2(1600.0, 900.0);
    // The whole view: within its edges, widened.
    let all = cam.frustum(size, 24.0);
    assert!(all.may_contain(&(cam.unproject(vec2(810.0, -460.0), 900.0), cam.unproject(vec2(810.0, -460.0), 900.0))));
    assert!(!all.may_contain(&(cam.unproject(vec2(830.0, 0.0), 900.0), cam.unproject(vec2(830.0, 0.0), 900.0))));
    let center = Pos2::ZERO;
    for at in [vec2(0.0, 0.0), vec2(300.0, -200.0), vec2(-640.0, 410.0)] {
        let f = cam.frustum_at(at, Vec2::splat(7.0));
        for (dx, dy, inside) in [(0.0, 0.0, true), (6.5, -6.5, true), (-6.9, 3.0, true), (7.5, 0.0, false), (0.0, -8.0, false), (-9.0, 9.0, false)] {
            let q = cam.unproject(at + vec2(dx, dy), 2500.0);
            assert_eq!(f.may_contain(&(q, q)), inside, "{at:?} + ({dx}, {dy})");
            assert!(cam.project(center, q).is_some());
        }
    }
}

#[test]
fn tubes_are_drawn_as_faces_instead_of_their_lines() {
    let tube = SceneLine { tube: true, ..line(Some(Color32::YELLOW)) };
    let scene = Scene3d { tubes: vec![tube_face(3)], wires: vec![SceneWire { line: tube.clone(), inside: None }, SceneWire { line: line(None), inside: None }], lines: vec![tube], ..Default::default() };
    let g = geometry(&scene, true);
    let s = &g.spans;
    assert_eq!(s.base.count, 3);
    assert_eq!((s.wires.count, s.stripes.count, s.top.count), (6, 0, 6));
    // A selected tube stays on top as a thin line (no diameter).
    let diameter = |vertex: i32| {
        let i = vertex as usize * LINE_STRIDE as usize + 40;
        f32::from_ne_bytes(g.lines[i..i + 4].try_into().unwrap())
    };
    assert_eq!((diameter(s.wires.first), diameter(s.top.first)), (2.4, 0.0));
}

fn frame_of(eye: V3, f: f32) -> Frame {
    Frame { camera: Camera { eye, right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], fwd: [0.0, 0.0, 1.0], f }, opacity: 1.0, hide_front: false, background: Color32::BLACK, tints: Vec::new(), highlight: Highlight::default() }
}

const VIEWPORT: Rect = Rect { min: Pos2::ZERO, max: Pos2::new(800.0, 600.0) };

/// Vertices a list of runs draws.
fn vertices(runs: &[Span]) -> Vec<i32> {
    runs.iter().flat_map(|s| s.first..s.first + s.count).collect()
}

#[test]
fn the_runs_drawn_are_the_vertices_of_the_objects_in_view() {
    let scene = super::super::tests::field_of_boxes(30);
    let g = geometry(&scene, true);
    let frame = frame_of([100.0, 30.0, -200.0], 1600.0);
    let p = plan(&scene, &g.spans, &frame, VIEWPORT);
    let seen = super::super::view3d::visible_objects(&scene, &frame.camera, VIEWPORT);
    assert!(seen.iter().any(|&s| s) && seen.iter().any(|&s| !s));
    // Two quads (12 vertices) per object, in the order of the objects: never fewer than those seen.
    let drawn = vertices(&p.runs[0]);
    assert!((0..scene.objects.len()).filter(|&o| seen[o]).flat_map(|o| o as i32 * 12..o as i32 * 12 + 12).all(|v| drawn.contains(&v)));
    assert!(p.runs[0].len() <= MAX_RUNS);
    assert!(p.runs[1].is_empty() && p.runs[2].is_empty());
}

#[test]
fn a_full_view_draws_everything_in_one_run() {
    let scene = super::super::tests::field_of_boxes(30);
    let g = geometry(&scene, true);
    let p = plan(&scene, &g.spans, &frame_of([400.0, 300.0, -20000.0], 800.0), VIEWPORT);
    assert_eq!(p.runs[0], vec![g.spans.base]);
}

#[test]
fn what_belongs_to_no_object_is_always_drawn() {
    // Ten objects of 3,000 vertices after 300 of no object.
    let whole = Span { first: 10, count: 30_300 };
    let grouped: Vec<(usize, Span)> = (0..10).map(|o| (o, Span { first: 310 + o as i32 * 3000, count: 3000 })).collect();
    let mut seen = vec![false; 10];
    assert_eq!(runs(whole, &grouped, &seen), vec![Span { first: 10, count: 300 }]);
    seen[9] = true;
    assert_eq!(runs(whole, &grouped, &seen), vec![Span { first: 10, count: 300 }, grouped[9].1]);
    assert_eq!(runs(whole, &grouped, &[true; 10]), vec![whole]);
    assert_eq!(runs(Span { first: 4, count: 3 }, &[], &[]), vec![Span { first: 4, count: 3 }]);
    assert!(runs(Span { first: 4, count: 0 }, &[], &[]).is_empty());
}

/// `n` objects of `size` vertices each, `gap` vertices apart, after 10 of no object.
fn spread(n: usize, size: i32, gap: i32) -> (Span, Vec<(usize, Span)>) {
    let grouped: Vec<_> = (0..n).map(|o| (o, Span { first: 10 + o as i32 * (size + gap), count: size })).collect();
    (Span { first: 0, count: 10 + n as i32 * (size + gap) }, grouped)
}

#[test]
fn runs_with_small_gaps_are_merged() {
    let (whole, grouped) = spread(100, 12, 500);
    let mut seen = vec![false; 100];
    seen[10] = true;
    seen[12] = true;
    seen[50] = true;
    let r = runs(whole, &grouped, &seen);
    // Objects 10 and 12 are 1,012 vertices apart; 50 is far enough to stay alone.
    assert_eq!(r, vec![Span { first: 0, count: 10 }, Span { first: grouped[10].1.first, count: 12 + 2 * 512 }, grouped[50].1]);
}

#[test]
fn too_many_runs_draw_the_whole_part_in_one_call() {
    let (whole, grouped) = spread(2000, 12, 3000);
    let mut seen = vec![false; 2000];
    (0..MAX_RUNS + 1).for_each(|i| seen[i * 20 + 1] = true);
    assert_eq!(runs(whole, &grouped, &seen), vec![whole]);
    seen.fill(false);
    (0..MAX_RUNS - 1).for_each(|i| seen[i * 20 + 1] = true);
    assert_eq!(runs(whole, &grouped, &seen).len(), MAX_RUNS);
}

#[test]
fn a_large_share_draws_the_whole_part_in_one_call() {
    let (whole, grouped) = spread(10, 3000, 0);
    let mut seen = [false; 10];
    seen[..6].fill(true);
    assert_eq!(runs(whole, &grouped, &seen).len(), 1);
    assert!(runs(whole, &grouped, &seen)[0].count < whole.count);
    seen[6..8].fill(true);
    assert_eq!(runs(whole, &grouped, &seen), vec![whole]);
}

#[test]
fn the_runs_cover_every_object_seen() {
    // Pseudo-random views of objects of different sizes, in every regime.
    let mut state = 7u64;
    let mut next = |m: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) % m
    };
    for gap in [0, 500, 5000] {
        for odds in [1, 5, 50] {
            let (mut at, mut grouped) = (10, Vec::new());
            for o in 0..300 {
                let count = 6 + next(60) as i32;
                grouped.push((o, Span { first: at, count }));
                at += count + gap;
            }
            let whole = Span { first: 0, count: at };
            let seen: Vec<bool> = (0..300).map(|_| next(100) < odds).collect();
            let drawn = vertices(&runs(whole, &grouped, &seen));
            for &(o, s) in &grouped {
                if seen[o] {
                    assert!((s.first..s.first + s.count).all(|v| drawn.contains(&v)), "{gap} {odds} {o}");
                }
            }
            assert!(drawn.windows(2).all(|w| w[0] < w[1]));
        }
    }
}

#[test]
fn faces_are_grouped_by_object_without_changing_what_is_drawn() {
    let mut scene = Scene3d { faces: vec![face(3, None, Some(1), false), face(4, None, None, false), face(3, None, Some(0), false), face(3, None, Some(1), false)], ..Default::default() };
    scene.objects = vec![([0.0; 3], [1.0; 3]); 2];
    scene.ducts = vec![false; 2];
    let g = geometry(&scene, true);
    assert_eq!(g.spans.base, Span { first: 0, count: 15 });
    assert_eq!(g.spans.objects[0], vec![(0, Span { first: 6, count: 3 }), (1, Span { first: 9, count: 6 })]);
}

/// The processor's share of a frame at 10,000 boxes, zoomed out and zoomed in:
/// `cargo test -p openecraft-canvas --release -- --ignored --nocapture bench_gpu_frame`
#[test]
#[ignore]
fn bench_gpu_frame_of_a_large_layout() {
    let ordered = super::super::tests::field_of_boxes(100);
    // The same boxes with their objects in a shuffled (fixed seed) order, as in a project
    // whose items are not in space order.
    let mut perm: Vec<usize> = (0..ordered.objects.len()).collect();
    let mut state = 12345u64;
    for i in (1..perm.len()).rev() {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        perm.swap(i, (state >> 33) as usize % (i + 1));
    }
    let mut shuffled = super::super::tests::field_of_boxes(100);
    for (i, &p) in perm.iter().enumerate() {
        shuffled.objects[p] = ordered.objects[i];
        shuffled.ducts[p] = ordered.ducts[i];
    }
    shuffled.faces.iter_mut().for_each(|f| *f = f.with_obj(f.obj().map(|o| perm[o])));
    shuffled.bvh = openecraft_core::parts::bvh::Bvh::build(&shuffled.objects);
    shuffled.index_picks();
    for (name, scene) in [("ordered", &ordered), ("shuffled", &shuffled)] {
        let g = geometry(scene, true);
        for f in [900.0, 5000.0] {
            let frame = frame_of([500.0, 120.0, -300.0], f);
            let n = 200;
            let t = std::time::Instant::now();
            let mut p = plan(scene, &g.spans, &frame, VIEWPORT);
            for _ in 1..n {
                p = plan(scene, &g.spans, &frame, VIEWPORT);
            }
            let cpu = t.elapsed() / n;
            let drawn: i32 = p.runs[0].iter().map(|s| s.count).sum();
            println!("{name}, f {f}: plan {cpu:?}; {} draw calls, {drawn} of {} vertices drawn (before: 1 call, all)", p.runs[0].len(), g.spans.base.count);
        }
    }
}

/// A scene of three faces of the tints 0, 1 and none, and the instances of one mesh of two
/// triangles for the tints 0 and 2 (objects 0 and none) and of another for tint 1 (object 1).
fn instanced_scene() -> Scene3d {
    use super::super::instancing::{Instance, Instances, Mesh};
    use super::super::scene3d::Tint;
    let tinted = |t: u32| SceneFace { tint: t, ..face(3, None, None, false) };
    let tri = |z: f32| [[0.0, 0.0, z], [1.0, 0.0, z], [0.0, 1.0, z]];
    let map = [[1.0, 0.0, 0.0, 5.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
    let instance = |mesh: usize, tint: u32, obj: Option<usize>| Instance { mesh, map, base: Color32::GREEN, all: tint == 2, tint, obj };
    Scene3d {
        faces: vec![tinted(0), tinted(1), tinted(NO_TINT)],
        tints: vec![Tint::Item((0, 1)); 3],
        instances: Instances {
            meshes: vec![Mesh { tris: vec![tri(0.0), [[0.0; 3], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]], colors: vec![None, Some([1, 2, 3])] }, Mesh { tris: vec![tri(1.0)], colors: vec![None] }],
            instances: vec![instance(0, 0, Some(0)), instance(1, 1, Some(1)), instance(0, 2, None)],
        },
        ..Default::default()
    }
}

#[test]
fn models_drawn_as_instances_leave_the_faces() {
    let scene = instanced_scene();
    let g = geometry(&scene, true);
    // Only the face without a tint of an instance is drawn on its own.
    assert_eq!(g.spans.base.count, 3);
    assert_eq!(g.faces.len(), 3 * FACE_STRIDE as usize);
    assert_eq!(g.spans.meshes, vec![Span { first: 0, count: 6 }, Span { first: 6, count: 3 }]);
    assert_eq!(g.meshes.len(), 9 * MESH_STRIDE as usize);
    // A vertex of a mesh: position, normal, its own colour (255: it has one).
    assert_eq!(&g.meshes[12..20], &[0, 0, 127, 0, 0, 0, 0, 0]);
    assert_eq!(&g.meshes[3 * 20 + 12..3 * 20 + 20], &[127, 0, 0, 0, 1, 2, 3, 255]);
    // The instances mesh by mesh: map, colour (255: for all), tint.
    assert_eq!(g.spans.instances, vec![(0, Some(0)), (0, None), (1, Some(1))]);
    assert_eq!(g.instances.len(), 3 * INSTANCE_STRIDE);
    let f = |i: usize, k: usize| f32::from_ne_bytes(g.instances[i * INSTANCE_STRIDE + k * 4..i * INSTANCE_STRIDE + k * 4 + 4].try_into().unwrap());
    assert_eq!((f(0, 3), f(0, 13), f(1, 13), f(2, 13)), (5.0, 0.0, 2.0, 1.0));
    assert_eq!(&g.instances[INSTANCE_STRIDE + 48..INSTANCE_STRIDE + 52], &[0, 255, 0, 255]);
    // Without instances all faces are drawn.
    let plain = geometry(&scene, false);
    assert_eq!((plain.spans.base.count, plain.meshes.len(), plain.instances.len()), (9, 0, 0));
}

#[test]
fn instances_out_of_view_are_left_out() {
    let g = geometry(&instanced_scene(), true);
    assert_eq!(visible_instances(&g.spans, &[true, true]), (vec![0, 1, 2], vec![(0, 0, 2), (1, 2, 1)]));
    // Object 0 out of view: the instance of no object stays.
    assert_eq!(visible_instances(&g.spans, &[false, true]), (vec![1, 2], vec![(0, 0, 1), (1, 1, 1)]));
    assert_eq!(visible_instances(&g.spans, &[false, false]), (vec![1], vec![(0, 0, 1)]));
}

#[test]
fn a_highlight_makes_only_the_lines_again() {
    use super::super::scene3d::{Looks, SceneWay, Top, WayOf};
    let mut scene = Scene3d::default();
    for wi in 0..2 {
        let points = vec![[0.0, wi as f32 * 10.0, 0.0], [100.0, wi as f32 * 10.0, 0.0]];
        let looks = Looks { least: [3.5, 1.0], dimmed: (Color32::DARK_BLUE, None) };
        scene.ways.push(SceneWay { of: WayOf::Wire(wi), looks, top: Some(Top::Line { points: points.clone(), diameter: 0.0 }) });
        scene.wires.push(SceneWire { line: SceneLine { a: points[0], b: points[1], way: wi as u32, ..line(Some(Color32::YELLOW)) }, inside: None });
    }
    let (_, [wires, stripes, top]) = lines(&scene, &Highlight::default(), 0);
    assert_eq!((wires.count, stripes.count, top.count), (12, 12, 0));
    // The first selected: on top, the other dimmed without its stripe.
    let (data, [wires, stripes, top]) = lines(&scene, &Highlight { wire: Some(0), ..Default::default() }, 0);
    assert_eq!((wires.count, stripes.count, top.count), (6, 0, 6));
    let color = |v: i32| &data[v as usize * LINE_STRIDE as usize + 24..v as usize * LINE_STRIDE as usize + 28];
    let least = |v: i32| f32::from_ne_bytes(data[v as usize * LINE_STRIDE as usize + 36..][..4].try_into().unwrap());
    assert_eq!((color(wires.first), least(wires.first)), (&Color32::DARK_BLUE.to_array()[..], 1.0));
    assert_eq!((color(top.first), least(top.first)), (&super::super::wire_highlight().to_array()[..], 3.5));
}
