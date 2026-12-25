use super::*;
use super::super::PartsDb;
use egui::{pos2, vec2, PointerButton};
use openecraft_core::panel::EnclosureExt;
use openecraft_core::sample::demo_project;

/// The panel layout of the demo with its front or its 3D view run frame by frame.
struct Bench {
    ctx: egui::Context,
    ui: PanelUi,
    prj: Project,
    an: Analysis,
    time: f64,
}

const SIZE: egui::Vec2 = vec2(900.0, 1000.0);

impl Bench {
    fn new(view: View) -> Self {
        let prj = demo_project();
        let an = Analysis::build(&prj);
        let ui = PanelUi { offset: vec2(20.0, 20.0), zoom: 1.0, fit_pending: false, show_wires: true, view, ..Default::default() };
        let mut b = Bench { ctx: egui::Context::default(), ui, prj, an, time: 0.0 };
        b.frame(vec![]);
        b
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        self.time += 0.5;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), time: Some(self.time), events, ..Default::default() };
        let (ui, prj, an) = (&mut self.ui, &mut self.prj, &self.an);
        let mut out = self.ctx.run_ui(input, |ui_| {
            let mut prj = CopyOnWrite::direct(prj);
            match ui.view {
                View::ThreeD => ui.view_3d(ui_, &mut prj, 0, an),
                _ => ui.front_view(ui_, &mut prj, 0, an, &PartsDb::default()),
            }
        });
        out.textures_delta.clear();
    }

    /// Routes again what was changed.
    fn route(&mut self) {
        self.an = Analysis::build(&self.prj);
        self.frame(vec![]);
    }

    fn click(&mut self, at: Pos2) {
        let button = |pressed| egui::Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.route();
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        self.frame(vec![egui::Event::PointerMoved(from)]);
        self.frame(vec![button(from, true)]);
        self.frame(vec![egui::Event::PointerMoved(from + (to - from) * 0.5)]);
        self.frame(vec![egui::Event::PointerMoved(to)]);
        self.frame(vec![button(to, false)]);
        self.route();
    }

    fn key(&mut self, key: Key, shift: bool) {
        let modifiers = egui::Modifiers { shift, ..Default::default() };
        self.frame(vec![egui::Event::ModifiersChanged(modifiers), egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
        self.frame(vec![egui::Event::ModifiersChanged(Default::default()), egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers }]);
        self.route();
    }

    /// Where the point `x`, `y` of the plate is drawn in the front view.
    fn plate(&self, x: f32, y: f32) -> Pos2 {
        let fm = self.prj.layout.enclosures[0].face_offset(Face::Plate);
        pos2(x + fm.x + 20.0, y + fm.y + 20.0)
    }

    fn points(&self, key: &str) -> Vec<ControlPoint> {
        manual::control(&self.prj.layout, key).map_or(Vec::new(), |c| c.points.clone())
    }
}

const CABLE: &str = "-W1";
const LEAD: &str = "-K1:2|-X1:1";
const OTHER: &str = "-K1:4|-X1:2";

#[test]
fn a_route_is_laid_click_by_click_on_the_plate() {
    let mut b = Bench::new(View::Front);
    b.ui.select_key(&b.an, LEAD);
    b.ui.choose_tool(Tool::RouteByHand);
    b.click(b.plate(140.0, 460.0));
    assert_eq!(b.points(LEAD).len(), 1);
    // Near the ray along x of the last point: caught by it.
    b.click(b.plate(302.0, 465.0));
    let p = b.points(LEAD);
    assert_eq!((p.len(), p[1].at), (2, [303.0, 461.0, 0.0]));
    b.click(b.plate(300.0, 560.0));
    assert_eq!(b.points(LEAD).len(), 3);
    let it = b.an.routing.item(LEAD).unwrap();
    assert!(it.controls.len() == 3 && it.automatic.is_empty() && it.missed.is_empty(), "{:?}", it.control_error);
    // The arrow keys move the last one, with Shift farther; Backspace takes it back.
    let from = b.points(LEAD)[2].at;
    b.key(Key::ArrowRight, false);
    b.key(Key::ArrowDown, true);
    assert_eq!(b.points(LEAD)[2].at, [from[0] + 2.0, from[1] + 10.0, 0.0]);
    b.key(Key::Backspace, false);
    assert_eq!((b.points(LEAD).len(), b.ui.hand.marker), (2, Some(1)));
    // The next stretch slanted.
    b.ui.slant_route();
    b.click(b.plate(400.0, 560.0));
    let p = b.points(LEAD);
    assert!(p[2].slant && !p[1].slant, "{p:?}");
    b.key(Key::Enter, false);
    assert_eq!(b.ui.tool, Tool::Select);
    // Automatic again.
    b.ui.route_automatically();
    b.frame(vec![]);
    assert!(b.prj.layout.controls.is_empty());
}

