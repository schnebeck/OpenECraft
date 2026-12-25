use super::*;
use super::super::{wire_look, WireColors};

#[test]
fn duct_fingers_a_tube_passes_through_are_left_out() {
    // Two fingers of a duct; a cable passes through the first, beside the second.
    let duct = ([0.0, 0.0, 0.0], [100.0, 60.0, 60.0]);
    let fingers = vec![(0, 0..6, ([10.0, 0.0, 20.0], [16.0, 2.0, 60.0])), (0, 6..12, ([60.0, 0.0, 20.0], [66.0, 2.0, 60.0]))];
    let through = vec![([13.0, -50.0, 40.0], [13.0, 30.0, 40.0])].into_iter().map(|(a, b)| (vec![a, b], 4.0)).collect::<Vec<_>>();
    assert_eq!(fingers_hit(&fingers, &through, &[duct]), vec![0]);
    // Touching it with its thickness is enough; far away nothing.
    let touching = vec![(vec![[21.0, -50.0, 40.0], [21.0, 30.0, 40.0]], 6.0)];
    assert_eq!(fingers_hit(&fingers, &touching, &[duct]), vec![0]);
    let away = vec![(vec![[40.0, -50.0, 40.0], [40.0, 30.0, 40.0]], 4.0)];
    assert!(fingers_hit(&fingers, &away, &[duct]).is_empty());
}

#[test]
fn wires_along_the_plate_go_over_what_stands_in_their_way() {
    // A run 30 mm in front of the plate crosses a busbar 20 .. 70 mm in front of it.
    let busbar = ([100.0, 0.0, 20.0], [200.0, 50.0, 70.0]);
    let way = over(&[[0.0, 25.0, 30.0], [300.0, 25.0, 30.0]], &[busbar], &[], 1.5, 0.0);
    assert_eq!((way[0], way[way.len() - 1]), ([0.0, 25.0, 30.0], [300.0, 25.0, 30.0]));
    assert!(way.iter().any(|q| q[2] >= 72.5), "in front of it: {way:?}");
    for s in way.windows(2) {
        assert!(vec3::segment_in_box(s[0], s[1], ([98.5, -1.5, 18.5], [201.5, 51.5, 71.5])).is_none(), "{way:?}");
    }
    // Beside it nothing changes.
    let beside = [[0.0, 80.0, 30.0], [300.0, 80.0, 30.0]];
    assert_eq!(over(&beside, &[busbar], &[], 1.5, 0.0), beside.to_vec());
}

#[test]
fn wires_leave_their_own_devices_at_the_height_of_their_connection_points() {
    // A way along the plate (z 5) from a connection point inside the device (box x 0 ..
    // 50, y 0 .. 80) out to x 100: it leaves at the height of the connection point (60).
    let mut way = vec![[25.0, 70.0, 5.0], [25.0, 100.0, 5.0], [100.0, 100.0, 5.0]];
    leave_device(&mut way, ([0.0, 0.0, 0.0], [50.0, 80.0, 70.0]), 60.0);
    assert_eq!(way, vec![[25.0, 100.0, 60.0], [25.0, 100.0, 5.0], [100.0, 100.0, 5.0]]);
    // Nothing inside the device or all of it: as it is.
    let outside = vec![[60.0, 100.0, 5.0], [100.0, 100.0, 5.0]];
    let mut same = outside.clone();
    leave_device(&mut same, ([0.0, 0.0, 0.0], [50.0, 80.0, 70.0]), 60.0);
    assert_eq!(same, outside);
}

#[test]
fn wires_leave_the_openings_of_their_connection_points_along_their_axes() {
    // Out of an opening at z 80 pointing +y, to the duct depth (z 50) and on along +y:
    // out along the axis, down, on without going back.
    let mut way = vec![[454.0, 1640.0, 50.0], [454.0, 1745.0, 50.0]];
    out_of_terminal(&mut way, [454.0, 1640.0, 80.0], Some([0.0, 1.0, 0.0]), 9.0);
    assert_eq!(way, vec![[454.0, 1649.0, 80.0], [454.0, 1649.0, 50.0], [454.0, 1745.0, 50.0]]);
    // A second point right below the first one is no stretch of its own (it made the
    // way go out and back, laid out with a corner far away).
    let mut doubled = vec![[454.0, 1640.0, 50.0], [454.0, 1640.3, 50.0], [454.0, 1745.0, 50.0]];
    out_of_terminal(&mut doubled, [454.0, 1640.0, 80.0], Some([0.0, 1.0, 0.0]), 9.0);
    assert_eq!(doubled, way);
}

