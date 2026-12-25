use openecraft_core::panel::EnclosureExt;
use super::*;
use openecraft_core::panel::buildings as bld;
use openecraft_core::panel::{PLATE_MARGIN, PLATE_Z};
use openecraft_core::parts::vec3;
use openecraft_ui::view_cube::ViewCube;

/// A building with two levels and a room outside it.
fn building_and_room() -> (Project, [u64; 2], usize) {
    let mut prj = Project::default();
    let bi = bld::add_building(&mut prj, "+B1").unwrap();
    bld::add_level(&mut prj, bi, None, None, None).unwrap();
    let levels = [0, 1].map(|k| prj.layout.buildings[bi].levels[k].id);
    let free = bld::add_room(&mut prj, "+ROOM1", None).unwrap();
    (prj, levels, free)
}

#[test]
fn the_floor_plan_on_paper_lies_under_the_room_in_its_plan() {
    let (mut prj, levels, _) = building_and_room();
    let ri = bld::add_room(&mut prj, "+ROOM2", Some(levels[0])).unwrap();
    assert!(plan::paper_in_plan(&prj, ri).is_none());
    prj.layout.buildings[0].levels[0].plan = Some(panel::FloorPlan { px: [1000, 500], paper: 0.254, scale: 100.0, opacity: 0.5, ..Default::default() });
    let (_, c) = plan::paper_in_plan(&prj, ri).unwrap();
    // 1000 pixels of 0.254 mm at 1:100: 25.4 m.
    let w = ((c[1][0] - c[0][0]).powi(2) + (c[1][1] - c[0][1]).powi(2)).sqrt();
    assert!((w - 25_400.0).abs() < 1.0, "{w}");
    // Its corners in the room's plan are those of the site plan, in the room.
    let (_, site) = site_plan::floor_plan_corners(&prj, 0, levels[0]).unwrap();
    let back = panel::site_poses(&prj)[ri].apply([c[2][0], 0.0, c[2][1]]);
    assert!((back[0] - site[2][0]).abs() < 1.0 && (back[2] - site[2][1]).abs() < 1.0, "{back:?} {site:?}");
    // Not under rooms of other levels.
    let upper = bld::add_room(&mut prj, "+ROOM3", Some(levels[1])).unwrap();
    assert!(plan::paper_in_plan(&prj, upper).is_none());
}

#[test]
fn new_rooms_go_onto_the_level_selected_in_the_navigator() {
    let (mut prj, [l0, l1], free) = building_and_room();
    let mut ui = PanelUi::default();
    ui.new_room(&mut prj);
    assert_eq!(bld::building_of(&prj.layout, ui.enclosure), None, "no level selected");
    ui.nav_action(&mut prj, NavAction::Level(l1));
    ui.new_room(&mut prj);
    assert_eq!(bld::rooms_on(&prj.layout, l1), vec![ui.enclosure]);
    assert_eq!(ui.nav_level, Some(l1), "the level stays selected for more rooms");
    ui.nav_action(&mut prj, NavAction::Level(l1));
    assert_eq!(ui.nav_level, None, "a second click unselects it");
    ui.nav_action(&mut prj, NavAction::NewRoomOn(l0));
    assert_eq!(bld::rooms_on(&prj.layout, l0), vec![ui.enclosure], "context menu of a level");
    assert!(bld::rooms_on(&prj.layout, l0).iter().all(|&r| r != free));
    // A removed level is forgotten.
    ui.nav_level = Some(999_999);
    ui.new_room(&mut prj);
    assert_eq!((ui.nav_level, bld::building_of(&prj.layout, ui.enclosure)), (None, None));
}

#[test]
fn rooms_dropped_onto_a_level_stand_on_it() {
    let (mut prj, [l0, l1], free) = building_and_room();
    let mut ui = PanelUi::default();
    ui.nav_action(&mut prj, NavAction::Put(free, l0));
    assert_eq!(bld::rooms_on(&prj.layout, l0), vec![free]);
    assert!(!ui.status.is_empty());
    ui.nav_action(&mut prj, NavAction::Put(free, l1));
    assert_eq!((bld::rooms_on(&prj.layout, l0), bld::rooms_on(&prj.layout, l1)), (vec![], vec![free]), "moved to another level");
    ui.nav_action(&mut prj, NavAction::TakeOut(free));
    assert_eq!(bld::building_of(&prj.layout, free), None);
    prj.layout.enclosures.push(panel::Enclosure { name: "+CAB1".into(), ..Default::default() });
    let cabinet = prj.layout.enclosures.len() - 1;
    ui.nav_action(&mut prj, NavAction::Put(cabinet, l0));
    assert!(bld::rooms_on(&prj.layout, l0).is_empty(), "only rooms stand on levels: {}", ui.status);
}

#[test]
fn a_room_clicked_in_the_navigator_keeps_3d_or_shows_its_floor_plan() {
    let (mut prj, [l0, _], free) = building_and_room();
    let on_level = bld::add_room(&mut prj, "+ROOM2", Some(l0)).unwrap();
    let mut ui = PanelUi { view: View::ThreeD, ..Default::default() };
    ui.nav_action(&mut prj, NavAction::Open(on_level));
    assert_eq!((ui.enclosure, ui.view), (on_level, View::ThreeD));
    for view in [View::Front, View::Plan] {
        ui.view = view;
        ui.nav_action(&mut prj, NavAction::Open(free));
        assert_eq!((ui.enclosure, ui.view, ui.in_room), (free, View::Plan, true), "{view:?}");
    }
    // From the site too.
    ui.nav_action(&mut prj, NavAction::Site(None));
    ui.nav_action(&mut prj, NavAction::Open(on_level));
    assert_eq!((ui.site, ui.enclosure, ui.view), (false, on_level, View::Plan));
}

#[test]
fn the_site_shows_the_site_plan_or_the_whole_plant_in_3d() {
    let (mut prj, [l0, _], free) = building_and_room();
    let on_level = bld::add_room(&mut prj, "+ROOM2", Some(l0)).unwrap();
    let mut ui = PanelUi { view: View::Front, ..Default::default() };
    ui.nav_action(&mut prj, NavAction::Site(None));
    assert_eq!((ui.site, ui.view), (true, View::Plan), "a 2D view becomes the site plan");
    ui.view = View::ThreeD;
    ui.enclosure = free;
    let shown: Vec<usize> = ui.shown_3d(&prj, free).into_iter().map(|s| s.0).collect();
    assert_eq!(shown, (0..prj.layout.enclosures.len()).collect::<Vec<_>>(), "every room of the plant");
    assert_eq!((ui.buildings_3d(&prj, free), ui.view_frame(&prj, free)), (vec![0], None));
    // A building clicked is highlighted in it; the 3D view stays.
    ui.nav_action(&mut prj, NavAction::Site(Some(0)));
    assert_eq!((ui.site_plan.building, ui.view), (Some(0), View::ThreeD));
    // A wall view or a drawing tool leaves the site.
    ui.front_face(Face::Wall(0), false);
    assert!(!ui.site);
    ui.nav_action(&mut prj, NavAction::Site(None));
    ui.choose_tool(Tool::Walls);
    assert!(!ui.site);
    assert!(on_level != free);
}

#[test]
fn a_level_clicked_in_the_3d_view_shows_its_rooms_side_by_side() {
    let (mut prj, [l0, l1], free) = building_and_room();
    let a = bld::add_room(&mut prj, "+ROOM2", Some(l0)).unwrap();
    let b = bld::add_room(&mut prj, "+ROOM3", Some(l0)).unwrap();
    let up = bld::add_room(&mut prj, "+ROOM4", Some(l1)).unwrap();
    prj.layout.enclosures.push(panel::Enclosure { name: "+CAB1".into(), width: 600.0, height: 2000.0, depth: 400.0, ..Default::default() });
    let cabinet = prj.layout.enclosures.len() - 1;
    panel::set_room(&mut prj, cabinet, Some(b), None).unwrap();
    let mut ui = PanelUi { view: View::ThreeD, enclosure: free, ..Default::default() };
    ui.nav_action(&mut prj, NavAction::Level(l0));
    let shown = ui.shown_3d(&prj, free);
    assert_eq!(shown.iter().map(|s| s.0).collect::<Vec<_>>(), vec![a, b, cabinet], "the rooms of the level with the cabinets in them");
    // At their places in the plant: next to each other.
    let poses = panel::site_poses(&prj);
    assert!(shown.iter().all(|&(k, pose)| pose.at == poses[k].at));
    assert!(poses[b].at[0] >= poses[a].at[0] + prj.layout.enclosures[a].width - 0.5);
    assert_eq!((ui.level_3d(), ui.buildings_3d(&prj, free), ui.view_frame(&prj, free), ui.nav_level), (Some(l0), vec![0], None, Some(l0)));
    ui.nav_action(&mut prj, NavAction::Level(l1));
    assert_eq!(ui.shown_3d(&prj, free).into_iter().map(|s| s.0).collect::<Vec<_>>(), vec![up]);
    // Clicked again: all of the plant, the building highlighted.
    ui.nav_action(&mut prj, NavAction::Level(l1));
    assert_eq!((ui.level_3d(), ui.site, ui.site_plan.building, ui.nav_level), (None, true, Some(0), None));
    assert_eq!(ui.shown_3d(&prj, free).len(), prj.layout.enclosures.len());
    // In a 2D view a level is only chosen for new rooms.
    let mut ui = PanelUi { view: View::Plan, ..Default::default() };
    ui.nav_action(&mut prj, NavAction::Level(l0));
    assert_eq!((ui.site, ui.level_3d(), ui.nav_level), (false, None, Some(l0)));
}

#[test]
fn buildings_get_new_levels_and_the_site_new_buildings_from_their_menus() {
    let (mut prj, _, _) = building_and_room();
    let mut ui = PanelUi::default();
    ui.nav_action(&mut prj, NavAction::NewLevel(0, false));
    let b = &prj.layout.buildings[0];
    let top = b.levels.last().unwrap();
    assert_eq!((b.levels.len(), top.elevation, ui.nav_level), (3, 6000.0, Some(top.id)), "on top, selected for new rooms");
    ui.nav_action(&mut prj, NavAction::NewLevel(0, true));
    let b = &prj.layout.buildings[0];
    assert_eq!((b.levels.len(), b.levels[0].elevation), (4, -bld::LEVEL_HEIGHT), "a basement");
    // The application adds the building with the command of the buildings plugin.
    ui.nav_action(&mut prj, NavAction::NewBuilding);
    assert!(ui.new_building);
    assert_eq!(prj.layout.buildings.len(), 1);
    let bi = bld::add_building(&mut prj, "+B2").unwrap();
    ui.building_added(&prj, bi);
    assert_eq!((ui.site, ui.site_plan.building), (true, Some(1)));
}

#[test]
fn fill_colours_follow_the_limit() {
    let green = fill_color(10.0, 70.0);
    assert_eq!(fill_color(56.0, 70.0), green, "up to 80 % of the limit");
    let orange = fill_color(60.0, 70.0);
    assert_ne!(orange, green);
    assert_eq!(fill_color(70.0, 70.0), orange, "the limit itself is still allowed");
    let red = fill_color(70.5, 70.0);
    assert!(red != orange && red != green);
}

#[test]
fn profile_end_handles_resize_without_moving_the_opposite_end() {
    let original = PanelItem { kind: ItemKind::Rail, x: 100.0, y: 50.0, w: 200.0, h: 35.0, ..Default::default() };
    let mut item = original.clone();
    resize_profile_end(&mut item, &original, ProfileEnd::Start, 70.0);
    assert_eq!((item.x, item.w, item.y, item.h), (70.0, 230.0, 50.0, 35.0));

    resize_profile_end(&mut item, &original, ProfileEnd::End, 340.0);
    assert_eq!((item.x, item.w), (100.0, 240.0));
    resize_profile_end(&mut item, &original, ProfileEnd::End, 6000.0);
    assert_eq!(item.w, 5000.0, "the length matches the property editor's maximum");

    let vertical = PanelItem { kind: ItemKind::Duct, x: 20.0, y: 100.0, w: 40.0, h: 200.0, ..Default::default() };
    item = vertical.clone();
    resize_profile_end(&mut item, &vertical, ProfileEnd::End, 245.0);
    assert_eq!((item.x, item.y, item.w, item.h), (20.0, 100.0, 40.0, 145.0));

    resize_profile_end(&mut item, &vertical, ProfileEnd::End, 104.0);
    assert_eq!(item.h, 10.0, "the length cannot be shorter than the property editor's minimum");
}

#[test]
fn selected_profile_can_be_resized_with_its_mounted_group_members_selected() {
    let rail = PanelItem { id: 1, kind: ItemKind::Rail, ..Default::default() };
    let device = PanelItem { id: 2, kind: ItemKind::Device, ..Default::default() };
    let mut enclosure = Enclosure { items: vec![rail, device], ..Default::default() };
    let selection = [1, 2].into_iter().collect();
    assert_eq!(selected_profile(&enclosure, &selection, Face::Plate).map(|i| i.id), Some(1));

    enclosure.items.push(PanelItem { id: 3, kind: ItemKind::Rail, ..Default::default() });
    let selection = [1, 2, 3].into_iter().collect();
    assert!(selected_profile(&enclosure, &selection, Face::Plate).is_none());
}

#[test]
fn panel_items_rotate_during_a_move_and_keep_following_the_cursor() {
    fn frame(
        ctx: &egui::Context,
        ui: &mut PanelUi,
        prj: &mut Project,
        an: &Analysis,
        time: f64,
        events: Vec<egui::Event>,
    ) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui_| ui.front_view(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(prj), 0, an, &PartsDb::default())).textures_delta.clear();
    }

    for (shift, expected, (w, h), rotation, (expected_w, expected_h)) in [
        (false, panel::PanelRotation::Deg90, (40.0, 80.0), Some(panel::PanelRotation::Deg0), (80.0, 40.0)),
        (true, panel::PanelRotation::Deg270, (40.0, 80.0), Some(panel::PanelRotation::Deg0), (80.0, 40.0)),
        (false, panel::PanelRotation::Deg90, (40.0, 40.0), None, (40.0, 40.0)),
    ] {
        let item = PanelItem {
            id: 1,
            x: 120.0 - w / 2.0,
            y: 140.0 - h / 2.0,
            w,
            h,
            rotation,
            ..Default::default()
        };
        let mut prj = Project::default();
        prj.layout.enclosures.push(Enclosure { items: vec![item], ..Default::default() });
        let an = Analysis::build(&prj);
        let mut ui = PanelUi { offset: egui::Vec2::ZERO, zoom: 1.0, fit_pending: false, ..Default::default() };
        let ctx = egui::Context::default();
        let start = egui::pos2(120.0, 140.0);
        let moved = egui::pos2(140.0, 150.0);
        let placed = egui::pos2(170.0, 170.0);
        let event = |pos, button, pressed, modifiers| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        };

        frame(&ctx, &mut ui, &mut prj, &an, 0.0, vec![egui::Event::PointerMoved(start)]);
        frame(&ctx, &mut ui, &mut prj, &an, 0.1, vec![event(start, egui::PointerButton::Primary, true, Default::default())]);
        frame(&ctx, &mut ui, &mut prj, &an, 0.2, vec![egui::Event::PointerMoved(moved)]);
        let modifiers = egui::Modifiers { shift, ..Default::default() };
        frame(
            &ctx,
            &mut ui,
            &mut prj,
            &an,
            0.3,
            vec![event(moved, egui::PointerButton::Secondary, true, modifiers)],
        );
        frame(&ctx, &mut ui, &mut prj, &an, 0.4, vec![egui::Event::PointerMoved(placed)]);
        frame(
            &ctx,
            &mut ui,
            &mut prj,
            &an,
            0.5,
            vec![event(placed, egui::PointerButton::Secondary, false, Default::default())],
        );
        frame(
            &ctx,
            &mut ui,
            &mut prj,
            &an,
            0.6,
            vec![event(placed, egui::PointerButton::Primary, false, Default::default())],
        );

        let item = &prj.layout.enclosures[0].items[0];
        assert_eq!(item.rotation, Some(expected), "shift: {shift}");
        assert_eq!(
            (item.x + item.w / 2.0, item.y + item.h / 2.0),
            (placed.x, placed.y),
            "shift: {shift}, status: {}",
            ui.status
        );
        assert_eq!((item.w, item.h), (expected_w, expected_h), "shift: {shift}");
        assert!(ui.drag.is_none(), "primary release ends the move");
    }
}

#[test]
fn door_sides_have_their_own_tools() {
    let mut ui = PanelUi { face: Face::Door, ..Default::default() };
    assert!(!ui.tool_allowed(&Tool::Duct) && ui.tool_allowed(&Tool::Cutout));
    ui.door_inside = true;
    assert!(ui.tool_allowed(&Tool::Duct) && !ui.tool_allowed(&Tool::Cutout));
    assert!(!ui.tool_allowed(&Tool::Rail) && !ui.tool_allowed(&Tool::Busbar));
    assert_eq!(ui.profile_here_for(&Tool::Duct), Some((ItemKind::Duct, panel::DOOR_DUCT_PART.into())));
    ui.face = Face::Plate;
    assert!(ui.tool_allowed(&Tool::Rail) && ui.tool_allowed(&Tool::Duct));
    assert_eq!(ui.profile_here_for(&Tool::Duct), Some((ItemKind::Duct, panel::DUCT_PART.into())));
}

#[test]
fn chosen_profile_parts_are_kept_per_kind_and_door() {
    let mut ui = PanelUi::default();
    ui.choose_profile_part(ItemKind::Duct, "GEN.DUCT-60X80");
    ui.choose_profile_part(ItemKind::Rail, "GEN.RAIL-TS35X15-1M");
    assert_eq!(ui.profile_here_for(&Tool::Duct), Some((ItemKind::Duct, "GEN.DUCT-60X80".into())));
    assert_eq!(ui.profile_here_for(&Tool::Rail), Some((ItemKind::Rail, "GEN.RAIL-TS35X15-1M".into())));
    assert_eq!(ui.profile_here_for(&Tool::Busbar), Some((ItemKind::Busbar, panel::BUSBAR_PART.into())));
    ui.face = Face::Door;
    assert_eq!(ui.profile_here_for(&Tool::Duct), Some((ItemKind::Duct, panel::DOOR_DUCT_PART.into())), "the door keeps its own choice");
}

#[test]
fn ducts_behind_the_door_are_hidden_from_the_front() {
    let duct = PanelItem { kind: ItemKind::Duct, face: Face::Door, ..Default::default() };
    let device = PanelItem { kind: ItemKind::Device, face: Face::Door, ..Default::default() };
    let plate_duct = PanelItem { kind: ItemKind::Duct, ..Default::default() };
    assert!(hidden_behind_door(false, &duct));
    assert!(!hidden_behind_door(true, &duct));
    assert!(!hidden_behind_door(false, &device) && !hidden_behind_door(false, &plate_duct));
}

#[test]
fn the_inside_of_the_door_is_mirrored() {
    let e = Enclosure { width: 600.0, ..Default::default() };
    let mut ui = PanelUi::default();
    assert_eq!(ui.mirror(&e), None);
    ui.face = Face::Door;
    assert_eq!(ui.mirror(&e), None);
    ui.door_inside = true;
    assert_eq!(ui.mirror(&e), Some(600.0));
}

#[test]
fn the_3d_view_shows_all_enclosures_at_their_places() {
    let mut prj = Project::default();
    for name in ["+A", "+B"] {
        prj.layout.enclosures.push(Enclosure { name: name.into(), ..Default::default() });
    }
    panel::set_site(&mut prj, 1, Some(SitePlace { x: 3000.0, z: 1000.0, angle: 90.0 }));
    let mut ui = PanelUi::default();
    assert_eq!(ui.shown_3d(&prj, 0).iter().map(|s| s.0).collect::<Vec<_>>(), vec![0]);
    ui.show_site = true;
    let shown = ui.shown_3d(&prj, 0);
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[1].1.at, [3000.0, 0.0, 1000.0]);
    let cam = view3d::default_cam(&prj, &shown);
    assert!(cam.target[0] > 600.0 && cam.target[2] > 0.0, "the camera looks at both");
}

#[test]
fn focusing_frames_the_whole_view_unless_zoomed_in() {
    let mut prj = Project::default();
    let item = PanelItem { id: 5, x: 100.0, y: 50.0, w: 40.0, h: 80.0, ..Default::default() };
    prj.layout.enclosures.push(Enclosure { name: "+A".into(), width: 800.0, height: 2000.0, items: vec![item], ..Default::default() });
    let mut ui = PanelUi::default();
    let full = view3d::default_cam(&prj, &ui.shown_3d(&prj, 0));
    ui.focus_item(&prj, 0, 5);
    assert_eq!(ui.cam.as_ref().map(|c| (c.target, c.dist)), Some((full.target, full.dist)), "Fit shows the whole enclosure");
    ui.cam.as_mut().unwrap().dist = full.dist / 3.0;
    ui.focus_item(&prj, 0, 5);
    let near = ui.cam.as_ref().unwrap();
    assert!(near.target[1] > 1800.0 && near.dist == full.dist / 3.0, "zoomed in, the camera turns to the item near the top");
    ui.cam.as_mut().unwrap().dist = full.dist * 2.0;
    ui.focus_item(&prj, 0, 5);
    assert_eq!(ui.cam.as_ref().unwrap().target, full.target, "zoomed out, everything stays in view");
}

#[test]
fn rooms_show_their_walls_and_cabinets() {
    let mut prj = Project::default();
    prj.layout.enclosures.push(Enclosure { name: "+A".into(), id: 7, ..Default::default() });
    let mut ui = PanelUi::default();
    ui.new_room(&mut prj);
    ui.new_room(&mut prj);
    assert_eq!(prj.layout.enclosures[2].name, "+ROOM2");
    let room = 1;
    ui.enclosure = room;
    assert!(ui.enclosure_index(&prj).is_some() && ui.in_room);
    assert_eq!((ui.face, ui.view), (Face::Wall(0), View::Plan));
    assert!(ui.tool_allowed(&Tool::Rail) && ui.tool_allowed(&Tool::Duct) && ui.tool_allowed(&Tool::Walls));
    assert!(!ui.tool_allowed(&Tool::Busbar) && !ui.tool_allowed(&Tool::Cutout));
    panel::set_room(&mut prj, 0, Some(room), Some(SitePlace { x: 500.0, z: 200.0, angle: 0.0 })).unwrap();
    let shown = ui.shown_3d(&prj, room);
    assert_eq!(shown.iter().map(|s| s.0).collect::<Vec<_>>(), vec![room, 0]);
    assert_eq!(shown[1].1.at, [500.0, 0.0, 200.0], "in the room's coordinates");
    // Back to a cabinet: its faces again.
    ui.enclosure = 0;
    ui.enclosure_index(&prj);
    assert!(!ui.in_room && !ui.tool_allowed(&Tool::Walls));
    assert_eq!(ui.view, View::Front, "no floor plan of a cabinet");
}

#[test]
fn walls_are_drawn_at_right_angles_and_closed() {
    // Corners snap to the grid and follow the last one at a right angle.
    assert_eq!(plan::ortho_corner(None, p(1020.0, 1980.0)), p(1000.0, 2000.0));
    assert_eq!(plan::ortho_corner(Some(p(0.0, 0.0)), p(3990.0, 220.0)), p(4000.0, 0.0));
    assert_eq!(plan::ortho_corner(Some(p(4000.0, 0.0)), p(4100.0, 2980.0)), p(4000.0, 3000.0));
    // An L drawn without its last corner is closed at a right angle.
    let drawn = [p(0.0, 0.0), p(6000.0, 0.0), p(6000.0, 6000.0), p(3000.0, 6000.0), p(3000.0, 3000.0)];
    let closed = plan::closed_outline(&drawn).unwrap();
    assert_eq!(closed.len(), 6);
    assert!(closed.contains(&[0.0, 3000.0]));
    assert!(plan::closed_outline(&drawn[..2]).is_err(), "too few walls");
    // Finishing the drawing gives the room its outline.
    let mut prj = Project::default();
    let mut ui = PanelUi::default();
    ui.new_room(&mut prj);
    ui.wall_points = drawn.to_vec();
    ui.finish_walls(&mut prj, 0);
    assert_eq!(panel::walls(&prj.layout.enclosures[0]).len(), 6);
    assert!(ui.wall_points.is_empty() && ui.tool == Tool::Select);
}

#[test]
fn doors_and_windows_are_placed_in_rooms_only() {
    let mut prj = Project::default();
    prj.layout.enclosures.push(Enclosure { name: "+A".into(), ..Default::default() });
    let mut ui = PanelUi::default();
    ui.enclosure_index(&prj);
    assert!(!ui.tool_allowed(&Tool::Opening(Opening::Door)), "not in a cabinet");
    ui.new_room(&mut prj);
    ui.view = View::ThreeD;
    ui.choose_tool(Tool::Opening(Opening::Window));
    assert_eq!((ui.tool.clone(), ui.view), (Tool::Opening(Opening::Window), View::Plan), "placed in the floor plan");
    ui.front_face(Face::Wall(1), false);
    ui.choose_tool(Tool::Opening(Opening::Door));
    assert_eq!(ui.view, View::Front, "or in the view of a wall");
}

#[test]
fn inner_walls_are_drawn_as_a_chain() {
    let mut prj = Project::default();
    let mut ui = PanelUi::default();
    ui.new_room(&mut prj);
    ui.choose_tool(Tool::InnerWalls);
    assert_eq!((ui.tool.clone(), ui.view), (Tool::InnerWalls, View::Plan));
    let id = panel::add_inner_wall(&mut prj, 0, [2000.0, 0.0], [2000.0, 1500.0], 100.0).unwrap();
    // Its sides are in the walls menu's faces and take doors.
    let faces = prj.layout.enclosures[0].faces();
    assert!(faces.contains(&Face::Inner(id, 0)) && faces.contains(&Face::Inner(id, 1)));
    ui.front_face(Face::Inner(id, 1), false);
    ui.choose_tool(Tool::Opening(Opening::Door));
    assert_eq!(ui.view, View::Front, "placed in the view of the side");
}

#[test]
fn ducts_in_front_of_devices_are_painted_over_them() {
    // Seen from the left, the vertical duct at the left edge of the demo's mounting
    // plate is in front of the devices; it was always painted behind them.
    let prj = openecraft_core::sample::demo_project();
    let e = &prj.layout.enclosures[0];
    let shown: Vec<&PanelItem> = e.items.iter().filter(|i| i.face == Face::Plate && matches!(i.kind, ItemKind::Duct | ItemKind::Device)).collect();
    let boxes: Vec<_> = shown.iter().map(|i| panel::item_box(e, i)).collect();
    let duct = (0..shown.len()).filter(|&i| shown[i].kind == ItemKind::Duct && shown[i].h > shown[i].w).min_by(|&a, &b| shown[a].x.total_cmp(&shown[b].x)).unwrap();
    let eye = [-3000.0, e.height / 2.0, e.depth + 500.0];
    let order = openecraft_core::parts::vec3::paint_order(&boxes, eye);
    let rank = |i: usize| order.iter().position(|&k| k == i).unwrap();
    let devices: Vec<usize> = (0..shown.len()).filter(|&i| shown[i].kind == ItemKind::Device).collect();
    assert!(!devices.is_empty());
    for d in devices {
        assert!(rank(d) < rank(duct), "{} before the duct", shown[d].tag);
    }
}