#[test]
fn a_route_is_laid_from_its_end_too() {
    let mut b = Bench::new(View::Front);
    b.ui.select_key(&b.an, LEAD);
    b.ui.choose_tool(Tool::RouteByHand);
    // -X1 is its end: the point nearer to it is the last one of the route.
    b.click(b.plate(80.0, 570.0));
    b.click(b.plate(300.0, 570.0));
    let p = b.points(LEAD);
    assert_eq!((p[0].at[0], p[1].at[0], b.ui.hand.marker), (301.0, 81.0, Some(0)));
}

#[test]
fn a_control_point_snaps_into_the_slot_of_a_duct_wall() {
    let mut b = Bench::new(View::Front);
    b.ui.select_key(&b.an, LEAD);
    b.ui.choose_tool(Tool::RouteByHand);
    b.click(b.plate(203.0, 482.0));
    let p = b.points(LEAD)[0];
    let Some(Surface::Duct(id, 0)) = p.on else { panic!("{p:?}") };
    let d = b.prj.layout.enclosures[0].item(id).unwrap();
    assert_eq!((d.x, d.y), (40.0, 480.0));
    let (finger, step) = panel::duct_fingers(d.w);
    let in_slot = (p.at[0] % step - finger) / (step - finger);
    assert!((in_slot - 0.5).abs() < 0.01, "in the middle of the slot: {in_slot}");
    // The arrow keys: to the next slot, to the other wall.
    b.key(Key::ArrowRight, false);
    b.key(Key::ArrowDown, false);
    let q = b.points(LEAD)[0];
    assert!((q.at[0] - p.at[0] - step).abs() < 0.01 && q.on == Some(Surface::Duct(id, 1)), "{q:?}");
}

#[test]
fn a_control_point_is_dragged_along_a_ray_and_off_it() {
    let mut b = Bench::new(View::Front);
    b.ui.select_key(&b.an, LEAD);
    b.ui.choose_tool(Tool::RouteByHand);
    b.click(b.plate(300.0, 450.0));
    b.key(Key::Escape, false);
    assert_eq!(b.ui.tool, Tool::Select);
    b.drag(b.plate(300.0, 450.0), b.plate(360.0, 454.0));
    assert_eq!(b.points(LEAD)[0].at, [361.0, 451.0, 0.0]);
    b.drag(b.plate(361.0, 451.0), b.plate(401.0, 331.0));
    assert_eq!(b.points(LEAD)[0].at, [401.0, 331.0, 0.0]);
    // Deleted with the key.
    b.key(Key::Delete, false);
    assert!(b.points(LEAD).is_empty());
}

#[test]
fn a_route_follows_the_one_clicked() {
    let mut b = Bench::new(View::Front);
    b.ui.select_key(&b.an, LEAD);
    b.ui.choose_tool(Tool::RouteByHand);
    for (x, y) in [(140.0, 460.0), (300.0, 460.0), (300.0, 560.0)] {
        b.click(b.plate(x, y));
    }
    b.key(Key::Enter, false);
    b.ui.select_key(&b.an, OTHER);
    b.ui.choose_tool(Tool::FollowRoute);
    b.click(b.plate(230.0, 460.0));
    assert_eq!(b.ui.tool, Tool::Select);
    assert_eq!(b.an.routing.item(OTHER).unwrap().follows.as_deref(), Some(LEAD), "{}", b.ui.status);
    b.ui.select_key(&b.an, OTHER);
    // It has no control points of its own to show.
    assert!(b.ui.control_handles(&b.prj, &b.an).is_empty());
    let far = |b: &Bench| b.an.routing.item(OTHER).unwrap().points.iter().map(|q| q[0]).fold(0.0, f32::max);
    let before = far(&b);
    // The one followed is moved: it goes along.
    b.prj.layout.controls.iter_mut().find(|c| c.key == LEAD).unwrap().points.iter_mut().skip(1).for_each(|p| p.at[0] = 400.0);
    b.route();
    assert!((far(&b) - before - 100.0).abs() < 5.0, "{before} {}", far(&b));
}

