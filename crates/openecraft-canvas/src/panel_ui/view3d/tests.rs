use super::*;

/// A camera at the origin looking along z, and a view centred on it, where the pointer
/// (x, y) meets the plane at depth `z` in (x, y).
fn camera() -> (Camera, Rect) {
    (Camera { eye: [0.0; 3], right: [1.0, 0.0, 0.0], up: [0.0, -1.0, 0.0], fwd: [0.0, 0.0, 1.0], f: 1000.0 }, Rect::from_center_size(Pos2::ZERO, vec2(2000.0, 2000.0)))
}

/// A face of `pts` facing the camera, of `item` or of the PV array `pv`.
fn owned(pts: [[f32; 3]; 4], item: Option<(usize, u64)>, pv: Option<u64>) -> super::super::scene3d::SceneFace {
    let face = super::super::scene3d::SceneFace::new(pts, 4, [0.0, 0.0, -1.0], Color32::GRAY, EQUIPMENT).with_item(item);
    pv.map_or(face, |pv| face.with_pv(pv))
}

/// Faces 100 × 100 at the depths `at`, facing the camera: (depth, item, PV array).
#[allow(clippy::type_complexity)]
fn faces_at(at: &[(f32, Option<(usize, u64)>, Option<u64>)]) -> Scene3d {
    let mut s = Scene3d::default();
    for &(z, item, pv) in at {
        let pts = [[0.0, 0.0, z], [100.0, 0.0, z], [100.0, 100.0, z], [0.0, 100.0, z]];
        s.faces.push(owned(pts, item, pv));
    }
    s.index_picks();
    s
}

#[test]
fn a_click_into_the_air_clears_the_selected_cable() {
    let prj = Project::default();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { selected_route: Some("=MD-W11".into()), selected_wire: Some(("-K1:A1".into(), "-K2:A1".into())), ..Default::default() };
    ui.selection.insert(7);
    assert!(!ui.pick_3d(&prj, &an, &Scene3d::default(), &camera().0, camera().1, &|_| None, Pos2::ZERO));
    assert!(ui.selected_route.is_none() && ui.selected_wire.is_none() && ui.selection.is_empty());
}

#[test]
fn selecting_a_device_or_wire_drops_the_selected_cable() {
    let mut ui = PanelUi { selected_route: Some("=MD-W11".into()), ..Default::default() };
    ui.select_item(7);
    assert!(ui.selected_route.is_none());
    ui.selected_route = Some("=MD-W11".into());
    ui.select_wire(("-K1:A1".into(), "-K2:A1".into()));
    assert!(ui.selected_route.is_none() && ui.selection.is_empty());
}

#[test]
fn a_cable_in_front_of_a_device_is_picked_one_behind_it_not() {
    use openecraft_core::panel::{Enclosure, PanelItem};
    let mut prj = Project::default();
    prj.layout.enclosures.push(Enclosure { items: vec![PanelItem { id: 7, kind: ItemKind::Device, ..Default::default() }], ..Default::default() });
    let an = Analysis::build(&prj);
    // A device face around the pointer, 1000 mm away; a cable across it in front or behind.
    let (cam, rect) = camera();
    let view = |q: V3| Some((Pos2::new(q[0], q[1]), q[2]));
    for (depth, cable) in [(900.0, true), (1100.0, false)] {
        let mut scene = faces_at(&[(1000.0, Some((0, 7)), None)]);
        scene.picks.push(([0.0, 50.0, depth], [100.0, 50.0, depth], RouteRef::Item("=W1".into())));
        scene.index_picks();
        let mut ui = PanelUi::default();
        ui.pick_3d(&prj, &an, &scene, &cam, rect, &view, Pos2::new(50.0, 51.0));
        assert_eq!(ui.selected_route.is_some(), cable, "{depth}");
        assert_eq!(ui.selection.contains(&7), !cable, "{depth}");
    }
}

#[test]
fn a_pv_array_clicked_is_selected_with_its_properties() {
    let prj = openecraft_core::sample::example("office_building").unwrap();
    let an = Analysis::build(&prj);
    let id = prj.layout.buildings.iter().flat_map(|b| &b.roofs).flat_map(|r| &r.solar).next().unwrap().id;
    let (cam, rect) = camera();
    let mut ui = PanelUi::default();
    ui.selection.insert(7);
    assert!(ui.pick_3d(&prj, &an, &faces_at(&[(1000.0, None, Some(id))]), &cam, rect, &|_| None, Pos2::new(50.0, 50.0)));
    assert_eq!(ui.selected_array, Some(id));
    assert!(ui.selection.is_empty() && ui.status.contains("PV1") && ui.status.contains("kWp"), "{}", ui.status);
    // A click into the air or on an item drops it.
    ui.pick_3d(&prj, &an, &Scene3d::default(), &cam, rect, &|_| None, Pos2::new(50.0, 50.0));
    assert_eq!(ui.selected_array, None);
    ui.selected_array = Some(id);
    ui.select_item(7);
    assert_eq!(ui.selected_array, None);
    // In front of an item under the roof drawn after it (an outlet in the attic below).
    let both = faces_at(&[(2000.0, Some((0, 1_234_567)), None), (1000.0, None, Some(id))]);
    ui.pick_3d(&prj, &an, &both, &cam, rect, &|_| None, Pos2::new(50.0, 50.0));
    assert_eq!(ui.selected_array, Some(id));
}