#[test]
fn wires_routed_through_ducts_lie_inside_the_duct_boxes() {
    // The 3D view draws the pieces of a wire inside a duct box over that duct; the
    // stretches between the first and the last point of a route run in the ducts.
    let prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let e = &prj.layout.enclosures[0];
    let ducts: Vec<_> = e.items.iter().filter(|i| i.kind == ItemKind::Duct && i.face == Face::Plate).map(|i| panel::item_box(e, i)).collect();
    let z = panel::DUCT_PROFILE.1 * 0.5;
    let mut checked = 0;
    for w in an.wiring.iter().filter(|w| w.enclosure == 0 && w.route.via_ducts) {
        let pts: Vec<[f32; 3]> = w.route.points.iter().map(|q| [PLATE_MARGIN + q.x, PLATE_MARGIN + q.y, PLATE_Z + z]).collect();
        for q in pts.iter().skip(1).take(pts.len().saturating_sub(2)) {
            assert!(ducts.iter().any(|(lo, hi)| (0..3).all(|k| q[k] >= lo[k] - 0.5 && q[k] <= hi[k] + 0.5)), "{} at {q:?}", w.number);
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[test]
fn cable_cores_are_drawn_with_their_cable() {
    // The link cable between two batteries in the rack is drawn by the 3D routing; its
    // cores are not drawn again as wires over the rear of the rack.
    let prj = openecraft_core::sample::example("building_services").unwrap();
    let an = openecraft_analysis::checked_analysis(&prj);
    let rack = prj.layout.enclosures.iter().position(|e| e.name == "+RACK").unwrap();
    assert!(an.wiring.iter().any(|w| w.cable == "=ESS-W97" && w.in_enclosure(rack)));
    assert!(an.routing.item("=ESS-W97").is_some_and(|c| c.routed()));
    let mut ui = PanelUi::default();
    let shown = ui.shown_3d(&prj, rack);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, rack, &shown);
    let cores = scene.picks.iter().filter(|(_, _, t)| matches!(t, routing_ui::RouteRef::Wire(wi) if an.wiring[*wi].cable == "=ESS-W97")).count();
    assert_eq!(cores, 0);
    assert!(scene.picks.iter().any(|(_, _, t)| matches!(t, routing_ui::RouteRef::Item(key) if key == "=ESS-W97")));
    // The battery cable parts in front of the battery into its cores to + and -: each a
    // smooth curve out of the end of the cable into its connection point, coming in
    // against the direction it leaves it in; they are seen without the cable being
    // selected.
    let w71 = an.routing.item("=ESS-W71").unwrap();
    let end = w71.ends.iter().find(|e| e.tag == "=ESS+RACK-G1").unwrap();
    assert_eq!((end.cores.len(), end.exits.len()), (2, 2));
    let lines = ui.routing_lines_3d(&prj, &an, &[rack], &|_, q| q, None, None);
    let lines: Vec<_> = lines.iter().filter(|l| matches!(&l.target, routing_ui::RouteRef::Item(k) if k == "=ESS-W71")).collect();
    let (pos, (_, pose)) = (panel::positions(&prj.layout)[rack], shown[0]);
    let view = |q: [f32; 3]| pose.apply([q[0] - pos[0], prj.layout.enclosures[rack].height - (q[1] - pos[1]), q[2] - pos[2]]);
    for (core, exit) in end.cores.iter().zip(&end.exits) {
        let line = lines.iter().find(|l| l.points.last() == Some(core) && l.diameter < w71.diameter).unwrap_or_else(|| panic!("{core:?}"));
        let dirs: Vec<[f32; 3]> = line.points.windows(2).map(|s| vec3::norm(vec3::sub(s[1], s[0]))).collect();
        assert!(dirs.windows(2).all(|d| vec3::dot(d[0], d[1]) > 0.7), "{:?}", line.points);
        assert!(vec3::dot(dirs[dirs.len() - 1], vec3::norm(*exit)) < -0.9, "{:?}", line.points);
        let start = line.points[0];
        assert!(lines.iter().any(|l| l.diameter == w71.diameter && l.points.iter().any(|q| vec3::dist(*q, start) <= w71.diameter / 2.0 + 0.01)), "{start:?}");
        let at = view(*core);
        assert!(scene.wires.iter().any(|w| [w.line.a, w.line.b].iter().any(|q| (0..3).all(|k| (q[k] - at[k]).abs() < 0.5)) && w.line.a != w.line.b), "{core:?} not drawn");
    }
}

#[test]
fn lights_and_heating_elements_of_rooms_are_drawn_in_3d_with_their_models() {
    use openecraft_core::installation as inst;
    let mut prj = openecraft_core::sample::example("electrical_room").unwrap();
    let room = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let (lo, hi) = panel::bounds(&panel::outline(&prj.layout.enclosures[room]));
    let at = |prj: &Project, fx: f32, fz: f32| {
        let q = panel::site_poses(prj)[room].apply([lo[0] + (hi[0] - lo[0]) * fx, 0.0, lo[1] + (hi[1] - lo[1]) * fz]);
        [q[0], q[2]]
    };
    let light = { let q = at(&prj, 0.5, 0.5); inst::place(&mut prj, room, "GEN.LAMP-CEILING-LED", q) }.unwrap();
    let heater = { let q = at(&prj, 0.5, 0.02); inst::place(&mut prj, room, "GEN.HEATER-TOWEL-500", q) }.unwrap();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi::default();
    let shown = ui.shown_3d(&prj, room);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, room, &shown);
    for (id, name) in [(light, "light"), (heater, "heater")] {
        let faces: Vec<&super::scene3d::SceneFace> = scene.faces.iter().filter(|f| f.item().is_some_and(|i| i.1 == id)).collect();
        // Their models, not boxes of six faces.
        assert!(faces.len() > 30, "{name}: {} faces", faces.len());
    }
    // The light hangs under the ceiling, the heater stands low on the wall.
    let top = |id: u64| scene.faces.iter().filter(|f| f.item().is_some_and(|i| i.1 == id)).flat_map(|f| f.pts[..f.n as usize].iter().map(|q| q[1])).fold(f32::MIN, f32::max);
    assert!(top(light) > top(heater), "{} {}", top(light), top(heater));
}

#[test]
fn cables_run_on_through_the_cable_glands_into_the_room() {
    // The motor cable of pump 1 leaves its cabinet through the gland in the roof: the
    // stretch through the cabinet and the one through the room are one line through it.
    let prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = Analysis::build(&prj);
    let room = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let w1 = an.routing.item("=P1-W1").unwrap();
    assert_eq!(w1.legs.len(), 2);
    let mut ui = PanelUi { show_wires: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, room);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, room, &shown);
    let k = w1.legs[0].enclosure;
    let (pos, pose) = (panel::positions(&prj.layout)[k], shown.iter().find(|s| s.0 == k).unwrap().1);
    let gland = *w1.legs[0].points.last().unwrap();
    let g = pose.apply([gland[0] - pos[0], prj.layout.enclosures[k].height - (gland[1] - pos[1]), gland[2] - pos[2]]);
    // A piece of the cable crosses the roof just above the gland.
    let above = g[1] + 20.0;
    let through = scene.picks.iter().filter(|(_, _, t)| matches!(t, routing_ui::RouteRef::Item(key) if key == "=P1-W1")).any(|(a, b, _)| {
        let (lo, hi) = if a[1] < b[1] { (a, b) } else { (b, a) };
        if !(lo[1] <= above && hi[1] >= above) || hi[1] - lo[1] < 1e-3 {
            return false;
        }
        let t = (above - lo[1]) / (hi[1] - lo[1]);
        let q = [0, 1, 2].map(|i| lo[i] + (hi[i] - lo[i]) * t);
        (q[0] - g[0]).hypot(q[2] - g[2]) < 30.0
    });
    assert!(through, "no piece of the cable through the gland at {g:?}");
}

#[test]
fn wires_run_through_the_cable_passages_in_one_bend() {
    // Wires from +CAB1 to +CAB2 of the pump room pass the cable passage between them
    // bent round, not with a corner where their stretches in the two cabinets meet.
    let prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { show_wires: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, 0);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    let pos = panel::positions(&prj.layout);
    let mut checked = 0;
    for (wi, w) in an.wiring.iter().enumerate().filter(|(_, w)| w.legs.len() == 1 && w.cable.is_empty()) {
        let (k, pose) = shown.iter().copied().find(|s| s.0 == w.enclosure).unwrap();
        let q = w.legs[0].passage;
        let p = pose.apply([q[0] - pos[k][0], prj.layout.enclosures[k].height - (q[1] - pos[k][1]), q[2] - pos[k][2]]);
        let segs: Vec<_> = scene.picks.iter().filter(|(_, _, t)| matches!(t, routing_ui::RouteRef::Wire(i) if *i == wi)).collect();
        let near = |a: [f32; 3]| vec3::dist(a, p) < 40.0;
        for s in segs.windows(2).filter(|s| vec3::dist(s[0].1, s[1].0) < 0.01 && near(s[0].1)) {
            let (u, v) = (vec3::norm(vec3::sub(s[0].1, s[0].0)), vec3::norm(vec3::sub(s[1].1, s[1].0)));
            assert!(vec3::dot(u, v) > 0.6, "{} turns sharply at {:?}: {:?}", w.number, s[0].1, segs.iter().filter(|t| near(t.0)).map(|t| (t.0, t.1)).collect::<Vec<_>>());
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[test]
fn routed_pipes_are_round_tubes_bent_round_their_corners() {
    let prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = Analysis::build(&prj);
    let room = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let pipe = an.routing.items.iter().find(|i| i.kind == routing3d::RouteKind::Tube && i.routed() && i.points.len() > 3).expect("a pipe with corners");
    let mut ui = PanelUi { show_wires: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, room);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, room, &shown);
    assert!(!scene.round_tubes.is_empty());
    // Its corners are arcs: more segments than the route has corners.
    let segments: Vec<_> = scene.picks.iter().filter(|(_, _, t)| matches!(t, routing_ui::RouteRef::Item(k) if *k == pipe.key)).collect();
    assert!(segments.len() > pipe.points.len(), "{} segments, {} points", segments.len(), pipe.points.len());
    assert!(scene.wires.iter().any(|w| w.line.tube && w.line.diameter == pipe.diameter));
}

#[test]
fn cables_are_picked_on_the_plate_like_wires() {
    let prj = openecraft_core::sample::demo_project();
    let an = openecraft_analysis::checked_analysis(&prj);
    let pos = panel::positions(&prj.layout);
    // The middle of a segment of a cable's route over the plate of a cabinet.
    let (ei, index, q) = an
        .routing
        .items
        .iter()
        .enumerate()
        .filter(|(_, it)| it.kind == routing3d::RouteKind::Cable && it.routed())
        .find_map(|(i, it)| {
            let ei = *it.enclosures.first()?;
            let pts = it.stretches_in_lineup(&prj.layout, ei).into_iter().find(|s| s.len() >= 2)?;
            let (a, b) = (pts[0], pts[1]);
            Some((ei, i, p((a[0] + b[0]) / 2.0 - pos[ei][0] - PLATE_MARGIN, (a[1] + b[1]) / 2.0 - pos[ei][1] - PLATE_MARGIN)))
        })
        .expect("a cable over a plate");
    let mut ui = PanelUi::default();
    assert!(ui.cables_at(&prj, &an, ei, q, 2.0).contains(&index));
    assert!(ui.cables_at(&prj, &an, ei, p(-5000.0, -5000.0), 2.0).is_empty());
    // Picked, it is shown as in the 3D view: no wire or item selected with it.
    ui.selection.insert(7);
    ui.selected_wire = Some(("-K1:A1".into(), "-K2:A1".into()));
    ui.select_route(&an, &an.routing.items[index].key);
    assert_eq!(ui.selected_route.as_deref(), Some(an.routing.items[index].key.as_str()));
    assert!(ui.selected_wire.is_none() && ui.selection.is_empty() && ui.status.contains(&an.routing.items[index].label));
}

#[test]
fn wires_entering_the_ducts_take_out_the_fingers_they_pass() {
    // Shown, the wires pass through the walls of the ducts: the fingers there are left out.
    let prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let faces = |show_wires: bool| {
        let mut ui = PanelUi { show_wires, ..Default::default() };
        let shown = ui.shown_3d(&prj, 0);
        ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown).faces.len()
    };
    let (hidden, shown) = (faces(false), faces(true));
    assert!(shown < hidden && (hidden - shown) % 6 == 0, "{hidden} faces, {shown} with the wires");
}

#[test]
fn wires_running_together_lie_side_by_side() {
    // In the ducts of the demo cabinet many wires run the same way: no two straight runs
    // of different wires lie inside each other (but at their ends, where they leave their
    // devices over them).
    let prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { show_wires: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, 0);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    let axis = |a: [f32; 3], b: [f32; 3]| {
        let along: Vec<usize> = (0..3).filter(|&k| (a[k] - b[k]).abs() > 0.01).collect();
        (along.len() == 1 && (a[along[0]] - b[along[0]]).abs() > 30.0).then(|| along[0])
    };
    // The pieces of each wire without the stretch at either end of each piece.
    type Segment = ([f32; 3], [f32; 3]);
    let mut pieces: Vec<(usize, Vec<Segment>)> = Vec::new();
    for (a, b, t) in &scene.picks {
        let routing_ui::RouteRef::Wire(wi) = t else { continue };
        match pieces.last_mut() {
            Some((w, segs)) if w == wi && segs.last().is_some_and(|s| s.1 == *a) => segs.push((*a, *b)),
            _ => pieces.push((*wi, vec![(*a, *b)])),
        }
    }
    let runs: Vec<(usize, usize, [f32; 3], [f32; 3])> = pieces
        .iter()
        .flat_map(|(wi, segs)| segs.iter().skip(1).take(segs.len().saturating_sub(2)).filter_map(move |(a, b)| axis(*a, *b).map(|k| (*wi, k, *a, *b))))
        .collect();
    let radius = |wi: usize| openecraft_core::harness::outer_diameter(&an.wiring[wi].cross_section) / 2.0;
    let mut together = 0;
    for (i, &(w1, k1, a1, b1)) in runs.iter().enumerate() {
        for &(w2, k2, a2, b2) in &runs[i + 1..] {
            if w1 == w2 || k1 != k2 {
                continue;
            }
            let overlap = a1[k1].max(b1[k1]).min(a2[k1].max(b2[k1])) - a1[k1].min(b1[k1]).max(a2[k1].min(b2[k1]));
            let apart = (0..3).filter(|&k| k != k1).map(|k| (a1[k] - a2[k]).powi(2)).sum::<f32>().sqrt();
            if overlap > 10.0 && apart < radius(w1) + radius(w2) + 2.0 {
                together += 1;
                assert!(apart >= radius(w1) + radius(w2) - 0.01, "{} and {} inside each other: {a1:?} {b1:?} / {a2:?} {b2:?}", an.wiring[w1].number, an.wiring[w2].number);
            }
        }
    }
    assert!(together > 5, "{together} runs side by side");
}

#[test]
fn wires_and_cables_laid_side_by_side_keep_in_front_of_the_plate() {
    // In the cabinets of the demo and of the building (their view: the plate in front of
    // z 0) every wire and cable drawn inside stays in front of the mounting plate with
    // its whole thickness.
    let demo = openecraft_core::sample::demo_project();
    let building = openecraft_core::sample::example("building_services").unwrap();
    for (prj, name) in [(&demo, "+CAB1"), (&building, "+CC1")] {
        let an = Analysis::build(prj);
        let ei = prj.layout.enclosures.iter().position(|e| e.name.ends_with(name)).unwrap();
        let e = &prj.layout.enclosures[ei];
        let mut ui = PanelUi { enclosure: ei, show_wires: true, ..Default::default() };
        let shown = ui.shown_3d(prj, ei);
        let scene = ui.scene_3d(&egui::Context::default(), prj, &an, ei, &shown);
        let inside = |q: &[f32; 3]| q[0] > 0.0 && q[0] < e.width && q[1] > 0.0 && q[1] < e.height && q[2] < e.depth;
        let mut checked = 0;
        for (a, b, t) in &scene.picks {
            let radius = match t {
                routing_ui::RouteRef::Wire(wi) if an.wiring[*wi].door == (None, None) => openecraft_core::harness::outer_diameter(&an.wiring[*wi].cross_section) / 2.0,
                routing_ui::RouteRef::Item(key) => an.routing.item(key).map_or(0.0, |i| i.diameter / 2.0),
                _ => continue,
            };
            for q in [a, b].into_iter().filter(|q| inside(q)) {
                assert!(q[2] >= PLATE_Z + radius - 0.01, "{name}: {q:?} behind the plate (a cable: {})", matches!(t, routing_ui::RouteRef::Item(_)));
                checked += 1;
            }
        }
        assert!(checked > 100, "{name}: {checked}");
    }
}

#[test]
fn wires_pass_in_front_of_the_busbars() {
    // In the main distribution of the building the wires from the circuit breakers to
    // the duct above them cross the busbar: in front of it, not through it.
    let prj = openecraft_core::sample::example("building_services").unwrap();
    let an = Analysis::build(&prj);
    let ei = prj.layout.enclosures.iter().position(|e| e.items.iter().any(|i| i.kind == ItemKind::Busbar)).expect("busbars");
    let e = &prj.layout.enclosures[ei];
    let mut ui = PanelUi { enclosure: ei, show_wires: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, ei);
    let pose = shown.iter().find(|s| s.0 == ei).unwrap().1;
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, ei, &shown);
    let busbars: Vec<([f32; 3], [f32; 3])> = e
        .items
        .iter()
        .filter(|i| i.kind == ItemKind::Busbar)
        .map(|i| {
            let (a, b) = panel::item_box(e, i);
            let (lo, hi) = (pose.apply([a[0], e.height - b[1], a[2]]), pose.apply([b[0], e.height - a[1], b[2]]));
            ([0, 1, 2].map(|k| lo[k].min(hi[k]) + 0.5), [0, 1, 2].map(|k| lo[k].max(hi[k]) - 0.5))
        })
        .collect();
    let mut crossing = 0;
    for (a, b, t) in &scene.picks {
        if !matches!(t, routing_ui::RouteRef::Wire(_)) {
            continue;
        }
        for bx in &busbars {
            if openecraft_core::parts::vec3::segment_in_box(*a, *b, *bx).is_some() {
                crossing += 1;
            }
        }
    }
    assert_eq!(crossing, 0, "wire segments through a busbar");
}

#[test]
fn wires_go_into_the_openings_of_generated_connection_points() {
    // The generated connection points of the demo lie on the upper and lower edges of
    // their devices: the wire drawn to one starts in its opening and leaves it along its
    // axis, up or down at its height (its first millimetres out of the device), not
    // straight back to the plate along the device. Links of one device are not drawn.
    use openecraft_core::parts::vec3::{dist, dot, scale, sub};
    let prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let e = &prj.layout.enclosures[0];
    let mut ui = PanelUi { enclosure: 0, show_wires: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, 0);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    let mut checked = 0;
    for (wi, w) in an.wiring.iter().enumerate().filter(|(_, w)| w.enclosure == 0 && w.door == (None, None) && !w.links_one_device()) {
        let segs: Vec<([f32; 3], [f32; 3])> = scene.picks.iter().filter(|p| matches!(p.2, routing_ui::RouteRef::Wire(i) if i == wi)).map(|p| (p.0, p.1)).collect();
        for (t, axis, kind, from, to) in [(w.terminals.0, w.axes.0, w.ends.0, &w.from, &w.to), (w.terminals.1, w.axes.1, w.ends.1, &w.to, &w.from)] {
            let Some(t) = t.filter(|_| kind == panel::EndKind::Generated) else { continue };
            let (t, axis) = ([t[0], e.height - t[1], t[2]], axis.map(|x| [x[0], -x[1], x[2]]).expect("the axis of a connection point"));
            assert!(axis[1].abs() > 0.99, "{} – {}: generated points open up or down, not {axis:?}", w.from, w.to);
            let inserted = scene3d::wire_end(&prj, &an.ends, from, to, &w.cross_section).inserted();
            let hole = sub(t, scale(axis, inserted));
            assert!(segs.iter().any(|s| dist(s.0, hole) < 0.01 || dist(s.1, hole) < 0.01), "{} – {}: the drawn wire does not start in the opening below {t:?}", w.from, w.to);
            // Along the drawn wire from the opening to 4 mm out of the device.
            let mut at = hole;
            let mut used = vec![false; segs.len()];
            while dist(at, hole) < inserted + 4.0 {
                let Some(k) = (0..segs.len()).find(|&k| !used[k] && (dist(segs[k].0, at) < 0.01 || dist(segs[k].1, at) < 0.01)) else { break };
                used[k] = true;
                at = if dist(segs[k].0, at) < 0.01 { segs[k].1 } else { segs[k].0 };
            }
            let d = sub(at, hole);
            assert!(dist(at, hole) >= inserted + 4.0 && dot(d, axis) > 0.9 * dist(at, hole), "{} – {}: out of the opening at {t:?} towards {d:?}", w.from, w.to);
            checked += 1;
        }
    }
    assert!(checked > 20, "{checked}");
}

#[test]
fn face_summaries_count_openings_apart() {
    let item = |kind: ItemKind, opening: Opening| PanelItem { kind, opening, ..Default::default() };
    let rail = item(ItemKind::Rail, Opening::Cutout);
    let window = item(ItemKind::Cutout, Opening::Window);
    let door = item(ItemKind::Cutout, Opening::Door);
    let device = item(ItemKind::Device, Opening::Cutout);
    assert_eq!(face_summary(&[]), "empty");
    assert_eq!(face_summary(&[&window]), "1 window");
    assert_eq!(face_summary(&[&rail, &device, &device, &door]), "1 rail, 2 devices, 1 door");
}

#[test]
fn inner_walls_end_on_the_walls_of_the_room() {
    let room = panel::new_room(&mut Project::default(), "+ROOM1", 4030.0, 3000.0, 2800.0);
    let walls = panel::walls(&room);
    // The grid alone would leave 50 mm to the rear wall and 30 mm to the right one.
    assert_eq!(plan::inner_corner(&walls, None, p(2000.0, 40.0)), p(2000.0, 0.0));
    assert_eq!(plan::inner_corner(&walls, Some(p(2000.0, 1000.0)), p(4010.0, 1000.0)), p(4030.0, 1000.0));
    // Away from the walls the grid stays.
    assert_eq!(plan::inner_corner(&walls, Some(p(2000.0, 0.0)), p(2000.0, 1490.0)), p(2000.0, 1500.0));
}

#[test]
fn new_enclosures_and_rooms_take_free_names() {
    let mut prj = Project::default();
    let mut ui = PanelUi::default();
    ui.new_room(&mut prj);
    ui.new_enclosure_dialog(&prj, &PartsDb::default());
    assert_eq!(ui.new_enclosure.as_ref().map(|n| n.name.as_str()), Some("+CAB1"));
    ui.new_room(&mut prj);
    assert_eq!(prj.layout.enclosures[1].name, "+ROOM2");
}

#[test]
fn pipe_runs_and_the_floor_belong_to_rooms() {
    let mut prj = Project::default();
    let mut ui = PanelUi::default();
    // Not in a cabinet.
    let cab = panel::new_enclosure(&mut prj, panel::ENCLOSURE_PART, "+CAB1");
    prj.layout.enclosures.push(cab);
    ui.enclosure_index(&prj);
    ui.choose_tool(Tool::PipeRun);
    assert_eq!(ui.tool, Tool::Select);
    // In a room on any of its faces, the floor among them.
    ui.new_room(&mut prj);
    let ri = ui.enclosure_index(&prj).unwrap();
    assert!(prj.layout.enclosures[ri].faces().contains(&Face::Bottom));
    ui.front_face(Face::Bottom, false);
    ui.choose_tool(Tool::PipeRun);
    assert_eq!((ui.tool.clone(), ui.view, ui.face), (Tool::PipeRun, View::Front, Face::Bottom));
    // Corners at right angles, along the longer direction.
    assert_eq!(ortho(Some(p(0.0, 0.0)), p(500.0, 40.0)), p(500.0, 0.0));
    assert_eq!(ortho(Some(p(0.0, 0.0)), p(40.0, -500.0)), p(0.0, -500.0));
    assert_eq!(ortho(None, p(40.0, 50.0)), p(40.0, 50.0));
}

#[test]
fn a_device_from_the_schematic_is_shown_where_it_is_placed() {
    let prj = openecraft_core::sample::example("building_services").unwrap();
    let mut ui = PanelUi::default();
    assert!(!ui.focus_device(&prj, "=NOPE-X1", false), "not placed");
    // On the floor of a room: the floor plan with the device selected.
    let (ei, it) = panel::locate(&prj, "=WAT+TR-GP1").expect("booster pump placed");
    assert!(ui.focus_device(&prj, "=WAT+TR-GP1", false));
    assert_eq!((ui.enclosure, ui.view, ui.selection.iter().copied().collect::<Vec<_>>()), (ei, View::Plan, vec![it.id]));
    // In 3D the camera looks at it from close by.
    assert!(ui.focus_device(&prj, "=WAT+TR-GP1", true));
    assert_eq!(ui.view, View::ThreeD);
    let cam = ui.cam.expect("camera");
    let full = view3d::default_cam(&prj, &ui.shown_3d(&prj, ei));
    assert!(cam.dist < full.dist, "{} {}", cam.dist, full.dist);
    // On a mounting plate: the front view of its cabinet.
    let (ci, _) = panel::locate(&prj, "=CTL+CC1-A1").expect("PLC placed");
    assert!(ui.focus_device(&prj, "=CTL+CC1-A1", false));
    assert_eq!((ui.enclosure, ui.view, ui.face), (ci, View::Front, Face::Plate));
}

/// Shapes of one frame of the 3D view of the room of `prj`, and the smallest alpha of
/// a filled shape.
fn room_frame(ui: &mut PanelUi, prj: &mut Project, an: &openecraft_core::analysis::Analysis) -> (usize, u8) {
    let room = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    (ui.enclosure, ui.view) = (room, View::ThreeD);
    let ctx = egui::Context::default();
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 800.0))), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui_| ui.view_3d(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(prj), room, an));
    out.textures_delta.clear();
    let mut alpha = 255;
    let cube = egui::Rect::from_min_max(egui::pos2(1200.0 - ViewCube::full().size().x - 6.0, 0.0), egui::pos2(1200.0, ViewCube::full().size().y + 6.0));
    for s in &out.shapes {
        // Unfilled paths are outlines, not faces; the view cube is no face of the room.
        if let egui::Shape::Path(p) = &s.shape {
            if p.fill.a() > 0 && !cube.contains_rect(p.visual_bounding_rect()) {
                alpha = alpha.min(p.fill.a());
            }
        }
    }
    (out.shapes.len(), alpha)
}

#[test]
fn the_camera_glides_to_a_standard_view_over_the_frames() {
    let mut prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let mut ui = PanelUi::default();
    room_frame(&mut ui, &mut prj, &an);
    let start = ui.cam.unwrap();
    let (yaw, pitch) = openecraft_core::parts::vec3::view_from([0, 1, 0], start.yaw);
    let pitch = pitch.min(nav3d::MAX_PITCH);
    let goal = Orbit { yaw, pitch, ..start };
    ui.cam_goal = Some((goal, start));
    let room = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let ctx = egui::Context::default();
    for _ in 0..200 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 800.0))), predicted_dt: 1.0 / 60.0, ..Default::default() };
        ctx.run_ui(input, |ui_| ui.view_3d(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), room, &an)).textures_delta.clear();
        if ui.cam_goal.is_none() {
            break;
        }
    }
    assert_eq!(ui.cam, Some(goal), "arrived at the view from above");
}

#[test]
fn the_view_cube_turns_the_camera_to_the_face_clicked() {
    let mut prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let mut ui = PanelUi::default();
    room_frame(&mut ui, &mut prj, &an);
    let start = ui.cam.unwrap();
    let room = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let cube = ViewCube::full();
    let centre = egui::pos2(1200.0 - cube.size().x / 2.0 - 6.0, cube.size().y / 2.0 + 6.0);
    // The middle of the front face, lower left of the middle of the cube seen from the front right.
    let proj = openecraft_ui::view_cube::Projection::new(start.yaw, start.pitch, centre, cube.half);
    let front = proj.regions().into_iter().find(|r| r.dir == [0, 0, 1]).unwrap();
    let at = (front.pts.iter().fold(egui::Vec2::ZERO, |s, p| s + p.to_vec2()) / 4.0).to_pos2();
    let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let ctx = egui::Context::default();
    let mut events = vec![vec![], vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![press(false)]];
    events.extend((0..200).map(|_| vec![]));
    for ev in events {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 800.0))), predicted_dt: 1.0 / 60.0, events: ev, ..Default::default() };
        ctx.run_ui(input, |ui_| ui.view_3d(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), room, &an)).textures_delta.clear();
    }
    assert!(ui.cam_goal.is_none(), "arrived");
    assert_eq!(ui.cam, Some(Orbit { yaw: 0.0, pitch: 0.0, ..start }), "seen from the front, nothing else changed");
}

#[test]
fn walls_in_front_and_the_ceiling_can_be_left_out() {
    let mut prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let mut ui = PanelUi::default();
    let (all, alpha) = room_frame(&mut ui, &mut prj, &an);
    assert!(alpha < 200, "walls in front are see-through");
    ui.hide_ceiling = true;
    let (no_ceiling, _) = room_frame(&mut ui, &mut prj, &an);
    assert!(no_ceiling < all, "{no_ceiling} {all}");
    ui.hide_front_walls = true;
    let (open, _) = room_frame(&mut ui, &mut prj, &an);
    assert!(open < no_ceiling, "{open} {no_ceiling}");
    // Opaque walls in front.
    let mut ui = PanelUi { wall_opacity: 1.0, ..Default::default() };
    assert_eq!(room_frame(&mut ui, &mut prj, &an).1, 255);
}

#[test]
fn wires_take_their_own_colours() {
    let rgb = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
    let blue = rgb(openecraft_core::potentials::color_rgb("BU").unwrap());
    assert_eq!(wire_look(WireColors::IEC, "BU", false, false, false), (blue, None, 1.5));
    let (green, yellow) = (rgb(openecraft_core::potentials::color_rgb("GN").unwrap()), rgb(openecraft_core::potentials::color_rgb("YE").unwrap()));
    assert_eq!(wire_look(WireColors::IEC, "gn/ye", false, false, false), (green, Some(yellow), 1.5), "two colours: a stripe");
    assert_eq!(wire_look(WireColors::IEC, "", false, false, false).0, WIRE_COLOR, "no colour code");
    assert_eq!(wire_look(WireColors::IEC, "BU", true, false, false).0, WIRE_HIGHLIGHT);
    assert_eq!(wire_look(WireColors::IEC, "BU", false, true, false).0, WIRE_DONE);
    assert_eq!(wire_look(WireColors::IEC, "BU", false, false, true).0, blue.gamma_multiply(0.3), "dimmed while another is selected");
    // A colour code of the project (issue #889), also as the stripe of two colours.
    let own = [openecraft_core::potentials::ColorCode { code: "LBU".into(), name: "light blue".into(), rgb: [120, 190, 240] }];
    let light = rgb([120, 190, 240]);
    assert_eq!(wire_look(WireColors::new(&own), "LBU", false, false, false), (light, None, 1.5));
    assert_eq!(wire_look(WireColors::new(&own), "WH/LBU", false, false, false).1, Some(light));
    assert_eq!(wire_look(WireColors::IEC, "LBU", false, false, false).0, WIRE_COLOR, "unknown without the project");
}

#[test]
fn wires_in_3d_have_their_colour_and_size() {
    let mut prj = openecraft_core::sample::example("cabinet_lineup").unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let colors: std::collections::HashSet<Color32> = an.wiring.iter().filter_map(|w| openecraft_core::potentials::color_rgb(&w.color)).map(|c| Color32::from_rgb(c[0], c[1], c[2])).collect();
    assert!(colors.len() > 1, "the example has wires of several colours");
    let e = an.wiring[0].enclosure;
    // Lines of one frame of the 3D view: their colours and the widest.
    let frame = |ui: &mut PanelUi, prj: &mut Project| {
        let ctx = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 800.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui_| ui.view_3d(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(prj), e, &an));
        out.textures_delta.clear();
        let mut seen = std::collections::HashSet::new();
        let mut widest = 0.0f32;
        for s in &out.shapes {
            if let egui::Shape::LineSegment { stroke, .. } = &s.shape {
                seen.insert(stroke.color);
                widest = widest.max(stroke.width);
            }
        }
        (seen, widest)
    };
    let mut ui = PanelUi { enclosure: e, view: View::ThreeD, ..Default::default() };
    let (seen, far) = frame(&mut ui, &mut prj);
    assert!(colors.iter().filter(|c| seen.contains(c)).count() > 1, "drawn in their colours");
    // Closer, the wires are thicker on the screen.
    let cam = ui.cam.as_mut().unwrap();
    cam.dist *= 0.2;
    let (_, near) = frame(&mut ui, &mut prj);
    assert!(near > far, "{near} {far}");
}

