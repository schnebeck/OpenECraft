use super::*;
use crate::ref_drawing::{load, RefLayer};
use crate::symbols::Anchor;

/// An architect's floor plan, 10 m wide: walls, furniture (off) and a room name.
fn plan() -> String {
    let pairs = "0 SECTION|2 HEADER|9 $INSUNITS|70 4|0 ENDSEC|0 SECTION|2 TABLES|0 TABLE|2 LAYER|0 LAYER|2 WALLS|70 0|62 1|\
                 0 LAYER|2 FURNITURE|70 0|62 -3|0 ENDTAB|0 ENDSEC|0 SECTION|2 ENTITIES|0 LINE|8 WALLS|10 0|20 0|11 10000|21 0|\
                 0 LINE|8 WALLS|10 10000|20 0|11 10000|21 6000|0 CIRCLE|8 FURNITURE|10 5000|20 3000|40 500|\
                 0 TEXT|8 WALLS|10 1000|20 1000|40 250|1 Kitchen|0 ENDSEC|0 EOF";
    pairs.split('|').flat_map(|x| x.trim().splitn(2, ' ').map(str::to_string).collect::<Vec<_>>()).collect::<Vec<_>>().join("\n") + "\n"
}

/// Records what is drawn; `view` is the part of the page that can be seen.
#[derive(Default)]
struct Rec {
    lines: Vec<(P, P)>,
    circles: Vec<(P, f32)>,
    texts: Vec<(P, String, f32)>,
    layers: Vec<Option<String>>,
    details: Vec<Option<f32>>,
    view: Option<(R, f32)>,
}

impl Draw for Rec {
    fn view(&self) -> Option<(R, f32)> {
        self.view
    }
    fn line(&mut self, a: P, b: P, _: f32, _: Ink, _: bool) {
        self.lines.push((a, b));
    }
    fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
    fn circle(&mut self, c: P, r: f32, _: f32, _: Ink, _: bool) {
        self.circles.push((c, r));
    }
    fn text(&mut self, pos: P, text: &str, size: f32, _: Anchor, _: VAnchor, _: Ink) {
        self.texts.push((pos, text.to_string(), size));
    }
    fn layer(&mut self, name: Option<&str>) {
        self.layers.push(name.map(String::from));
    }
    fn detail(&mut self, size: Option<f32>) {
        self.details.push(size);
    }
}

fn reference() -> RefDrawing {
    let mut r = RefDrawing { name: "Architect".into(), at: p(50.0, 250.0), scale: 50.0, ..Default::default() };
    load(&mut r, "plan.dxf", &plan()).unwrap();
    r
}

fn near(a: P, b: P) -> bool {
    (a.x - b.x).abs() < 1e-2 && (a.y - b.y).abs() < 1e-2
}

#[test]
fn the_visible_layers_are_drawn_where_the_placement_puts_them() {
    let r = reference();
    let mut d = Rec::default();
    draw(&mut d, &r, &Affine::of(&r), false);
    assert_eq!(d.lines.len(), 2);
    assert!(near(d.lines[0].0, p(50.0, 250.0)) && near(d.lines[0].1, p(250.0, 250.0)), "{:?}", d.lines[0]);
    assert!(d.circles.is_empty(), "the furniture layer is off");
    assert_eq!(d.texts.len(), 1);
    assert!((d.texts[0].2 - 5.0).abs() < 1e-3, "250 mm high at 1:50: {:?}", d.texts[0]);
    assert_eq!(d.layers.first().cloned().flatten().as_deref(), Some("Architect$WALLS"));
    assert_eq!(d.layers.last(), Some(&None), "the layer is reset at the end");
}

#[test]
fn hidden_and_unprinted_layers_are_left_out() {
    let mut r = reference();
    r.layers = vec![RefLayer { name: "walls".into(), visible: true, print: false, color: None }, RefLayer { name: "FURNITURE".into(), ..Default::default() }];
    let mut screen = Rec::default();
    draw(&mut screen, &r, &Affine::of(&r), false);
    assert_eq!((screen.lines.len(), screen.circles.len()), (2, 1));
    assert!((screen.circles[0].1 - 10.0).abs() < 1e-3, "500 mm at 1:50");
    let mut print = Rec::default();
    draw(&mut print, &r, &Affine::of(&r), true);
    assert_eq!((print.lines.len(), print.circles.len(), print.texts.len()), (0, 1, 0));
}