#[test]
fn a_route_follows_one_after_the_other_where_they_are_clicked() {
    let (a, b_, key) = ("-T1:M|-K1:A2", "-Q1:21|-K1:14", "-F1:2|-T1:L");
    let mut b = Bench::new(View::Front);
    let id = b.prj.layout.enclosures[0].id;
    let plate = |x: f32, y: f32| ControlPoint { enclosure: id, at: [x, y, 0.0], on: Some(Surface::Face(Face::Plate)), ..Default::default() };
    for (k, points) in [(a, [plate(251.0, 291.0), plate(251.0, 481.0)]), (b_, [plate(331.0, 61.0), plate(331.0, 241.0)])] {
        for (n, p) in points.into_iter().enumerate() {
            manual::insert(&mut b.prj, &b.an.routing, k, n, p).unwrap();
        }
        b.route();
        assert!(b.an.routing.item(k).unwrap().missed.is_empty(), "{k}");
    }
    // As the context menu of the route starts it.
    for (joint, x, y) in [(Joint::From, 251.0, 460.0), (Joint::To, 251.0, 380.0), (Joint::From, 331.0, 220.0), (Joint::To, 331.0, 90.0)] {
        b.ui.select_key(&b.an, key);
        let at = manual::shown_at(&b.prj, &plate(x, y), 0.0).unwrap();
        b.ui.set_tool(Tool::FollowRoute);
        (b.ui.hand.follower, b.ui.hand.place) = (Some(key.to_string()), Some((joint, at)));
        b.click(b.plate(x, y));
        assert_eq!((&b.ui.tool, &b.ui.hand.place), (&Tool::Select, &None), "{}", b.ui.status);
    }
    let it = b.an.routing.item(key).unwrap();
    assert_eq!((it.leaders().collect::<Vec<_>>(), it.control_error.as_ref()), (vec![a, b_], None));
    let near = |p: &ControlPoint, x: f32, y: f32| (p.at[0] - x).abs() < 30.0 && (p.at[1] - y).abs() < 10.0;
    let p = b.points(key);
    assert!(p.len() == 4 && near(&p[0], 251.0, 460.0) && near(&p[1], 251.0, 380.0) && near(&p[2], 331.0, 220.0) && near(&p[3], 331.0, 90.0), "{p:?}");
    assert_eq!(p.iter().map(|p| p.auto).collect::<Vec<_>>(), [false, false, true, false]);
    // Each handle names the one it runs beside from there or up to there.
    b.ui.select_key(&b.an, key);
    let named: Vec<_> = b.ui.control_handles(&b.prj, &b.an).into_iter().map(|h| h.joint.unwrap().0).collect();
    assert_eq!(named, [Joint::From, Joint::To, Joint::From, Joint::To]);
    // Esc leaves the tool and forgets the place.
    b.ui.set_tool(Tool::FollowRoute);
    b.ui.hand.place = Some((Joint::From, [0.0; 3]));
    b.key(Key::Escape, false);
    assert!(b.ui.tool == Tool::Select && b.ui.hand.place.is_none());
}

#[test]
fn the_ribbon_lets_the_automatic_routing_lay_a_stretch() {
    let mut b = Bench::new(View::Front);
    b.ui.select_key(&b.an, LEAD);
    b.ui.choose_tool(Tool::RouteByHand);
    b.click(b.plate(140.0, 460.0));
    // While laying: the next stretches, until it is chosen again.
    b.ui.automatic_stretch();
    b.frame(vec![]);
    assert!(b.ui.stretching() && !b.ui.slanting());
    b.click(b.plate(300.0, 460.0));
    b.ui.automatic_stretch();
    b.frame(vec![]);
    b.click(b.plate(300.0, 560.0));
    b.key(Key::Enter, false);
    assert_eq!(b.points(LEAD).iter().map(|p| p.auto).collect::<Vec<_>>(), [false, true, false]);
    // For the control point selected otherwise.
    b.ui.select_key(&b.an, LEAD);
    let h = b.ui.control_handles(&b.prj, &b.an).remove(2);
    assert!(b.ui.click_marker(Some(&h), &b.prj, &b.an));
    b.ui.automatic_stretch();
    b.frame(vec![]);
    assert_eq!(b.points(LEAD).iter().map(|p| p.auto).collect::<Vec<_>>(), [false, true, true]);
    assert!(b.ui.stretching());
    // The button goes along when the stretch is changed elsewhere, as by undo.
    manual::set_auto(&mut b.prj, &b.an.routing, LEAD, 2, false).unwrap();
    b.frame(vec![]);
    assert!(!b.ui.stretching());
}