/// Draws one frame of the 3D view of the room of `prj`; the shapes it painted.
fn room_shapes(ui: &mut PanelUi, prj: &mut Project, an: &openecraft_core::analysis::Analysis, yaw: f32) -> Vec<egui::Shape> {
    let room = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    (ui.enclosure, ui.view) = (room, View::ThreeD);
    if let Some(cam) = ui.cam.as_mut() {
        cam.yaw = yaw;
    }
    let ctx = egui::Context::default();
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 800.0))), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui_| ui.view_3d(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(prj), room, an));
    out.textures_delta.clear();
    out.shapes.into_iter().map(|s| s.shape).collect()
}

#[test]
fn the_3d_scene_is_built_again_only_when_what_it_shows_changes() {
    let mut prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let mut ui = PanelUi::default();
    let id = |ui: &PanelUi| ui.scene.as_ref().map(|s| s.id);
    let first = room_shapes(&mut ui, &mut prj, &an, 0.5);
    let built = id(&ui);
    assert!(built.is_some());
    // Turning the camera only projects the scene again.
    let turned = room_shapes(&mut ui, &mut prj, &an, 1.5);
    assert_eq!(id(&ui), built);
    assert_ne!(first.len(), 0);
    assert_ne!(format!("{first:?}"), format!("{turned:?}"));
    // A selection and what is linked to it only colour the scene: the same one.
    let room = ui.enclosure;
    let item = prj.layout.enclosures[room].items[0].id;
    ui.selection.insert(item);
    let selected_shapes = room_shapes(&mut ui, &mut prj, &an, 1.5);
    let selected = id(&ui);
    assert_eq!(selected, built);
    assert_ne!(format!("{selected_shapes:?}"), format!("{turned:?}"), "drawn in the colour of the selection");
    ui.linked.insert(item + 1);
    room_shapes(&mut ui, &mut prj, &an, 1.5);
    assert_eq!(id(&ui), selected);
    // The ceiling, a moved item and a new analysis build it again.
    ui.hide_ceiling = true;
    room_shapes(&mut ui, &mut prj, &an, 1.5);
    assert_ne!(id(&ui), selected);
    let hidden = id(&ui);
    prj.layout.enclosures[room].items[0].x += 10.0;
    room_shapes(&mut ui, &mut prj, &an, 1.5);
    assert_ne!(id(&ui), hidden);
    let moved = id(&ui);
    room_shapes(&mut ui, &mut prj, &an, 1.5);
    assert_eq!(id(&ui), moved);
    let an = openecraft_core::analysis::Analysis::build(&prj);
    room_shapes(&mut ui, &mut prj, &an, 1.5);
    assert_ne!(id(&ui), moved);
}

#[test]
fn the_graphics_card_draws_the_scene_and_egui_the_rest() {
    let mut prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let mut painted = PanelUi::default();
    let mut gpu = PanelUi { gpu_3d: true, ..Default::default() };
    let shapes = room_shapes(&mut gpu, &mut prj, &an, 0.5);
    let callbacks = shapes.iter().filter(|s| matches!(s, egui::Shape::Callback(_))).count();
    assert_eq!(callbacks, 1);
    // No faces painted by egui: the background, labels, outlines and the hint only.
    let all = room_shapes(&mut painted, &mut prj, &an, 0.5);
    assert!(shapes.len() * 4 < all.len(), "{} {}", shapes.len(), all.len());
    assert!(!all.iter().any(|s| matches!(s, egui::Shape::Callback(_))));
}

#[test]
fn clicking_in_the_3d_view_picks_from_the_scene_with_the_graphics_card_too() {
    let mut prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    for gpu_3d in [false, true] {
        let mut ui = PanelUi { gpu_3d, ..Default::default() };
        room_shapes(&mut ui, &mut prj, &an, 0.5);
        let room = ui.enclosure;
        let scene = ui.scene.clone().unwrap();
        let cam = ui.cam.unwrap();
        let (eye, right, up, fwd) = cam.basis();
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 800.0));
        let camera = gpu3d::Camera { eye, right, up, fwd, f: rect.height() * 1.3 };
        let prims = view3d::project(&scene, &[], &scene3d::Highlight::default(), &camera, rect, ui.wall_opacity, false);
        // The centre of a device face that nothing picked is drawn over, clicked.
        let centre = |pts: &[egui::Pos2]| (pts.iter().fold(egui::Vec2::ZERO, |a, q| a + q.to_vec2()) / pts.len() as f32).to_pos2();
        let top = |q: egui::Pos2| prims.iter().rev().find_map(|p| match p {
            view3d::Prim::Face { pts, n, item: Some(item), .. } if super::view3d::point_in_convex(q, &pts[..*n as usize]) => Some(item.1),
            _ => None,
        });
        let target = prims.iter().rev().find_map(|p| match p {
            view3d::Prim::Face { pts, n, item: Some((k, id)), .. } if prj.layout.enclosures[*k].item(*id).is_some_and(|i| i.kind == ItemKind::Device) => {
                let at = centre(&pts[..*n as usize]);
                (top(at) == Some(*id) && rect.contains(at)).then_some((at, *id))
            }
            _ => None,
        });
        let Some((at, id)) = target else { panic!("no device face") };
        let ctx = egui::Context::default();
        for (t, pressed) in [(0.0, None), (0.1, Some(true)), (0.15, Some(false))] {
            let mut events = vec![egui::Event::PointerMoved(at)];
            events.extend(pressed.map(|pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }));
            let input = egui::RawInput { screen_rect: Some(rect), time: Some(t), events, ..Default::default() };
            ctx.run_ui(input, |ui_| ui.view_3d(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), room, &an)).textures_delta.clear();
        }
        assert!(ui.selection.contains(&id), "gpu {gpu_3d}");
    }
}

#[test]
fn a_selected_cable_shows_its_properties() {
    // As a selected wire: the panel shows the cable with its route and the devices at
    // its ends, not the properties of the enclosure.
    let mut prj = openecraft_core::sample::demo_project();
    let an = openecraft_analysis::checked_analysis(&prj);
    let cable = an.routing.items.iter().find(|i| i.kind == routing3d::RouteKind::Cable && i.routed()).expect("a routed cable");
    let device = cable.ends.iter().filter_map(|e| prj.layout.enclosures.get(e.enclosure?)?.item(e.item?)).find(|i| !i.tag.is_empty()).expect("a device at an end").tag.clone();
    // Its cores with the connection points they join.
    let core = an.connections.iter().find(|c| c.cable == cable.key).expect("a core of the cable");
    let points = [core.a, core.b].map(|pin| openecraft_core::netlist::pin_designation(&prj, pin));
    let mut ui = PanelUi { selected_route: Some(cable.key.clone()), ..Default::default() };
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |c| {
        egui::CentralPanel::default().show(c, |u| ui.properties(u, &mut prj, &an, &PartsDb::default()));
    });
    fn texts(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) => out.push(t.galley.job.text.clone()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    out.textures_delta.clear();
    let mut shown = Vec::new();
    out.shapes.iter().for_each(|c| texts(&c.shape, &mut shown));
    for want in [cable.label.as_str(), tr("Free air"), tr("Connected devices"), device.as_str(), tr("Cores"), points[0].as_str(), points[1].as_str()] {
        assert!(shown.iter().any(|t| t.contains(want)), "{want} in {shown:?}");
    }
    assert!(!shown.iter().any(|t| t == tr("Enclosure")), "{shown:?}");
}

#[test]
fn wires_are_laid_out_on_another_thread_with_their_progress_shown() {
    let prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let ctx = egui::Context::default();
    let mut ui = PanelUi { show_wires: true, ..Default::default() };
    ui.layouts.wait = 0;
    let shown = ui.shown_3d(&prj, 0);
    let first = ui.scene_3d(&ctx, &prj, &an, 0, &shown);
    // With threads the scene does not wait for the layout: its wires are shown as routed
    // until it is done (without threads it is done at once).
    if let Some(key) = first.waiting {
        assert!(ui.layouts.running(key) && ui.layouts.progress().is_some_and(|p| (0.0..=1.0).contains(&p)));
        while ui.layouts.progress().is_some() {
            ui.layouts.collect();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    let laid = ui.scene_3d(&ctx, &prj, &an, 0, &shown);
    assert!(laid.waiting.is_none() && ui.layouts.progress().is_none());
    assert!(first.waiting.is_none() || laid.id != first.id);
    assert_eq!(ui.scene_3d(&ctx, &prj, &an, 0, &shown).id, laid.id, "kept");
    // A wire selected keeps the scene; one mounted draws it again with the same layout,
    // none worked out again.
    let wire = an.wiring.iter().position(|w| w.in_enclosure(0) && !w.links_one_device() && w.cable.is_empty()).unwrap();
    ui.selected_wire = Some(an.wiring[wire].key());
    assert_eq!(ui.scene_3d(&ctx, &prj, &an, 0, &shown).id, laid.id, "kept");
    ui.done_wires.insert(an.wiring[wire].key());
    let done = ui.scene_3d(&ctx, &prj, &an, 0, &shown);
    assert!(done.id != laid.id && done.waiting.is_none() && ui.layouts.progress().is_none());
    // During a gesture none is worked out: shown as routed.
    let mut moved = prj.clone();
    let device = moved.layout.enclosures[0].items.iter().position(|i| i.kind == ItemKind::Device).unwrap();
    moved.layout.enclosures[0].items[device].x += 30.0;
    ui.drag = Some(MoveDrag { start: openecraft_core::geom::p(0.0, 0.0), originals: Vec::new(), resize: None, before: None });
    let dragged = ui.scene_3d(&ctx, &moved, &an, 0, &shown);
    assert!(dragged.waiting.is_some() && ui.layouts.progress().is_none());
}

#[test]
fn wires_to_the_door_keep_their_layout_while_it_turns() {
    // The wires are laid out once with the door open; while it turns, the parts on the
    // door turn with it and the wires inside stay where they were laid (issue #270).
    let prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let ctx = egui::Context::default();
    let mut ui = PanelUi { show_wires: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, 0);
    let open = ui.scene_3d(&ctx, &prj, &an, 0, &shown);
    assert!(open.waiting.is_none());
    let on_door = |t: &routing_ui::RouteRef| matches!(t, routing_ui::RouteRef::Wire(wi) if an.wiring[*wi].door != (None, None));
    assert!(open.tube_paths.iter().any(|(_, _, t)| on_door(t)), "the demo has wires to its door");
    // No new layout is worked out (none would be waited for).
    ui.layouts.wait = 0;
    ui.door_open = false;
    ui.door_angle = DOOR_OPEN_ANGLE / 2.0;
    let turning = ui.scene_3d(&ctx, &prj, &an, 0, &shown);
    assert!(turning.waiting.is_none() && ui.layouts.progress().is_none());
    assert_eq!(open.tube_paths.len(), turning.tube_paths.len());
    let e = &prj.layout.enclosures[0];
    let pose = shown.iter().find(|s| s.0 == 0).unwrap().1;
    let hinge = pose.apply([if e.door_hinge == panel::DoorHinge::Right { e.width } else { 0.0 }, 0.0, e.depth]);
    let off_hinge = |q: [f32; 3]| ((q[0] - hinge[0]).powi(2) + (q[2] - hinge[2]).powi(2)).sqrt();
    let mut turned = 0;
    for (n, ((a, _, t), (b, _, _))) in open.tube_paths.iter().zip(&turning.tube_paths).enumerate() {
        assert_eq!(a.len(), b.len(), "way {n}");
        if !on_door(t) {
            assert_eq!(a, b, "way {n} stays");
            continue;
        }
        if !matches!(t, routing_ui::RouteRef::Wire(wi) if an.wiring[*wi].enclosure == 0) {
            continue;
        }
        turned += 1;
        // Its end on the door moves, the end on the plate does not; inside the enclosure
        // the wire keeps its distance to the hinge.
        for (p, q) in a.iter().zip(b) {
            assert!((off_hinge(*p) - off_hinge(*q)).abs() < 0.01 && (p[1] - q[1]).abs() < 0.01, "way {n} turns about the hinge: {p:?} {q:?}");
        }
        assert!(a.iter().zip(b).any(|(p, q)| vec3::dist(*p, *q) > 10.0), "way {n} turns with the door");
        let jumper = matches!(t, routing_ui::RouteRef::Wire(wi) if an.wiring[*wi].on_door());
        assert!(jumper || a.iter().zip(b).any(|(p, q)| p == q), "way {n} stays inside");
    }
    assert!(turned > 0);
}

#[test]
fn cores_part_from_their_cable_without_lying_in_each_other() {
    // The five cores of the main cable to the AC distribution part in front of its
    // terminals: each from its own place in the cable, none inside another where they
    // start, thinner than half the cable.
    let prj = openecraft_core::sample::example("building_services").unwrap();
    let an = Analysis::build(&prj);
    let acd = prj.layout.enclosures.iter().position(|e| e.name == "+ACD").unwrap();
    let w12 = an.routing.item("=MD-W12").unwrap();
    let ui = PanelUi::default();
    let lines = ui.routing_lines_3d(&prj, &an, &[acd], &|_, q| q, None, None);
    let at = w12.ends.iter().find(|e| e.tag == "=ESS+ACD-X0").unwrap();
    let cores: Vec<_> = lines.iter().filter(|l| l.as_is && at.cores.iter().any(|q| l.points.last() == Some(q))).collect();
    assert_eq!(cores.len(), 5);
    for (i, a) in cores.iter().enumerate() {
        assert!(a.diameter < w12.diameter * 0.5);
        for b in &cores[i + 1..] {
            assert!(vec3::dist(a.points[0], b.points[0]) >= a.diameter - 0.01, "{:?} {:?}", a.points[0], b.points[0]);
        }
    }
}

#[test]
fn a_cable_ending_behind_a_corner_ends_on_its_bend() {
    // Along x, round a corner (bend radius 100) and 110 on along y to the middle of two
    // connection points: the cores part 60 before them, 50 behind the corner, where the
    // bend of the cable has not ended yet.
    let way = [[0.0, 0.0, 0.0], [500.0, 0.0, 0.0], [500.0, 60.0, 0.0], [500.0, 110.0, 0.0]];
    let at = [([495.0, 110.0, 0.0], [0.0, -1.0, 0.0]), ([505.0, 110.0, 0.0], [0.0, -1.0, 0.0])];
    let (keep, tail, cores) = routing_ui::fan_out(&way, &[0.0, 100.0, 0.0, 0.0], &at, &[], 20.0, 5.0, None);
    // The cable keeps its way up to the corner and ends on the bend round it, as far
    // behind the corner (along y) as it was cut.
    assert_eq!(keep, 1);
    assert!(vec3::dist(tail[0], [400.0, 0.0, 0.0]) < 0.01 && tail.len() > 3, "{tail:?}");
    assert!(tail.iter().all(|q| (vec3::dist(*q, [400.0, 100.0, 0.0]) - 100.0).abs() < 0.01), "{tail:?}");
    let end = tail[tail.len() - 1];
    assert!((end[1] - 50.0).abs() < 0.01, "{tail:?}");
    // The cores go on from there the way the bend runs.
    for core in &cores {
        let on = vec3::norm(vec3::sub(core[1], core[0]));
        assert!(vec3::dist(core[0], end) < 10.0 && on[0] > 0.3 && on[1] > 0.7, "{core:?}");
    }
    // Further behind the corner nothing changes: it ends on its straight way.
    let long = [[0.0, 0.0, 0.0], [500.0, 0.0, 0.0], [500.0, 300.0, 0.0], [500.0, 350.0, 0.0]];
    let at = [([495.0, 350.0, 0.0], [0.0, -1.0, 0.0]), ([505.0, 350.0, 0.0], [0.0, -1.0, 0.0])];
    let (keep, tail, _) = routing_ui::fan_out(&long, &[0.0, 100.0, 0.0, 0.0], &at, &[], 20.0, 5.0, None);
    assert_eq!((keep, tail), (2, vec![[500.0, 290.0, 0.0]]));
}

#[test]
fn the_cores_of_a_cable_come_straight_into_their_ferrules() {
    // Two cores parting to terminals 40 mm apart, their wires leaving them downwards: with
    // 14 mm ferrules each ends straight up into its terminal for that long.
    let way = [[0.0, 0.0, 0.0], [0.0, 400.0, 0.0], [0.0, 500.0, 0.0]];
    let at = [([-20.0, 500.0, 0.0], [0.0, -1.0, 0.0]), ([20.0, 500.0, 0.0], [0.0, -1.0, 0.0])];
    let (_, _, cores) = routing_ui::fan_out(&way, &[0.0; 3], &at, &[14.0, 0.0], 20.0, 5.0, None);
    let (head, _) = vec3::split_at(&cores[0].iter().rev().copied().collect::<Vec<_>>(), 14.0);
    assert!(head.iter().all(|q| (q[0] + 20.0).abs() < 1e-3 && q[2].abs() < 1e-3), "{head:?}");
    assert_eq!(cores[0].last(), Some(&at[0].0));
    // Without one the curve comes into its point as before.
    let (_, _, plain) = routing_ui::fan_out(&way, &[0.0; 3], &at, &[], 20.0, 5.0, None);
    assert_eq!(plain[1], cores[1]);
    assert!(vec3::dist(plain[0][plain[0].len() - 2], at[0].0) < 14.0);
}

#[test]
fn the_faces_of_the_busbars_point_outward() {
    // Seen in the view, every face of the bars and their holders points away from the
    // system (a bar wound inside out shows its far faces, which fight with the holders
    // behind them); and nothing of a busbar lies in the plane of the plate.
    let prj = openecraft_core::sample::example("industrial_main_distribution").unwrap();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { enclosure: 0, show_wires: false, ..Default::default() };
    let shown = ui.shown_3d(&prj, 0);
    let s = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    let e = &prj.layout.enclosures[0];
    let mut checked = 0;
    for bar in e.items.iter().filter(|i| i.kind == ItemKind::Busbar) {
        let (lo, hi) = panel::item_box(e, bar);
        let (lo, hi) = ([lo[0], e.height - hi[1], lo[2]], [hi[0], e.height - lo[1], hi[2]]);
        for f in s.faces.iter().filter(|f| f.item() == Some((0, bar.id))) {
            let n = f.n as usize;
            let mid = [0, 1, 2].map(|k| f.pts[..n].iter().map(|p| p[k]).sum::<f32>() / n as f32);
            // A face on the outside of the system's box points out of it.
            let axis = (0..3).max_by(|&i, &j| f.normal[i].abs().total_cmp(&f.normal[j].abs())).unwrap();
            let out = if (mid[axis] - hi[axis]).abs() < 0.01 { 1.0 } else if (mid[axis] - lo[axis]).abs() < 0.01 { -1.0 } else { continue };
            assert!(f.normal[axis] * out > 0.99, "{} face at {mid:?} with normal {:?}", bar.part, f.normal);
            checked += 1;
        }
    }
    assert!(checked > 50, "{checked}");
}

#[test]
fn the_cores_of_a_cable_stay_between_their_ends() {
    // A cable up along y (z 200 in front of the plate) that turns towards the plate
    // right before its three terminals, 185 apart up the plate at z 90: the cores part
    // in the turn, heading at the plate, and must not swing on past the terminals
    // (into the bars they sit on) before they come up to them.
    let way = [[0.0, 0.0, 200.0], [0.0, 700.0, 200.0], [0.0, 705.0, 90.0], [0.0, 890.0, 90.0]];
    let at = [([0.0, 705.0, 90.0], [0.0, -1.0, 0.0]), ([0.0, 890.0, 90.0], [0.0, -1.0, 0.0]), ([0.0, 1075.0, 90.0], [0.0, -1.0, 0.0])];
    let (_, tail, cores) = routing_ui::fan_out(&way, &[0.0, 110.0, 110.0, 0.0], &at, &[], 55.0, 14.0, None);
    let end = tail[tail.len() - 1];
    for (core, (q, _)) in cores.iter().zip(&at) {
        let start = core[0];
        assert!(vec3::dist(start, end) < 30.0, "{start:?} off the cable's end {end:?}");
        for p in core {
            assert!(p[2] >= start[2].min(q[2]) - 0.01 && p[2] <= start[2].max(q[2]) + 0.01 && p[1] <= q[1] + 0.01, "{core:?}");
        }
    }
    // The terminal strip's box reaches to z 125: the cable ends clear of it (its
    // radius and more in front), the cores to the upper two terminals pass the lower
    // ones in front of the box (a core's radius and more), the core to the first comes
    // down into it without rising first.
    let strip = (([-20.0, 680.0, 20.0], [20.0, 1100.0, 125.0]), [0.0, 0.0, 1.0]);
    let (_, tail, cores) = routing_ui::fan_out(&way, &[0.0, 110.0, 110.0, 0.0], &at, &[], 55.0, 14.0, Some(strip));
    assert!(tail.iter().all(|p| p[2] >= 125.0 + 27.5 + 1.0 - 0.01), "{tail:?}");
    for (k, (core, (q, _))) in cores.iter().zip(&at).enumerate() {
        let passing: Vec<&[f32; 3]> = core.iter().filter(|p| at[..k].iter().any(|(o, _)| (p[1] - o[1]).abs() < 30.0)).collect();
        assert!(passing.iter().all(|p| p[2] >= 125.0 + 7.0 + 1.0 - 0.5), "core {k}: {core:?}");
        assert!(core.iter().all(|p| p[2] <= 250.0 && p[1] <= q[1] + 0.01), "core {k}: {core:?}");
        if k == 0 {
            assert!(core.iter().all(|p| p[2] <= core[0][2] + 0.01), "{core:?}");
        }
    }
}

#[test]
fn a_cable_that_is_not_routed_is_marked_in_the_3d_view() {
    // The motor cable of the demo with half a metre of clearance: not drawn, a
    // warning at both of its ends in the cabinet instead.
    let mut prj = openecraft_core::sample::demo_project();
    panel::place_accessory(&mut prj, 0, "GEN.GLAND-M25", Face::Bottom, openecraft_core::geom::p(80.0, 100.0)).unwrap();
    prj.layout.routing.clearance = 500.0;
    let an = Analysis::build(&prj);
    assert!(!an.routing.item("-W1").unwrap().routed());
    let mut ui = PanelUi { enclosure: 0, show_wires: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, 0);
    let s = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    let warnings: Vec<&scene3d::SceneLabel> = s.labels.iter().filter(|l| l.warning && l.tag.contains("-W1")).collect();
    assert_eq!(warnings.len(), 2, "{:?}", s.labels.iter().filter(|l| l.warning).map(|l| &l.tag).collect::<Vec<_>>());
    assert!(warnings.iter().all(|l| l.tag.contains(&openecraft_i18n::tr("not routed: {}").replace("{}", ""))), "{}", warnings[0].tag);
    assert!(!s.tube_paths.iter().any(|(_, _, t)| matches!(t, routing_ui::RouteRef::Item(k) if k == "-W1")));
}

/// Where the segments `a`–`b` and `c`–`d` come nearest to each other: the points on both.
fn segment_nearest(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    use openecraft_core::parts::vec3::{add, dot, sub};
    let (u, v, w) = (sub(b, a), sub(d, c), sub(a, c));
    let (uu, uv, vv, uw, vw) = (dot(u, u), dot(u, v), dot(v, v), dot(u, w), dot(v, w));
    let den = uu * vv - uv * uv;
    let mut s = if den.abs() < 1e-6 { 0.0 } else { ((uv * vw - vv * uw) / den).clamp(0.0, 1.0) };
    let t = if vv > 1e-9 { (uv * s + vw) / vv } else { 0.0 }.clamp(0.0, 1.0);
    s = if uu > 1e-9 { (uv * t - uw) / uu } else { 0.0 }.clamp(0.0, 1.0);
    (add(a, u.map(|x| x * s)), add(c, v.map(|x| x * t)))
}

/// Least distance from the segment `a`–`b` to a box (sampled along the segment).
fn box_gap(a: [f32; 3], b: [f32; 3], (lo, hi): ([f32; 3], [f32; 3])) -> f32 {
    (0..=12)
        .map(|k| {
            let t = k as f32 / 12.0;
            let q = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
            let d = [0, 1, 2].map(|i| (lo[i] - q[i]).max(q[i] - hi[i]).max(0.0));
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .fold(f32::INFINITY, f32::min)
}

/// The locknut of a cable gland inside its enclosure (view coordinates), the hole of the
/// gland through its wall, the box of the whole gland, its id and a name.
type Locknut = (([f32; 3], [f32; 3]), ([f32; 3], [f32; 3]), ([f32; 3], [f32; 3]), u64, String);

/// The segment `a`–`b` runs through the box (exactly, however thin the box).
fn segment_crosses_box(a: [f32; 3], b: [f32; 3], (lo, hi): ([f32; 3], [f32; 3])) -> bool {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for k in 0..3 {
        let d = b[k] - a[k];
        if d.abs() < 1e-9 {
            if a[k] < lo[k] || a[k] > hi[k] {
                return false;
            }
            continue;
        }
        let (u, v) = ((lo[k] - a[k]) / d, (hi[k] - a[k]) / d);
        t0 = t0.max(u.min(v));
        t1 = t1.min(u.max(v));
    }
    t0 <= t1
}

fn within_box(q: [f32; 3], (lo, hi): ([f32; 3], [f32; 3])) -> bool {
    (0..3).all(|k| q[k] >= lo[k] && q[k] <= hi[k])
}

/// Distance of a point (x, z) from the edges of a floor plan.
fn outline_gap(pts: &[[f32; 2]], q: [f32; 2]) -> f32 {
    let mut least = f32::INFINITY;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let (ab, aq) = ([b[0] - a[0], b[1] - a[1]], [q[0] - a[0], q[1] - a[1]]);
        let len2 = ab[0] * ab[0] + ab[1] * ab[1];
        let t = if len2 < 1e-9 { 0.0 } else { ((aq[0] * ab[0] + aq[1] * ab[1]) / len2).clamp(0.0, 1.0) };
        let p = [a[0] + ab[0] * t, a[1] + ab[1] * t];
        least = least.min(((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt());
    }
    least
}

/// What the wires, cables and tubes drawn in the 3D views of a project (every line-up
/// and room) clip: each other and themselves (beyond the overlap the layout leaves
/// where they are packed: a millimetre and a half between wires, two and a half
/// millimetres where a cable or pipe is involved), the devices, busbars, rails and
/// accessories, the bases, walls (but the fingers taken out) and covers of the cable
/// ducts, the walls, plate and door of a cabinet (but where they go out through a
/// gland or a passage), and the walls, floor and ceiling of a room; a line per clip.
fn clipping_in_3d(prj: &Project) -> Vec<String> {
    clipping_in_3d_of(prj, &Analysis::build(prj), None)
}

/// [`clipping_in_3d`] with the analysis `an`, in the scene of the line-up or room `only`
/// (none: in all of them).
fn clipping_in_3d_of(prj: &Project, an: &Analysis, only: Option<usize>) -> Vec<String> {
    use openecraft_core::panel::{self, Face, ItemKind, Role, PLATE_Z};
    use openecraft_core::parts::vec3::V3;
    let pos = panel::positions(&prj.layout);
    let tol = 0.3;
    let mut out = Vec::new();
    let scenes: Vec<usize> = (0..prj.layout.enclosures.len())
        .filter(|&k| prj.layout.enclosures[k].is_room() || panel::lineup_of(&prj.layout, k).first() == Some(&k))
        .filter(|&k| only.is_none_or(|o| o == k))
        .collect();
    for ei in scenes {
        let mut ui = PanelUi { enclosure: ei, show_wires: true, ..Default::default() };
        let shown = ui.shown_3d(prj, ei);
        // The tubes are laid out on another thread: the scene with them laid out.
        let ctx = egui::Context::default();
        let mut s = ui.scene_3d(&ctx, prj, an, ei, &shown);
        let started = std::time::Instant::now();
        while s.waiting.is_some() && started.elapsed().as_secs() < 600 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            s = ui.scene_3d(&ctx, prj, an, ei, &shown);
        }
        assert!(s.waiting.is_none(), "the layout of {} was not done", prj.layout.enclosures[ei].name);
        let view = prj.layout.enclosures[ei].name.clone();
        let label = |t: &routing_ui::RouteRef| match t {
            routing_ui::RouteRef::Wire(wi) => format!("wire {} - {}", an.wiring[*wi].from, an.wiring[*wi].to),
            routing_ui::RouteRef::Item(key) => key.clone(),
            routing_ui::RouteRef::None => "?".into(),
        };
        let ends_of = |t: &routing_ui::RouteRef| -> Vec<u64> {
            match t {
                routing_ui::RouteRef::Wire(wi) => vec![an.wiring[*wi].items.0, an.wiring[*wi].items.1],
                routing_ui::RouteRef::Item(key) => an.routing.item(key).map(|i| i.ends.iter().filter_map(|e| e.item).collect()).unwrap_or_default(),
                routing_ui::RouteRef::None => Vec::new(),
            }
        };
        // The tubes: way, radius, name, the items at the ends.
        let tubes: Vec<(Vec<V3>, f32, String, Vec<u64>)> = s.tube_paths.iter().map(|(p, r, t)| (p.clone(), *r, label(t), ends_of(t))).collect();
        // Wires to the door run along the door leaf: not held to the shell.
        let on_door: Vec<bool> = s.tube_paths.iter().map(|(_, _, t)| matches!(t, routing_ui::RouteRef::Wire(wi) if an.wiring[*wi].door != (None, None))).collect();
        // Solids (view coordinates) with the item they are (0: none) and a name; holes
        // through the shells a tube may pass: glands, passages, openings.
        let mut solids: Vec<((V3, V3), u64, String)> = Vec::new();
        // The cable trays of a room: inside one a tube is off the room's surfaces.
        let mut trays: Vec<(V3, V3)> = Vec::new();
        // The boxes of the items (view coordinates) by id.
        let mut boxes: std::collections::HashMap<u64, (V3, V3)> = std::collections::HashMap::new();
        // Holes with how far round them a tube may still pass (through the shell).
        let mut holes: Vec<((V3, V3), f32)> = Vec::new();
        // The locknuts of the cable glands inside, with the hole of each through its
        // wall and the box of the whole gland.
        let mut nuts: Vec<Locknut> = Vec::new();
        let grown = |(lo, hi): (V3, V3), g: f32| (lo.map(|v| v - g), hi.map(|v| v + g));
        for &(k, pose) in &shown {
            let e = &prj.layout.enclosures[k];
            let h = e.height;
            let seen = |(lo, hi): (V3, V3)| -> (V3, V3) {
                let pts: Vec<V3> = (0..8).map(|c| pose.apply([[lo[0], hi[0]][c & 1], h - [lo[1], hi[1]][c >> 1 & 1], [lo[2], hi[2]][c >> 2]])).collect();
                ([0, 1, 2].map(|i| pts.iter().map(|q| q[i]).fold(f32::INFINITY, f32::min)), [0, 1, 2].map(|i| pts.iter().map(|q| q[i]).fold(f32::NEG_INFINITY, f32::max)))
            };
            let name = |it: &openecraft_core::panel::PanelItem| if it.tag.is_empty() { format!("{} {}", e.name, it.part) } else { it.tag.clone() };
            for it in &e.items {
                let bx = panel::item_box(e, it);
                boxes.insert(it.id, seen(bx));
                if it.kind == ItemKind::Duct && e.is_room() {
                    trays.push(seen(bx));
                }
                match it.kind {
                    // A terminal strip across the bars: each terminal a solid of its own,
                    // so that a core to one of them may not pass through the others.
                    ItemKind::Device if panel::busbars::terminals_on_bars(prj, it).is_some() => {
                        for (sub, _, label) in panel::busbars::terminals_on_bars(prj, it).unwrap_or_default() {
                            solids.push((seen(panel::item_box(e, &sub)), it.id, format!("{}:{label}", name(it))));
                        }
                    }
                    ItemKind::Device | ItemKind::Busbar | ItemKind::Rail => solids.push((seen(bx), it.id, name(it))),
                    ItemKind::Accessory => {
                        // Cable glands and the membranes of cable entry flanges.
                        if openecraft_core::routing3d::entries(prj, k).iter().any(|g| g.id == it.id) {
                            holes.push((seen(bx), e.wall() + 8.0));
                            // Its locknut inside: in the way of every cable but the one through it.
                            if it.z + it.d > 0.0 {
                                let nut = openecraft_core::panel::PanelItem { z: 0.0, d: it.z + it.d, ..it.clone() };
                                let hole = openecraft_core::panel::PanelItem { z: -e.wall(), d: e.wall(), ..it.clone() };
                                nuts.push((seen(panel::item_box(e, &nut)), seen(panel::item_box(e, &hole)), seen(bx), it.id, format!("{} locknut", name(it))));
                            }
                        } else {
                            solids.push((seen(bx), it.id, name(it)));
                        }
                    }
                    ItemKind::Duct if it.face == Face::Plate && !e.is_room() => {
                        for (part, _, finger) in panel::duct_boxes(e, it, true) {
                            let b = seen(part);
                            let drawn = s.faces.iter().filter(|f| f.item() == Some((k, it.id))).any(|f| (0..f.n as usize).all(|i| within_box(f.pts[i], grown(b, 0.01))));
                            if !finger || drawn {
                                solids.push((b, it.id, format!("{} duct at ({:.0}, {:.0}){}", e.name, it.x, it.y, if finger { " (finger)" } else { "" })));
                            }
                        }
                    }
                    ItemKind::Cutout => holes.push((seen(bx), e.wall() + 1.0)),
                    _ => {}
                }
            }
            if e.is_room() {
                for c in panel::components(e).into_iter().filter(|c| matches!(c.role, Role::RoomWall(Face::Inner(..)))) {
                    for bx in c.boxes {
                        solids.push((seen(bx), 0, format!("{} inner wall", e.name)));
                    }
                }
            } else {
                for p in panel::passages(&prj.layout, &pos, k) {
                    let c = [p.at[0] - pos[k][0], p.at[1] - pos[k][1], p.at[2] - pos[k][2]];
                    let t = e.wall() + 4.0;
                    holes.push((seen(([c[0] - t, c[1] - p.half[0] - 1.0, c[2] - p.half[1] - 1.0], [c[0] + t, c[1] + p.half[0] + 1.0, c[2] + p.half[1] + 1.0])), 0.0));
                }
            }
        }
        let in_hole = |q: V3, r: f32| holes.iter().any(|(b, g)| within_box(q, grown(*b, g + 2.0 * r)));
        // Points along a tube, every 10 mm at least.
        let samples = |way: &[V3]| -> Vec<V3> {
            let mut v = Vec::new();
            for seg in way.windows(2) {
                let n = (vec3::dist(seg[0], seg[1]) / 10.0).ceil().max(1.0) as usize;
                for k in 0..n {
                    let t = k as f32 / n as f32;
                    v.push([0, 1, 2].map(|i| seg[0][i] + (seg[1][i] - seg[0][i]) * t));
                }
            }
            v.extend(way.last().copied());
            v
        };
        let room = prj.layout.enclosures[ei].is_room().then(|| (panel::outline(&prj.layout.enclosures[ei]), prj.layout.enclosures[ei].height));
        for (ti, (way, r, what, ends)) in tubes.iter().enumerate() {
            let r = *r;
            // Solids; the item a tube ends at only where it comes up to its end there.
            let zone = (4.0 * r + 20.0).max(3.0 * prj.layout.routing.grid + r);
            let at_end = |b: &(V3, V3)| [way.first(), way.last()].into_iter().flatten().any(|q| within_box(*q, grown(*b, zone)));
            for seg in way.windows(2) {
                for (b, id, name) in &solids {
                    if ends.contains(id) && at_end(b) {
                        continue;
                    }
                    let gap = box_gap(seg[0], seg[1], *b);
                    if gap < r - tol {
                        out.push(format!("{view}: {what} (r {r:.1}) into {name} [({:.1}, {:.1}, {:.1}) - ({:.1}, {:.1}, {:.1})] by {:.1} mm, segment ({:.1}, {:.1}, {:.1}) - ({:.1}, {:.1}, {:.1})", b.0[0], b.0[1], b.0[2], b.1[0], b.1[1], b.1[2], r - gap, seg[0][0], seg[0][1], seg[0][2], seg[1][0], seg[1][1], seg[1][2]));
                        break;
                    }
                }
                // The cable through a gland (or ending at it, or drawn up to it where the
                // room behind is not shown) passes its locknut; every other one keeps clear.
                for (b, hole, gland, id, name) in &nuts {
                    let through = ends.contains(id) || way.windows(2).any(|s| segment_crosses_box(s[0], s[1], *hole)) || [way.first(), way.last()].into_iter().flatten().any(|q| within_box(*q, grown(*gland, 1.0)));
                    let gap = box_gap(seg[0], seg[1], *b);
                    if !through && gap < r - tol {
                        out.push(format!("{view}: {what} (r {r:.1}) into {name} by {:.1} mm", r - gap));
                        break;
                    }
                }
            }
            // Shells of the cabinets shown, and the room.
            for q in samples(way) {
                if in_hole(q, r) || on_door[ti] {
                    continue;
                }
                let mut in_cabinet = false;
                for &(k, pose) in &shown {
                    let e = &prj.layout.enclosures[k];
                    if e.is_room() {
                        continue;
                    }
                    let l = pose.local(q);
                    let (w, h, d, t) = (e.width, e.height, e.depth, e.wall());
                    if l[0] <= 0.0 || l[0] >= w || l[1] <= 0.0 || l[1] >= h || l[2] <= 0.0 || l[2] >= d {
                        continue;
                    }
                    in_cabinet = true;
                    let bad = if l[0] < t + r - tol {
                        Some("left wall")
                    } else if l[0] > w - t - r + tol {
                        Some("right wall")
                    } else if l[1] < t + r - tol {
                        Some("bottom")
                    } else if l[1] > h - t - r + tol {
                        Some("roof")
                    } else if l[2] < PLATE_Z + r - tol {
                        Some("mounting plate")
                    } else if l[2] > d - t - r + tol {
                        Some("door")
                    } else {
                        None
                    };
                    if let Some(bad) = bad {
                        out.push(format!("{view}: {what} into the {bad} of {} at ({:.0}, {:.0}, {:.0})", e.name, l[0], l[1], l[2]));
                    }
                }
                let in_tray = trays.iter().any(|b| within_box(q, grown(*b, 1.0)));
                // Up to the device at its end a tube comes as near to the room's walls as
                // the device stands.
                let at_end = ends.iter().filter_map(|id| boxes.get(id)).any(|b| within_box(q, grown(*b, 2.0 * r + 1.0)));
                if let (Some((outline, height)), false, false, false) = (&room, in_cabinet, in_tray, at_end) {
                    let inside = panel::inside_outline(outline, [q[0], q[2]]);
                    let gap = outline_gap(outline, [q[0], q[2]]);
                    if !inside || gap < r - tol {
                        out.push(format!("{view}: {what} into a wall of the room at ({:.0}, {:.0}, {:.0})", q[0], q[1], q[2]));
                    } else if q[1] < r - tol {
                        out.push(format!("{view}: {what} into the floor at ({:.0}, {:.0}, {:.0})", q[0], q[1], q[2]));
                    } else if q[1] > height - r + tol {
                        out.push(format!("{view}: {what} into the ceiling at ({:.0}, {:.0}, {:.0})", q[0], q[1], q[2]));
                    }
                    // The cabinets standing in the room (but through their glands).
                    for &(k, pose) in shown.iter().filter(|s| !prj.layout.enclosures[s.0].is_room()) {
                        let e = &prj.layout.enclosures[k];
                        let l = pose.local(q);
                        let d = [(-l[0]).max(l[0] - e.width), (-l[1]).max(l[1] - e.height), (-l[2]).max(l[2] - e.depth)].map(|v| v.max(0.0));
                        let gap = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                        if gap < r - tol {
                            out.push(format!("{view}: {what} into cabinet {} by {:.1} mm at ({:.0}, {:.0}, {:.0})", e.name, r - gap, q[0], q[1], q[2]));
                        }
                    }
                }
            }
        }
        // Each other and themselves: the segments in a grid of cells.
        let cell = 100.0;
        let mut grid: std::collections::HashMap<[i32; 3], Vec<(usize, usize)>> = std::collections::HashMap::new();
        let key = |v: f32| (v / cell).floor() as i32;
        let cells_of = |a: V3, b: V3, r: f32| -> Vec<[i32; 3]> {
            let lo = [0, 1, 2].map(|k| key(a[k].min(b[k]) - r));
            let hi = [0, 1, 2].map(|k| key(a[k].max(b[k]) + r));
            let mut v = Vec::new();
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        v.push([x, y, z]);
                    }
                }
            }
            v
        };
        let along: Vec<Vec<f32>> = tubes
            .iter()
            .map(|(way, ..)| {
                let mut v = vec![0.0];
                for seg in way.windows(2) {
                    v.push(v[v.len() - 1] + vec3::dist(seg[0], seg[1]));
                }
                v
            })
            .collect();
        for (i, (way, r, ..)) in tubes.iter().enumerate() {
            for j in 0..way.len().saturating_sub(1) {
                for c in cells_of(way[j], way[j + 1], *r) {
                    grid.entry(c).or_default().push((i, j));
                }
            }
        }
        let mut reported: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
        for (i, (way, r, what, ends)) in tubes.iter().enumerate() {
            for j in 0..way.len().saturating_sub(1) {
                let mut seen: Vec<(usize, usize)> = Vec::new();
                for c in cells_of(way[j], way[j + 1], *r) {
                    for &(i2, j2) in grid.get(&c).map(Vec::as_slice).unwrap_or(&[]) {
                        if (i2, j2) <= (i, j) || seen.contains(&(i2, j2)) {
                            continue;
                        }
                        seen.push((i2, j2));
                        let (way2, r2, what2, _) = &tubes[i2];
                        if i2 == i {
                            // The same tube: far enough along it to be another part.
                            if (along[i][j] - along[i][j2]).abs() < 4.0 * r + vec3::dist(way[j], way[j + 1]) {
                                continue;
                            }
                        } else if what2 == what {
                            continue; // the cores of a cable with it and each other
                        }
                        // Two tubes ending at one connection point converge there, and
                        // the cores of a cable part at its end item where the wires start
                        // (told by where the two come nearest to each other); not for
                        // long: two cables through one entry lie side by side.
                        let (near, other) = segment_nearest(way[j], way[j + 1], way2[j2], way2[j2 + 1]);
                        let ends_at = |w: &[V3]| [w.first(), w.last()].into_iter().flatten().copied().collect::<Vec<V3>>();
                        let shared = ends_at(way).iter().any(|e| ends_at(way2).iter().any(|f| vec3::dist(*e, *f) < r + r2 + 1.0) && vec3::dist(*e, near) < (60.0 * (r + r2)).min(300.0));
                        // At a device both end at they converge as far as the routing lets
                        // them: three of its cells from the device at least.
                        let (_, _, _, ends2) = &tubes[i2];
                        let zone = (4.0 * (r + r2) + 20.0).max(3.0 * prj.layout.routing.grid + r + r2);
                        let same_item = ends.iter().any(|id| ends2.contains(id) && boxes.get(id).is_some_and(|b| within_box(near, grown(*b, zone))));
                        // (A tube with itself converges nowhere.)
                        if i2 != i && (shared || same_item) {
                            continue;
                        }
                        // Pushed apart until they overlap by no more than the layout leaves
                        // where they are packed.
                        let wires = what.starts_with("wire ") && what2.starts_with("wire ");
                        let left = if wires { 1.5 } else { 2.5 };
                        let gap = vec3::dist(near, other);
                        if gap < r + r2 - left && reported.insert((i.min(i2), i.max(i2))) {
                            out.push(format!("{view}: {what} and {what2} by {:.1} mm at ({:.0}, {:.0}, {:.0})", r + r2 - gap, near[0], near[1], near[2]));
                        }
                    }
                }
            }
        }
    }
    out
}

#[test]
fn nothing_drawn_in_3d_clips_anything() {
    let example = |key: &str| openecraft_core::sample::example(key).unwrap();
    let projects = [
        ("demo", openecraft_core::sample::demo_project()),
        ("demo, ducts from the floor up, door loops", {
            let mut prj = openecraft_core::sample::demo_project();
            (prj.layout.routing.fill_from_floor, prj.layout.routing.hinge_loop) = (true, true);
            prj
        }),
        ("pump_room", example("pump_room")),
        ("building_services", example("building_services")),
        ("pv_transformer_metering", example("pv_transformer_metering")),
        ("industrial_main_distribution", example("industrial_main_distribution")),
    ];
    for (name, prj) in projects {
        let clips = clipping_in_3d(&prj);
        assert!(clips.is_empty(), "{name}: {} clips:\n{}", clips.len(), clips.join("\n"));
    }
}

#[test]
fn twice_the_wires_in_the_ducts_of_a_cabinet_clip_nothing() {
    // Every wire the ducts of +CC2 of the building carry drawn twice: half as many wires
    // again in the ducts of its line-up, and a second wire on each connection point (two
    // wires on one terminal), the terminals of the bus coupler just beside a duct among
    // them. No wire leaves its duct (through a wall or the cover), passes through
    // another one or anything else.
    let prj = openecraft_core::sample::example("building_services").unwrap();
    let cc2 = prj.layout.enclosures.iter().position(|e| e.name == "+CC2").unwrap();
    let mut an = Analysis::build(&prj);
    let twins: Vec<_> = an
        .wiring
        .iter()
        .filter(|w| w.in_enclosure(cc2) && w.route.via_ducts && !openecraft_core::routing3d::wire_in_3d(&prj.layout, w))
        .map(|w| openecraft_core::panel::RoutedWire { from: format!("{} (2)", w.from), ..w.clone() })
        .collect();
    assert!(twins.len() > 50 && twins.iter().any(|w| w.to.ends_with("-A10:Us") || w.from.starts_with("=CTL+CC2-A10:Up")), "{}", twins.len());
    an.wiring.extend(twins);
    let lineup = openecraft_core::panel::lineup_of(&prj.layout, cc2)[0];
    let clips = clipping_in_3d_of(&prj, &an, Some(lineup));
    assert!(clips.is_empty(), "{} clips:
{}", clips.len(), clips.join("
"));
}

/// The tubes drawn in the 3D views of a project and those of them that bend tighter
/// than their bend radius somewhere ([`bundles::tight_bends`]).
fn tight_in_3d(prj: &Project) -> (usize, Vec<String>) {
    use openecraft_core::routing3d::{bundles, RouteKind};
    let an = Analysis::build(prj);
    let (mut all, mut tight) = (0, Vec::new());
    let scenes: Vec<usize> = (0..prj.layout.enclosures.len()).filter(|&k| prj.layout.enclosures[k].is_room() || openecraft_core::panel::lineup_of(&prj.layout, k).first() == Some(&k)).collect();
    for ei in scenes {
        let mut ui = PanelUi { enclosure: ei, show_wires: true, ..Default::default() };
        let shown = ui.shown_3d(prj, ei);
        let ctx = egui::Context::default();
        let mut s = ui.scene_3d(&ctx, prj, &an, ei, &shown);
        while s.waiting.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(20));
            s = ui.scene_3d(&ctx, prj, &an, ei, &shown);
        }
        for (points, half, target) in &s.tube_paths {
            let (radius, name) = match target {
                routing_ui::RouteRef::Wire(wi) => (prj.layout.routing.bend_radius(RouteKind::Wire, 2.0 * half), format!("{} - {}", an.wiring[*wi].from, an.wiring[*wi].to)),
                routing_ui::RouteRef::Item(key) => match an.routing.item(key) {
                    // The cores of a cable are as thin as wires.
                    Some(it) if (2.0 * half - it.diameter).abs() < 0.01 => (it.radii.iter().copied().fold(0.0, f32::max), key.clone()),
                    _ => continue,
                },
                routing_ui::RouteRef::None => continue,
            };
            all += 1;
            if let Some((at, r)) = bundles::tight_bends(points, radius).first() {
                tight.push(format!("{}: {name} with {r:.0} of {radius:.0} mm at ({:.0}, {:.0}, {:.0})", prj.layout.enclosures[ei].name, at[0], at[1], at[2]));
            }
        }
    }
    (all, tight)
}