#[test]
fn wires_come_down_before_the_ducts_not_through_their_covers() {
    // A run at duct depth (z 30) crosses a device (z up to 70) standing right before a
    // duct (y 100 .. 150, 60 deep): it comes down before the wall of the duct, not into
    // it through its cover.
    let device = ([100.0, 0.0, 0.0], [200.0, 100.0, 70.0]);
    let duct = ([0.0, 100.0, 0.0], [300.0, 150.0, 60.0]);
    let way = over(&[[150.0, -50.0, 30.0], [150.0, 125.0, 30.0]], &[device], &[duct], 1.5, 0.0);
    let down = way.windows(2).find(|s| s[0][2] > 30.0 && s[1][2] == 30.0).expect("comes down");
    assert!(down[1][1] <= 100.0, "{way:?}");
    assert_eq!(way[way.len() - 1], [150.0, 125.0, 30.0]);
    // Without the duct it comes down right behind the device.
    let plain = over(&[[150.0, -50.0, 30.0], [150.0, 125.0, 30.0]], &[device], &[], 1.5, 0.0);
    assert!(plain.windows(2).any(|s| s[0][2] > 30.0 && s[1][2] == 30.0 && s[1][1] > 100.0), "{plain:?}");
}

#[test]
fn wires_come_down_to_the_duct_before_its_wall() {
    // Out of a device (connection point at y 200, z 150) to a duct (y 0 .. 80, 100 deep)
    // whose depth the way runs at: it comes down just before the wall of the duct, not
    // inside the duct through its cover.
    let duct = ([0.0, 0.0, 20.0], [600.0, 80.0, 100.0]);
    let mut along = vec![[300.0, 40.0, 150.0], [300.0, 40.0, 50.0], [100.0, 40.0, 50.0]];
    down_before_duct(&mut along, [300.0, 200.0, 150.0], &[duct], 1.5);
    assert_eq!(along[0][2], 150.0);
    assert!(along[0][1] >= 80.0 + 2.0 && along[0][1] < 90.0, "{along:?}");
    assert_eq!(along[1], [along[0][0], along[0][1], 50.0]);
    assert_eq!(&along[2..], &[[300.0, 40.0, 50.0], [100.0, 40.0, 50.0]]);
    // Outside the ducts it stays as it is.
    let mut plain = vec![[300.0, 140.0, 150.0], [300.0, 140.0, 50.0]];
    down_before_duct(&mut plain, [300.0, 200.0, 150.0], &[duct], 1.5);
    assert_eq!(plain, vec![[300.0, 140.0, 150.0], [300.0, 140.0, 50.0]]);
}

