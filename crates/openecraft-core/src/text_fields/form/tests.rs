use super::*;
use crate::geom::p;
use crate::render::{Draw, Ink};
use crate::symbols::Anchor;

fn text(pos: P, text: &str, anchor: Anchor, angle: f32, bold: bool, italic: bool) -> FormItem {
    FormItem::Text { pos, text: text.into(), size: 3.0, anchor, label: false, max_width: 0.0, width_factor: 1.0, bold, italic, angle, color: None, show: Default::default() }
}

/// `q` lies in the quadrilateral `c` (either way round), `tol` mm outside counting as in.
fn in_frame(c: &[P; 4], q: P, tol: f32) -> bool {
    let side = |i: usize| {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / a.dist(b).max(1e-6)
    };
    (0..4).all(|i| side(i) >= -tol) || (0..4).all(|i| side(i) <= tol)
}

#[test]
fn every_text_of_a_title_block_has_a_frame_that_encloses_it_upright_and_turned() {
    #[derive(Default)]
    struct Texts(Vec<[P; 4]>);
    impl Draw for Texts {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
            self.styled_text(pos, text, &TextStyle::plain(size, h, v), ink);
        }
        fn styled_text(&mut self, pos: P, shown: &str, style: &TextStyle, _: Ink) {
            self.0.push(readability::text_corners(pos, shown, style));
        }
    }
    let value = |t: &str| t.replace("{page}", "12 of 40 WW");
    for angle in [0.0, 90.0] {
        let items = vec![
            FormItem::Line { a: p(0.0, 0.0), b: p(10.0, 0.0), width: 0.35, color: None, dashed: false, show: Default::default() },
            text(p(5.0, 5.0), "Drawn by", Anchor::Left, angle, false, false),
            text(p(40.0, 5.0), "Page {page}\nsecond line", Anchor::Center, angle, true, true),
            text(p(80.0, 5.0), "WWWWWWWWWW", Anchor::Right, angle, true, false),
            text(p(90.0, 5.0), "{empty}", Anchor::Left, angle, false, false),
        ];
        let fields = fields(&items, &|t: &str| value(t).replace("{empty}", ""));
        assert_eq!(fields.iter().map(|f| f.owner).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
        assert!(fields[3].empty, "a field with nothing to show keeps a frame to be picked");
        for f in &fields[..3] {
            let mut t = Texts::default();
            let ctx = forms::Context { logo: None, page_type: None, value: &value };
            forms::draw_items(&mut t, std::slice::from_ref(&items[f.owner as usize]), P::default(), 1.0, &ctx);
            assert!(!t.0.is_empty());
            for c in t.0 {
                assert!(c.iter().all(|q| in_frame(&f.corners, *q, 0.01)), "{angle}°: {} sticks out of {:?}: {c:?}", f.name, f.corners);
            }
        }
    }
}

#[test]
fn the_format_of_a_title_block_text_is_kept_in_the_element() {
    let mut it = text(p(5.0, 5.0), "Drawn by", Anchor::Left, 0.0, false, false);
    assert_eq!(format_of(&it), Format { size: Some(3.0), bold: Some(false), italic: Some(false), anchor: Some(Anchor::Left), angle: Some(0.0), ..Format::default() });
    set_format(&mut it, &Format { bold: Some(true), anchor: Some(Anchor::Center), angle: Some(-270.0), ..Format::default() });
    place(&mut it, p(7.0, 8.0));
    assert!(matches!(it, FormItem::Text { bold: true, anchor: Anchor::Center, angle: 90.0, size: 3.0, .. }));
    assert_eq!(origin(&it), p(7.0, 8.0));
}