#[test]
fn tubes_drawn_in_3d_keep_their_bend_radius_where_they_do_not_cross() {
    // The cabinets without cable ducts: every conductor is laid by the 3D routing, bent
    // with its radius, laid on its lane without a step and drawn straight out of its
    // connection points, and routes cross each other only where they come up to their
    // ends. There, and where thin wires come onto their lanes a little tighter than
    // their radius, the view still draws a bend too tight: about one tube in six in
    // example 13 (three of them on its doors, laid along the plate), one in ten in
    // example 14; it was more than half of them.
    for (key, most) in [("pv_transformer_metering", 0.2), ("industrial_main_distribution", 0.12)] {
        let (all, tight) = tight_in_3d(&openecraft_core::sample::example(key).unwrap());
        assert!(all > 50 && (tight.len() as f32) <= most * all as f32, "{key}: {} of {all}:\n{}", tight.len(), tight.join("\n"));
    }
}

/// A house: two levels, a room on each, a stair between them and a gable roof low over
/// the attic with a roof window; the index of the attic.
fn house() -> (Project, usize) {
    let mut prj = Project::default();
    let bi = bld::add_building(&mut prj, "+H1").unwrap();
    bld::add_level(&mut prj, bi, None, None, None).unwrap();
    let levels = [0, 1].map(|k| prj.layout.buildings[bi].levels[k].id);
    let mut rooms = [0; 2];
    for (k, level) in levels.into_iter().enumerate() {
        rooms[k] = bld::add_room(&mut prj, &format!("+R{k}"), Some(level)).unwrap();
        let e = &mut prj.layout.enclosures[rooms[k]];
        (e.width, e.depth) = (8000.0, 6000.0);
        e.site = Some(SitePlace::default());
    }
    panel::stairs::add_stair(&mut prj, bi, panel::StairKind::QuarterLanding, 1000.0, 5000.0, levels[0], None).unwrap();
    let roof = panel::roofs::add_roof(&mut prj, bi, panel::RoofShape::Gable).unwrap();
    let r = prj.layout.buildings[bi].roofs.iter_mut().find(|r| r.id == roof).unwrap();
    r.eaves = 4000.0;
    panel::roofs::add_window(&mut prj, bi, 0, None).unwrap();
    (prj, rooms[1])
}

#[test]
fn the_3d_view_shows_the_whole_building_with_stairs_and_roof() {
    let (prj, attic) = house();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { in_room: true, ..Default::default() };
    // The room alone: its walls cut by the slope, the roof window seen from inside.
    let shown = ui.shown_3d(&prj, attic);
    assert_eq!(shown.len(), 1);
    let alone = ui.scene_3d(&egui::Context::default(), &prj, &an, attic, &shown);
    assert!(alone.faces.iter().any(|f| f.decal && f.layer == 1), "the roof window inside");
    // The whole building: both rooms, the slabs, the stair and the roof above the attic.
    ui.toggle_building();
    let shown = ui.shown_3d(&prj, attic);
    assert_eq!(shown.len(), 2);
    let all = ui.scene_3d(&egui::Context::default(), &prj, &an, attic, &shown);
    assert!(all.faces.len() > alone.faces.len() + 50, "{} / {}", all.faces.len(), alone.faces.len());
    let ridge = panel::roofs::ridge_height(&prj.layout.buildings[0].roofs[0]) - 3000.0;
    assert!(all.bounds.1[1] > ridge, "the roof over the attic: {:?}", all.bounds);
    assert!(all.bounds.0[1] < -2900.0, "the ground floor below it");
    // Without ceilings and roofs: no roof faces any more.
    ui.hide_ceiling = true;
    let open = ui.scene_3d(&egui::Context::default(), &prj, &an, attic, &shown);
    assert!(open.bounds.1[1] < ridge, "{:?}", open.bounds);
    // All enclosures of the plant: the building in the plant's coordinates.
    ui.hide_ceiling = false;
    ui.show_site = true;
    let shown = ui.shown_3d(&prj, attic);
    let site = ui.scene_3d(&egui::Context::default(), &prj, &an, attic, &shown);
    assert!(site.bounds.1[1] > ridge + 3000.0 - 1.0 && site.bounds.0[1] > -400.0, "{:?}", site.bounds);
}

#[test]
fn pv_arrays_lie_on_the_roof_of_the_whole_building() {
    let (mut prj, attic) = house();
    let mut ui = PanelUi { in_room: true, ..Default::default() };
    ui.toggle_building();
    let faces = |ui: &mut PanelUi, prj: &Project| {
        let an = Analysis::build(prj);
        let shown = ui.shown_3d(prj, attic);
        ui.scene_3d(&egui::Context::default(), prj, &an, attic, &shown).faces.len()
    };
    let before = faces(&mut ui, &prj);
    // Two rows of four modules on the rear slope: each module ten faces and its junction
    // box six, each rail six, its five roof hooks twelve each (with their plates) and its
    // earthing clamp six.
    panel::solar::add_array(&mut prj, 0, 0, Some([4000.0, 1500.0])).unwrap();
    assert!(panel::solar::problems(&prj).is_empty());
    assert_eq!(faces(&mut ui, &prj), before + 8 * (10 + 6) + 4 * (6 + 5 * 12 + 6));
    // The modules hidden: the mounting stays.
    ui.hide_pv_modules = true;
    assert_eq!(faces(&mut ui, &prj), before + 4 * (6 + 5 * 12 + 6));
    ui.hide_pv_modules = false;
    // Hidden with the roof.
    ui.hide_ceiling = true;
    let (mut bare, _) = house();
    bare.layout.buildings[0].roofs[0].solar.clear();
    let hidden = faces(&mut ui, &prj);
    assert_eq!(hidden, faces(&mut ui, &bare));
}

#[test]
fn pv_arrays_are_picked_selected_and_drawn_with_their_cabling() {
    let (mut prj, attic) = house();
    let id = panel::solar::add_array(&mut prj, 0, 0, Some([4000.0, 1500.0])).unwrap();
    // One string of the eight modules on an inverter on the attic's gable wall.
    for (tag, part) in [("=PV-T1", "GEN.INV-PV-10KW"), ("=PV-PE1", "GEN.MET-BAR-10")] {
        let mut d = openecraft_core::model::DeviceData::default();
        d.parts.push(openecraft_core::parts::PartRef { number: part.into(), count: 1, total: false, ..Default::default() });
        prj.devices.insert(tag.into(), d);
        prj.parts.push(openecraft_core::parts::catalog().iter().find(|p| p.number == part).unwrap().clone());
    }
    panel::solar::strings::add_string(&mut prj, panel::solar::ArrayRef { roof: Some((0, 0)), index: 0 }).unwrap();
    prj.layout.buildings[0].roofs[0].solar[0].earthing = "=PV-PE1".into();
    let h = prj.layout.enclosures[attic].height;
    panel::place_device_on(&mut prj, attic, "=PV-T1", openecraft_core::geom::p(2000.0, h - 1600.0), Face::Wall(1)).unwrap();
    panel::place_device_on(&mut prj, attic, "=PV-PE1", openecraft_core::geom::p(2000.0, h - 900.0), Face::Wall(1)).unwrap();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { in_room: true, ..Default::default() };
    ui.toggle_building();
    let scene = |ui: &mut PanelUi| {
        let shown = ui.shown_3d(&prj, attic);
        ui.scene_3d(&egui::Context::default(), &prj, &an, attic, &shown)
    };
    let s = scene(&mut ui);
    // Its faces are picked as the array; the leads (seven links, plus and minus) and the
    // earthing conductor are drawn, the earthing one green with a yellow stripe.
    let own = s.faces.iter().filter(|f| f.pv() == Some(id)).count();
    assert_eq!(own, 8 * (10 + 6) + 4 * (6 + 5 * 12 + 6));
    assert!(s.wires.iter().any(|w| w.line.stripe.is_some()), "the earthing conductor");
    let red = s.wires.iter().filter(|w| w.line.color == egui::Color32::from_rgb(205, 40, 36)).count();
    assert!(red >= 3, "the plus lead down to the inverter: {red}");
    // See-through: the modules glass (seen through from everywhere), the mounting solid.
    ui.see_through_pv = true;
    let s = scene(&mut ui);
    let glass = s.faces.iter().filter(|f| f.pv() == Some(id) && f.side().is_some_and(|k| s.sides[k].glass)).count();
    assert_eq!(glass, 8 * (10 + 6));
    ui.see_through_pv = false;
    // Selected: its cells in the colour of the selection, its mounting in another one, in
    // the same scene; nothing else changes colour.
    let before = scene(&mut ui);
    ui.selected_array = Some(id);
    let s = scene(&mut ui);
    assert_eq!(s.id, before.id, "no new scene");
    let tints = ui.tints_3d(&s, attic, &scene3d::Highlight::default());
    let coloured = |f: &&super::scene3d::SceneFace| tints.get(f.tint as usize).copied().flatten();
    let cells: Vec<egui::Color32> = s.faces.iter().filter(|f| f.pv() == Some(id)).filter_map(|f| coloured(&f)).collect();
    assert!(cells.contains(&crate::env::selection(egui::Color32::from_rgb(255, 150, 40))) && cells.contains(&egui::Color32::from_rgb(240, 175, 110)));
    assert!(s.faces.iter().filter(|f| coloured(f).is_some()).all(|f| f.pv() == Some(id)));
    // A changed selection colour shows at once in the cells of the selected array.
    let green = openecraft_core::settings::with_levels(user_levels(&[(openecraft_core::settings::SELECTION_COLOR, "#00ff00")]), || {
        let s = scene(&mut ui);
        ui.tints_3d(&s, attic, &scene3d::Highlight::default())
    });
    assert!(s.faces.iter().filter(|f| f.pv() == Some(id)).filter_map(|f| green.get(f.tint as usize).copied().flatten()).any(|c| c.g() > c.r() && c.g() > c.b()));
    // The roof picked: its tops in a colour of their own, in the same scene too.
    ui.selected_array = None;
    let roof = prj.layout.buildings[0].roofs[0].id;
    ui.selected_roof = Some(super::RoofTarget { building: 0, roof, at: [0.0; 2] });
    let s = scene(&mut ui);
    assert_eq!(s.id, before.id, "no new scene");
    let tints = ui.tints_3d(&s, attic, &scene3d::Highlight::default());
    let tops = s.faces.iter().filter(|f| tints.get(f.tint as usize).copied().flatten() == Some(super::scene3d::SELECTED_ROOF)).count();
    assert!(tops > 0 && s.faces.iter().all(|f| tints.get(f.tint as usize).copied().flatten().is_none_or(|c| c == super::scene3d::SELECTED_ROOF)));
    ui.selected_roof = None;
    // The attic alone: the array over it with its cabling, the roof window seen from
    // outside on its ceiling too.
    ui.toggle_building();
    ui.selected_array = None;
    let alone = scene(&mut ui);
    assert_eq!(alone.faces.iter().filter(|f| f.pv() == Some(id)).count(), own);
    assert!(!alone.wires.is_empty());
    let up = alone.faces.iter().filter(|f| f.decal && f.layer == 0 && f.normal[1] > 0.1).count();
    assert!(up >= 2, "the frame and the glass of the roof window outside: {up}");
    // The room below shows no array.
    let below = prj.layout.enclosures.iter().position(|e| e.name == "+R0").unwrap();
    let shown = ui.shown_3d(&prj, below);
    let low = ui.scene_3d(&egui::Context::default(), &prj, &an, below, &shown);
    assert!(!low.faces.iter().any(|f| f.pv().is_some()));
}