#[test]
fn wire_ends_are_cut_off_the_way() {
    use openecraft_core::production::{EndPiece, EndShape, Termination};
    let way = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 100.0, 0.0]];
    let (red, grey) = (Color32::RED, Color32::GRAY);
    let round = |length: f32, diameter: f32, c: Color32| (EndPiece { length, diameter, color: [0; 3], shape: EndShape::Round }, c);
    // A ferrule (sleeve and collar) at the first end, the bare conductor at the last.
    let ends = [EndLook { pieces: vec![round(8.0, 1.8, grey), round(6.0, 3.8, red)], straight: 14.0, ..Default::default() }, EndLook { pieces: vec![round(8.0, 1.6, Color32::BROWN)], straight: 0.0, ..Default::default() }];
    let up = [0.0, 0.0, 1.0];
    let pieces = with_ends(&way, 3.0, Color32::BLUE, None, &ends, up);
    let looks: Vec<(f32, f32, Color32)> = pieces.iter().map(|p| (vec3::path_length(&p.path), p.diameter, p.color)).collect();
    assert_eq!(looks.len(), 4);
    assert_eq!((looks[0].1, looks[0].2, looks[1].1, looks[1].2), (1.8, grey, 3.8, red));
    assert!((looks[0].0 - 8.0).abs() < 1e-4 && (looks[1].0 - 6.0).abs() < 1e-4, "{looks:?}");
    assert_eq!((looks[2].1, looks[2].2), (3.0, Color32::BLUE));
    assert!((looks[2].0 - 178.0).abs() < 1e-3, "{looks:?}");
    assert_eq!(pieces[0].path[0], way[0]);
    assert_eq!(pieces[3].path.last(), Some(&way[2]));
    assert!((looks[3].0 - 8.0).abs() < 1e-4 && looks[3].2 == Color32::BROWN);
    assert!(pieces.iter().all(|p| p.flat.is_empty()));
    // Too short for its ends: drawn without them.
    let short = [[0.0, 0.0, 0.0], [20.0, 0.0, 0.0]];
    assert_eq!(with_ends(&short, 3.0, Color32::BLUE, None, &ends, up).len(), 1);
    // The look of a wire end: ferrule or bare copper, as the layout sets.
    let mut prj = openecraft_core::sample::demo_project();
    let wire_ends = openecraft_core::production::Ends::default();
    let rgb = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
    let colors = |look: &EndLook| look.iter().map(|p| p.1).collect::<Vec<_>>();
    assert_eq!(colors(&wire_end(&prj, &wire_ends, "-K1:1", "-X1:1", "1.5 mm²")), vec![rgb(openecraft_core::production::SLEEVE_RGB), rgb([35, 35, 38])]);
    // The ferrule does not bend: the wire runs straight out as far as it reaches.
    assert_eq!(wire_end(&prj, &wire_ends, "-K1:1", "-X1:1", "1.5 mm²").straight, 14.0);
    prj.layout.ferrules = false;
    assert_eq!(colors(&wire_end(&prj, &wire_ends, "-K1:1", "-X1:1", "1.5 mm²")), vec![rgb(openecraft_core::production::COPPER_RGB)]);
    assert_eq!(wire_end(&prj, &wire_ends, "-K1:1", "-X1:1", "1.5 mm²").straight, 0.0);
    assert!(wire_end(&prj, &wire_ends, "-K1:1", "-X1:1", "").is_empty());
    // A ring terminal chosen for the last end: its flat ring lies round the end of the
    // way, across `up`.
    openecraft_core::production::set_termination(&mut prj, "-K1:1", "", Some(Termination::Ring));
    // Two wires sharing a twin ferrule: it is shown at the first of them, the other one
    // shows only its conductor in it.
    let pair = openecraft_core::production::Ends::of([("-X9:1", "-K8:1"), ("-X9:1", "-K9:1")].map(|(a, b)| (a.to_string(), b.to_string(), "1.5 mm²".to_string())));
    prj.layout.ferrules = true;
    openecraft_core::production::choose_termination(&mut prj, &pair, "-X9:1", "-K8:1", Some(Termination::TwinFerrule));
    assert_eq!(colors(&wire_end(&prj, &pair, "-X9:1", "-K8:1", "1.5 mm²"))[0], rgb(openecraft_core::production::SLEEVE_RGB));
    assert_eq!(colors(&wire_end(&prj, &pair, "-X9:1", "-K9:1", "1.5 mm²")), vec![rgb(openecraft_core::production::COPPER_RGB)]);
    let ring = wire_end(&prj, &wire_ends, "-K1:1", "-X1:1", "1.5 mm²");
    assert!(matches!(ring[0].0.shape, EndShape::Ring { .. }));
    let pieces = with_ends(&way, 3.0, Color32::BLUE, None, &[EndLook::default(), ring], up);
    let tip = pieces.last().unwrap();
    assert!(!tip.flat.is_empty());
    let near = |v: &V3| vec3::length(sub(*v, way[2])) <= 8.0;
    assert!(tip.flat.iter().flatten().all(near), "round the connection point");
    assert!(tip.flat.iter().flatten().all(|v| v[2].abs() <= 0.5), "flat across up");
}

