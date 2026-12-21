use super::*;
use crate::model::panel::SitePlace;

/// A room 5 m × 4 m with an inner wall, a cabinet +CAB1 standing in it and a device -M1 on
/// its floor; at 10 mm a pixel.
fn room() -> (Project, usize) {
    let mut prj = Project::default();
    let room = panel::new_room(&mut prj, "+R1", 5000.0, 4000.0, 2800.0);
    prj.layout.enclosures.push(room);
    panel::add_inner_wall(&mut prj, 0, [2500.0, 0.0], [2500.0, 2000.0], 100.0).unwrap();
    let cab = Enclosure { id: prj.new_id().max(2), name: "+CAB1".into(), width: 800.0, depth: 400.0, height: 2000.0, ..Default::default() };
    prj.layout.enclosures.push(cab);
    panel::set_room(&mut prj, 1, Some(0), Some(SitePlace { x: 1000.0, z: 3000.0, angle: 0.0 })).unwrap();
    let it = PanelItem { id: 77, kind: ItemKind::Device, tag: "-M1".into(), x: 3500.0, y: 2500.0, w: 600.0, h: 400.0, d: 500.0, face: Face::Bottom, ..Default::default() };
    prj.layout.enclosures[0].items.push(it);
    (prj, 0)
}

const PX: f32 = 10.0;

#[test]
fn the_floor_plan_has_a_text_for_each_wall_inner_wall_cabinet_and_floor_item() {
    let (prj, ei) = room();
    let t = texts(&prj, ei, PX);
    let kinds: Vec<RoomTextOf> = t.iter().map(|t| t.of).collect();
    assert_eq!(kinds.iter().filter(|k| matches!(k, RoomTextOf::Wall(_))).count(), 4);
    assert!(kinds.iter().any(|k| matches!(k, RoomTextOf::Inner(_))));
    assert!(t.iter().any(|t| t.of == RoomTextOf::Cabinet(prj.layout.enclosures[1].id) && t.text == "+CAB1"));
    let m = t.iter().find(|t| t.of == RoomTextOf::Item(77)).unwrap();
    assert_eq!(m.text, "-M1");
    // As high on the screen at every zoom as the screen font of the floor plan: 11 px.
    assert!((m.style.size / PX / CAP - 11.0).abs() < 1e-4);
    for t in &t {
        assert_eq!(of_key(key(t.of)), t.of);
    }
    assert_eq!(fields(&prj, ei, PX).len(), t.len());
}

#[test]
fn a_text_moved_turned_and_sized_keeps_it_at_every_zoom_and_reset_forgets_it() {
    let (mut prj, ei) = room();
    let k = key(RoomTextOf::Item(77));
    let before = texts(&prj, ei, PX).into_iter().find(|t| t.of == RoomTextOf::Item(77)).unwrap();
    let e = &mut prj.layout.enclosures[ei];
    let from = origin(e, k);
    assert!(place(e, k, from + p(200.0, -100.0)));
    assert!(set_format(e, k, &Format { size: Some(150.0), angle: Some(450.0), bold: Some(true), ..Format::default() }));
    assert_eq!(e.plan_texts.len(), 1);
    for px in [PX, 3.0] {
        let t = texts(&prj, ei, px).into_iter().find(|t| t.of == RoomTextOf::Item(77)).unwrap();
        assert_eq!((t.pos, t.style.size, t.style.angle, t.style.bold), (before.auto + p(200.0, -100.0), 150.0, 90.0, true));
    }
    let f = fields(&prj, ei, PX).into_iter().find(|f| f.owner == k).unwrap();
    assert!(f.corners.iter().all(|q| q.dist(before.auto + p(200.0, -100.0)) < 1000.0));
    assert_eq!(format_of(&prj, ei, k, PX).size, Some(150.0));
    assert!(owner_point(&prj, ei, k).is_some());
    let e = &mut prj.layout.enclosures[ei];
    assert!(reset(e, k));
    assert!(e.plan_texts.is_empty(), "a text back where the floor plan puts it is not kept");
}