#[test]
fn on_screen_what_lies_outside_the_view_or_is_too_small_is_left_out() {
    let r = reference();
    // The bottom wall runs from (50, 250) to (250, 250), the right one up from (250, 250).
    let mut d = Rec { view: Some((R::from_points(p(0.0, 240.0), p(100.0, 260.0)), 4.0)), ..Default::default() };
    draw(&mut d, &r, &Affine::of(&r), false);
    assert_eq!(d.lines.len(), 1, "only the bottom wall reaches into the view");
    let mut far = Rec { view: Some((R::from_points(p(0.0, 0.0), p(500.0, 500.0)), 0.001)), ..Default::default() };
    draw(&mut far, &r, &Affine::of(&r), false);
    assert!(far.lines.is_empty(), "below half a pixel");
}

#[test]
fn affine_maps_compose_and_invert() {
    let r = RefDrawing { at: p(10.0, 20.0), scale: 100.0, angle: 90.0, ..Default::default() };
    let m = Affine::of(&r);
    assert!(near(m.apply(p(1000.0, 0.0)), r.place(p(1000.0, 0.0))));
    assert!((m.factor() - 0.01).abs() < 1e-6 && (m.angle() - 90.0).abs() < 1e-3);
    let outer = Affine::scaled(0.5, p(3.0, 4.0));
    let q = m.then(&outer).apply(p(200.0, 300.0));
    let expected = r.place(p(200.0, 300.0));
    assert!(near(q, p(3.0 + expected.x * 0.5, 4.0 + expected.y * 0.5)));
    let back = m.inverse().unwrap();
    assert!(near(back.apply(m.apply(p(123.0, -45.0))), p(123.0, -45.0)));
    assert!(Affine::scaled(0.0, p(0.0, 0.0)).inverse().is_none());
}

#[test]
fn colours_are_faded_towards_the_paper() {
    assert_eq!(faded([0, 0, 0], 50), [128, 128, 128]);
    assert_eq!(faded([255, 0, 0], 0), [255, 0, 0]);
    assert_eq!(faded([10, 20, 30], 100), [255, 255, 255]);
}

#[test]
fn a_level_drawing_moves_and_turns_with_its_building() {
    use crate::model::panel::{Building, Level};
    let mut prj = crate::model::Project::default();
    let mut b = Building { levels: vec![Level { id: 9, name: "GF".into(), ..Default::default() }], ..Default::default() };
    (b.site.x, b.site.z, b.site.angle) = (1000.0, 2000.0, 90.0);
    prj.layout.buildings.push(b);
    let m = building_to_plant(&prj, 9);
    let pose = crate::panel::buildings::building_pose(&prj.layout.buildings[0]);
    for q in [p(0.0, 0.0), p(500.0, 0.0), p(0.0, 300.0)] {
        let v = pose.apply([q.x, 0.0, q.y]);
        assert!(near(m.apply(q), p(v[0], v[2])), "{q:?}");
    }
    assert_eq!(building_to_plant(&prj, 8), Affine::scaled(1.0, p(0.0, 0.0)), "no such level: as it is");
}

#[test]
fn each_item_tells_its_size_on_the_page() {
    let r = reference();
    let mut d = Rec::default();
    draw(&mut d, &r, &Affine::of(&r), false);
    // The two walls (10 m and 6 m) and the 250 mm text at 1:50, then the end of the drawing.
    let sizes: Vec<f32> = d.details.iter().flatten().copied().collect();
    assert_eq!(sizes.len(), 3, "{:?}", d.details);
    assert!((sizes[0] - 200.0).abs() < 1e-2 && (sizes[1] - 120.0).abs() < 1e-2, "{sizes:?}");
    assert_eq!(d.details.last(), Some(&None));
}