#[test]
fn ways_to_the_door_turn_with_it_and_bend_over_the_hinge() {
    // A way from the door (open at DOOR_OPEN_ANGLE) over the hinge loop into the
    // enclosure; hinge on the left front edge at the origin.
    let left = panel::DoorLeaf { x: 0.0, w: 400.0, hinge: panel::DoorHinge::Left };
    let right = panel::DoorLeaf { hinge: panel::DoorHinge::Right, ..left };
    let open = |q: V3| door_swing_dir(&left, DOOR_OPEN_ANGLE, q);
    let at = [open([300.0, 500.0, -15.0]), open([20.0, 500.0, -15.0]), [20.0, 400.0, -45.0], [60.0, 400.0, -200.0]];
    let door: Vec<DoorPoint> = at.iter().zip([1.0, 1.0, 0.0, 0.0]).map(|(&at, share)| DoorPoint { at, share, hinge: [0.0; 3], axis: [0.0, -1.0, 0.0], looped: true }).collect();
    // Closed: the part on the door where the closed door has it, the part inside stays.
    let closed = with_door(&at, &door, -DOOR_OPEN_ANGLE);
    let n = closed.len();
    for (q, want) in [closed[0], closed[1], closed[n - 2], closed[n - 1]].iter().zip([[300.0, 500.0, -15.0], [20.0, 500.0, -15.0], at[2], at[3]]) {
        assert!(vec3::dist(*q, want) < 1e-3, "{q:?} {want:?}");
    }
    // Round the hinge between them, however far the door is open: not much nearer to its axis
    // than its ends are, and in front of the cabinet, not through its side.
    for open in [0.0, DOOR_OPEN_ANGLE, std::f32::consts::PI] {
        let round = with_door(&at, &door, open - DOOR_OPEN_ANGLE);
        let round = &round[1..round.len() - 1];
        assert!(round.iter().all(|q| q[0].hypot(q[2]) > 20.0 && q[0].hypot(q[2]) < 49.3), "{round:?}");
        assert!(round.iter().all(|q| q[0] > 0.0 || q[2] > 0.0), "{round:?}");
    }
    // Over the hinge loop it turns part of the way.
    let mid = vec3::scale(vec3::add(at[1], at[2]), 0.5);
    let bent = with_door(&[mid], &door, -DOOR_OPEN_ANGLE)[0];
    assert!((bent[0].hypot(bent[2]) - (25.0 + 2425.0_f32.sqrt()) / 2.0).abs() < 1e-2 && (bent[1] - 450.0).abs() < 1e-3, "{bent:?}");
    // Without the loop only the points it has: between door and cabinet straight.
    let door: Vec<DoorPoint> = door.iter().map(|d| DoorPoint { looped: false, ..*d }).collect();
    assert_eq!((with_door(&at, &door, 0.0), with_door(&at, &door, -DOOR_OPEN_ANGLE).len()), (at.to_vec(), at.len()));
    let bent = with_door(&[mid], &door, -DOOR_OPEN_ANGLE)[0];
    let half = door_swing_dir(&left, -DOOR_OPEN_ANGLE / 2.0, mid);
    assert!(vec3::dist(bent, half) < 1e-3, "{bent:?} {half:?}");
    // Right hinge: mirrored.
    let q = door_swing_dir(&right, 0.5, [-100.0, 0.0, -10.0]);
    let m = door_swing_dir(&left, 0.5, [100.0, 0.0, -10.0]);
    assert!(vec3::dist(q, [-m[0], m[1], m[2]]) < 1e-4);
    assert!(vec3::dist(turn_about([-100.0, 0.0, -10.0], [0.0; 3], [0.0, 1.0, 0.0], 0.5), q) < 1e-3);
}

#[test]
fn the_selection_and_what_is_linked_to_it_colour_their_tints() {
    let tints = vec![Tint::Item((0, 1)), Tint::Drive((0, 1)), Tint::Item((1, 1)), Tint::Item((0, 2)), Tint::Drive((1, 2)), Tint::Item((0, 3))];
    let scene = Scene3d { tints, ..Default::default() };
    let mut ui = PanelUi::default();
    assert!(ui.tints_3d(&scene, 0, &Highlight::default()).is_empty(), "nothing highlighted");
    ui.selection.insert(1);
    ui.linked.extend([1, 2]);
    let (selected, linked) = (Some(crate::env::selection(Color32::from_rgb(255, 150, 40))), Some(wire_highlight()));
    // The selection in the enclosure shown (a drive too), before what is linked; a drive is
    // never linked.
    assert_eq!(ui.tints_3d(&scene, 0, &Highlight::default()), vec![selected, selected, linked, linked, None, None]);
    assert_eq!(ui.tints_3d(&scene, 1, &Highlight::default()), vec![linked, None, selected, linked, None, None]);
}