#[test]
fn a_route_is_put_under_the_one_clicked() {
    let mut b = Bench::new(View::Front);
    b.ui.select_key(&b.an, LEAD);
    b.ui.choose_tool(Tool::RouteByHand);
    for (x, y) in [(140.0, 460.0), (300.0, 460.0), (300.0, 560.0)] {
        b.click(b.plate(x, y));
    }
    b.key(Key::Enter, false);
    b.ui.select_key(&b.an, OTHER);
    b.ui.choose_tool(Tool::LayUnder);
    b.click(b.plate(230.0, 460.0));
    let c = b.prj.layout.controls.iter().find(|c| c.key == OTHER).unwrap();
    assert_eq!((&b.ui.tool, c.layer, c.points.len(), &c.follow), (&Tool::Select, -1, 0, &None), "{}", b.ui.status);
}

#[test]
fn control_points_are_set_on_surfaces_in_the_3d_view() {
    let mut b = Bench::new(View::ThreeD);
    b.ui.door_open = true;
    for _ in 0..12 {
        b.frame(vec![]);
    }
    b.ui.select_key(&b.an, CABLE);
    b.ui.choose_tool(Tool::RouteByHand);
    assert_eq!(b.ui.view, View::ThreeD);
    b.click(pos2(430.0, 600.0));
    let p = b.points(CABLE);
    assert_eq!(p.len(), 1, "{}", b.ui.status);
    assert!(p[0].on.is_some(), "{p:?}");
    b.click(pos2(560.0, 640.0));
    assert_eq!(b.points(CABLE).len(), 2);
    b.frame(vec![egui::Event::PointerMoved(pos2(500.0, 520.0))]);
    let it = b.an.routing.item(CABLE).unwrap();
    assert!(it.routed() && it.controls.len() == 2, "{:?}", it.control_error);
    // On the grid of the enclosure, whatever pixel was clicked.
    for q in b.points(CABLE) {
        let at = panel::face_point(&b.prj.layout.enclosures[0], Face::Plate, q.at);
        assert_eq!(q.on, Some(Surface::Face(Face::Plate)));
        assert!((0..2).all(|k| (at[k] / 2.0 - (at[k] / 2.0).round()).abs() < 1e-2), "{at:?}");
    }
}

#[test]
fn a_ray_catches_the_pointer_near_it() {
    // Seen straight from the front, one mm a pixel.
    let to_view = |q: V3| q;
    let screen = |v: V3| Some((pos2(v[0], v[1]), 1000.0 - v[2]));
    let through = |_: Option<usize>, _: Option<usize>, q: V3| q;
    let space = |x: f32, y: f32| Space3d { to_view: &to_view, through: &through, door_angle: 0.0, shown: &[], screen: &screen, eye: [x, y, 1000.0], toward: [0.0, 0.0, -1.0] };
    let from = [100.0, 100.0, 20.0];
    assert_eq!(space(203.0, 105.0).caught(from, pos2(203.0, 105.0)), Some((0, [203.0, 100.0, 20.0])));
    assert_eq!(space(96.0, 300.0).caught(from, pos2(96.0, 300.0)), Some((1, [100.0, 300.0, 20.0])));
    assert_eq!(space(200.0, 200.0).caught(from, pos2(200.0, 200.0)), None);
    // At the control point itself none is chosen yet.
    assert_eq!(space(105.0, 100.0).caught(from, pos2(105.0, 100.0)), None);
    assert_eq!((caught_2d(pos2(0.0, 0.0), pos2(50.0, 5.0)), caught_2d(pos2(0.0, 0.0), pos2(3.0, -50.0)), caught_2d(pos2(0.0, 0.0), pos2(40.0, 40.0))), (Some(0), Some(1), None));
}

#[test]
fn a_point_of_the_view_is_found_in_the_turned_enclosure_it_lies_in() {
    let b = Bench::new(View::ThreeD);
    let it = b.an.routing.item(CABLE).unwrap();
    let k = it.enclosures[0];
    let pose = SitePose { at: [3000.0, 0.0, 500.0], angle: std::f32::consts::FRAC_PI_2 };
    let shown = [(k, pose)];
    let (to_view, through, screen) = (|q: V3| q, |_: Option<usize>, _: Option<usize>, q: V3| q, |_: V3| None);
    let space = Space3d { to_view: &to_view, through: &through, door_angle: 0.0, shown: &shown, screen: &screen, eye: [0.0; 3], toward: [0.0, 0.0, -1.0] };
    let (hit, q, door) = space.hit(&b.prj, it, pose.apply([100.0, 200.0, 30.0])).unwrap();
    let at = panel::positions(&b.prj.layout)[k];
    assert!(hit == k && !door);
    assert!(dist(q, [at[0] + 100.0, at[1] + b.prj.layout.enclosures[k].height - 200.0, at[2] + 30.0]) < 0.1, "{q:?}");
    // On the open door it is where it lies there with the door closed.
    let e = &b.prj.layout.enclosures[k];
    let leaf = &panel::doors::leaves(e)[0];
    let open = Space3d { door_angle: 1.8, ..space };
    let on = [400.0, 300.0, e.depth - 20.0];
    let (hit, q, door) = open.hit(&b.prj, it, pose.apply(super::super::door_swing(e, leaf, 1.8, on))).unwrap();
    assert!(hit == k && door);
    assert!(dist(q, [at[0] + on[0], at[1] + e.height - on[1], at[2] + on[2]]) < 0.1, "{q:?}");
    // Nothing of the route is shown: no point.
    assert!(Space3d { shown: &[], ..space }.hit(&b.prj, it, [0.0; 3]).is_none());
}

