use super::*;

#[derive(Default)]
struct Texts(Vec<(P, String, TextStyle)>);

impl Draw for Texts {
    fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
    fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, _: Ink) {
        self.0.push((pos, text.into(), TextStyle::plain(size, h, v)));
    }
    fn styled_text(&mut self, pos: P, text: &str, style: &TextStyle, _: Ink) {
        self.0.push((pos, text.into(), *style));
    }
}

fn sample() -> (Project, Enclosure) {
    let device = PanelItem { id: 1, kind: ItemKind::Device, tag: "-K1".into(), x: 100.0, y: 100.0, w: 45.0, h: 90.0, ..Default::default() };
    let duct = PanelItem { id: 2, kind: ItemKind::Duct, part: "GEN.DUCT40x60".into(), x: 20.0, y: 20.0, w: 400.0, h: 40.0, ..Default::default() };
    let e = Enclosure { name: "+S1".into(), width: 600.0, height: 600.0, items: vec![device, duct], ..Default::default() };
    (Project::default(), e)
}

fn texts(prj: &Project, e: &Enclosure) -> Vec<(P, String, TextStyle)> {
    let mut d = Texts::default();
    draw_enclosure(&mut d, e, Face::Plate, false, p(0.0, 0.0), 1.0, &BTreeSet::new(), &BTreeSet::new(), prj);
    d.0
}

#[test]
fn a_label_the_user_placed_turned_and_sized_is_drawn_so_and_the_others_as_before() {
    let (prj, mut e) = sample();
    let before = texts(&prj, &e);
    let labels = item_labels(&prj, &e, Face::Plate, false);
    let l = labels.iter().find(|l| l.item == 1).unwrap();
    assert!(l.auto && l.kind == ItemLabelKind::Tag && l.centre == p(122.5, 145.0));
    assert!(labels.iter().any(|l| l.item == 2 && l.kind == ItemLabelKind::Profile));
    let m = e.face_offset(Face::Plate);
    let tag = before.iter().find(|t| t.1 == l.text).unwrap().clone();
    assert_eq!(tag.0, l.centre + m);
    e.items[0].label = ItemLabel { offset: Some(p(0.0, -60.0)), angle: Some(90.0), size: Some(5.0), ..Default::default() };
    let after = texts(&prj, &e);
    let placed = after.iter().find(|t| t.1 == tag.1).unwrap();
    assert_eq!(placed.0, tag.0 + p(0.0, -60.0));
    assert_eq!((placed.2.angle, placed.2.size), (90.0, 5.0));
    // The duct's label stays where it was.
    let duct = |v: &[(P, String, TextStyle)]| v.iter().find(|t| t.1.contains("L = ") || t.1.contains("mm")).map(|t| t.0);
    assert_eq!(duct(&before), duct(&after));
}

#[test]
fn a_label_with_a_box_width_wraps_and_an_untouched_label_is_not_written() {
    let (prj, mut e) = sample();
    assert!(!serde_json::to_string(&e.items[0]).unwrap().contains("label"));
    e.items[0].tag = "-K1 main pump contactor".into();
    e.items[0].label = ItemLabel { width: 20.0, ..Default::default() };
    let labels = item_labels(&prj, &e, Face::Plate, false);
    let l = labels.iter().find(|l| l.item == 1).unwrap();
    assert!(l.lines.len() >= 2, "{:?}", l.lines);
    let c = l.corners();
    // The box width, or the widest line where a word is longer.
    let widest = l.lines.iter().map(|(_, t)| text::drawn_width(t, l.style.size, false)).fold(0.0, f32::max);
    assert!((c[0].dist(c[1]) - 20.0f32.max(widest + l.style.size * 0.4)).abs() < 1e-3);
    assert!(serde_json::to_string(&e.items[0]).unwrap().contains("\"label\""));
}

/// `q` lies in the quadrilateral `c`, `tol` outside counting as in.
fn in_frame(c: &[P; 4], q: P, tol: f32) -> bool {
    let side = |sign: f32| (0..4).all(|i| {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        sign * ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / a.dist(b).max(1e-6) >= -tol
    });
    side(1.0) || side(-1.0)
}

#[test]
fn every_label_frame_encloses_its_drawn_text_upright_and_turned() {
    let (prj, mut e) = sample();
    e.items[0].tag = "-K1 main pump contactor".into();
    let m = e.face_offset(Face::Plate);
    for (angle, width, italic) in [(0.0, 0.0, false), (90.0, 0.0, false), (0.0, 8.0, true), (90.0, 8.0, true)] {
        for it in &mut e.items {
            it.label = ItemLabel { angle: Some(angle), width, offset: Some(p(0.0, 0.0)), text: crate::model::PropText { italic, ..Default::default() }, ..Default::default() };
        }
        let labels = item_labels(&prj, &e, Face::Plate, false);
        for (at, shown, style) in texts(&prj, &e) {
            let c = crate::render::readability::text_corners(at, &shown, &style);
            let framed = labels.iter().any(|l| c.iter().all(|q| in_frame(&l.corners().map(|k| k + m), *q, 0.05)));
            assert!(framed, "{shown:?} at {angle}°, width {width}: {c:?} in none of {:?}", labels.iter().map(|l| l.corners()).collect::<Vec<_>>());
        }
    }
}