#[test]
fn a_selected_item_takes_its_colour_on_all_faces_but_the_openings_of_its_connection_points() {
    // The demo without the 3D models of its parts: its devices are boxes with openings.
    let mut prj = openecraft_core::sample::demo_project();
    prj.parts.iter_mut().for_each(|p| p.model_3d = None);
    let an = Analysis::build(&prj);
    let mut ui = PanelUi::default();
    let shown = ui.shown_3d(&prj, 0);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    // A device drawn as a box with the openings of its connection points.
    let opening = scene.faces.iter().find(|f| f.decal && f.item().is_some() && f.color == lit(OPENING_COLOR, f.normal)).expect("an opening");
    let (k, id) = opening.item().unwrap();
    ui.selection.insert(id);
    let tints = ui.tints_3d(&scene, k, &Highlight::default());
    let selected = crate::env::selection(Color32::from_rgb(255, 150, 40));
    let faces: Vec<&SceneFace> = scene.faces.iter().filter(|f| f.item() == Some((k, id))).collect();
    let (openings, own): (Vec<&SceneFace>, Vec<&SceneFace>) = faces.iter().partition(|f| f.tint == NO_TINT);
    assert!(!openings.is_empty() && openings.iter().all(|f| f.decal && f.color == lit(OPENING_COLOR, f.normal)));
    assert!(!own.is_empty() && own.iter().all(|f| tints[f.tint as usize] == Some(selected)));
    // No other face takes the colour.
    assert_eq!(scene.faces.iter().filter(|f| tints.get(f.tint as usize).is_some_and(Option::is_some)).count(), own.len());
}

#[test]
fn models_of_the_same_shape_are_instances_drawn_where_and_as_their_faces_are() {
    use super::super::instancing::{apply, normal};
    use openecraft_core::sample::{layout_bench_project, BENCH_SEED};
    let prj = layout_bench_project(12, BENCH_SEED);
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { show_site: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, 0);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    let inst = &scene.instances;
    assert!(!inst.meshes.is_empty() && inst.instances.len() > 2 * inst.meshes.len(), "{} meshes, {} instances", inst.meshes.len(), inst.instances.len());
    for i in &inst.instances {
        // The faces of its item (those with an area), in order, are its mesh's triangles mapped.
        let faces: Vec<&SceneFace> = scene.faces.iter().filter(|f| f.tint == i.tint).collect();
        let m = &inst.meshes[i.mesh];
        let mesh = m.tris.iter().zip(&m.colors).filter(|(t, _)| {
            let w = t.map(|q| apply(&i.map, q));
            norm(cross(sub(w[1], w[0]), sub(w[2], w[0]))) != [0.0; 3]
        });
        let mut n = 0;
        for (f, (t, own)) in faces.iter().zip(mesh) {
            let w = t.map(|q| apply(&i.map, q));
            assert!(w.iter().zip(&f.pts).all(|(a, b)| vec3::dist(*a, *b) < 0.05), "{w:?} {:?}", f.pts);
            // Lit as the face is, in its own colour or the item's.
            let base = if i.all { i.base } else { own.map_or(i.base, |[r, g, b]| Color32::from_rgb(r, g, b)) };
            let c = lit(base, norm(normal(&i.map, super::super::instancing::tri_normal(t))));
            assert!(c.to_array().iter().zip(f.color.to_array()).all(|(a, b)| a.abs_diff(b) <= 2), "{c:?} {:?}", f.color);
            n += 1;
        }
        assert_eq!(n, faces.len());
    }
}

#[test]
fn faces_stay_small() {
    // Millions of them in a large layout: 144 and 144 bytes before.
    assert!(std::mem::size_of::<SceneFace>() <= 96, "{}", std::mem::size_of::<SceneFace>());
    assert!(std::mem::size_of::<TubeFace>() <= 56, "{}", std::mem::size_of::<TubeFace>());
}

#[test]
fn a_face_keeps_what_it_belongs_to() {
    let f = SceneFace::new([[0.0; 3]; 4], 4, [0.0, 0.0, 1.0], Color32::RED, EQUIPMENT);
    assert_eq!((f.side(), f.obj(), f.item(), f.pv(), f.tint), (None, None, None, None, NO_TINT));
    let id = u64::MAX - 5;
    let f = f.with_side(Some(3)).with_obj(Some(70_000)).with_item(Some((12, id)));
    assert_eq!((f.side(), f.obj(), f.item(), f.pv()), (Some(3), Some(70_000), Some((12, id)), None));
    let f = f.with_pv(1 << 40).with_obj(None);
    assert_eq!((f.side(), f.obj(), f.item(), f.pv()), (Some(3), None, None, Some(1 << 40)));
    // A tube face as the graphics card takes it.
    let t = TubeFace::new([[0.0; 3]; 4], 3, [0.0, 1.0, 0.0], Color32::from_rgb(200, 100, 50));
    let lit_up = lit(Color32::from_rgb(200, 100, 50), [0.0, 1.0, 0.0]);
    assert_eq!((t.normal, t.color), ([0, 127, 0], [lit_up.r(), lit_up.g(), lit_up.b(), (shade([0.0, 1.0, 0.0]) * 255.0).round() as u8]));
}