#[test]
fn earth_electrodes_and_lightning_protection_are_drawn_with_the_building() {
    let (mut prj, attic) = house();
    panel::earthing::add_electrode(&mut prj, 0, panel::ElectrodeKind::Ring, None).unwrap();
    prj.layout.buildings[0].lightning = Some(panel::Lightning::default());
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { in_room: true, ..Default::default() };
    ui.toggle_building();
    let scene = |ui: &mut PanelUi| {
        let shown = ui.shown_3d(&prj, attic);
        ui.scene_3d(&egui::Context::default(), &prj, &an, attic, &shown)
    };
    let ring = egui::Color32::from_rgb(60, 140, 80);
    let conductor = egui::Color32::from_rgb(205, 210, 216);
    let s = scene(&mut ui);
    let count = |s: &super::scene3d::Scene3d, c: egui::Color32| s.wires.iter().filter(|w| w.line.color == c).count();
    assert_eq!(count(&s, ring), 4, "the ring round the walls");
    let on_roof = count(&s, conductor);
    assert!(on_roof > 10, "ridge, roof and down conductors: {on_roof}");
    // Without the roofs: the down conductors and the ring stay.
    ui.hide_ceiling = true;
    let s = scene(&mut ui);
    assert_eq!(count(&s, ring), 4);
    assert_eq!(count(&s, conductor), 2, "the two down conductors");
    // The site plan draws them too.
    let ctx = egui::Context::default();
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let input = egui::RawInput { screen_rect: Some(rect), ..Default::default() };
    ctx.run_ui(input, |ui_| {
        site_plan::paint(ui_, rect, &prj, &site_plan::SitePlan::default(), None);
    })
    .textures_delta
    .clear();
}

#[test]
fn roof_windows_are_drawn_with_the_slope_they_lie_in() {
    let (prj, attic) = house();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { in_room: true, ..Default::default() };
    ui.toggle_building();
    let shown = ui.shown_3d(&prj, attic);
    let s = ui.scene_3d(&egui::Context::default(), &prj, &an, attic, &shown);
    // The glass (decal faces of the roof) shares the side of the covering under it, after
    // it: seen through from outside, the slope is not painted over it.
    let glass: Vec<&super::scene3d::SceneFace> = s.faces.iter().filter(|f| f.decal && f.layer == 0 && f.side().is_some()).collect();
    assert!(!glass.is_empty());
    for g in glass {
        let side = g.side().unwrap();
        let first = s.faces.iter().position(|f| f.side() == Some(side)).unwrap();
        assert!(!s.faces[first].decal, "the covering first");
    }
}

#[test]
fn buildings_are_dragged_and_turned_in_the_edit_mode_of_the_site_plan() {
    let (mut prj, attic) = house();
    let mut ui = PanelUi::default();
    ui.choose_site_tool(SiteTool::Move);
    assert_eq!((ui.site, ui.site_tool), (true, SiteTool::Move));
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    ui.site_plan.extent = Some(site_plan::extent(&prj));
    let frame = site_plan::frame(rect, &prj, &ui.site_plan);
    let poses = panel::site_poses(&prj);
    let middle = poses[attic].apply([4000.0, 0.0, 3000.0]);
    let at = frame.at([middle[0], middle[2]]);
    assert_eq!(site_plan::building_at(&prj, &poses, &frame, at), Some(0));
    // Dragged 100 points to the right: the building and its rooms follow.
    let before = prj.layout.buildings[0].site;
    let ctx = egui::Context::default();
    let step = |prj: &mut Project, ui: &mut PanelUi, t: f64, events: Vec<egui::Event>| {
        let input = egui::RawInput { screen_rect: Some(rect), time: Some(t), events, ..Default::default() };
        ctx.run_ui(input, |ui_| {
            let (r, resp) = ui_.allocate_exact_size(rect.size(), egui::Sense::click_and_drag());
            ui.site_tools(ui_, r, &resp, &mut openecraft_core::engine::CopyOnWrite::direct(prj));
        })
        .textures_delta
        .clear();
    };
    let to = at + egui::vec2(100.0, 0.0);
    let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    step(&mut prj, &mut ui, 0.0, vec![egui::Event::PointerMoved(at)]);
    step(&mut prj, &mut ui, 0.1, vec![press(at, true)]);
    for k in 1..=5 {
        step(&mut prj, &mut ui, 0.1 + 0.05 * k as f64, vec![egui::Event::PointerMoved(at + egui::vec2(20.0 * k as f32, 0.0))]);
    }
    assert!(ui.busy(), "a gesture while dragged");
    step(&mut prj, &mut ui, 0.5, vec![press(to, false)]);
    let after = prj.layout.buildings[0].site;
    assert!(((after.x - before.x) - 100.0 / frame.scale).abs() <= 10.0, "{after:?} {before:?}");
    assert_eq!(after.z, before.z);
    assert!(!ui.busy() && ui.status.contains("+H1"), "{}", ui.status);
    // R turns the building under the pointer by 90°.
    step(&mut prj, &mut ui, 0.7, vec![egui::Event::PointerMoved(to), egui::Event::Key { key: egui::Key::R, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
    assert_eq!(prj.layout.buildings[0].site.angle, 90.0);
    // Chosen again, the edit mode stops; a click on a room opens it only outside it.
    ui.choose_site_tool(SiteTool::Move);
    assert_eq!(ui.site_tool, SiteTool::Select);
}

#[test]
fn earth_rods_and_air_termination_rods_are_clicked_into_the_site_plan() {
    let (mut prj, attic) = house();
    let mut ui = PanelUi::default();
    let poses = panel::site_poses(&prj);
    let on_roof = poses[attic].apply([4000.0, 0.0, 3000.0]);
    let beside = poses[attic].apply([-1500.0, 0.0, -1500.0]);
    // An air-termination rod on the roof; one off the roofs is refused.
    ui.earthing_target = Some(0);
    ui.choose_site_tool(SiteTool::AirRod);
    ui.site_click(&mut prj, [on_roof[0], on_roof[2]], false);
    let lp = prj.layout.buildings[0].lightning.as_ref().expect("lightning protection with the rod");
    assert_eq!(lp.rods.len(), 1);
    ui.site_click(&mut prj, [beside[0] - 20_000.0, beside[2]], false);
    assert_eq!(prj.layout.buildings[0].lightning.as_ref().unwrap().rods.len(), 1);
    assert!(ui.status.contains("+H1"), "{}", ui.status);
    // Earth rods beside the building, for the building chosen.
    ui.choose_site_tool(SiteTool::EarthRod);
    ui.site_click(&mut prj, [beside[0], beside[2]], false);
    ui.site_click(&mut prj, [beside[0] + 3000.0, beside[2]], false);
    let rods: Vec<&panel::Electrode> = prj.layout.buildings[0].electrodes.iter().filter(|e| e.kind == panel::ElectrodeKind::Rod).collect();
    assert_eq!(rods.len(), 2);
    assert!(panel::earthing::problems(&prj).is_empty(), "outside the walls");
    assert_eq!(ui.earthing_building(&prj), Some(0));
}

#[test]
fn installation_zones_and_opened_walls_are_seen_through() {
    let (prj, attic) = house();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { in_room: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, attic);
    let plain = ui.scene_3d(&egui::Context::default(), &prj, &an, attic, &shown);
    assert!(!plain.sides.iter().any(|s| s.glass));
    ui.show_zones = true;
    let zones = ui.scene_3d(&egui::Context::default(), &prj, &an, attic, &shown);
    let bands = openecraft_core::routing3d::flush::bands(&prj, attic, &prj.layout.routing).len();
    assert_eq!(zones.sides.iter().filter(|s| s.glass).count(), bands);
    // Opened: the walls of the room are glass too, seen from inside and outside.
    ui.show_zones = false;
    ui.open_walls = true;
    let open = ui.scene_3d(&egui::Context::default(), &prj, &an, attic, &shown);
    let walls = open.sides.iter().filter(|s| s.glass).count();
    assert!(walls >= 4, "{walls}");
    let eye = [100_000.0, 100_000.0, 100_000.0];
    assert!(open.sides.iter().filter(|s| s.glass).all(|s| s.layer(eye, true) == Some(OUTER_WALLS)));
}

#[test]
fn wire_ends_show_their_ferrules_or_the_bare_copper() {
    let mut prj = openecraft_core::sample::demo_project();
    let mut ui = PanelUi { show_wires: true, ..Default::default() };
    let rgb = |c: [u8; 3]| egui::Color32::from_rgb(c[0], c[1], c[2]);
    let (sleeve, copper) = (rgb(openecraft_core::production::SLEEVE_RGB), rgb(openecraft_core::production::COPPER_RGB));
    for ferrules in [true, false] {
        prj.layout.ferrules = ferrules;
        let an = Analysis::build(&prj);
        let shown = ui.shown_3d(&prj, 0);
        let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
        let count = |c: egui::Color32| scene.wires.iter().filter(|w| w.line.tube && w.line.color == c).count();
        let (with, bare) = (count(sleeve), count(copper));
        assert!(if ferrules { with > 0 && bare == 0 } else { with == 0 && bare > 0 }, "ferrules {ferrules}: {with} sleeve, {bare} copper pieces");
    }
    // Ring terminals chosen at a device: their rings are flat faces among the tubes,
    // their insulated sleeves in the colour of the cross-section.
    prj.layout.ferrules = true;
    let an = Analysis::build(&prj);
    let device = an.wiring.iter().find(|w| w.cable.is_empty()).map(|w| w.from.rsplit_once(':').unwrap().0.to_string()).unwrap();
    let before = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &ui.shown_3d(&prj, 0)).tubes.len();
    openecraft_core::production::set_termination(&mut prj, &device, "", Some(openecraft_core::production::Termination::Ring));
    let an = Analysis::build(&prj);
    let shown = ui.shown_3d(&prj, 0);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    assert!(scene.tubes.len() > before, "the rings add faces: {before} -> {}", scene.tubes.len());
    let insulated = [[210, 40, 40], [40, 90, 200], [235, 200, 40]].map(rgb);
    assert!(scene.wires.iter().any(|w| w.line.tube && insulated.contains(&w.line.color)), "insulated sleeves");
}

#[test]
fn cables_leaving_the_enclosure_have_their_core_ends() {
    // -W1 runs from the cabinet to the motor: its cores are not in the panel wiring.
    let mut prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    assert!(an.wiring.iter().all(|w| w.cable != "-W1"));
    let ends = terminations::core_ends(&prj, &an, "-W1");
    assert!(ends.iter().any(|(at, _, _)| at == "-X1:1"), "{ends:?}");
    let other = ends.iter().find(|(at, _, _)| at == "-X1:1").unwrap().1.clone();
    openecraft_core::production::set_termination(&mut prj, "-X1:1", &other, Some(openecraft_core::production::Termination::Fork));
    assert!(!routing_ui::core_end(&prj, &an, "-W1", "-X1:1").is_empty());
}

/// How far the ends of the tubes drawn in the 3D views of a project bend away from a
/// straight line as far out of their connection points as their ferrules or terminals
/// reach: the worst ones (by how far), and how many ends were looked at.
fn bent_terminations(prj: &Project) -> (usize, Vec<(f32, String)>) {
    let an = Analysis::build(prj);
    let (mut all, mut bent) = (0, Vec::new());
    let scenes: Vec<usize> = (0..prj.layout.enclosures.len()).filter(|&k| prj.layout.enclosures[k].is_room() || openecraft_core::panel::lineup_of(&prj.layout, k).first() == Some(&k)).collect();
    for ei in scenes {
        let mut ui = PanelUi { enclosure: ei, show_wires: true, ..Default::default() };
        let shown = ui.shown_3d(prj, ei);
        let ctx = egui::Context::default();
        let mut s = ui.scene_3d(&ctx, prj, &an, ei, &shown);
        while s.waiting.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(20));
            s = ui.scene_3d(&ctx, prj, &an, ei, &shown);
        }
        for ((points, _, target), straight) in s.tube_paths.iter().zip(&s.straight_ends) {
            for (k, &length) in straight.iter().enumerate().filter(|(_, l)| **l > 0.0) {
                let mut way = points.clone();
                if k == 1 {
                    way.reverse();
                }
                let (head, _) = vec3::split_at(&way, length);
                let along = vec3::norm(vec3::sub(head[head.len() - 1], head[0]));
                let off = head.iter().map(|q| {
                    let v = vec3::sub(*q, head[0]);
                    vec3::length(vec3::sub(v, vec3::scale(along, vec3::dot(v, along))))
                });
                all += 1;
                let worst = off.fold(0.0, f32::max);
                if worst > 0.25 {
                    let name = match target {
                        routing_ui::RouteRef::Wire(wi) => format!("{} - {}", an.wiring[*wi].from, an.wiring[*wi].to),
                        routing_ui::RouteRef::Item(key) => key.clone(),
                        routing_ui::RouteRef::None => String::new(),
                    };
                    bent.push((worst, format!("{name} end {k}: {worst:.2} mm off within {length} mm")));
                }
            }
        }
    }
    bent.sort_by(|a, b| b.0.total_cmp(&a.0));
    (all, bent)
}

#[test]
fn cores_and_wires_laid_by_hand_end_in_the_openings_of_their_terminals() {
    // As a wire along the cable ducts: the tip of the ferrule in the opening, not before it.
    let mut prj = openecraft_core::sample::demo_project();
    let key = "-K1:2|-X1:1";
    lay_on_plate(&mut prj, key, &[[300.0, 460.0], [300.0, 560.0]]);
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { enclosure: 0, show_wires: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, 0);
    let ctx = egui::Context::default();
    let mut s = ui.scene_3d(&ctx, &prj, &an, 0, &shown);
    while s.waiting.is_some() {
        std::thread::sleep(std::time::Duration::from_millis(20));
        s = ui.scene_3d(&ctx, &prj, &an, 0, &shown);
    }
    let pos = panel::positions(&prj.layout);
    let tips: Vec<[f32; 3]> = s.tube_paths.iter().flat_map(|(p, ..)| [p[0], p[p.len() - 1]]).collect();
    // Drawn into the opening at `at`, which its wire leaves in the direction `out`.
    let ends_in = |at: [f32; 3], out: [f32; 3], by: f32| {
        let tip = scene3d::layout_to_view(&prj, &shown, &pos, 0, None, vec3::sub(at, vec3::scale(vec3::norm(out), by)));
        tips.iter().any(|t| vec3::dist(*t, tip) < 0.5)
    };
    let mut cores = 0;
    for it in an.routing.items.iter().filter(|i| i.routed() && !i.points.is_empty()) {
        for ((q, out), pin) in it.ends.iter().filter(|e| e.enclosure == Some(0)).flat_map(|e| e.cores.iter().zip(&e.exits).zip(&e.pins)) {
            assert!(ends_in(*q, *out, routing_ui::core_end(&prj, &an, &it.key, pin).inserted()), "{} core at {q:?}", it.key);
            cores += 1;
        }
    }
    assert!(cores > 2, "{cores}");
    let w = &an.wiring[an.routing.item(key).unwrap().wire.unwrap()];
    for (at, axis, from, to) in [(w.terminals.0, w.axes.0, &w.from, &w.to), (w.terminals.1, w.axes.1, &w.to, &w.from)] {
        assert!(ends_in(vec3::add(at.unwrap(), pos[0]), axis.unwrap(), scene3d::wire_end(&prj, &an.ends, from, to, &w.cross_section).inserted()), "{from}");
    }
}

/// The route `key` laid by hand over points of the mounting plate.
fn lay_on_plate(prj: &mut Project, key: &str, points: &[[f32; 2]]) {
    use openecraft_core::routing3d::manual;
    let an = Analysis::build(prj);
    let points = points.iter().map(|at| manual::face_marker(prj, 0, panel::Face::Plate, *at, 0.0)).collect();
    manual::lay(prj, &an.routing, key, points, false).unwrap();
}

#[test]
fn a_route_laid_by_hand_is_drawn_on_the_floor_of_the_duct_where_its_points_lie() {
    // Through the cable duct below -K1, in which other wires lie: not on top of them.
    let mut prj = openecraft_core::sample::demo_project();
    let key = "-K1:2|-X1:1";
    let duct = prj.layout.enclosures[0].items.iter().find(|i| i.kind == ItemKind::Duct && i.face == panel::Face::Plate && i.w > i.h && i.y == 480.0).unwrap().clone();
    let y = duct.y + duct.h / 2.0;
    lay_on_plate(&mut prj, key, &[[160.0, y], [360.0, y]]);
    let an = Analysis::build(&prj);
    let it = an.routing.item(key).unwrap();
    assert!(it.missed.is_empty() && it.controls.len() == 2, "{:?}", it.control_error);
    let mut ui = PanelUi { enclosure: 0, show_wires: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, 0);
    let s = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    let (path, half, _) = s.tube_paths.iter().find(|t| matches!(t.2, routing_ui::RouteRef::Wire(wi) if Some(wi) == it.wire)).unwrap();
    let base = panel::duct_walls(&duct).2;
    let floor = scene3d::layout_to_view(&prj, &shown, &panel::positions(&prj.layout), 0, None, vec3::add(panel::face_point(&prj.layout.enclosures[0], panel::Face::Plate, [260.0, y, duct.z + base]), panel::positions(&prj.layout)[0]));
    // Between its points, where it does not rise over a wall.
    let off = path.windows(2).filter(|p| (p[0][0] - floor[0]) * (p[1][0] - floor[0]) <= 0.0).map(|p| p[0][2].min(p[1][2]) - floor[2]).fold(f32::INFINITY, f32::min);
    assert!((off - half - openecraft_core::routing3d::manual::LAID_GAP).abs() < 0.1, "{off} above the floor, {half} thick");
}

#[test]
fn an_end_goes_as_far_into_its_terminal_as_its_ferrule_and_the_opening_allow() {
    use openecraft_core::production::{self, Termination};
    let mut prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let w = an.wiring.iter().find(|w| w.cable.is_empty()).unwrap();
    let (from, to, device) = (w.from.clone(), w.to.clone(), w.from.rsplit_once(':').unwrap().0.to_string());
    let into = |prj: &Project, cs: &str| scene3d::wire_end(prj, &Analysis::build(prj).ends, &from, &to, cs).inserted();
    production::set_termination(&mut prj, &device, "", Some(Termination::Ferrule));
    // 8 mm deep where the part does not tell it: the longer ones look out.
    assert_eq!(["0.5", "1.5", "4", "25"].map(|cs| into(&prj, cs)), [8.0; 4]);
    production::set_termination(&mut prj, &device, "", Some(Termination::Ring));
    assert_eq!(into(&prj, "1.5"), 0.0);
}

#[test]
fn ferrules_and_terminals_are_not_bent() {
    // A ferrule or crimped terminal does not bend: wires and cores run straight out of
    // their connection points as far as it reaches, along the cable ducts (demo, example
    // 9) and laid by the 3D routing (example 14), also where a route leaves a connection
    // point beside the cells of the routing. A ring terminal at a device too.
    let example = |key: &str| openecraft_core::sample::example(key).unwrap();
    let mut rings = openecraft_core::sample::demo_project();
    let an = Analysis::build(&rings);
    let device = an.wiring.iter().find(|w| w.cable.is_empty()).map(|w| w.from.rsplit_once(':').unwrap().0.to_string()).unwrap();
    openecraft_core::production::set_termination(&mut rings, &device, "", Some(openecraft_core::production::Termination::Ring));
    for (name, prj) in [("demo", openecraft_core::sample::demo_project()), ("rings", rings), ("cabinet_lineup", example("cabinet_lineup")), ("industrial_main_distribution", example("industrial_main_distribution"))] {
        let (all, bent) = bent_terminations(&prj);
        let list: Vec<&str> = bent.iter().map(|b| b.1.as_str()).collect();
        assert!(all > 40 && bent.is_empty(), "{name}: {} of {all}:\n{}", bent.len(), list.join("\n"));
    }
}

#[test]
fn items_are_copied_and_pasted_where_they_are_clicked() {
    fn frame(ctx: &egui::Context, ui: &mut PanelUi, prj: &mut Project, an: &Analysis, time: f64, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))),
            time: Some(time),
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui_| ui.front_view(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(prj), 0, an, &PartsDb::default())).textures_delta.clear();
    }
    let button = |pos, button, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
    let rail = PanelItem { id: 1, kind: ItemKind::Rail, x: 100.0, y: 100.0, w: 200.0, h: 35.0, ..Default::default() };
    let device = PanelItem { id: 2, kind: ItemKind::Device, tag: "-K1".into(), x: 400.0, y: 400.0, w: 20.0, h: 80.0, ..Default::default() };
    let mut prj = Project { next_id: 10, ..Default::default() };
    prj.layout.enclosures.push(Enclosure { items: vec![rail, device], mounting_origin: Some([0.0; 3]), ..Default::default() });
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { offset: egui::Vec2::ZERO, zoom: 1.0, fit_pending: false, ..Default::default() };
    let ctx = egui::Context::default();
    let mut t = 0.0;
    let mut step = |ui: &mut PanelUi, prj: &mut Project, events: Vec<egui::Event>| {
        t += 0.05;
        frame(&ctx, ui, prj, &an, t, events);
    };

    // A right click selects the rail and opens the context menu.
    let on_rail = egui::pos2(150.0, 117.0);
    step(&mut ui, &mut prj, vec![egui::Event::PointerMoved(on_rail)]);
    step(&mut ui, &mut prj, vec![button(on_rail, PointerButton::Secondary, true)]);
    step(&mut ui, &mut prj, vec![button(on_rail, PointerButton::Secondary, false)]);
    step(&mut ui, &mut prj, vec![]);
    assert_eq!(ui.selection, BTreeSet::from([1]));
    assert!(egui::Popup::is_any_open(&ctx), "context menu");
    step(&mut ui, &mut prj, vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
    step(&mut ui, &mut prj, vec![]);
    assert!(!egui::Popup::is_any_open(&ctx) && ui.selection.contains(&1), "Esc closes the menu only");

    // Ctrl+C, Ctrl+V: the copy follows the pointer, a click places it.
    step(&mut ui, &mut prj, vec![egui::Event::Copy]);
    let text = ui.clip.as_ref().expect("copied").to_text();
    step(&mut ui, &mut prj, vec![egui::Event::Paste(text.clone())]);
    assert_eq!((ui.tool.clone(), prj.layout.enclosures[0].items.len()), (Tool::Paste, 2));
    let at = egui::pos2(400.0, 302.0);
    step(&mut ui, &mut prj, vec![egui::Event::PointerMoved(at)]);
    step(&mut ui, &mut prj, vec![button(at, PointerButton::Primary, true)]);
    step(&mut ui, &mut prj, vec![button(at, PointerButton::Primary, false)]);
    let e = &prj.layout.enclosures[0];
    assert_eq!((e.items.len(), ui.tool.clone()), (3, Tool::Select));
    let copy = e.items.iter().find(|i| i.id >= 10).unwrap();
    assert_eq!((copy.kind, copy.x, copy.y, copy.w), (ItemKind::Rail, 300.0, 285.0, 200.0));
    assert_eq!(ui.selection, BTreeSet::from([copy.id]));

    // Esc and a right click end the pasting without placing anything.
    for cancel in [
        vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }],
        vec![button(at, PointerButton::Secondary, true), button(at, PointerButton::Secondary, false)],
    ] {
        step(&mut ui, &mut prj, vec![egui::Event::Paste(text.clone())]);
        assert_eq!(ui.tool, Tool::Paste);
        step(&mut ui, &mut prj, cancel);
        assert_eq!((ui.tool.clone(), prj.layout.enclosures[0].items.len()), (Tool::Select, 3));
    }

    // Devices are placed once: they are not copied; other text is no paste.
    ui.selection = BTreeSet::from([2]);
    step(&mut ui, &mut prj, vec![egui::Event::Copy]);
    assert_eq!(ui.clip.as_ref().map(|c| c.to_text()), Some(text));
    step(&mut ui, &mut prj, vec![egui::Event::Paste("-K1".into())]);
    assert_eq!(ui.tool, Tool::Select);
}

#[test]
fn cut_items_leave_the_layout_and_devices_go_back_to_place() {
    let rail = PanelItem { id: 1, kind: ItemKind::Rail, x: 100.0, y: 100.0, w: 200.0, h: 35.0, ..Default::default() };
    let fan = PanelItem { id: 2, kind: ItemKind::Accessory, x: 120.0, y: 90.0, w: 40.0, h: 60.0, mounted_on: 1, ..Default::default() };
    let on_rail = PanelItem { id: 3, kind: ItemKind::Device, tag: "-K1".into(), x: 200.0, y: 80.0, w: 20.0, h: 80.0, mounted_on: 1, ..Default::default() };
    let device = PanelItem { id: 4, kind: ItemKind::Device, tag: "-K2".into(), x: 400.0, y: 400.0, w: 20.0, h: 80.0, ..Default::default() };
    let mut prj = Project { next_id: 10, ..Default::default() };
    prj.layout.enclosures.push(Enclosure { items: vec![rail, fan, on_rail, device], ..Default::default() });
    let ctx = egui::Context::default();
    // A device alone: back to the devices to place, nothing to paste.
    let mut ui = PanelUi { selection: BTreeSet::from([4]), ..Default::default() };
    ui.cut_selection(&ctx, &mut prj);
    assert!(prj.layout.enclosures[0].item(4).is_none() && ui.clip.is_none() && ui.selection.is_empty());

    // Ctrl+X on the rail: it goes with what is mounted on it, the device to place.
    let an = Analysis::build(&prj);
    ui.selection = BTreeSet::from([1]);
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), events: vec![egui::Event::Cut], ..Default::default() };
    ctx.run_ui(input, |ui_| ui.front_view(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &an, &PartsDb::default())).textures_delta.clear();
    assert!(prj.layout.enclosures[0].items.is_empty());
    let clip = ui.clip.as_ref().expect("cut");
    let kinds: Vec<ItemKind> = clip.items.iter().map(|i| i.kind).collect();
    assert_eq!(kinds, [ItemKind::Rail, ItemKind::Accessory]);
    assert!(ui.can_paste());
}

#[test]
fn the_installation_menu_keeps_its_size_on_every_tab() {
    // Opened from a button like the ribbon's menus (a justified menu popup), frame after
    // frame while the pointer moves over it: it does not grow with what it shows.
    let (prj, _) = house();
    let mut ui = PanelUi { in_room: true, ..Default::default() };
    let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 1000.0));
    for tab in 0..INSTALLATION.len() {
        let ctx = egui::Context::default();
        ui.installation.tab = tab;
        let mut sizes = Vec::new();
        for frame in 0..16 {
            let pos = egui::pos2(60.0 + 40.0 * frame as f32, 120.0 + 25.0 * frame as f32);
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(frame as f64 * 0.05), events: vec![egui::Event::PointerMoved(pos)], ..Default::default() };
            let mut size = egui::Vec2::ZERO;
            ctx.run_ui(input, |ui_| {
                let button = ui_.button("menu");
                let shown = egui::Popup::menu(&button).open(true).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|menu| ui.installation_menu(menu, &prj, &PartsDb::default()));
                size = shown.map_or(egui::Vec2::ZERO, |r| r.response.rect.size());
            })
            .textures_delta
            .clear();
            sizes.push(size);
        }
        let last = sizes[sizes.len() - 1];
        assert!(last.x > 700.0 && last.x < 800.0 && last.y < 1000.0, "tab {tab}: {sizes:?}");
        assert!(sizes[3..].iter().all(|s| (s.x - last.x).abs() < 1.0 && (s.y - last.y).abs() < 1.0), "tab {tab}: {sizes:?}");
    }
}

#[test]
fn freestanding_arrays_and_the_roofs_to_pick_are_in_the_site_view() {
    let (mut prj, attic) = house();
    let id = panel::solar::add_ground_array(&mut prj, None).unwrap();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { in_room: true, show_site: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, attic);
    let s = ui.scene_3d(&egui::Context::default(), &prj, &an, attic, &shown);
    // Forty modules (ten faces each and the junction box), on posts and table beams.
    assert_eq!(s.faces.iter().filter(|f| f.pv() == Some(id)).count(), 40 * (10 + 6) + (24 + 12 + 8 + 2) * 6);
    // The tops of the roof can be picked, its corners in the building's floor plan.
    assert!(!s.roof_picks.is_empty() && s.roof_picks.iter().all(|r| r.building == 0 && r.roof == prj.layout.buildings[0].roofs[0].id && r.pts.len() == r.plan.len()));
    // A click in the site plan with the tool places another one.
    ui.choose_site_tool(SiteTool::PvArray);
    ui.site_click(&mut prj, [0.0, -30_000.0], false);
    assert_eq!(prj.layout.plot.solar.len(), 2);
    assert_eq!((prj.layout.plot.solar[1].x, prj.layout.plot.solar[1].z), (0.0, -30_000.0));
    assert_eq!(ui.selected_array, Some(prj.layout.plot.solar[1].id));
}