#[test]
fn the_control_point_selected_is_not_carried_over_to_another_route() {
    let mut b = Bench::new(View::Front);
    b.ui.select_route(&b.an, CABLE);
    b.ui.hand.marker = Some(1);
    b.ui.select_route(&b.an, CABLE);
    assert_eq!(b.ui.hand.marker, Some(1));
    b.ui.select_route(&b.an, "-W2");
    assert_eq!(b.ui.hand.marker, None);
}

#[test]
fn a_tool_that_cannot_lay_a_route_says_so() {
    let mut b = Bench::new(View::Front);
    b.ui.face = Face::Door;
    b.ui.choose_tool(Tool::RouteByHand);
    assert!(b.ui.tool == Tool::Select && b.ui.status.contains("mounting plate"), "{}", b.ui.status);
    b.ui.face = Face::Plate;
    b.ui.choose_tool(Tool::RouteByHand);
    assert!(b.ui.tool == Tool::RouteByHand);
    // Without a route chosen it asks for one, whether it runs to the door or not.
    let asks = b.ui.hand_help(&b.an);
    for door in [true, false] {
        b.ui.select_wire(b.an.wiring.iter().find(|w| (w.door != (None, None)) == door).unwrap().key());
        assert_ne!(b.ui.hand_help(&b.an), asks);
    }
}

/// A wire to a device on the door is laid by hand on the open door as one in the cabinet.
#[test]
fn a_wire_to_the_door_is_laid_on_the_open_door() {
    const DOOR: &str = "-S3:14|-Q1:21";
    let mut b = Bench::new(View::ThreeD);
    b.ui.door_open = true;
    for _ in 0..12 {
        b.frame(vec![]);
    }
    b.ui.select_key(&b.an, DOOR);
    assert_eq!(b.ui.control_key(&b.an).as_deref(), Some(DOOR));
    // Where a point of the door is drawn: a control point there shows it.
    let on = |b: &Bench, x: f32, y: f32| ControlPoint { enclosure: b.prj.layout.enclosures[0].id, at: [x, y, 0.0], on: Some(Surface::Face(Face::Door)), ..Default::default() };
    let drawn = |b: &mut Bench, x: f32, y: f32| {
        let was = b.prj.clone();
        let p = on(b, x, y);
        manual::lay(&mut b.prj, &b.an.routing, DOOR, vec![p], false).unwrap();
        b.route();
        let at = b.ui.handles_3d[0].0;
        b.prj = was;
        b.route();
        at
    };
    let (first, second, to) = (drawn(&mut b, 250.0, 500.0), drawn(&mut b, 100.0, 500.0), drawn(&mut b, 250.0, 620.0));
    b.ui.choose_tool(Tool::RouteByHand);
    b.click(first);
    b.click(second);
    let near = |p: &ControlPoint, x: f32, y: f32| p.on_door() && (p.at[0] - x).abs() < 8.0 && (p.at[1] - y).abs() < 8.0;
    let p = b.points(DOOR);
    assert!(p.len() == 2 && near(&p[0], 250.0, 500.0) && near(&p[1], 100.0, 500.0), "{} {p:?}", b.ui.status);
    let it = b.an.routing.item(DOOR).unwrap();
    assert!(it.controls.len() == 2 && it.control_error.is_none(), "{:?}", it.control_error);
    // Dragged it stays on the door.
    b.key(Key::Enter, false);
    let from = b.ui.handles_3d.iter().find(|h| h.1.index == 0).unwrap().0;
    b.drag(from, to);
    let p = b.points(DOOR);
    assert!(p.len() == 2 && near(&p[0], 250.0, 620.0), "{} {p:?}", b.ui.status);
}