#[test]
fn a_round_tube_knows_its_triangles_before_they_are_made() {
    let corner = vec![[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 0.0, 0.0005], [100.0, 80.0, 0.0], [100.0, 80.0, 40.0]];
    for (path, diameter, sides) in [(corner.clone(), 4.0, WIRE_SIDES), (corner, 12.0, TUBE_SIDES), (vec![[0.0; 3], [0.0; 3]], 4.0, 6), (vec![[0.0; 3], [5.0, 0.0, 0.0]], 0.0, 6), (vec![[0.0; 3], [5.0, 0.0, 0.0]], 3.0, 2)] {
        let t = RoundTube::new(path.clone(), diameter, Color32::RED, Some(Color32::YELLOW), sides);
        let faces: Vec<TubeFace> = t.faces().map(|f| f.0).collect();
        assert_eq!(t.count, faces.len(), "{path:?} {diameter} {sides}");
        assert!(faces.iter().all(|f| f.n == 3));
    }
    // The stripe along a third of the sides.
    let t = RoundTube::new(vec![[0.0; 3], [100.0, 0.0, 0.0]], 4.0, Color32::RED, Some(Color32::YELLOW), 6);
    let yellow = t.faces().filter(|f| f.0.color[0] > 0 && f.0.color[2] == 0 && f.0.color[1] > f.0.color[0] / 2).count();
    assert!(yellow > 0 && yellow < t.count);
}

#[test]
fn the_faces_of_the_tubes_carry_their_tints() {
    let f = TubeFace::new([[0.0; 3]; 4], 3, [0.0, 0.0, 1.0], Color32::RED);
    let mut s = Scene3d::default();
    s.add_tubes([f, f], NO_TINT);
    s.add_tubes([f], 4);
    s.add_tubes([], 5);
    s.add_tubes([f, f], 4);
    s.add_tubes([f], 7);
    assert_eq!(s.tube_tints, vec![(0, NO_TINT), (2, 4), (5, 7)]);
    s.round_tubes.push(RoundTube { tints: [2, 3], ..RoundTube::new(vec![[0.0; 3], [100.0, 0.0, 0.0]], 4.0, Color32::RED, Some(Color32::YELLOW), 6) });
    let tints: Vec<u32> = s.tube_faces().map(|f| f.1).collect();
    let round = s.round_tubes[0].count;
    // The stripe takes the second tint (a third of the sides).
    assert!(tints[..round].iter().all(|t| [2, 3].contains(t)) && tints[..round].contains(&3) && tints[..round].contains(&2));
    assert_eq!(tints[round..], [NO_TINT, NO_TINT, 4, 4, 4, 7]);
}

/// The scene of the 3D view of `ui` of the enclosure `ei` of `prj`, and what it shows.
fn scene_of(ui: &mut PanelUi, prj: &Project, an: &Analysis, ei: usize) -> (Arc<Scene3d>, Vec<(usize, SitePose)>) {
    let shown = ui.shown_3d(prj, ei);
    (ui.scene_3d(&egui::Context::default(), prj, an, ei, &shown), shown)
}

/// The lines of `scene` among the equipment of the way `of`.
fn lines_of<'a>(scene: &'a Scene3d, of: &WayOf) -> Vec<&'a SceneLine> {
    scene.wires.iter().map(|w| &w.line).filter(|l| scene.ways.get(l.way as usize).is_some_and(|w| w.of == *of)).collect()
}