#[test]
fn parts_placed_in_a_room_go_into_the_schematic_for_the_protective_device_chosen() {
    let mut prj = openecraft_core::sample::example("electrical_room").unwrap();
    let ri = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let mut ui = PanelUi { in_room: true, enclosure: ri, ..Default::default() };
    // The menu chooses the first protective device of a final circuit.
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |u| ui.breaker_choice(u, &prj)).textures_delta.clear();
    let breaker = ui.installation.breaker.clone().unwrap();
    assert!(!breaker.is_empty());
    // A click on the rear wall in the 3D view.
    let e = &prj.layout.enclosures[ri];
    let w = panel::side(e, Face::Wall(0)).unwrap();
    // A point a fraction `t` along the wall, `out` in front of it. Each socket gets a place
    // of its own: the cable of one on top of another finds no way, and a search that
    // finds none tries every way (minutes in a test build).
    let at = |prj: &Project, t: f32, out: f32| {
        let p = [w.a[0] + (w.b[0] - w.a[0]) * t + w.normal[0] * out, w.a[1] + (w.b[1] - w.a[1]) * t + w.normal[1] * out];
        let q = panel::site_poses(prj)[ri].apply([p[0], 1000.0, p[1]]);
        [q[0], q[2]]
    };
    let q = at(&prj, 0.5, 20.0);
    ui.place_in_room(&mut prj, ri, "GEN.SOCKET-F-UP", q, None);
    let it = prj.layout.enclosures[ri].items.last().unwrap().clone();
    assert_eq!((it.part.as_str(), it.face), ("GEN.SOCKET-F-UP", Face::Wall(0)));
    assert!(!it.tag.is_empty(), "{}", ui.status);
    assert!(ui.status.contains(&it.tag), "{}", ui.status);
    // The status names the cable and where it comes from.
    let (cable, from) = openecraft_core::installation::feed_of(&prj, &it.tag).unwrap();
    assert!(ui.status.contains(&cable) && ui.status.contains(&from), "{}", ui.status);
    // Without a protective device it stays out of the schematic, and the status says so.
    ui.installation.breaker = Some(String::new());
    let q = at(&prj, 0.3, 20.0);
    ui.place_in_room(&mut prj, ri, "GEN.SOCKET-F-UP", q, None);
    let later = prj.layout.enclosures[ri].items.last().unwrap().clone();
    assert!(later.tag.is_empty());
    assert!(ui.status.contains("not in the schematic"), "{}", ui.status);
    // Put into the schematic afterwards, for the protective device then chosen.
    ui.installation.breaker = Some(breaker);
    ui.put_into_schematic(&mut prj, &later.part, later.id);
    let tag = prj.layout.enclosures[ri].item(later.id).unwrap().tag.clone();
    assert!(!tag.is_empty() && openecraft_core::installation::feed_of(&prj, &tag).is_some(), "{}", ui.status);
    let routing = Analysis::build(&prj).routing;
    let unrouted: Vec<&str> = routing.problems.iter().filter(|p| p.level == openecraft_core::routing3d::Level::Error).map(|p| p.message.as_str()).collect();
    assert!(unrouted.is_empty(), "the cables of both sockets are routed: {unrouted:?}");
    // A click on the surface of the wall itself, a hair outside the room: on the wall
    // inside, seen in the 3D view.
    let q = at(&prj, 0.7, -1.0);
    ui.place_in_room(&mut prj, ri, "GEN.SOCKET-F-UP", q, None);
    let on_wall = prj.layout.enclosures[ri].items.last().unwrap().clone();
    assert_eq!(on_wall.face, Face::Wall(0), "{}", ui.status);
    let an = Analysis::build(&prj);
    let shown = ui.shown_3d(&prj, ri);
    let s = ui.scene_3d(&egui::Context::default(), &prj, &an, ri, &shown);
    assert!(s.faces.iter().any(|f| f.item() == Some((ri, on_wall.id))), "the socket is drawn");
}

#[test]
fn a_part_goes_where_the_wall_is_clicked_and_is_deleted_with_the_delete_key() {
    let mut prj = openecraft_core::sample::example("electrical_room").unwrap();
    let ri = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let mut ui = PanelUi { in_room: true, enclosure: ri, ..Default::default() };
    ui.installation.breaker = Some(String::new());
    let w = panel::side(&prj.layout.enclosures[ri], Face::Wall(0)).unwrap();
    let mid = [(w.a[0] + w.b[0]) / 2.0, (w.a[1] + w.b[1]) / 2.0];
    let q = panel::site_poses(&prj)[ri].apply([mid[0], 0.0, mid[1]]);
    // Clicked on the wall at 1.6 m, far from the zones of a socket outlet: there.
    let target = view3d::Target { room: Some(ri), at: [q[0], q[2]], height: Some(1600.0) };
    ui.place_at(&mut prj, ri, &[ri], "GEN.SOCKET-F-UP", Some(target));
    let it = prj.layout.enclosures[ri].items.last().unwrap().clone();
    assert_eq!((it.part.as_str(), it.face), ("GEN.SOCKET-F-UP", Face::Wall(0)), "{}", ui.status);
    let poses = panel::site_poses(&prj);
    let pl = openecraft_core::installation::placed(&prj, &poses, ri, &it).unwrap();
    assert!((pl.height - 1600.0).abs() < 5.0, "{}", pl.height);
    // Selected and deleted.
    ui.select_item(it.id);
    ui.delete_selected_3d(&mut prj);
    assert!(prj.layout.enclosures[ri].item(it.id).is_none());
    assert!(ui.selection.is_empty());
}

#[test]
fn zooming_in_3d_closes_in_on_the_enclosure_but_never_goes_through_it() {
    for (example, room) in [("cabinet_lineup", false), ("pump_room", true)] {
        let mut prj = openecraft_core::sample::example(example).unwrap();
        let an = openecraft_core::analysis::Analysis::build(&prj);
        let ei = prj.layout.enclosures.iter().position(|e| e.is_room() == room).unwrap();
        let mut ui = PanelUi { enclosure: ei, view: View::ThreeD, ..Default::default() };
        let ctx = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1200.0, 800.0))), ..Default::default() };
        ctx.run_ui(input, |ui_| ui.view_3d(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), ei, &an)).textures_delta.clear();
        let scene = ui.scene.clone().unwrap();
        let f = 1000.0;
        for hide_front_walls in [false, true] {
            let camera = |o: &Orbit| {
                let (eye, right, up, fwd) = o.basis();
                gpu3d::Camera { eye, right, up, fwd, f }
            };
            let surface = |o: &Orbit, at: Vec2| view3d::solid_depth_at(&scene, &camera(o), at, ui.wall_opacity, hide_front_walls);
            let start = ui.cam.unwrap();
            for at in [Vec2::ZERO, vec2(60.0, -40.0)] {
                let z0 = surface(&start, at).unwrap_or_else(|| panic!("{example}: something solid under the pointer"));
                let seen = camera(&start).unproject(at, z0);
                let mut cam = start;
                for _ in 0..40 {
                    let z = surface(&cam, at);
                    nav3d::zoom_at(&mut cam, 2.0, at, f, z);
                }
                let (q, z) = camera(&cam).project(Pos2::ZERO, seen).unwrap_or_else(|| panic!("{example}: zoomed past what was seen"));
                assert!((q.to_vec2() - at).length() * z / f < 0.05, "{example}: still under the pointer (mm on it): {q:?}");
                // Grazing a floor, the point seen at the start may lie a little off the
                // ray; the surface ahead is right in front.
                assert!(z > nav3d::GAP - 1.0, "{example}: not past it: {z}");
                let ahead = surface(&cam, at).unwrap();
                assert!((ahead - nav3d::GAP).abs() < 0.01, "{example}: right in front of it: {ahead}");
                // Zooming out again moves away.
                for _ in 0..12 {
                    let z = surface(&cam, at);
                    nav3d::zoom_at(&mut cam, 0.5, at, f, z);
                }
                assert!(camera(&cam).project(Pos2::ZERO, seen).is_some_and(|(_, z)| z > z0), "{example}: zoomed out again");
                // Without the surface the camera walks on through it.
                let mut blind = start;
                for _ in 0..100 {
                    nav3d::zoom_at(&mut blind, 1.25, at, f, None);
                }
                assert!(camera(&blind).project(Pos2::ZERO, seen).is_none(), "{example}: the old way went through");
            }
        }
    }
}

#[test]
fn points_move_on_the_face_they_are_seen_on() {
    let prj = openecraft_core::sample::demo_project();
    let pos = panel::positions(&prj.layout);
    let q = [pos[0][0] + 150.0, pos[0][1] + 300.0, pos[0][2] + 120.0];
    // Over the plate: the plate point, moved on it at the same depth.
    let f = routing_ui::face_xy(&prj, &pos, 0, Face::Plate, q);
    let off = prj.layout.enclosures[0].face_offset(Face::Plate);
    assert!((f.x - (150.0 - off.x)).abs() < 1e-3 && (f.y - (300.0 - off.y)).abs() < 1e-3, "{f:?}");
    let moved = routing_ui::moved_on_face(&prj, &pos, 0, Face::Plate, q, p(f.x + 40.0, f.y - 10.0));
    assert!(vec3::dist(moved, [q[0] + 40.0, q[1] - 10.0, q[2]]) < 1e-3, "{moved:?}");
    // On a side wall: along it, keeping the distance from it.
    let side = routing_ui::moved_on_face(&prj, &pos, 0, Face::Left, q, routing_ui::face_xy(&prj, &pos, 0, Face::Left, q));
    assert!(vec3::dist(side, q) < 1e-3);
    // The point of a segment drawn nearest, and how far from it.
    let segments = [((), [0.0, 0.0, 0.0], [100.0, 0.0, 50.0])].into_iter();
    let (at, d) = routing_ui::nearest_on(segments, |_, v| Some(p(v[0], v[1])), p(40.0, 3.0)).unwrap();
    assert!(vec3::dist(at, [40.0, 0.0, 20.0]) < 1e-3 && (d - 3.0).abs() < 1e-3, "{at:?} {d}");
}

#[test]
fn a_control_point_is_added_on_a_cable_and_dragged_in_the_front_view() {
    fn frame(ctx: &egui::Context, ui: &mut PanelUi, prj: &mut Project, an: &Analysis, time: f64, events: Vec<egui::Event>) {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 1000.0))), time: Some(time), events, ..Default::default() };
        ctx.run_ui(input, |ui_| ui.front_view(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(prj), 0, an, &PartsDb::default())).textures_delta.clear();
    }
    let button = |pos, button, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
    let mut prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { offset: egui::Vec2::ZERO, zoom: 1.0, fit_pending: false, ..Default::default() };
    let pos = panel::positions(&prj.layout);
    let fm = prj.layout.enclosures[0].face_offset(Face::Plate);
    let screen = |prj: &Project, q: [f32; 3]| {
        let f = routing_ui::face_xy(prj, &pos, 0, Face::Plate, q);
        egui::pos2(f.x + fm.x, f.y + fm.y)
    };
    // The middle of the longest stretch of -W1 over the plate, right-clicked.
    let w1 = an.routing.item("-W1").unwrap();
    let flat = |s: &[[f32; 3]]| (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
    let longest = w1.points.windows(2).max_by(|a, b| flat(a).total_cmp(&flat(b))).unwrap();
    let on = [(longest[0][0] + longest[1][0]) / 2.0, (longest[0][1] + longest[1][1]) / 2.0, (longest[0][2] + longest[1][2]) / 2.0];
    let s = screen(&prj, on);
    let ctx = egui::Context::default();
    frame(&ctx, &mut ui, &mut prj, &an, 0.0, vec![egui::Event::PointerMoved(s)]);
    frame(&ctx, &mut ui, &mut prj, &an, 0.1, vec![button(s, egui::PointerButton::Secondary, true)]);
    frame(&ctx, &mut ui, &mut prj, &an, 0.2, vec![button(s, egui::PointerButton::Secondary, false)]);
    let menu = ui.route_menu.clone().expect("the cable right-clicked");
    assert_eq!((menu.key.as_str(), menu.handle, ui.selected_route.as_deref()), ("-W1", None, Some("-W1")));
    assert!((menu.at[0] - on[0]).abs() < 1.0 && (menu.at[1] - on[1]).abs() < 1.0, "{:?} {on:?}", menu.at);
    // The open menu lies over the point: closed first.
    frame(&ctx, &mut ui, &mut prj, &an, 0.3, vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
    // Added there (the menu entry), the control point is drawn where the route passes it.
    routing3d::add_control(&mut prj, &an.routing, "-W1", menu.at).unwrap();
    let an = Analysis::build(&prj);
    let handles = ui.control_handles(&prj, &an);
    assert_eq!(handles.len(), 1);
    assert!(handles[0].ok && !handles[0].moving);
    // Dragged 60 px up: it moves 60 mm on the plate, as far from it as before.
    let (from, sh) = (handles[0].at, screen(&prj, handles[0].at));
    let to = sh + egui::vec2(0.0, -60.0);
    frame(&ctx, &mut ui, &mut prj, &an, 1.0, vec![egui::Event::PointerMoved(sh)]);
    frame(&ctx, &mut ui, &mut prj, &an, 1.1, vec![button(sh, egui::PointerButton::Primary, true)]);
    frame(&ctx, &mut ui, &mut prj, &an, 1.2, vec![egui::Event::PointerMoved(to)]);
    assert!(ui.control_drag.is_some(), "the drag takes the control point, not an item");
    assert!(ui.control_handles(&prj, &an)[0].moving);
    frame(&ctx, &mut ui, &mut prj, &an, 1.3, vec![button(to, egui::PointerButton::Primary, false)]);
    frame(&ctx, &mut ui, &mut prj, &an, 1.4, Vec::new());
    assert!(ui.control_drag.is_none());
    let now = routing3d::control_points(&prj, "-W1")[0];
    assert!((now[0] - from[0]).abs() < 5.0 && (now[1] - (from[1] - 60.0)).abs() < 5.0 && (now[2] - from[2]).abs() < 1e-3, "{now:?} {from:?} {}", ui.status);
    assert!(prj.layout.enclosures[0].items.iter().all(|i| i.x == openecraft_core::sample::demo_project().layout.enclosures[0].item(i.id).map_or(i.x, |o| o.x)), "no item moved");
}

#[test]
fn a_control_point_is_added_on_a_wire_in_the_front_view() {
    let mut prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { offset: egui::Vec2::ZERO, zoom: 1.0, fit_pending: false, show_wires: true, ..Default::default() };
    let ctx = egui::Context::default();
    let input = |time: f64, events| egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 1000.0))), time: Some(time), events, ..Default::default() };
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() };
    // The middle of the longest stretch of a wire along the ducts, right-clicked.
    let wi = an.wiring.iter().position(|w| w.door == (None, None) && !routing3d::wire_in_3d(&prj.layout, w) && an.routing.item(&routing3d::wire_key(w)).is_some_and(|i| i.routed())).unwrap();
    let path = an.wiring[wi].paths_in(0, Face::Plate)[0].to_vec();
    let s = path.windows(2).max_by(|a, b| a[0].dist(a[1]).total_cmp(&b[0].dist(b[1]))).unwrap();
    let fm = prj.layout.enclosures[0].face_offset(Face::Plate);
    let at = egui::pos2((s[0].x + s[1].x) / 2.0 + fm.x, (s[0].y + s[1].y) / 2.0 + fm.y);
    for (time, events) in [(0.0, vec![egui::Event::PointerMoved(at)]), (0.1, vec![button(at, true)]), (0.2, vec![button(at, false)])] {
        ctx.run_ui(input(time, events), |ui_| ui.front_view(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &an, &PartsDb::default())).textures_delta.clear();
    }
    // The wire under the pointer is selected and kept for the menu.
    let menu = ui.route_menu.clone().expect("a wire right-clicked");
    let picked = ui.wire_index(&an).expect("a wire selected");
    assert_eq!((menu.key.clone(), menu.handle, ui.selected_route.clone()), (routing3d::wire_key(&an.wiring[picked]), None, None));
    // Added there, it is routed in 3D through it and shown where it passes.
    routing3d::add_control(&mut prj, &an.routing, &menu.key, menu.at).unwrap();
    let an = Analysis::build(&prj);
    let handles = ui.control_handles(&prj, &an);
    assert_eq!(handles.len(), 1);
    assert!(handles[0].ok, "{:?}", an.issues.iter().map(|i| i.message()).collect::<Vec<_>>());
    assert_eq!(an.routing.item(&menu.key).unwrap().controls.len(), 1);
    // A wire to the door takes them too.
    let door = an.wiring.iter().find(|w| w.door != (None, None)).unwrap().key();
    ui.select_wire(door);
    assert!(ui.control_key(&an).is_some() && ui.control_handles(&prj, &an).is_empty());
}


#[test]
fn a_control_point_goes_on_the_wire_chosen_in_a_duct_and_its_error_is_told() {
    let mut prj = openecraft_core::sample::demo_project();
    let mut an = Analysis::build(&prj);
    let mut ui = PanelUi { offset: egui::Vec2::ZERO, zoom: 1.0, fit_pending: false, show_wires: true, ..Default::default() };
    let ctx = egui::Context::default();
    let mut time = 0.0;
    let mut frame = |ui: &mut PanelUi, prj: &mut Project, an: &Analysis, events: Vec<egui::Event>| {
        time += 0.5;
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 1000.0))), time: Some(time), events, ..Default::default() };
        ctx.run_ui(input, |ui_| ui.front_view(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(prj), 0, an, &PartsDb::default())).textures_delta.clear();
    };
    let button = |pos, b, pressed| egui::Event::PointerButton { pos, button: b, pressed, modifiers: Default::default() };
    let click = |b| move |at| vec![vec![egui::Event::PointerMoved(at)], vec![button(at, b, true)], vec![button(at, b, false)]];
    // A point of a duct where several wires lie on top of each other.
    let fm = prj.layout.enclosures[0].face_offset(Face::Plate);
    let (at, candidates) = an
        .wiring
        .iter()
        .filter(|w| w.door == (None, None))
        .flat_map(|w| w.paths_in(0, Face::Plate).into_iter().flat_map(|pts| pts.windows(2).map(|s| p((s[0].x + s[1].x) / 2.0, (s[0].y + s[1].y) / 2.0)).collect::<Vec<_>>()))
        .map(|q| (q, panel::wires_at(&an.wiring, 0, Face::Plate, q, 6.0)))
        .find(|(_, c)| c.len() >= 3 && c.iter().all(|&wi| an.routing.item(&routing3d::wire_key(&an.wiring[wi])).is_some_and(|i| i.routed())))
        .expect("wires on top of each other");
    let at = egui::pos2(at.x + fm.x, at.y + fm.y);
    // Clicked twice: the second wire there is chosen; the right click keeps it.
    for events in click(egui::PointerButton::Primary)(at).into_iter().chain(click(egui::PointerButton::Primary)(at)) {
        frame(&mut ui, &mut prj, &an, events);
    }
    let chosen = ui.wire_index(&an).unwrap();
    assert_eq!(chosen, candidates[1]);
    for events in click(egui::PointerButton::Secondary)(at) {
        frame(&mut ui, &mut prj, &an, events);
    }
    frame(&mut ui, &mut prj, &an, vec![]);
    let key = routing3d::wire_key(&an.wiring[chosen]);
    assert_eq!((ui.wire_index(&an), ui.route_menu.as_ref().map(|m| m.key.clone())), (Some(chosen), Some(key.clone())));
    // The first entry of the menu adds the control point to it; it stays selected.
    let menu = ctx.memory(|m| m.areas().visible_layer_ids().into_iter().filter(|l| l.order == egui::Order::Foreground).find_map(|l| m.area_rect(l.id))).expect("the menu");
    for events in click(egui::PointerButton::Primary)(egui::pos2(menu.min.x + 30.0, menu.min.y + 14.0)) {
        frame(&mut ui, &mut prj, &an, events);
    }
    assert_eq!(prj.layout.controls.iter().map(|c| c.key.clone()).collect::<Vec<_>>(), vec![key.clone()]);
    an = Analysis::build(&prj);
    frame(&mut ui, &mut prj, &an, vec![egui::Event::PointerMoved(egui::pos2(880.0, 990.0))]);
    assert_eq!(ui.wire_index(&an).map(|wi| an.wiring[wi].key()), Some(an.wiring[chosen].key()));
    assert_eq!(ui.control_handles(&prj, &an).len(), 1);
    // Moved into a device: once routed again the status tells why it is not passed.
    let t1 = prj.layout.enclosures[0].items.iter().find(|i| i.tag == "-T1").unwrap().clone();
    let (lo, hi) = panel::item_box(&prj.layout.enclosures[0], &t1);
    let inside = std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0 + panel::positions(&prj.layout)[0][k]);
    // (A point free in space: one on a surface would lie in front of the device.)
    prj.layout.controls[0].points[0].on = None;
    ui.control_drag = Some(routing_ui::ControlDrag { key: key.clone(), index: 0, at: inside, from: inside, view: None, point: None });
    ui.drop_control(&mut prj, &an);
    ui.control_feedback(&an);
    assert!(ui.status.contains("moved"), "{}", ui.status);
    an = Analysis::build(&prj);
    ui.control_feedback(&an);
    let error = an.routing.item(&key).unwrap().control_error.clone().expect("an error");
    assert_eq!(ui.status, error);
}

#[test]
fn a_dropped_control_point_shows_it_is_routed_until_the_routing_has_it() {
    let mut prj = openecraft_core::sample::demo_project();
    let mut cache = openecraft_core::analysis::QueryDb::default();
    let an = cache.analyse(&prj);
    let mut ui = PanelUi::default();
    ui.select_route(&an, "-W1");
    routing3d::add_control(&mut prj, &an.routing, "-W1", an.routing.item("-W1").unwrap().points[2]).unwrap();
    let an = cache.analyse(&prj);
    let at = routing3d::control_points(&prj, "-W1")[0];
    let to = [at[0] + 50.0, at[1] - 60.0, at[2]];
    ui.control_drag = Some(routing_ui::ControlDrag { key: "-W1".into(), index: 0, at: to, from: at, view: None, point: None });
    ui.drop_control(&mut prj, &an);
    // Dropped: the routing shown does not have it yet.
    assert!(ui.status.contains("routing again"), "{}", ui.status);
    assert!(ui.control_handles(&prj, &an).iter().all(|h| h.pending && h.ok));
    ui.control_feedback(&an);
    assert!(ui.status.contains("routing again"));
    // The routing that stands in for the whole one has it: the result in the status line.
    let quick = cache.analyse_kept(&prj, &an.routing);
    assert!(quick.routes_pending);
    assert!(ui.control_handles(&prj, &quick).iter().all(|h| !h.pending));
    ui.control_feedback(&quick);
    assert!(ui.status.starts_with("Cable -W1 is led through its control points"), "{}", ui.status);
}

#[test]
fn cable_ties_hold_the_bundles_of_wires_without_cable_ducts() {
    // Example 14 has no cable ducts: its thin wires are tied into bundles, and the 3D
    // view draws a cable tie (a band of quads among the tubes, which are triangles:
    // an outside and an inside for each of its sides) round the tubes of a bundle
    // where the routing says one sits.
    let prj = openecraft_core::sample::example("industrial_main_distribution").unwrap();
    let an = Analysis::build(&prj);
    let ties: usize = an.routing.bundles.iter().map(|b| b.ties.len()).sum();
    assert!(ties > 50, "{ties} cable ties");
    let ctx = egui::Context::default();
    let laid_out = |show_wires: bool| {
        let mut ui = PanelUi { show_wires, ..Default::default() };
        let shown = ui.shown_3d(&prj, 0);
        let mut scene = ui.scene_3d(&ctx, &prj, &an, 0, &shown);
        while scene.waiting.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(20));
            scene = ui.scene_3d(&ctx, &prj, &an, 0, &shown);
        }
        scene
    };
    let scene = laid_out(true);
    let sides = 2 * scene3d::TIE_SIDES;
    let bands: Vec<_> = scene.tubes.iter().filter(|f| f.n == 4).collect();
    let drawn = bands.len() / sides;
    assert!(bands.len() % sides == 0 && drawn > ties / 2 && drawn <= ties, "{} faces of {ties} cable ties", bands.len());
    // Each goes round two tubes at least, no wider than a bundle gets (two thirds of a
    // cell of the routing each way, and the lanes its tubes change over).
    let from = |q: [f32; 3], a: [f32; 3], b: [f32; 3]| {
        let d = vec3::sub(b, a);
        let t = (vec3::dot(vec3::sub(q, a), d) / vec3::dot(d, d).max(1e-9)).clamp(0.0, 1.0);
        vec3::dist(q, vec3::add(a, vec3::scale(d, t)))
    };
    for band in bands.chunks(sides) {
        let middle = vec3::scale(band.iter().flat_map(|f| f.pts).fold([0.0; 3], vec3::add), 1.0 / (4 * sides) as f32);
        let radius = band.iter().flat_map(|f| f.pts).map(|q| vec3::dist(q, middle)).fold(0.0, f32::max);
        let inside = scene.tube_paths.iter().filter(|(points, half, _)| points.windows(2).any(|s| from(middle, s[0], s[1]) < radius - half + 0.5)).count();
        assert!(inside >= 2 && radius < 30.0, "{inside} tubes in a band of {radius} mm at {middle:?}");
    }
    // They are drawn with the wires only, and a cabinet with cable ducts has none.
    assert!(laid_out(false).tubes.iter().all(|f| f.n != 4));
    let demo = openecraft_core::sample::demo_project();
    let an = Analysis::build(&demo);
    assert!(an.routing.bundles.iter().all(|b| b.ties.is_empty()));
}

/// Drags the navigator's row showing `from` onto the row showing `to` (its upper or lower
/// half) with the pointer, as a user does.
fn drag_in_navigator(prj: &mut Project, ui: &mut PanelUi, from: &str, to: &str, after: bool) {
    let ctx = egui::Context::default();
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 800.0));
    let db = PartsDb::default();
    let mut t = 0.0;
    let mut frame = |prj: &mut Project, ui: &mut PanelUi, events: Vec<egui::Event>| {
        t += 1.0 / 60.0;
        let input = egui::RawInput { screen_rect: Some(rect), time: Some(t), predicted_dt: 1.0 / 60.0, events, ..Default::default() };
        let mut out = ctx.run_ui(input, |c| {
            egui::CentralPanel::default().show(c, |u| ui.navigator(u, prj, &db));
        });
        out.textures_delta.clear();
        let mut rows = Vec::new();
        fn texts(s: &egui::epaint::ClippedShape, out: &mut Vec<(String, egui::Rect)>) {
            fn walk(s: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
                match s {
                    egui::Shape::Text(t) => out.push((t.galley.job.text.clone(), t.visual_bounding_rect())),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    _ => {}
                }
            }
            walk(&s.shape, out);
        }
        out.shapes.iter().for_each(|s| texts(s, &mut rows));
        rows
    };
    let rows = frame(prj, ui, vec![]);
    let find = |rows: &[(String, egui::Rect)], name: &str| rows.iter().find(|(t, _)| t.starts_with(&format!("{name} "))).map(|r| r.1).unwrap_or_else(|| panic!("no row {name} in {rows:?}"));
    let (a, b) = (find(&rows, from).center(), find(&rows, to));
    let b = if after { egui::pos2(b.center().x, b.bottom() - 1.0) } else { egui::pos2(b.center().x, b.top() + 1.0) };
    let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(prj, ui, vec![egui::Event::PointerMoved(a)]);
    frame(prj, ui, vec![press(a, true)]);
    for k in 1..=8 {
        let p = a + (b - a) * (k as f32 / 8.0);
        frame(prj, ui, vec![egui::Event::PointerMoved(p)]);
    }
    frame(prj, ui, vec![egui::Event::PointerMoved(b)]);
    frame(prj, ui, vec![press(b, false)]);
    frame(prj, ui, vec![]);
}

#[test]
fn navigator_rows_are_dragged_to_reorder_them_and_into_rooms() {
    let mut prj = Project::default();
    for name in ["+A1", "+A2", "+A3"] {
        prj.layout.enclosures.push(panel::Enclosure { name: name.into(), width: 600.0, height: 2000.0, depth: 400.0, ..Default::default() });
    }
    let room = bld::add_room(&mut prj, "+ROOM1", None).unwrap();
    let mut ui = PanelUi::default();
    let names = |prj: &Project| prj.layout.enclosures.iter().filter(|e| !e.is_room()).map(|e| e.name.clone()).collect::<Vec<_>>();
    drag_in_navigator(&mut prj, &mut ui, "+A3", "+A1", false);
    assert_eq!(names(&prj), ["+A3", "+A1", "+A2"], "{}", ui.status);
    // Onto the room: it stands in it.
    drag_in_navigator(&mut prj, &mut ui, "+A1", "+ROOM1", true);
    let a1 = prj.layout.enclosures.iter().position(|e| e.name == "+A1").unwrap();
    let room = prj.layout.enclosures.iter().position(|e| e.name == "+ROOM1").unwrap_or(room);
    assert_eq!(panel::room_of(&prj.layout, a1), Some(room), "{}", ui.status);
    // Buildings among the buildings.
    for name in ["+B1", "+B2"] {
        bld::add_building(&mut prj, name).unwrap();
    }
    drag_in_navigator(&mut prj, &mut ui, "+B2", "+B1", false);
    assert_eq!(prj.layout.buildings.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["+B2", "+B1"], "{}", ui.status);
}

#[test]
fn each_leaf_of_a_double_door_turns_about_its_own_hinge() {
    let mut prj = Project::default();
    let mut e = Enclosure { name: "+A1".into(), width: 800.0, height: 1000.0, ..Default::default() };
    panel::doors::split(&mut e, Some(300.0));
    for (id, x) in [(1, 100.0), (2, 600.0)] {
        e.items.push(PanelItem { id, kind: ItemKind::Device, face: Face::Door, x, y: 400.0, w: 60.0, h: 60.0, d: 40.0, ..Default::default() });
    }
    prj.layout.enclosures.push(e);
    let an = openecraft_analysis::checked_analysis(&prj);
    let mut ui = PanelUi::default();
    let shown = ui.shown_3d(&prj, 0);
    let centre_x = |ui: &mut PanelUi, id: u64| {
        let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
        let xs: Vec<f32> = scene.faces.iter().filter(|f| f.item() == Some((0, id))).flat_map(|f| f.pts.map(|q| q[0])).collect();
        xs.iter().sum::<f32>() / xs.len() as f32
    };
    ui.door_angle = 0.0;
    let closed = [centre_x(&mut ui, 1), centre_x(&mut ui, 2)];
    assert!((closed[0] - 130.0).abs() < 1.0 && (closed[1] - 630.0).abs() < 1.0, "{closed:?}");
    // Opened: the left leaf swings out to the left, the right one to the right.
    ui.door_angle = DOOR_OPEN_ANGLE;
    let open = [centre_x(&mut ui, 1), centre_x(&mut ui, 2)];
    assert!(open[0] < 60.0 && open[1] > 740.0, "{open:?}");
}

