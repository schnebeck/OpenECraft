use super::*;
use crate::geom::p;
use crate::render::{Draw, Ink};
use crate::symbols::{BlockAlign, PropertyBlock};

/// The corners of every text `prims` draw on `inst`, as the renderer measures them.
fn drawn(prims: &[Prim], inst: &SymbolInst) -> Vec<(usize, String, [P; 4])> {
    #[derive(Default)]
    struct Texts(Vec<(P, String, TextStyle)>);
    impl Draw for Texts {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
            self.styled_text(pos, text, &TextStyle::plain(size, h, v), ink);
        }
        fn styled_text(&mut self, pos: P, shown: &str, style: &TextStyle, _: Ink) {
            self.0.push((pos, shown.to_string(), *style));
        }
    }
    let mut out = Vec::new();
    for (i, prim) in prims.iter().enumerate() {
        let mut t = Texts::default();
        render::draw_prims(&mut t, std::slice::from_ref(prim), inst, Ink::Line);
        out.extend(t.0.into_iter().filter(|(_, s, _)| !s.trim().is_empty()).map(|(pos, s, st)| (i, s.clone(), readability::text_corners(pos, &s, &st))));
    }
    out
}

/// `q` lies in the quadrilateral `c` (either way round), `tol` mm outside counting as in.
fn in_frame(c: &[P; 4], q: P, tol: f32) -> bool {
    let side = |i: usize| {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / a.dist(b).max(1e-6)
    };
    (0..4).all(|i| side(i) >= -tol) || (0..4).all(|i| side(i) <= tol)
}

fn texts(angle: f32) -> Vec<Prim> {
    let turned = (angle != 0.0).then_some(angle);
    vec![
        Prim::Line { a: p(0.0, 0.0), b: p(8.0, 0.0), dashed: false },
        Prim::Text { pos: p(2.0, -4.0), text: "Wide text WWW\nsecond".into(), size: 2.0, anchor: Anchor::Left, angle: turned, color: None },
        Prim::Field { kind: FieldKind::Tag, pos: p(10.0, 0.0), size: 2.5, anchor: Anchor::Center, angle: turned },
        Prim::Field { kind: FieldKind::FunctionText, pos: p(10.0, 6.0), size: 2.2, anchor: Anchor::Right, angle: turned },
        Prim::Field { kind: FieldKind::Label, pos: p(0.0, 8.0), size: 2.2, anchor: Anchor::Left, angle: turned },
        Prim::PropertyBlock(PropertyBlock {
            rows: vec![BlockRow::Field(FieldKind::FunctionText), BlockRow::Property("part.number".into()), BlockRow::Text("free".into())],
            pos: p(-10.0, 0.0),
            step: p(0.0, 3.0),
            size: 2.5,
            anchor: Anchor::Left,
            angle,
            align: BlockAlign::Start,
            color: None,
        }),
    ]
}

fn inst() -> SymbolInst {
    let mut s = SymbolInst { tag: "-K1".into(), function_text: "Motor protection\nsecond line".into(), ..Default::default() };
    s.values.insert_missing("part.number".into(), "ABC-123-WWW".into());
    s
}

#[test]
fn every_text_of_a_symbol_has_a_frame_that_encloses_it_upright_and_turned() {
    for angle in [0.0, 90.0, 30.0] {
        let prims = texts(angle);
        let fields = fields(&prims, &inst());
        assert_eq!(fields.iter().map(|f| f.owner).collect::<Vec<_>>(), vec![1, 2, 3, 4, 5], "the line has no text");
        assert!(fields[3].empty && fields[3].name == tr("Label"), "an empty label keeps a frame to be picked");
        for (i, text, corners) in drawn(&prims, &inst()) {
            let f = fields.iter().find(|f| f.owner == i as u64).expect("a frame");
            assert!(corners.iter().all(|q| in_frame(&f.corners, *q, 0.01)), "{angle}°: {text:?} of {} sticks out of {:?}: {corners:?}", f.name, f.corners);
        }
    }
}

#[test]
fn the_format_of_a_symbol_text_is_its_height_alignment_and_angle_kept_in_the_element() {
    let mut prims = texts(0.0);
    assert_eq!(format_of(&prims[1]), Format { size: Some(2.0), anchor: Some(Anchor::Left), angle: Some(0.0), ..Format::default() });
    assert_eq!(format_of(&prims[0]), Format::default(), "a line has no text");
    // Given 0° a text without an angle stays upright when the symbol turns.
    set_format(&mut prims[1], &Format { size: Some(3.0), angle: Some(0.0), ..Format::default() });
    assert!(matches!(prims[1], Prim::Text { size: 3.0, angle: None, .. }));
    set_format(&mut prims[2], &Format { anchor: Some(Anchor::Right), angle: Some(375.0), ..Format::default() });
    assert!(matches!(prims[2], Prim::Field { anchor: Anchor::Right, angle: Some(15.0), .. }));
    set_format(&mut prims[5], &Format { angle: Some(-90.0), size: Some(0.1), ..Format::default() });
    assert!(matches!(&prims[5], Prim::PropertyBlock(b) if b.angle == -90.0 && b.size == 0.5));
    // The rows of a turned block keep following each other across its text.
    let Prim::PropertyBlock(b) = &prims[5] else { unreachable!() };
    assert!(b.step.dist(p(-3.0, 0.0)) < 1e-4, "rows of text running down follow to the left: {:?}", b.step);
    set_format(&mut prims[5], &Format { angle: Some(0.0), ..Format::default() });
    let Prim::PropertyBlock(b) = &prims[5] else { unreachable!() };
    assert!(b.step.dist(p(0.0, 3.0)) < 1e-4, "upright again, rows below each other: {:?}", b.step);
    place(&mut prims[5], p(1.0, 2.0));
    assert_eq!(origin(&prims[5]), p(1.0, 2.0));
}
