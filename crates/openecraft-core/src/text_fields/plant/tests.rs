use super::*;
use crate::analysis::Analysis;
use crate::field::{Node, Outline, Place, Segment};
use crate::model::Project;
use crate::render::{Draw, Ink, TextStyle, VAnchor};
use crate::symbols::Anchor;

const SCALE: f32 = 10.0;

/// A plant layout: an outline, a segment between two nodes, a place and a place whose tag is empty.
fn plant() -> (Project, Plan) {
    let mut prj = Project::default();
    let f = &mut prj.field;
    f.nodes = vec![Node { id: 1, name: "A".into(), x: 0.0, y: 0.0, z: 0.0 }, Node { id: 2, name: "B".into(), x: 12.0, y: 0.0, z: 0.0 }];
    f.segments.push(Segment { id: 3, name: "T1 WWWW".into(), a: 1, b: 2, ..Default::default() });
    f.outlines.push(Outline { id: 4, name: "Machine hall".into(), points: vec![[-2.0, -6.0], [20.0, -6.0], [20.0, 8.0]], ..Default::default() });
    f.places.push(Place { tag: "+CAB1".into(), node: 1, ..Default::default() });
    f.places.push(Place { tag: String::new(), node: 2, ..Default::default() });
    let plan = Analysis::build(&prj).field;
    (prj, plan)
}

/// `q` lies in the quadrilateral `c` (either way round), `tol` outside counting as in.
fn in_frame(c: &[P; 4], q: P, tol: f32) -> bool {
    let side = |i: usize| {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / a.dist(b).max(1e-6)
    };
    (0..4).all(|i| side(i) >= -tol) || (0..4).all(|i| side(i) <= tol)
}

/// The corners of every text the plant layout draws, as the renderer measures them.
fn drawn(prj: &Project, plan: &Plan) -> Vec<(String, [P; 4])> {
    #[derive(Default)]
    struct Texts(Vec<(String, [P; 4])>);
    impl Draw for Texts {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
            self.styled_text(pos, text, &TextStyle::plain(size, h, v), ink);
        }
        fn styled_text(&mut self, pos: P, shown: &str, style: &TextStyle, _: Ink) {
            if !shown.trim().is_empty() {
                self.0.push((shown.to_string(), readability::text_corners(pos, shown, style)));
            }
        }
    }
    let mut t = Texts::default();
    draw::draw(&mut t, prj, plan, P::default(), SCALE, None);
    t.0
}

#[test]
fn every_name_of_the_plant_layout_has_a_frame_that_encloses_it_upright_and_turned() {
    let (mut prj, plan) = plant();
    for angle in [0.0, 90.0] {
        for k in fields(&prj.field, &plan, SCALE).iter().map(|f| f.owner) {
            set_format(&mut prj.field, k, &Format { angle: Some(angle), bold: Some(true), italic: Some(angle > 0.0), ..Format::default() }, SCALE);
        }
        let fields = fields(&prj.field, &plan, SCALE);
        assert_eq!(fields.len(), 4, "outline, segment and two places");
        assert_eq!(fields.iter().filter(|f| f.empty).count(), 1, "the empty tag keeps a frame to be picked");
        let drawn = drawn(&prj, &plan);
        assert_eq!(drawn.len(), 3);
        for (text, corners) in drawn {
            let f = fields.iter().find(|f| f.text == text).expect("a frame");
            assert!(corners.iter().all(|q| in_frame(&f.corners, *q, 0.01)), "{angle}°: {text:?} sticks out of {:?}", f.corners);
        }
    }
}

#[test]
fn a_name_is_moved_sized_turned_and_reset_and_an_untouched_one_is_not_written() {
    let (mut prj, plan) = plant();
    let seg = TextOf::Segment(3).key();
    assert_eq!(TextOf::from_key(seg), TextOf::Segment(3));
    assert_eq!(TextOf::from_key(TextOf::Place(1).key()), TextOf::Place(1));
    let before = fields(&prj.field, &plan, SCALE).into_iter().find(|f| f.owner == seg).unwrap();
    assert_eq!(format_of(&prj.field, &plan, seg, SCALE).size, Some(draw::usual_size(SCALE) * 0.8));
    // Moved by 1 m and given a height of 4 mm at 10 units a metre: 0.4 m of the plant.
    let from = origin(&prj.field, seg, SCALE);
    assert!(place(&mut prj.field, seg, from + p(10.0, 0.0), SCALE));
    assert!(set_format(&mut prj.field, seg, &Format { size: Some(4.0), angle: Some(-370.0), ..Format::default() }, SCALE));
    let t = &prj.field.segments[0].text;
    assert_eq!((t.offset, t.size, t.angle), (Some([1.0, 0.0]), 0.4, -10.0));
    let after = fields(&prj.field, &plan, SCALE).into_iter().find(|f| f.owner == seg).unwrap();
    assert!((after.bounds.center().x - before.bounds.center().x - 10.0).abs() < 1.0);
    // Drawn at another scale it keeps its height in metres.
    assert_eq!(format_of(&prj.field, &plan, seg, 20.0).size, Some(8.0));
    assert_eq!(owner_point(&prj.field, seg, SCALE), Some(p(60.0, 0.0)));
    assert!(reset(&mut prj.field, seg) && prj.field.segments[0].text.is_auto());
    let json = serde_json::to_string(&prj.field).unwrap();
    assert!(!json.contains("\"text\""), "{json}");
}