#[test]
fn a_double_door_is_made_one_leaf_again_in_the_properties() {
    // Where a text is drawn on the screen.
    fn text_at(shapes: &[egui::epaint::ClippedShape], text: &str) -> Option<egui::Pos2> {
        fn find(s: &egui::Shape, text: &str) -> Option<egui::Pos2> {
            match s {
                egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos + t.galley.rect.center().to_vec2()),
                egui::Shape::Vec(v) => v.iter().find_map(|s| find(s, text)),
                _ => None,
            }
        }
        shapes.iter().find_map(|c| find(&c.shape, text))
    }
    let mut prj = Project::default();
    let mut e = Enclosure { name: "+CAB1".into(), width: 800.0, height: 2000.0, depth: 400.0, ..Default::default() };
    panel::doors::split(&mut e, Some(400.0));
    prj.layout.enclosures.push(e);
    let an = Analysis::build(&prj);
    let mut ui = PanelUi::default();
    let ctx = egui::Context::default();
    let mut frame = |prj: &mut Project, time: f64, events: Vec<egui::Event>| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 3000.0))), time: Some(time), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui_| ui.properties(ui_, prj, &an, &PartsDb::default()));
        out.textures_delta.clear();
        out.shapes
    };
    let shapes = frame(&mut prj, 0.0, Vec::new());
    let at = text_at(&shapes, tr("One leaf")).expect("the door row is shown");
    let click = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(&mut prj, 0.1, vec![egui::Event::PointerMoved(at), click(true)]);
    frame(&mut prj, 0.2, vec![click(false)]);
    frame(&mut prj, 0.3, Vec::new());
    assert!(prj.layout.enclosures[0].door_leaves.is_empty());
}

#[test]
fn a_makers_door_in_one_piece_opens_as_two_leaves() {
    // A maker's enclosure 800 mm wide whose door is one box of large triangles.
    let mut prj = Project::default();
    let mut part = openecraft_core::parts::Part { number: "MAK.800".into(), width: 800.0, height: 600.0, depth: 350.0, ..Default::default() };
    part.tech_data = "Enclosure system: compact".into();
    let mut mesh = openecraft_core::parts::Mesh3d::default();
    for tri in [vec3::box_triangles([0.0, 0.0, 0.0], [1.5, 600.0, 345.0]), vec3::box_triangles([2.0, 2.0, 334.0], [798.0, 598.0, 350.0])].concat() {
        let base = mesh.vertices.len() as u32;
        mesh.vertices.extend(tri);
        mesh.triangles.push([base, base + 1, base + 2]);
    }
    part.model_3d = Some(mesh.into());
    prj.parts.push(part);
    let mut e = panel::new_enclosure(&mut prj, "MAK.800", "+A1");
    assert!(panel::maker_model(&prj, &e).is_some());
    panel::doors::split(&mut e, Some(300.0));
    prj.layout.enclosures.push(e);
    let an = openecraft_analysis::checked_analysis(&prj);
    let mut ui = PanelUi::default();
    let shown = ui.shown_3d(&prj, 0);
    let pose = shown[0].1;
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    // Opened, every piece of the door stays on one leaf: within its width of its hinge.
    let hinges = [(pose.apply([0.0, 0.0, 350.0]), 300.0), (pose.apply([800.0, 0.0, 350.0]), 500.0)];
    let door: Vec<_> = scene.faces.iter().filter(|f| f.layer == 3 && f.item().is_none()).collect();
    assert!(!door.is_empty());
    for f in door {
        let fits = hinges.iter().any(|(h, w)| f.pts[..f.n as usize].iter().all(|q| (q[0] - h[0]).hypot(q[2] - h[2]) <= w + 20.0));
        assert!(fits, "{:?}", &f.pts[..f.n as usize]);
    }
}

#[test]
fn a_duct_over_the_joint_of_a_double_door_opens_cut_with_both_leaves() {
    let mut prj = Project::default();
    let mut e = Enclosure { name: "+A1".into(), width: 800.0, height: 1000.0, depth: 300.0, ..Default::default() };
    panel::doors::split(&mut e, Some(300.0));
    e.items.push(PanelItem { id: 1, kind: ItemKind::Duct, face: Face::Door, x: 60.0, y: 200.0, w: 420.0, h: 25.0, d: 25.0, ..Default::default() });
    prj.layout.enclosures.push(e);
    let an = openecraft_analysis::checked_analysis(&prj);
    let mut ui = PanelUi::default();
    let shown = ui.shown_3d(&prj, 0);
    let pose = shown[0].1;
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    // Each piece within its leaf's reach of its hinge, and pieces on both leaves.
    let hinges = [(pose.apply([0.0, 0.0, 300.0]), 300.0), (pose.apply([800.0, 0.0, 300.0]), 500.0)];
    let reach = |f: &&scene3d::SceneFace| hinges.iter().position(|(h, w)| f.pts[..f.n as usize].iter().all(|q| (q[0] - h[0]).hypot(q[2] - h[2]) <= w + 60.0));
    let duct: Vec<_> = scene.faces.iter().filter(|f| f.item() == Some((0, 1))).collect();
    assert!(!duct.is_empty());
    assert!(duct.iter().all(|f| reach(f).is_some()), "{:?}", duct.iter().find(|f| reach(f).is_none()).map(|f| f.pts));
    assert!(duct.iter().any(|f| reach(f) == Some(1)) && duct.iter().any(|f| reach(f) == Some(0)));
}

#[test]
fn a_device_on_the_door_is_aimed_at_where_the_open_door_holds_it() {
    let prj = openecraft_core::sample::demo_project();
    let (ei, it) = panel::locate(&prj, "-P2").expect("pilot light on the door");
    assert_eq!(it.face, Face::Door);
    let e = &prj.layout.enclosures[ei];
    let mut ui = PanelUi { door_open: false, ..PanelUi::default() };
    assert!(ui.focus_device(&prj, "-P2", true));
    assert!(ui.door_open);
    let shown = ui.shown_3d(&prj, ei);
    let pose = shown.iter().find(|s| s.0 == ei).map(|s| s.1).unwrap_or_default();
    let (lo, hi) = panel::item_box(e, it);
    let closed = [(lo[0] + hi[0]) / 2.0, e.height - (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let leaves = panel::doors::leaves(e);
    let open = door_swing(e, &leaves[panel::doors::leaf_of(e, it)], ui.prefs_3d.door_open_angle(), closed);
    let target = ui.cam.expect("camera").target;
    let dist = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt();
    assert!(dist(target, pose.apply(open)) < 1e-3, "{target:?} {open:?}");
    assert!(dist(target, pose.apply(closed)) > 100.0, "the door swings the device far away");
    // The door turns about its hinge: the hinge edge stays, the device keeps its distance to it.
    let hinge = [leaves[0].hinge_x(), closed[1], e.depth];
    assert!((dist(open, hinge) - dist(closed, hinge)).abs() < 1e-2);
    // The mounting assistant aims at the same place.
    let mut cam = view3d::default_cam(&prj, &shown);
    cam.dist = 500.0;
    let mut ui = PanelUi { cam: Some(cam), ..PanelUi::default() };
    ui.focus_item(&prj, ei, it.id);
    assert!(dist(ui.cam.unwrap().target, pose.apply(open)) < 1e-3);
    // A door the user opens further: the view follows it.
    let mut ui = PanelUi::default();
    ui.prefs_3d.door_angle = 120.0;
    assert!(ui.focus_device(&prj, "-P2", true));
    let wide = door_swing(e, &leaves[panel::doors::leaf_of(e, it)], 120f32.to_radians(), closed);
    assert!(dist(ui.cam.unwrap().target, pose.apply(wide)) < 1e-3);
    assert!(dist(wide, open) > 10.0);
}

#[test]
fn the_door_opens_as_far_as_the_user_chose() {
    let mut ui = PanelUi::default();
    assert!((ui.prefs_3d.door_open_angle() - DOOR_OPEN_ANGLE).abs() < 0.01);
    assert!(!ui.door_turning());
    ui.prefs_3d.door_angle = 180.0;
    assert!(ui.door_turning(), "turns on to the new angle");
    ui.door_angle = std::f32::consts::PI;
    assert!(!ui.door_turning());
    // Outside the angles offered (an old or edited setting): the nearest one.
    ui.prefs_3d.door_angle = 300.0;
    assert!((ui.prefs_3d.door_open_angle() - std::f32::consts::PI).abs() < 1e-4);
    ui.prefs_3d.door_angle = 10.0;
    assert!((ui.prefs_3d.door_open_angle() - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    ui.prefs_3d.door_angle = f32::NAN;
    assert!((ui.prefs_3d.door_open_angle() - DOOR_OPEN_ANGLE).abs() < 0.01);
}

#[test]
fn a_drag_orbits_the_other_way_round_when_inverted() {
    let mut prefs = Prefs3d::default();
    let dl = vec2(10.0, -4.0);
    assert_eq!(prefs.orbit_drag(dl), dl);
    prefs.invert_x = true;
    assert_eq!(prefs.orbit_drag(dl), vec2(-10.0, -4.0));
    prefs.invert_y = true;
    assert_eq!(prefs.orbit_drag(dl), vec2(-10.0, 4.0));
    prefs.invert_x = false;
    assert_eq!(prefs.orbit_drag(dl), vec2(10.0, 4.0));
    // Stored by the application; missing keys keep their defaults.
    let back: Prefs3d = serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
    assert_eq!(back, prefs);
    let old: Prefs3d = serde_json::from_str(r#"{"invert_y":true}"#).unwrap();
    assert_eq!(old, Prefs3d { invert_y: true, ..Prefs3d::default() });
}

#[test]
fn the_view_bar_switches_the_settings_of_the_show_group() {
    let mut ui = PanelUi::default();
    assert!(ui.prefs_3d.view_bar, "shown unless switched off");
    // Every button is a view setting of Layout space › Show, switched there as in the ribbon.
    let show = openecraft_shell::ribbon::tab(openecraft_shell::ribbon::TabId::LayoutSpace).groups.iter().find(|g| g.id == "show").unwrap();
    for room in [false, true] {
        ui.in_room = room;
        let cmds = ui.view_bar_commands();
        assert!(cmds.contains(&Cmd::LayoutWires) && cmds.contains(&Cmd::LayoutOpenDucts), "{room}");
        for &cmd in cmds {
            assert!(show.items.iter().any(|i| i.cmd() == cmd), "{cmd:?} not in Show");
            let before = ui.view_setting(cmd).unwrap();
            assert!(ui.toggle_view_setting(cmd));
            assert_eq!(ui.view_setting(cmd), Some(!before), "{cmd:?}");
            assert!(ui.toggle_view_setting(cmd));
            assert_eq!(ui.view_setting(cmd), Some(before), "{cmd:?}");
        }
    }
    // Ducts are opened and the wires hidden as by the ribbon commands.
    ui.toggle_view_setting(Cmd::LayoutOpenDucts);
    assert!(ui.open_ducts);
    ui.toggle_view_setting(Cmd::LayoutWires);
    assert!(!ui.show_wires);
    // Other commands are not view settings.
    assert_eq!(ui.view_setting(Cmd::Layout3d), None);
    assert!(!ui.toggle_view_setting(Cmd::LayoutFit));
    let old: Prefs3d = serde_json::from_str(r#"{"door_angle":120.0}"#).unwrap();
    assert!(old.view_bar, "kept settings of before get the row");
}

#[test]
fn faces_of_objects_outside_the_view_are_left_out_and_none_in_view() {
    let mut prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let mut ui = PanelUi::default();
    room_shapes(&mut ui, &mut prj, &an, 0.5);
    let scene = ui.scene.clone().unwrap();
    let (eye, right, up, fwd) = ui.cam.unwrap().basis();
    let size = egui::vec2(1200.0, 800.0);
    // Zoomed in, so that part of the equipment is out of the view.
    let camera = gpu3d::Camera { eye, right, up, fwd, f: size.y * 6.0 };
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), size);
    let seen = view3d::visible_objects(&scene, &camera, rect);
    assert_eq!(seen.len(), scene.objects.len());
    assert!(seen.iter().any(|&s| !s), "something is out of the view");
    for face in scene.faces.iter().filter(|f| f.obj().is_some_and(|o| !seen[o])) {
        let pts: Vec<_> = face.pts[..face.n as usize].iter().filter_map(|&q| camera.project(rect.center(), q)).collect();
        if pts.len() == face.n as usize {
            let hull = egui::Rect::from_points(&pts.iter().map(|p| p.0).collect::<Vec<_>>());
            assert!(!hull.intersects(rect), "face {:?} is in view", face.pts);
        }
    }
}

/// A grid of `n * n` boxes of two faces each, seen from the side and above.
pub(super) fn field_of_boxes(n: usize) -> scene3d::Scene3d {
    let mut s = scene3d::Scene3d::default();
    for i in 0..n * n {
        let (x, z) = ((i % n) as f32 * 30.0, (i / n) as f32 * 30.0);
        s.objects.push(([x, 0.0, z], [x + 20.0, 20.0, z + 20.0]));
        s.ducts.push(false);
        let top = [[x, 20.0, z], [x + 20.0, 20.0, z], [x + 20.0, 20.0, z + 20.0], [x, 20.0, z + 20.0]];
        let front = [[x, 0.0, z], [x + 20.0, 0.0, z], [x + 20.0, 20.0, z], [x, 20.0, z]];
        for (pts, normal) in [(top, [0.0, 1.0, 0.0]), (front, [0.0, 0.0, -1.0])] {
            s.faces.push(scene3d::SceneFace { outline: true, ..scene3d::SceneFace::new(pts, 4, normal, egui::Color32::GRAY, scene3d::EQUIPMENT).with_obj(Some(i)).with_item(Some((0, i as u64))) });
        }
    }
    s.reach = scene3d::reach(&s.objects, &s.faces);
    s.bvh = openecraft_core::parts::bvh::Bvh::build(&s.reach);
    s.index_picks();
    s
}

#[test]
fn projecting_a_field_of_boxes_leaves_out_those_outside_the_view() {
    let scene = field_of_boxes(30);
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let (right, up, fwd) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let camera = gpu3d::Camera { eye: [100.0, 30.0, -200.0], right, up, fwd, f: 1600.0 };
    let shown = view3d::project(&scene, &[], &scene3d::Highlight::default(), &camera, rect, 1.0, false);
    assert!(!shown.is_empty());
    assert!(shown.len() < scene.faces.len() / 2, "{} of {}", shown.len(), scene.faces.len());
}

/// `cargo test -p openecraft-canvas --release -- --ignored --nocapture bench_project`
#[test]
#[ignore]
fn bench_project_of_a_large_layout() {
    let scene = field_of_boxes(100);
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 900.0));
    let (right, up, fwd) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    // Zoomed in (a part of the field in view) and zoomed out (much of it).
    for (what, f) in [("zoomed in", 5000.0), ("zoomed out", 900.0)] {
        let camera = gpu3d::Camera { eye: [500.0, 120.0, -300.0], right, up, fwd, f };
        let t = std::time::Instant::now();
        let runs = 20;
        let mut n = 0;
        for _ in 0..runs {
            n = view3d::project(&scene, &[], &scene3d::Highlight::default(), &camera, rect, 1.0, false).len();
        }
        println!("{} objects, {what} (f {f}): {} primitives in view, project {:?}", scene.objects.len(), n, t.elapsed() / runs);
    }
}

#[test]
fn the_solid_face_under_the_pointer_is_found_through_the_runs_of_faces_as_one_by_one() {
    let mut scene = field_of_boxes(30);
    let (mut hits, mut found) = (0, Vec::new());
    for (eye, f) in [([100.0, 30.0, -200.0], 800.0), ([450.0, 400.0, -300.0], 500.0)] {
        let fwd = vec3::norm(vec3::sub([450.0, 0.0, 450.0], eye));
        let right = vec3::norm(vec3::cross([0.0, 1.0, 0.0], fwd));
        let up = vec3::cross(fwd, right);
        let camera = gpu3d::Camera { eye, right, up, fwd, f };
        for gx in 0..40 {
            for gy in 0..30 {
                let at = egui::vec2(-400.0 + gx as f32 * 20.0 + 0.37, -300.0 + gy as f32 * 20.0 + 0.61);
                found.push(view3d::solid_depth_at(&scene, &camera, at, 1.0, false));
            }
        }
    }
    // Without the runs every face is tried.
    scene.face_runs = Default::default();
    let mut k = 0;
    for (eye, f) in [([100.0, 30.0, -200.0], 800.0), ([450.0, 400.0, -300.0], 500.0)] {
        let fwd = vec3::norm(vec3::sub([450.0, 0.0, 450.0], eye));
        let right = vec3::norm(vec3::cross([0.0, 1.0, 0.0], fwd));
        let up = vec3::cross(fwd, right);
        let camera = gpu3d::Camera { eye, right, up, fwd, f };
        for gx in 0..40 {
            for gy in 0..30 {
                let at = egui::vec2(-400.0 + gx as f32 * 20.0 + 0.37, -300.0 + gy as f32 * 20.0 + 0.61);
                assert_eq!(found[k], view3d::solid_depth_at(&scene, &camera, at, 1.0, false), "{eye:?} at {at:?}");
                hits += found[k].is_some() as usize;
                k += 1;
            }
        }
    }
    assert!(hits > 500, "{hits}");
}

#[test]
fn paint_order_of_overlapping_rectangles_keeps_the_order_of_all_pairs() {
    use openecraft_core::parts::vec3;
    let scene = field_of_boxes(12);
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let (right, up, fwd) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    for (eye, f) in [([100.0, 30.0, -200.0], 800.0), ([-80.0, 200.0, 150.0], 400.0), ([170.0, 20.0, -40.0], 1500.0)] {
        let camera = gpu3d::Camera { eye, right, up, fwd, f };
        let mut rects: Vec<Option<egui::Rect>> = scene.objects.iter().map(|&(lo, hi)| view3d::screen_rect(&camera, rect, lo, hi)).collect();
        rects[5] = None; // a box behind the eye overlaps all
        let mut pairs = view3d::overlapping_pairs(&rects);
        pairs.sort();
        let expect: Vec<(usize, usize)> = (0..rects.len()).flat_map(|i| (i + 1..rects.len()).map(move |j| (i, j))).filter(|&(i, j)| rects[i].zip(rects[j]).is_none_or(|(a, b)| a.intersects(b))).collect();
        assert_eq!(pairs, expect);
        // Every pair with a plane between the boxes is in the order, and the order is a permutation.
        let order = vec3::paint_order_of(&scene.objects, eye, pairs.iter().copied());
        let mut rank = vec![0; order.len()];
        for (r, &i) in order.iter().enumerate() {
            rank[i] = r;
        }
        let mut sorted = order.clone();
        sorted.sort();
        assert_eq!(sorted, (0..scene.objects.len()).collect::<Vec<_>>());
        for &(i, j) in &pairs {
            let (a, b) = (vec3::may_hide(&scene.objects[i], &scene.objects[j], eye), vec3::may_hide(&scene.objects[j], &scene.objects[i], eye));
            if a && !b {
                assert!(rank[j] < rank[i], "{j} before {i}");
            } else if b && !a {
                assert!(rank[i] < rank[j], "{i} before {j}");
            }
        }
    }
}

/// What the painted faces say is under `ptr`: the last item face in painting order, a PV
/// array nearer to the eye than it winning (the scan `pick_face` replaced).
#[allow(clippy::type_complexity)]
fn painted_pick(prims: &[view3d::Prim], ptr: egui::Pos2) -> Option<(Option<(usize, u64)>, Option<u64>)> {
    let under = |prim: &view3d::Prim| match prim {
        view3d::Prim::Face { pts, z, n, item, pv, .. } if (item.is_some() || pv.is_some()) && view3d::point_in_convex(ptr, &pts[..*n as usize]) => Some((*item, *pv, z[..*n as usize].iter().sum::<f32>() / *n as f32)),
        _ => None,
    };
    let last = prims.iter().rev().find_map(under);
    let pv = prims.iter().filter_map(under).filter(|t| t.1.is_some()).min_by(|a, b| a.2.total_cmp(&b.2));
    match (last, pv) {
        (Some(l), Some(p)) if p.2 < l.2 => Some((p.0, p.1)),
        (l, p) => l.or(p).map(|t| (t.0, t.1)),
    }
}

#[test]
fn picking_through_the_tree_agrees_with_the_painted_faces() {
    let prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = Analysis::build(&prj);
    let room = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let mut ui = PanelUi { show_wires: true, ..Default::default() };
    let shown = ui.shown_3d(&prj, room);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, room, &shown);
    assert!(scene.object_item.iter().filter(|i| i.is_some()).count() > 3);
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let (b0, b1) = scene.bounds;
    let mid = [0, 1, 2].map(|k| (b0[k] + b1[k]) / 2.0);
    let size = (0..3).map(|k| b1[k] - b0[k]).fold(0.0, f32::max);
    let (mut hits, mut same, mut differ) = (0, 0, Vec::new());
    for (yaw, pitch) in [(0.4f32, 0.3f32), (-0.8, 0.5), (2.5, 0.2), (1.2, 0.9)] {
        let fwd = [yaw.sin() * pitch.cos(), -pitch.sin(), -yaw.cos() * pitch.cos()];
        let right = vec3::norm(vec3::cross(fwd, [0.0, 1.0, 0.0]));
        let up = vec3::cross(right, fwd);
        let eye = [0, 1, 2].map(|k| mid[k] - fwd[k] * size * 0.7);
        let camera = gpu3d::Camera { eye, right, up, fwd, f: 700.0 };
        let prims = view3d::project(&scene, &[], &scene3d::Highlight::default(), &camera, rect, 1.0, false);
        for gx in 0..40 {
            for gy in 0..30 {
                let ptr = egui::pos2(10.0 + gx as f32 * 20.0 + 0.37, 10.0 + gy as f32 * 20.0 + 0.61);
                let old = painted_pick(&prims, ptr);
                let new = view3d::pick_face(&scene, &camera, rect, ptr).map(|t| (t.0, t.1));
                hits += old.is_some() as usize;
                if old == new {
                    same += 1;
                } else {
                    differ.push((yaw, pitch, ptr, old, new));
                }
            }
        }
    }
    assert!(hits > 500, "only {hits} pointer positions on an item");
    // Only a rail or duct nearer than a device is picked where the painting shows the device.
    assert!(differ.iter().all(|d| d.4.is_some_and(|n| n.0.is_some_and(|(k, id)| prj.layout.enclosures[k].item(id).is_some_and(|i| i.kind != ItemKind::Device)))) && differ.len() * 100 <= same, "{} differ, {same} agree: {:?}", differ.len(), &differ[..differ.len().min(5)]);
}

#[test]
fn item_at_3d_picks_what_the_tree_of_the_scene_finds_with_the_camera_of_the_view() {
    let prj = openecraft_core::sample::example("pump_room").unwrap();
    let an = Analysis::build(&prj);
    let room = prj.layout.enclosures.iter().position(|e| e.is_room()).unwrap();
    let mut ui = PanelUi { show_wires: true, ..Default::default() };
    ui.show_enclosure(&prj, room);
    let ctx = egui::Context::default();
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    assert_eq!(ui.item_at_3d(&ctx, &prj, &an, rect, rect.center()), None, "no camera before the view was shown");
    let ei = ui.enclosure_index(&prj).unwrap();
    let shown = ui.shown_3d(&prj, ei);
    let cam = view3d::default_cam(&prj, &shown);
    ui.cam = Some(cam);
    let scene = ui.scene_3d(&ctx, &prj, &an, ei, &shown);
    let (eye, right, up, fwd) = cam.basis();
    let camera = gpu3d::Camera { eye, right, up, fwd, f: rect.height() * 1.3 };
    let mut hits = 0;
    for gx in 0..20 {
        for gy in 0..15 {
            let ptr = egui::pos2(10.0 + gx as f32 * 40.0 + 0.37, 10.0 + gy as f32 * 40.0 + 0.61);
            let item = ui.item_at_3d(&ctx, &prj, &an, rect, ptr);
            assert_eq!(item, view3d::pick_face(&scene, &camera, rect, ptr).and_then(|t| t.0), "at {ptr:?}");
            hits += item.is_some() as usize;
        }
    }
    assert!(hits > 10, "only {hits} places on an item");
}

/// `cargo test -p openecraft-canvas --release -- --ignored --nocapture bench_pick`
#[test]
#[ignore]
fn bench_pick_of_a_large_layout() {
    let scene = field_of_boxes(100);
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 900.0));
    let (right, up, fwd) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    for f in [900.0, 5000.0] {
        let camera = gpu3d::Camera { eye: [500.0, 120.0, -300.0], right, up, fwd, f };
        let (mut total, mut max, mut found) = (std::time::Duration::ZERO, std::time::Duration::ZERO, 0);
        let runs = 1000;
        for i in 0..runs {
            let ptr = egui::pos2((i * 37 % 1600) as f32 + 0.5, (i * 91 % 900) as f32 + 0.5);
            let t = std::time::Instant::now();
            found += view3d::pick_face(&scene, &camera, rect, ptr).is_some() as usize;
            let d = t.elapsed();
            total += d;
            max = max.max(d);
        }
        let mean = total / runs;
        println!("{} objects, f {f}: {found} of {runs} picks hit, mean {mean:?}, max {max:?}", scene.objects.len());
        if !cfg!(debug_assertions) {
            assert!(mean < std::time::Duration::from_millis(1), "mean {mean:?}");
        }
    }
}

#[test]
fn mounting_planes_are_added_shown_and_removed_in_the_layout() {
    let mut prj = Project::default();
    prj.layout.enclosures.push(Enclosure { id: 1, ..Default::default() });
    let mut ui = PanelUi::default();
    // A plate parallel to the face shown, its front shown at once.
    let plate = ui.add_plane(&mut prj, panel::PlaneKind::Plate).unwrap();
    assert_eq!((ui.face, ui.view), (Face::Plane(plate, 0), View::Front));
    assert_eq!(panel::plane(&prj.layout.enclosures[0], plate).unwrap().base, Face::Plate);
    // Every tool of the mounting plate works on a plane; routes are drawn on it.
    assert!([Tool::Rail, Tool::Duct, Tool::Busbar, Tool::Cutout].iter().all(|t| ui.tool_allowed(t)));
    assert!(ui.routes_on_face(&prj, 0));
    // A partition parallel to the wall shown, otherwise to the left side.
    let middle = ui.add_plane(&mut prj, panel::PlaneKind::Partition).unwrap();
    assert_eq!(panel::plane(&prj.layout.enclosures[0], middle).unwrap().base, Face::Left);
    ui.front_face(Face::Roof, false);
    let shelf = ui.add_plane(&mut prj, panel::PlaneKind::Partition).unwrap();
    assert_eq!(panel::plane(&prj.layout.enclosures[0], shelf).unwrap().base, Face::Roof);
    // A barrier the same way, across the whole cabinet: it divides it.
    let cover = ui.add_plane(&mut prj, panel::PlaneKind::Barrier).unwrap();
    assert_eq!(panel::plane(&prj.layout.enclosures[0], cover).unwrap().kind, panel::PlaneKind::Barrier);
    assert!(panel::separation::compartments(&prj.layout.enclosures[0]).count > 1);
    ui.front_face(Face::Left, false);
    let frame = ui.add_plane(&mut prj, panel::PlaneKind::SwingFrame).unwrap();
    assert_eq!(panel::plane(&prj.layout.enclosures[0], frame).unwrap().base, Face::Plate);
    // What is on a removed plane goes with it; the mounting plate is shown again.
    let id = prj.new_id();
    prj.layout.enclosures[0].items.push(PanelItem { id, face: Face::Plane(frame, 1), w: 40.0, h: 40.0, d: 20.0, ..Default::default() });
    ui.select_item(id);
    ui.remove_plane(&mut prj, frame);
    assert_eq!(ui.face, Face::Plate);
    assert!(ui.selection.is_empty() && prj.layout.enclosures[0].items.is_empty());
    assert_eq!(prj.layout.enclosures[0].planes.len(), 4);
    // A room has no planes: nothing is added.
    let room = bld::add_room(&mut prj, "+ROOM1", None).unwrap();
    ui.enclosure = room;
    assert!(ui.add_plane(&mut prj, panel::PlaneKind::Plate).is_none());
}

#[test]
fn swing_frames_swing_out_with_what_is_on_them() {
    // A cabinet 600 x 800 x 300 with a swing frame hinged on the left 150 mm behind the
    // door, a device on its front and one on the mounting plate.
    let mut prj = Project::default();
    prj.layout.enclosures.push(Enclosure { id: 1, depth: 300.0, ..Default::default() });
    let frame = panel::MountingPlane { kind: panel::PlaneKind::SwingFrame, x: 50.0, y: 100.0, w: 400.0, h: 500.0, distance: 127.0, thickness: 3.0, ..Default::default() };
    let id = panel::add_plane(&mut prj, 0, frame).unwrap();
    prj.layout.enclosures[0].items.push(PanelItem { id: 11, kind: ItemKind::Device, tag: "-K1".into(), x: 300.0, y: 200.0, w: 40.0, h: 60.0, d: 50.0, face: Face::Plane(id, 0), ..Default::default() });
    prj.layout.enclosures[0].items.push(PanelItem { id: 12, kind: ItemKind::Device, tag: "-K2".into(), x: 100.0, y: 600.0, w: 40.0, h: 60.0, d: 50.0, ..Default::default() });
    let an = Analysis::build(&prj);
    let mut ui = PanelUi::default();
    let shown = ui.shown_3d(&prj, 0);
    let centre = |ui: &mut PanelUi, id: u64| -> [f32; 3] {
        let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
        let pts: Vec<[f32; 3]> = scene.faces.iter().filter(|f| f.item() == Some((0, id))).flat_map(|f| f.pts).collect();
        [0, 1, 2].map(|k| pts.iter().map(|q| q[k]).sum::<f32>() / pts.len() as f32)
    };
    let around = |pts: &[[f32; 3]]| -> ([f32; 3], [f32; 3]) {
        ([0, 1, 2].map(|k| pts.iter().map(|q| q[k]).fold(f32::INFINITY, f32::min)), [0, 1, 2].map(|k| pts.iter().map(|q| q[k]).fold(f32::NEG_INFINITY, f32::max)))
    };
    let sheet = |ui: &mut PanelUi| -> ([f32; 3], [f32; 3]) {
        let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
        // The faces as large as the sheet: 400 x 500.
        let pts: Vec<[f32; 3]> = scene.faces.iter().filter(|f| f.item().is_none() && f.n == 4).filter(|f| {
            let (lo, hi) = around(&f.pts);
            (hi[1] - lo[1] - 500.0).abs() < 0.5 && ((hi[0] - lo[0] - 400.0).abs() < 0.5 || (hi[2] - lo[2] - 400.0).abs() < 0.5)
        }).flat_map(|f| f.pts).collect();
        around(&pts)
    };
    // In: the device 350 mm right of the hinge edge of the frame (x 75), in front of it.
    let (at, plate) = (centre(&mut ui, 11), centre(&mut ui, 12));
    assert!((at[0] - 395.0).abs() < 1.0 && at[2] > 150.0 && at[2] < 210.0, "{at:?}");
    let (lo, hi) = sheet(&mut ui);
    assert!((lo[0] - 75.0).abs() < 0.5 && (hi[0] - 475.0).abs() < 0.5 && (hi[2] - 150.0).abs() < 0.5, "{lo:?} {hi:?}");
    // Out by a quarter turn about its hinge edge at x 75, z 150: the sheet stands out of
    // the cabinet, the device at its end 320 mm in front of the hinge and left of it.
    ui.frame_angle = FRAME_OPEN_ANGLE;
    let out = centre(&mut ui, 11);
    assert!(out[0] < 75.0 && (out[2] - 470.0).abs() < 1.0 && (out[1] - at[1]).abs() < 0.01, "{out:?}");
    let (lo, hi) = sheet(&mut ui);
    assert!((lo[0] - 75.0).abs() < 0.5 && (hi[0] - 78.0).abs() < 0.5 && (lo[2] - 150.0).abs() < 0.5 && (hi[2] - 550.0).abs() < 0.5, "{lo:?} {hi:?}");
    // What is on the mounting plate stays where it is.
    assert_eq!(centre(&mut ui, 12), plate);
    // The command of the 3D view: frames come out only through the open door.
    assert_eq!(ui.view_setting(Cmd::LayoutFramesOpen), Some(false));
    assert!(ui.view_bar_commands().contains(&Cmd::LayoutFramesOpen));
}