#[test]
fn a_wire_selected_keeps_the_scene_its_tints_and_lines_show_it() {
    let prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { show_wires: true, ..Default::default() };
    let (scene, shown) = scene_of(&mut ui, &prj, &an, 0);
    // A wire drawn as a tube with pieces at its ends; another one is mounted.
    let tubes = |wi: usize| scene.tints.iter().any(|t| matches!(t, Tint::Way(w, Piece::End(_)) if scene.ways[*w as usize].of == WayOf::Wire(wi)));
    let wi = (0..an.wiring.len()).find(|&i| tubes(i)).expect("a wire with its ends");
    let done = (0..an.wiring.len()).find(|&i| i != wi && tubes(i)).unwrap();
    ui.done_wires.insert(an.wiring[done].key());
    let (scene, _) = scene_of(&mut ui, &prj, &an, 0);
    ui.selected_wire = Some(an.wiring[wi].key());
    assert_eq!(scene_of(&mut ui, &prj, &an, 0).0.id, scene.id, "the same scene");
    let h = ui.highlight_3d(&an, &shown);
    assert_eq!(h.wire, Some(wi));
    // Its tints in the colour of the highlight but its ends; the other wires dimmed as
    // `wire_look` and `wire_end` dim them, the routes as they are.
    let palette = WireColors::of(&prj);
    let tints = ui.tints_3d(&scene, 0, &h);
    let mut seen = [0; 3];
    for (t, tint) in scene.tints.iter().zip(&tints) {
        let Tint::Way(w, piece) = *t else { continue };
        let WayOf::Wire(i) = scene.ways[w as usize].of else {
            assert_eq!(*tint, None);
            continue;
        };
        let code = &an.wiring[i].color;
        let want = match (i == wi, piece) {
            (true, Piece::End(_)) => None,
            (true, _) => Some(wire_look(palette, code, true, false, false).0),
            (false, Piece::End(c)) => Some(dimmed_end(c)),
            (false, Piece::Color) => Some(wire_look(palette, code, false, i == done, true).0),
            (false, Piece::Stripe) => wire_look(palette, code, false, i == done, true).1,
        };
        assert_eq!(*tint, want, "{i} {piece:?}");
        seen[if i == wi { 0 } else if i == done { 1 } else { 2 }] += 1;
    }
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
    // The items at its ends in the colour of the highlight.
    let (a, b) = an.wiring[wi].items;
    for (t, tint) in scene.tints.iter().zip(&tints) {
        if let Tint::Item((_, id)) = *t {
            assert_eq!(tint.is_some(), id == a || id == b, "{id}");
        }
    }
    assert!(scene.tints.iter().zip(&tints).any(|(t, c)| matches!(t, Tint::Item(_)) && *c == Some(wire_highlight())));
    // Its lines on top of everything, wider and without the stripe, its ends in their own
    // colours; the others dimmed and thinner.
    assert!(lines_of(&scene, &WayOf::Wire(wi)).iter().all(|l| scene.look(l, &h).is_none()));
    let top = scene.top_lines(&h);
    assert!(top.iter().any(|l| l.end) && top.iter().any(|l| !l.end));
    assert!(top.iter().all(|l| l.stripe.is_none() && l.least == 3.5 && (l.end || l.color == wire_highlight())));
    let other = (0..an.wiring.len()).find(|&i| i != wi && i != done && !lines_of(&scene, &WayOf::Wire(i)).is_empty()).unwrap();
    for l in lines_of(&scene, &WayOf::Wire(other)) {
        let (color, stripe, least) = wire_look(palette, &an.wiring[other].color, false, false, true);
        let want = if l.end { (dimmed_end(l.color), None, least) } else { (color, stripe, least) };
        assert_eq!(scene.look(l, &h), Some(want));
    }
    // Nothing selected: as they are.
    ui.selected_wire = None;
    let h = ui.highlight_3d(&an, &shown);
    assert!(h.is_empty() && ui.tints_3d(&scene, 0, &h).is_empty() && scene.top_lines(&h).is_empty());
    assert!(scene.wires.iter().all(|w| scene.look(&w.line, &h) == Some((w.line.color, w.line.stripe, w.line.least))));
}