#[test]
fn a_device_clicked_in_another_cabinet_shows_that_cabinet_fitted() {
    use openecraft_core::panel::PanelItem;
    let mut prj = openecraft_core::sample::example("building_services").unwrap();
    let room = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let cabinet = panel::cabinets_in(&prj.layout, room)[0];
    prj.layout.enclosures[cabinet].items.push(PanelItem { id: 9_999, kind: ItemKind::Device, ..Default::default() });
    let an = Analysis::build(&prj);
    let (cam, rect) = camera();
    let faces = faces_at(&[(1000.0, Some((cabinet, 9_999)), None)]);
    let mut ui = PanelUi { enclosure: room, fit_pending: false, ..Default::default() };
    ui.cam = Some(default_cam(&prj, &ui.shown_3d(&prj, room)));
    ui.pick_3d(&prj, &an, &faces, &cam, rect, &|_| None, Pos2::new(50.0, 50.0));
    assert_eq!(ui.enclosure, cabinet);
    assert!(ui.selection.contains(&9_999) && ui.cam.is_none() && ui.fit_pending);
    // A device of the cabinet shown keeps the camera.
    ui.cam = Some(default_cam(&prj, &ui.shown_3d(&prj, cabinet)));
    ui.fit_pending = false;
    ui.pick_3d(&prj, &an, &faces, &cam, rect, &|_| None, Pos2::new(50.0, 50.0));
    assert!(ui.cam.is_some() && !ui.fit_pending);
}

#[test]
fn earth_electrodes_and_lightning_protection_are_picked_in_3d() {
    let prj = openecraft_core::sample::example("office_building").unwrap();
    let an = Analysis::build(&prj);
    let bi = prj.layout.buildings.iter().position(|b| b.name == "+B3").unwrap();
    let id = prj.layout.buildings[bi].electrodes[0].id;
    let mut scene = Scene3d::default();
    scene.earthing_picks.push(([0.0, 50.0, 900.0], [100.0, 50.0, 900.0], (bi, panel::lightning::Owner::Electrode(id))));
    let view = |q: V3| Some((Pos2::new(q[0], q[1]), q[2]));
    let mut ui = PanelUi::default();
    assert!(ui.pick_3d(&prj, &an, &scene, &camera().0, camera().1, &view, Pos2::new(50.0, 52.0)));
    assert_eq!(ui.selected_earthing, Some((bi, panel::lightning::Owner::Electrode(id))));
    assert!(ui.status.contains("E1") && ui.status.contains("+B3"), "{}", ui.status);
    // Too far from it: nothing.
    ui.pick_3d(&prj, &an, &scene, &camera().0, camera().1, &view, Pos2::new(50.0, 80.0));
    assert_eq!(ui.selected_earthing, None);
}

#[test]
fn a_roof_clicked_is_selected_with_the_point_on_it() {
    let mut prj = Project::default();
    let bi = panel::buildings::add_building(&mut prj, "+B1").unwrap();
    prj.layout.buildings[bi].roofs.push(panel::Roof { id: 5, name: "R1".into(), ..Default::default() });
    let an = Analysis::build(&prj);
    // The top of the roof as a square in view, 1000 mm away, over 0 … 10 m of the
    // building's floor plan in x and z.
    let mut scene = Scene3d::default();
    let plan = vec![[0.0, 3000.0, 0.0], [10_000.0, 3000.0, 0.0], [10_000.0, 3000.0, 10_000.0], [0.0, 3000.0, 10_000.0]];
    scene.roof_picks.push(super::super::scene3d::RoofPick { pts: vec![[0.0, 0.0, 1000.0], [100.0, 0.0, 1000.0], [100.0, 100.0, 1000.0], [0.0, 100.0, 1000.0]], plan, building: bi, roof: 5 });
    let view = |q: V3| Some((Pos2::new(q[0], q[1]), q[2]));
    let mut ui = PanelUi { selected_array: Some(9), ..Default::default() };
    assert!(ui.pick_3d(&prj, &an, &scene, &camera().0, camera().1, &view, Pos2::new(25.0, 75.0)));
    assert_eq!(ui.selected_roof, Some(RoofTarget { building: bi, roof: 5, at: [2500.0, 7500.0] }));
    assert!(ui.selected_array.is_none() && ui.open_properties && ui.status.contains("R1"), "{}", ui.status);
    // Beside it: nothing picked.
    ui.pick_3d(&prj, &an, &scene, &camera().0, camera().1, &view, Pos2::new(150.0, 50.0));
    assert!(ui.selected_roof.is_none());
}