#[test]
fn routes_turn_with_a_swing_frame_up_to_its_hinge() {
    let mut prj = Project::default();
    prj.layout.enclosures.push(Enclosure { id: 1, depth: 300.0, ..Default::default() });
    let frame = panel::MountingPlane { kind: panel::PlaneKind::SwingFrame, x: 50.0, y: 100.0, w: 400.0, h: 500.0, distance: 127.0, thickness: 3.0, ..Default::default() };
    let id = panel::add_plane(&mut prj, 0, frame).unwrap();
    prj.layout.enclosures[0].items.push(PanelItem { id: 11, kind: ItemKind::Device, face: Face::Plane(id, 0), ..Default::default() });
    prj.layout.enclosures[0].items.push(PanelItem { id: 12, kind: ItemKind::Device, ..Default::default() });
    let pos = panel::positions(&prj.layout);
    let end = |item: u64| openecraft_core::routing3d::End { enclosure: Some(0), item: Some(item), ..Default::default() };
    // From the device on the frame along it to the point beside its hinge, then to the plate.
    let e = &prj.layout.enclosures[0];
    let hinge = panel::planes::hinge_point(e, panel::plane(e, id).unwrap(), 300.0);
    let points = vec![[400.0, 300.0, 200.0], [100.0, 300.0, 200.0], hinge, [38.5, 300.0, 40.0], [150.0, 300.0, 40.0]];
    // A routed item to put the ends and the points into: any one of an example.
    let any = Analysis::build(&openecraft_core::sample::example("mounting_planes").unwrap()).routing.items[0].clone();
    let it = openecraft_core::routing3d::RoutedItem { ends: [end(11), end(12)], points: points.clone(), ..any.clone() };
    let mut ui = PanelUi::default();
    assert_eq!(ui.swung_with_frames(&prj, &pos, &it, &points, (true, true)), points);
    ui.frame_angle = FRAME_OPEN_ANGLE;
    let out = ui.swung_with_frames(&prj, &pos, &it, &points, (true, true));
    // The hinge line is at x 75, z 150: 325 right of it and 50 in front becomes 50 left and 325 in front.
    assert!((out[0][0] - 25.0).abs() < 0.01 && (out[0][2] - 475.0).abs() < 0.01 && out[0][1] == 300.0, "{:?}", out[0]);
    assert!((out[1][0] - 25.0).abs() < 0.01 && (out[1][2] - 175.0).abs() < 0.01, "{:?}", out[1]);
    assert_eq!(&out[2..], &points[2..]);
    // The other way round the same points turn; a stretch that does not reach the frame stays.
    let back = openecraft_core::routing3d::RoutedItem { ends: [end(12), end(11)], points: points.iter().rev().copied().collect(), ..any };
    let turned = ui.swung_with_frames(&prj, &pos, &back, &back.points, (true, true));
    assert_eq!(turned.iter().rev().copied().collect::<Vec<_>>(), out);
    assert_eq!(ui.swung_with_frames(&prj, &pos, &back, &back.points, (true, false)), back.points);
    // Between two devices on the frame everything turns.
    prj.layout.enclosures[0].items[1].face = Face::Plane(id, 1);
    let all = ui.swung_with_frames(&prj, &pos, &it, &points, (true, true));
    assert!(all.iter().zip(&points).all(|(a, b)| a != b));
}

#[test]
fn mounting_planes_are_placed_in_the_3d_view_and_moved_by_their_grips() {
    use openecraft_core::panel::{PlaneGrip, PlaneKind};
    let mut prj = Project::default();
    prj.layout.enclosures.push(Enclosure { id: 1, ..Default::default() });
    let mut ui = PanelUi { view: View::ThreeD, ..Default::default() };
    // The tool stays in the 3D view; a room has no planes.
    ui.choose_tool(Tool::Plane(PlaneKind::Partition));
    assert_eq!((ui.view, ui.tool.clone()), (View::ThreeD, Tool::Plane(PlaneKind::Partition)));
    assert!(!PanelUi { in_room: true, ..Default::default() }.tool_allowed(&Tool::Plane(PlaneKind::Plate)));
    // The cabinet 600 x 800 x 250 seen from the front, 2 m away.
    let pose = ui.shown_3d(&prj, 0)[0].1;
    let camera = gpu3d::Camera { eye: pose.apply([300.0, 400.0, 2000.0]), right: pose.turn([1.0, 0.0, 0.0]), up: [0.0, 1.0, 0.0], fwd: pose.turn([0.0, 0.0, -1.0]), f: 1000.0 };
    let cab = planes_ui::Cabinet3d { pose, height: 800.0, camera: &camera, centre: Pos2::new(500.0, 400.0) };
    let view = |q: [f32; 3]| pose.apply([q[0], 800.0 - q[1], q[2]]);
    assert_eq!(cab.enclosure(view([20.0, 30.0, 40.0])).map(f32::round), [20.0, 30.0, 40.0]);
    let ctx = egui::Context::default();
    let painter = ctx.layer_painter(egui::LayerId::background());
    // Over the left wall the plane is only shown; a click there puts a partition
    // parallel to that wall and selects it.
    let wall = view([2.0, 400.0, 150.0]);
    assert!(!ui.place_plane_3d(&painter, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &cab, Some(wall), false));
    assert!(prj.layout.enclosures[0].planes.is_empty());
    assert!(ui.place_plane_3d(&painter, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &cab, Some(wall), true));
    let pl = prj.layout.enclosures[0].planes[0].clone();
    assert_eq!((pl.kind, pl.base, ui.selected_plane, ui.tool.clone()), (PlaneKind::Partition, Face::Left, Some(pl.id), Tool::Select));
    // A click beside the cabinet places nothing.
    ui.set_tool(Tool::Plane(PlaneKind::Plate));
    assert!(ui.place_plane_3d(&painter, &mut openecraft_core::engine::CopyOnWrite::direct(&mut prj), 0, &cab, None, true));
    assert_eq!(prj.layout.enclosures[0].planes.len(), 1);
    ui.set_tool(Tool::Select);
    // A click on its sheet selects the plane, one beside it none.
    let (lo, hi) = panel::sheet_box(&prj.layout.enclosures[0], &pl);
    let middle = view(std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0));
    ui.deselect();
    ui.pick_plane_3d(&prj, 0, &cab, Some(middle));
    assert_eq!(ui.selected_plane, Some(pl.id));
    ui.pick_plane_3d(&prj, 0, &cab, Some(view([lo[0] + 100.0, 400.0, 150.0])));
    assert_eq!(ui.selected_plane, None);
    ui.selected_plane = Some(pl.id);
    // Its grips are drawn; the one in front of the sheet dragged to the right moves
    // the sheet away from the left wall, in steps of the grid.
    let frame = |ui: &mut PanelUi, prj: &mut Project, events: Vec<egui::Event>| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))), events, ..Default::default() };
        ctx.run_ui(input, |area| ui.plane_3d(area, &area.painter().clone(), &mut openecraft_core::engine::CopyOnWrite::direct(prj), 0, &cab)).drop_without_applying_deltas();
    };
    frame(&mut ui, &mut prj, Vec::new());
    assert_eq!(ui.plane_grips_3d.len(), 6);
    let grip = ui.plane_grips_3d.iter().find(|g| g.1 == PlaneGrip::Distance).unwrap().0;
    assert!(!ui.start_plane_drag(&prj, 0, grip + vec2(40.0, 40.0)), "nothing near the pointer");
    assert!(ui.start_plane_drag(&prj, 0, grip + vec2(2.0, -2.0)) && ui.busy());
    let to = grip + vec2(60.0, 0.0);
    let press = egui::Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: true, modifiers: Default::default() };
    frame(&mut ui, &mut prj, vec![egui::Event::PointerMoved(to), press]);
    let moved = prj.layout.enclosures[0].planes[0].clone();
    assert!(moved.distance > pl.distance + 50.0 && moved.distance % 5.0 == 0.0, "{} -> {}", pl.distance, moved.distance);
    assert_eq!((moved.x, moved.y, moved.w, moved.h), (pl.x, pl.y, pl.w, pl.h));
    // Released: the drag ends, the plane stays selected with its grips.
    let release = egui::Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Default::default() };
    frame(&mut ui, &mut prj, vec![release]);
    assert!(ui.plane_drag.is_none() && !ui.busy() && ui.plane_grips_3d.len() == 6);
    // Del removes it.
    ui.delete_selected_3d(&mut prj);
    assert!(prj.layout.enclosures[0].planes.is_empty() && ui.selected_plane.is_none());
}

#[test]
fn the_tool_of_a_mounting_plane_outlines_it_under_the_pointer_and_a_click_places_it() {
    use openecraft_core::panel::PlaneKind;
    let mut prj = Project::default();
    prj.layout.enclosures.push(Enclosure { id: 1, ..Default::default() });
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let mut ui = PanelUi { view: View::ThreeD, ..Default::default() };
    ui.choose_tool(Tool::Plane(PlaneKind::Plate));
    let ctx = egui::Context::default();
    // The lines of one frame of the 3D view in the colour of the planes.
    let frame = |ui: &mut PanelUi, prj: &mut Project, events: Vec<egui::Event>| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), predicted_dt: 1.0 / 60.0, events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui_| ui.view_3d(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(prj), 0, &an));
        out.textures_delta.clear();
        out.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == Color32::from_rgb(255, 150, 40))).count()
    };
    // The cabinet fills the middle of the view.
    let at = Pos2::new(600.0, 400.0);
    assert_eq!(frame(&mut ui, &mut prj, vec![]), 0);
    frame(&mut ui, &mut prj, vec![egui::Event::PointerMoved(at)]);
    assert_eq!(frame(&mut ui, &mut prj, vec![]), 12, "the edges of the sheet where it would go");
    assert!(prj.layout.enclosures[0].planes.is_empty());
    let click = |ui: &mut PanelUi, prj: &mut Project, pos: Pos2| {
        let press = |pressed| egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(ui, prj, vec![egui::Event::PointerMoved(pos)]);
        frame(ui, prj, vec![press(true)]);
        frame(ui, prj, vec![press(false)]);
    };
    click(&mut ui, &mut prj, at);
    let id = prj.layout.enclosures[0].planes[0].id;
    let pl = &prj.layout.enclosures[0].planes[0];
    assert_eq!((prj.layout.enclosures[0].planes.len(), ui.tool.clone()), (1, Tool::Select));
    assert_eq!((pl.kind, pl.base, ui.selected_plane), (PlaneKind::Plate, Face::Plate, Some(id)));
    // Selected: its edges and the stalk of its distance grip.
    assert_eq!(frame(&mut ui, &mut prj, vec![]), 13);
    assert_eq!(ui.plane_grips_3d.len(), 6);
    // A click beside the cabinet deselects it, one on its sheet selects it again.
    click(&mut ui, &mut prj, Pos2::new(30.0, 760.0));
    assert_eq!((ui.selected_plane, frame(&mut ui, &mut prj, vec![])), (None, 0));
    click(&mut ui, &mut prj, at);
    assert_eq!((ui.selected_plane, frame(&mut ui, &mut prj, vec![])), (Some(id), 13));
    assert_eq!(prj.layout.enclosures[0].planes.len(), 1);
}

#[test]
fn a_model_sticking_out_of_its_box_is_painted_over_the_neighbour_it_covers() {
    // Object 0 is long along the view and nearer to the eye; its far centre puts it first
    // by distance. Its model sticks out in front of object 1: the item boxes are apart on
    // the screen, the faces of 0 are not.
    let face = |pts: [vec3::V3; 4], obj: usize| scene3d::SceneFace { outline: true, ..scene3d::SceneFace::new(pts, 4, [0.0, 0.0, -1.0], egui::Color32::GRAY, scene3d::EQUIPMENT).with_obj(Some(obj)).with_item(Some((0, obj as u64))) };
    let front = |x0: f32, x1: f32, y0: f32, y1: f32, z: f32| [[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]];
    let mut scene = scene3d::Scene3d::default();
    scene.objects = vec![([0.0, 0.0, 0.0], [20.0, 20.0, 400.0]), ([60.0, 0.0, 40.0], [80.0, 20.0, 60.0])];
    scene.ducts = vec![false, false];
    scene.faces = vec![face(front(0.0, 20.0, 0.0, 20.0, 0.0), 0), face(front(20.0, 70.0, 5.0, 15.0, 30.0), 0), face(front(60.0, 80.0, 0.0, 20.0, 40.0), 1)];
    scene.reach = scene3d::reach(&scene.objects, &scene.faces);
    scene.bvh = openecraft_core::parts::bvh::Bvh::build(&scene.reach);
    let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let camera = gpu3d::Camera { eye: [10.0, 10.0, -200.0], right: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], fwd: [0.0, 0.0, 1.0], f: 1000.0 };
    let screen = |(lo, hi): (vec3::V3, vec3::V3)| view3d::screen_rect(&camera, rect, lo, hi).unwrap();
    assert!(!screen(scene.objects[0]).intersects(screen(scene.objects[1])), "the item boxes are apart");
    assert!(screen(scene.reach[0]).intersects(screen(scene.objects[1])));
    let prims = view3d::project(&scene, &[], &scene3d::Highlight::default(), &camera, rect, 1.0, false);
    let at = |obj: u64| prims.iter().position(|p| matches!(p, view3d::Prim::Face { item: Some((0, o)), .. } if *o == obj)).unwrap();
    assert!(at(1) < at(0), "object 1 is painted before the model of object 0 that covers it");
}

#[test]
fn a_link_of_one_device_is_drawn_in_3d_only_when_selected() {
    // The conveyor's link between the auxiliary contacts -K1:53 and -K1:83 is not
    // drawn in the ducts; selected in the wire list or the checklist it is, and can be
    // picked there.
    let prj = openecraft_core::sample::example("conveyor").unwrap();
    let an = Analysis::build(&prj);
    let link = an.wiring.iter().position(|w| w.links_one_device()).expect("a link of one device");
    let k = an.wiring[link].enclosure;
    let mut ui = PanelUi { enclosure: k, show_wires: true, ..Default::default() };
    let ctx = egui::Context::default();
    let shown = ui.shown_3d(&prj, k);
    let picked = |scene: &scene3d::Scene3d| scene.picks.iter().any(|(_, _, t)| matches!(t, routing_ui::RouteRef::Wire(i) if *i == link));
    assert!(!picked(&ui.scene_3d(&ctx, &prj, &an, k, &shown)));
    ui.selected_wire = Some((an.wiring[link].from.clone(), an.wiring[link].to.clone()));
    assert!(picked(&ui.scene_3d(&ctx, &prj, &an, k, &shown)));
}

fn user_levels(pairs: &[(&str, &str)]) -> openecraft_core::settings::Levels {
    openecraft_core::settings::Levels { user: pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() }
}

#[test]
fn the_3d_view_shows_the_axis_triad_unless_the_user_hides_it() {
    use openecraft_core::settings::{with_levels, HIDE_AXIS_TRIAD};
    let mut prj = Project::default();
    prj.layout.enclosures.push(Enclosure { id: 1, ..Default::default() });
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let mut ui = PanelUi { view: View::ThreeD, ..Default::default() };
    let ctx = egui::Context::default();
    // The red line of the x axis drawn in a frame of the 3D view.
    let mut x_axis = |prj: &mut Project| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), predicted_dt: 1.0 / 60.0, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui_| ui.view_3d(ui_, &mut openecraft_core::engine::CopyOnWrite::direct(prj), 0, &an));
        out.textures_delta.clear();
        out.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == Color32::from_rgb(215, 60, 55) && stroke.width == 2.0)).count()
    };
    assert_eq!(x_axis(&mut prj), 1);
    with_levels(user_levels(&[(HIDE_AXIS_TRIAD, "true")]), || assert_eq!(x_axis(&mut prj), 0));
}

#[test]
fn the_3d_view_paints_the_selection_and_the_highlight_in_the_colours_of_the_user() {
    use openecraft_core::settings::{with_levels, HIGHLIGHT_COLOR};
    with_levels(user_levels(&[(HIGHLIGHT_COLOR, "#00ff00")]), || {
        assert_eq!(wire_look(WireColors::IEC, "BU", true, false, false).0, Color32::from_rgb(0, 255, 0), "the selected wire");
    });
    assert_eq!(wire_look(WireColors::IEC, "BU", true, false, false).0, WIRE_HIGHLIGHT);
}

#[test]
fn the_3d_view_paints_the_selected_item_in_the_selection_colour_of_the_user() {
    use openecraft_core::settings::{with_levels, SELECTION_COLOR};
    let mut prj = Project::default();
    let mut e = Enclosure { id: 1, ..Default::default() };
    e.items.push(PanelItem { id: 5, kind: ItemKind::Device, x: 100.0, y: 100.0, w: 60.0, h: 60.0, d: 40.0, ..Default::default() });
    prj.layout.enclosures.push(e);
    let an = Analysis::build(&prj);
    let mut ui = PanelUi::default();
    let shown = ui.shown_3d(&prj, 0);
    let scene = ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown);
    ui.selection.insert(5);
    assert_eq!(ui.scene_3d(&egui::Context::default(), &prj, &an, 0, &shown).id, scene.id, "the same scene");
    // The colours of the faces of the item as drawn, the same ui: a changed colour shows at once.
    let item_faces: Vec<&scene3d::SceneFace> = scene.faces.iter().filter(|f| f.item() == Some((0, 5))).collect();
    assert!(!item_faces.is_empty() && item_faces.iter().all(|f| f.tint != scene3d::NO_TINT));
    let colors = || {
        let tints = ui.tints_3d(&scene, 0, &scene3d::Highlight::default());
        item_faces.iter().map(|f| tints[f.tint as usize].map(|c| scene3d::lit(c, f.normal))).collect::<Option<Vec<Color32>>>().unwrap_or_default()
    };
    let orange = colors();
    assert!(!orange.is_empty() && orange.iter().all(|c| c.r() > c.b()), "{orange:?}");
    let green = with_levels(user_levels(&[(SELECTION_COLOR, "#00ff00")]), colors);
    assert!(!green.is_empty() && green.iter().all(|c| c.g() > c.r() && c.g() > c.b()), "{green:?}");
    // Not in another enclosure than the one shown.
    assert!(ui.tints_3d(&scene, 1, &scene3d::Highlight::default()).iter().all(Option::is_none));
}

#[test]
fn the_ferrule_of_a_slanted_terminal_in_the_door_is_drawn_along_it_and_found_by_a_click() {
    use openecraft_core::parts::Exit;
    let mut prj = openecraft_core::sample::demo_project();
    prj.layout.routing.hinge_loop = true;
    let number = prj.layout.enclosures[0].items.iter().find(|i| i.tag == "-S3").unwrap().part.clone();
    let mut part = panel::part_by_number(&prj, &number).unwrap().into_owned();
    part.connection_points = openecraft_core::parts::default_connection_points(&part);
    part.connection_points.iter_mut().for_each(|c| (c.exit, c.turn, c.depth) = (Exit::Up, -30.0, 10.0));
    prj.parts.retain(|p| p.number != number);
    prj.parts.push(part);
    let an = Analysis::build(&prj);
    let mut ui = PanelUi { enclosure: 0, show_wires: true, door_open: false, door_angle: 0.0, ..Default::default() };
    let shown = ui.shown_3d(&prj, 0);
    let ctx = egui::Context::default();
    let mut s = ui.scene_3d(&ctx, &prj, &an, 0, &shown);
    while s.waiting.is_some() {
        std::thread::sleep(std::time::Duration::from_millis(20));
        s = ui.scene_3d(&ctx, &prj, &an, 0, &shown);
    }
    let ends: Vec<_> = s.ferrules.iter().filter(|(e, ..)| e.at.starts_with("-S3:")).collect();
    assert!(!ends.is_empty());
    for (end, [tip, back], target) in &ends {
        let d = vec3::norm(vec3::sub(*back, *tip));
        assert!(vec3::dist(d, [-0.5, 0.866, 0.0]) < 0.02, "{}: {d:?}", end.at);
        let w = match target {
            routing_ui::RouteRef::Wire(wi) => &an.wiring[*wi],
            _ => continue,
        };
        let at = if w.from == end.at { w.door.0 } else { w.door.1 }.unwrap();
        let e = &prj.layout.enclosures[0];
        assert!((vec3::dist(*tip, [at[0], e.height - at[1], at[2]]) - scene3d::wire_end(&prj, &an.ends, &end.at, &end.to, &end.cross_section).inserted()).abs() < 0.1, "{}", end.at);
        // Seen from the front, clicked in its middle: only with its wire selected.
        let on_screen = |v: [f32; 3]| Some(p(v[0], -v[1]));
        let middle = p((tip[0] + back[0]) / 2.0, -(tip[1] + back[1]) / 2.0);
        ui.deselect();
        assert_eq!(ui.ferrule_near(&an, &s.ferrules, on_screen, middle), None);
        ui.select_wire(w.key());
        assert_eq!(ui.ferrule_near(&an, &s.ferrules, on_screen, middle).as_ref(), Some(end));
    }
}

#[test]
fn a_wire_put_at_the_bottom_lies_under_the_others_in_its_duct() {
    // The wires through the middle of the duct of the demo most of them run in, by their
    // height: on its floor, row on row; one put to the bottom under all others.
    let mut prj = openecraft_core::sample::demo_project();
    prj.layout.routing.fill_from_floor = true;
    let ei = prj.layout.enclosures.iter().position(|e| e.name.ends_with("+CAB1")).unwrap();
    let ducts: Vec<PanelItem> = prj.layout.enclosures[ei].items.iter().filter(|i| i.kind == ItemKind::Duct && i.face == Face::Plate).cloned().collect();
    let mut ui = PanelUi { enclosure: ei, show_wires: true, ..Default::default() };
    let ctx = egui::Context::default();
    let mut heights = |prj: &Project, duct: &PanelItem| -> Vec<(String, f32, f32)> {
        let an = Analysis::build(prj);
        let shown = ui.shown_3d(prj, ei);
        let scene = ui.scene_3d(&ctx, prj, &an, ei, &shown);
        // (The view has its y upwards.)
        let e = &prj.layout.enclosures[ei];
        let (b0, b1) = panel::item_box(e, duct);
        let (lo, hi) = ([b0[0], e.height - b1[1]], [b1[0], e.height - b0[1]]);
        let k = usize::from(duct.h > duct.w);
        let at = (lo[k] + hi[k]) / 2.0;
        let mut list = Vec::new();
        for (path, radius, t) in scene.tube_paths.iter().map(|p| (&p.0, p.1, &p.2)) {
            let routing_ui::RouteRef::Wire(wi) = t else { continue };
            for s in path.windows(2).filter(|s| (s[0][k] - at) * (s[1][k] - at) < 0.0) {
                let q = |j: usize| s[0][j] + (s[1][j] - s[0][j]) * (at - s[0][k]) / (s[1][k] - s[0][k]);
                if q(1 - k) > lo[1 - k] && q(1 - k) < hi[1 - k] && q(2) > b0[2] && q(2) < b1[2] {
                    list.push((openecraft_core::routing3d::wire_key(&an.wiring[*wi]), q(2), radius));
                }
            }
        }
        list.sort_by(|a, b| a.1.total_cmp(&b.1));
        list
    };
    let (duct, before) = ducts.iter().map(|d| (d, heights(&prj, d))).max_by_key(|(_, l)| l.len()).unwrap();
    assert!(before.len() > 3, "{before:?}");
    // (The bottom of the duct is 2 mm thick.)
    assert!(before[0].1 - before[0].2 < PLATE_Z + 2.0 + 1.0, "{before:?}");
    let key = before[before.len() - 1].0.clone();
    let an = Analysis::build(&prj);
    openecraft_core::routing3d::manual::stack(&mut prj, &an.routing, &key, &openecraft_core::routing3d::manual::Place::Bottom).unwrap();
    let after = heights(&prj, duct);
    assert_eq!(after[0].0, key, "{before:?} {after:?}");
    assert!(after.iter().skip(1).all(|o| o.1 >= after[0].1 + after[0].2 + o.2 - 0.3), "{after:?}");
}

#[test]
fn the_cores_of_a_stripped_cable_are_drawn_in_their_colours() {
    let mut prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let e = prj.layout.enclosures[0].id;
    let mark = openecraft_core::model::routing3d::ControlPoint { enclosure: e, at: [115.0, 712.5, 37.5], on: None, ..Default::default() };
    openecraft_core::routing3d::manual::strip(&mut prj, &an.routing, "-W1", 0, Some(mark)).unwrap();
    let an = Analysis::build(&prj);
    let ui = PanelUi { show_wires: true, ..Default::default() };
    let lines = ui.routing_lines_3d(&prj, &an, &[0], &|_, q| q, None, None);
    // As the cable names them, though its connections are all set to BK.
    let color = |name: &str| super::wire_look(super::WireColors::of(&prj), name, false, false, false);
    for core in ["BN", "BK", "GY", "GNYE"] {
        let i = an.routing.items.iter().find(|i| i.core.as_ref().is_some_and(|c| c.core == core)).unwrap();
        let line = lines.iter().find(|l| matches!(&l.target, routing_ui::RouteRef::Item(k) if *k == i.key)).unwrap();
        assert_eq!((line.color, line.stripe), (color(core).0, color(core).1), "{core}");
        assert!(line.color != color("").0, "{core}");
    }
}

/// The cores that part at the device of a cable that is not stripped.
#[test]
fn the_cores_of_a_cable_that_fan_out_are_drawn_in_their_colours() {
    let prj = openecraft_core::sample::demo_project();
    let an = Analysis::build(&prj);
    let ui = PanelUi { show_wires: true, ..Default::default() };
    let lines = ui.routing_lines_3d(&prj, &an, &[0], &|_, q| q, None, None);
    let fan: Vec<_> = lines.iter().filter(|l| l.as_is && matches!(&l.target, routing_ui::RouteRef::Item(k) if k == "-W1")).collect();
    let color = |name: &str| super::wire_look(super::WireColors::of(&prj), name, false, false, false);
    for core in ["BN", "BK", "GY", "GNYE"] {
        assert_eq!(fan.iter().filter(|l| (l.color, l.stripe) == (color(core).0, color(core).1)).count(), 1, "{core}");
    }
}

/// #1536: black lines only on the white sheet, never on the dark canvas around it.
#[test]
fn the_views_of_the_layout_draw_nothing_dark_on_the_canvas_of_the_dark_theme() {
    assert!(!crate::env::dark_sheets(), "white sheets are the default");
    let mut prj = Project::default();
    prj.layout.enclosures.push(panel::Enclosure::default());
    let room = bld::add_room(&mut prj, "+ROOM1", None).unwrap();
    let q = panel::site_poses(&prj)[room].apply([1500.0, 0.0, 1500.0]);
    openecraft_core::installation::place(&mut prj, room, "GEN.LAMP-CEILING-LED", [q[0], q[2]]).unwrap();
    let cabinet = prj.layout.enclosures.iter().position(|e| !e.is_room()).unwrap();
    let an = Analysis::default();
    let mut draw = |what: &str, view: &mut dyn FnMut(&mut egui::Ui, &mut Project)| {
        let ctx = egui::Context::default();
        ctx.set_theme(egui::Theme::Dark);
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| view(ui, &mut prj));
            out.textures_delta.clear();
            shapes = out.shapes.into_iter().map(|s| s.shape).collect::<Vec<_>>();
        }
        assert!(shapes.len() > 1, "{what}");
        assert_eq!(crate::raster::dark_inks(&shapes), Vec::<String>::new(), "{what}");
    };
    for face in [Face::Plate, Face::Door, Face::Left] {
        let mut front = PanelUi { view: View::Front, face, show_heat: true, ..Default::default() };
        draw(&format!("panel layout {face:?}"), &mut |ui, prj| front.front_view(ui, &mut openecraft_core::engine::CopyOnWrite::direct(prj), cabinet, &an, &PartsDb::default()));
    }
    let mut plan = PanelUi { view: View::Plan, ..Default::default() };
    draw("floor plan", &mut |ui, prj| plan.plan_view(ui, &mut openecraft_core::engine::CopyOnWrite::direct(prj), room));
    draw("installation in the site plan", &mut |ui, prj| site_plan::paint_installation(ui, ui.max_rect(), prj, &site_plan::SitePlan::default(), &[], None));
}