#[test]
fn a_cable_selected_keeps_the_scene_and_is_drawn_on_top() {
    let prj = openecraft_core::sample::example("building_services").unwrap();
    let an = Analysis::build(&prj);
    let route = an.routing.items.iter().find(|i| i.routed() && i.wire.is_none() && i.diameter > 0.0).unwrap();
    let ei = route.enclosures[0];
    let mut ui = PanelUi { show_wires: true, enclosure: ei, ..Default::default() };
    let (scene, shown) = scene_of(&mut ui, &prj, &an, ei);
    ui.selected_route = Some(route.key.clone());
    assert_eq!(scene_of(&mut ui, &prj, &an, ei).0.id, scene.id, "the same scene");
    let h = ui.highlight_3d(&an, &shown);
    let of = WayOf::Route(route.key.clone());
    let tints = ui.tints_3d(&scene, ei, &h);
    let own: Vec<Option<Color32>> = scene.tints.iter().zip(&tints).filter(|(t, _)| matches!(t, Tint::Way(w, Piece::Color) if scene.ways[*w as usize].of == of)).map(|(_, c)| *c).collect();
    assert!(!own.is_empty() && own.iter().all(|c| *c == Some(wire_highlight())));
    // No wire is dimmed for it.
    assert!(scene.tints.iter().zip(&tints).all(|(t, c)| !matches!(t, Tint::Way(w, _) if matches!(scene.ways[*w as usize].of, WayOf::Wire(_))) || c.is_none()));
    let top = scene.top_lines(&h);
    // (The pieces at the ends of its cores in their own colours.)
    assert!(!top.is_empty() && top.iter().all(|l| (l.end || l.color == wire_highlight()) && [4.0, 2.0].contains(&l.least)));
    // Hidden with the wires, cables and tubes, it is drawn while selected: a new scene.
    ui.show_wires = false;
    let (hidden, _) = scene_of(&mut ui, &prj, &an, ei);
    assert!(hidden.ways.iter().any(|w| w.of == of) && hidden.ways.iter().all(|w| w.of == of || !matches!(w.of, WayOf::Route(_))));
}

#[test]
fn an_earthing_line_selected_takes_the_selection_colour_without_a_new_scene() {
    let prj = openecraft_core::sample::example("office_building").unwrap();
    let an = Analysis::build(&prj);
    let bi = prj.layout.buildings.iter().position(|b| b.name == "+B3").unwrap();
    let owner = lightning::Owner::Electrode(prj.layout.buildings[bi].electrodes[0].id);
    let mut ui = PanelUi { show_site: true, ..Default::default() };
    let (scene, shown) = scene_of(&mut ui, &prj, &an, 0);
    ui.selected_earthing = Some((bi, owner));
    assert_eq!(scene_of(&mut ui, &prj, &an, 0).0.id, scene.id, "the same scene");
    let h = ui.highlight_3d(&an, &shown);
    let lines = lines_of(&scene, &WayOf::Earthing(bi, owner));
    assert!(!lines.is_empty() && scene.top_lines(&h).is_empty());
    let selected = crate::env::selection(Color32::from_rgb(255, 150, 40));
    assert!(lines.iter().all(|l| scene.look(l, &h) == Some((selected, None, l.least + 1.5))));
    // The others as they are.
    assert!(scene.wires.iter().map(|w| &w.line).filter(|l| !lines.iter().any(|m| std::ptr::eq(*m, *l))).all(|l| scene.look(l, &h) == Some((l.color, l.stripe, l.least))));
}

#[test]
fn the_cores_of_a_stripped_cable_come_out_of_its_sheath() {
    let mut prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let mark = openecraft_core::model::routing3d::ControlPoint { enclosure: prj.layout.enclosures[0].id, at: [100.0, 755.0, 40.0], on: None, ..Default::default() };
    openecraft_core::routing3d::manual::strip(&mut prj, &an.routing, "-W1", 0, Some(mark)).unwrap();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { show_wires: true, ..Default::default() };
    let (scene, _) = scene_of(&mut ui, &prj, &an, 0);
    let tube = |key: &str| scene.tube_paths.iter().find(|(_, _, t)| matches!(t, RouteRef::Item(k) if k == key)).unwrap();
    let (sheath, thick, _) = tube("-W1");
    let mut starts: Vec<V3> = Vec::new();
    for it in an.routing.items.iter().filter(|i| i.core.is_some()) {
        let (way, r, _) = tube(&it.key);
        assert!(vec3::dist(way[0], sheath[0]) + r <= thick + 0.1, "{}: {:?} {:?}", it.key, way[0], sheath[0]);
        assert!(starts.iter().all(|q| vec3::dist(*q, way[0]) > 2.0 * r - 0.1), "{}: beside the others", it.key);
        starts.push(way[0]);
    }
    assert_eq!(starts.len(), 4);
}