#[test]
fn the_row_of_view_buttons_and_the_view_cube_do_not_cover_each_other() {
    let (size, cube) = (vec2(300.0, 28.0), ViewCube::full().size());
    for width in [320.0, 420.0, 480.0, 600.0, 1200.0] {
        let rect = Rect::from_min_size(Pos2::new(50.0, 20.0), vec2(width, 600.0));
        let bar = bar_rect(rect, size, cube);
        let corner = Rect::from_min_max(Pos2::new(rect.right() - cube.x - 6.0, rect.top()), Pos2::new(rect.right(), rect.top() + 6.0 + cube.y));
        assert!(!bar.intersects(corner), "{width}: {bar:?} and {corner:?}");
        assert!(rect.contains_rect(bar), "{width}: all buttons in the view");
    }
    let wide = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 600.0));
    assert_eq!(bar_rect(wide, size, cube).center().x, 600.0, "in the middle where there is room");
}

#[test]
fn faces_of_no_object_are_picked_through_their_groups_as_one_by_one() {
    // Rails of 40 items, each of many small faces at its own depth, some in front of
    // others; PV arrays among them.
    let mut s = Scene3d::default();
    for k in 0..40u64 {
        let (x, y, z) = ((k % 8) as f32 * 60.0 - 240.0, (k / 8) as f32 * 50.0 - 120.0, 300.0 + (k * 37 % 11) as f32 * 40.0);
        let (item, pv) = if k % 5 == 4 { (None, Some(k)) } else { (Some((0, k)), None) };
        for j in 0..30 {
            let (x0, y0) = (x + (j % 6) as f32 * 15.0, y + (j / 6) as f32 * 15.0);
            let pts = [[x0, y0, z + j as f32], [x0 + 15.0, y0, z + j as f32], [x0 + 15.0, y0 + 15.0, z + j as f32], [x0, y0 + 15.0, z + j as f32]];
            s.faces.push(owned(pts, item, pv));
        }
    }
    s.index_picks();
    assert_eq!(s.loose_faces.len(), 40);
    let (cam, rect) = camera();
    let one_by_one = |ptr: Pos2| {
        let dir = cam.ray(ptr - rect.center());
        let mut best: Option<Picked> = None;
        for f in &s.faces {
            if let Some(t) = ray_face(cam.eye, dir, f).filter(|t| best.is_none_or(|b| *t < b.2)) {
                best = Some((f.item(), f.pv(), t));
            }
        }
        best
    };
    let mut hits = 0;
    for gx in 0..60 {
        for gy in 0..40 {
            let ptr = egui::pos2(-1000.0 + gx as f32 * 33.0 + 0.37, -1000.0 + gy as f32 * 50.0 + 0.61);
            let expect = one_by_one(ptr);
            assert_eq!(pick_face(&s, &cam, rect, ptr), expect, "at {ptr:?}");
            hits += expect.is_some() as usize;
        }
    }
    assert!(hits > 100, "{hits}");
}

#[test]
fn the_segments_near_the_pointer_are_found_through_their_tree() {
    // Segments scattered in front of the camera, some crossing the eye's plane.
    let (cam, rect) = camera();
    let mut s = Scene3d::default();
    let mut seed = 7u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f32 / (1u64 << 31) as f32
    };
    for _ in 0..3000 {
        let a = [next() * 4000.0 - 2000.0, next() * 4000.0 - 2000.0, next() * 3000.0 - 100.0];
        let b = [a[0] + next() * 400.0 - 200.0, a[1] + next() * 400.0 - 200.0, a[2] + next() * 400.0 - 200.0];
        s.picks.push((a, b, RouteRef::Wire(s.picks.len())));
    }
    s.index_picks();
    let project = |q: V3| cam.project(rect.center(), q);
    let mut found = 0;
    for k in 0..400 {
        let ptr = rect.min + vec2((k * 37 % 400) as f32 * 5.0 + 0.3, (k * 91 % 397) as f32 * 5.0 + 0.7);
        let near = s.picks_near(&cam, rect, ptr, 6.0);
        assert!(near.windows(2).all(|w| w[0] < w[1]), "in their order");
        for (i, (a, b, _)) in s.picks.iter().enumerate() {
            let (Some(pa), Some(pb)) = (project(*a), project(*b)) else { continue };
            if openecraft_core::geom::dist_to_segment(p(ptr.x, ptr.y), p(pa.0.x, pa.0.y), p(pb.0.x, pb.0.y)) <= 6.0 {
                assert!(near.contains(&i), "segment {i} at {ptr:?}");
                found += 1;
            }
        }
        assert!(near.len() < s.picks.len() / 10, "{} of {}", near.len(), s.picks.len());
    }
    assert!(found > 50, "{found}");
}
