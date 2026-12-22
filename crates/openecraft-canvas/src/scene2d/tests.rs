use super::*;
use egui::epaint::Mesh;
use egui::{RawInput, Rect, ViewportId, ViewportInfo};
use openecraft_core::analysis::Analysis;
use openecraft_core::geom::p;
use openecraft_core::index::Index;
use openecraft_core::model::*;
use openecraft_core::render::{self, Opts};
use openecraft_core::sample::demo_project;
use std::collections::HashSet;

fn screen() -> Opts {
    Opts { screen: true, ..Default::default() }
}

fn record(prj: &Project, page: usize, opts: &Opts, prev: Option<&Scene>) -> Scene {
    let (idx, an) = (Index::build(prj), Analysis::build(prj));
    let mut b = SceneBuilder::default();
    render::draw_page_with_core_labels(&mut b, prj, &idx, &an, page, opts, &[]);
    b.finish(prev)
}

/// Two symbols apart from each other and a wire.
fn sample() -> Project {
    let mut prj = Project::default();
    let pg = &mut prj.pages[0];
    for (i, x) in [60.0, 160.0].into_iter().enumerate() {
        pg.symbols.push(SymbolInst { id: 10 + i as u64, sym: "coil".into(), pos: p(x, 100.0), tag: format!("-K{i}"), ..Default::default() });
    }
    pg.wires.push(Wire { id: 20, a: p(20.0, 40.0), b: p(300.0, 40.0), ..Default::default() });
    prj.fix_next_id();
    prj
}

#[test]
fn inks_round_trip_through_their_codes() {
    for ink in [Ink::Line, Ink::Wire, Ink::Text, Ink::Frame, Ink::FrameText, Ink::Selected, Ink::Highlight, Ink::Ghost, Ink::Pin, Ink::CrossRef, Ink::Error, Ink::Plate, Ink::Fill, Ink::Paper, Ink::Color([0, 0, 0]), Ink::Color([1, 200, 255])] {
        assert_eq!(ink_of(ink_code(ink)), ink);
    }
    assert_eq!(size_of::<Vertex>(), 36);
}

#[test]
fn every_item_is_a_chunk_of_its_own() {
    let s = record(&sample(), 0, &screen(), None);
    let owners: Vec<Owner> = s.chunks.iter().map(|c| c.key.owner).collect();
    for owner in [Owner::Symbol(10), Owner::Symbol(11), Owner::Item(20), Owner::Page] {
        assert!(owners.contains(&owner), "{owner:?} in {owners:?}");
    }
    assert_eq!(s.chunks.iter().map(|c| c.key).collect::<HashSet<_>>().len(), s.chunks.len(), "keys are unique");
    assert_eq!(s.tessellated, s.chunks.len());
    assert!(s.bytes() > 0);
}

#[test]
fn recording_again_tessellates_only_what_changed() {
    let mut prj = sample();
    let a = record(&prj, 0, &screen(), None);
    // The scene holds no view: a pan or a zoom records nothing, and the same page records the same.
    let b = record(&prj, 0, &screen(), Some(&a));
    assert_eq!((b.tessellated, b.diff(&a)), (0, Diff::default()));
    assert!(Arc::ptr_eq(&a.chunks[0].geometry, &b.chunks[0].geometry), "the geometry is kept");
    prj.pages[0].symbols[1].pos = p(180.0, 120.0);
    let c = record(&prj, 0, &screen(), Some(&b));
    assert_eq!(c.diff(&b), Diff { changed: vec![Key { owner: Owner::Symbol(11), n: 0 }], removed: vec![] });
    assert_eq!(c.tessellated, 1);
    prj.pages[0].symbols.remove(0);
    let d = record(&prj, 0, &screen(), Some(&c));
    assert_eq!(d.diff(&c).removed, [Key { owner: Owner::Symbol(10), n: 0 }]);
}

#[test]
fn empty_runs_of_the_page_do_not_move_the_keys_after_them() {
    let def = Project::default().symbol("coil").expect("a built-in symbol");
    let record = |ids: &[u64], prev: Option<&Scene>| {
        let mut b = SceneBuilder::default();
        b.line(p(0.0, 0.0), p(10.0, 0.0), 0.25, Ink::Frame, false);
        for id in ids {
            b.begin_symbol(&def, &SymbolInst { id: *id, ..Default::default() });
            b.line(p(0.0, 0.0), p(0.0, 10.0), 0.25, Ink::Line, false);
            b.end_symbol();
        }
        // Drawn by the page after its symbols, as revision marks and macro boxes are.
        b.line(p(0.0, 5.0), p(10.0, 5.0), 0.25, Ink::Ghost, true);
        b.finish(prev)
    };
    let a = record(&[1, 2], None);
    let b = record(&[2], Some(&a));
    assert_eq!(b.diff(&a), Diff { changed: vec![], removed: vec![Key { owner: Owner::Symbol(1), n: 0 }] });
    assert_eq!(b.tessellated, 0);
}

#[test]
fn a_selection_changes_only_the_selected_chunks() {
    let prj = sample();
    let a = record(&prj, 0, &screen(), None);
    let selected = Opts { selected: [20].into_iter().collect(), ..screen() };
    let b = record(&prj, 0, &selected, Some(&a));
    let diff = b.diff(&a);
    assert!(!diff.changed.is_empty() && diff.changed.iter().all(|k| k.owner == Owner::Item(20)), "{diff:?}");
    assert_eq!(b.tessellated, diff.changed.len());
}

#[test]
fn the_links_are_those_the_painter_collects() {
    #[derive(Default)]
    struct Links(Vec<(R, usize)>);
    impl Draw for Links {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, _: P, _: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {}
        fn link(&mut self, min: P, max: P, page: usize) {
            self.0.push((R::from_points(min, max), page));
        }
    }
    let prj = demo_project();
    let (idx, an) = (Index::build(&prj), Analysis::build(&prj));
    let mut linked = 0;
    for page in 0..prj.pages.len() {
        let mut links = Links::default();
        render::draw_page_with_core_labels(&mut links, &prj, &idx, &an, page, &screen(), &[]);
        let scene = record(&prj, page, &screen(), None);
        assert_eq!(scene.links, links.0, "page {page}");
        linked += usize::from(!links.0.is_empty());
    }
    assert!(linked > 0, "the demo has cross references");
}

#[test]
fn small_reference_drawing_items_are_dropped_at_a_view() {
    let mut b = SceneBuilder::default();
    b.detail(Some(1.0));
    b.line(p(0.0, 0.0), p(1.0, 1.0), 0.18, Ink::Color([0, 0, 0]), false);
    b.circle(p(0.0, 0.0), 0.5, 0.18, Ink::Line, false);
    b.detail(None);
    b.line(p(0.0, 0.0), p(10.0, 10.0), 0.18, Ink::Line, false);
    let s = b.finish(None);
    let pal = Palette::with_sheet(false, false);
    let at = |zoom: f32| s.expand(&View { origin: Pos2::ZERO, zoom, ppp: 1.0, pal: &pal });
    let (far, near) = (at(0.25), at(4.0));
    // Under half a pixel the line and the circle are left out; the plain line stays.
    assert_eq!(far.vertices.len(), 8);
    assert!(near.vertices.len() > 16, "{}", near.vertices.len());
}

/// What the painter draws for `f` at a view, tessellated by egui (without its prepared discs,
/// which the scene's circles are not compared with).
fn painter_mesh(origin: Pos2, zoom: f32, ppp: f32, dark: bool, f: &dyn Fn(&mut dyn Draw)) -> Mesh {
    let ctx = egui::Context::default();
    let viewports = std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(ppp), ..Default::default() })).collect();
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))), viewports, ..Default::default() };
    let pal = Palette::with_sheet(dark, dark);
    let mut out = ctx.run_ui(input, |ui| {
        let mut d = EguiDraw { painter: ui.painter(), origin, zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
        f(&mut d);
    });
    out.textures_delta.clear();
    let options = TessellationOptions { prerasterized_discs: false, ..Default::default() };
    let mut t = Tessellator::new(out.pixels_per_point, options, [1, 1], Vec::new());
    let mut mesh = Mesh::default();
    for s in out.shapes {
        t.tessellate_shape(s.shape, &mut mesh);
    }
    mesh
}

fn scene_mesh(origin: Pos2, zoom: f32, ppp: f32, dark: bool, f: &dyn Fn(&mut dyn Draw)) -> Mesh {
    let mut b = SceneBuilder::default();
    f(&mut b);
    let pal = Palette::with_sheet(dark, dark);
    b.finish(None).expand(&View { origin, zoom, ppp, pal: &pal })
}

/// The scene's triangles at a view are the painter's: the same vertices, colours and triangles.
fn same_as_painter(name: &str, f: &dyn Fn(&mut dyn Draw)) {
    for (origin, zoom, ppp, dark) in [(pos2(10.0, 20.0), 2.0, 1.0, false), (pos2(10.3, 20.6), 3.0, 1.25, true), (pos2(5.0, 5.0), 0.5, 0.5, false), (pos2(7.7, 3.1), 8.0, 2.0, true)] {
        let (a, b) = (painter_mesh(origin, zoom, ppp, dark, f), scene_mesh(origin, zoom, ppp, dark, f));
        let at = format!("{name} at zoom {zoom}, {ppp} pixels per point");
        if 1.0 <= 0.9 / ppp {
            // Thin strokes: egui draws three edges, the scene four of which the inner two meet.
            let points = |m: &Mesh| {
                let mut v: Vec<(i64, i64, [u8; 4])> = m.vertices.iter().map(|v| ((v.pos.x * 64.0).round() as i64, (v.pos.y * 64.0).round() as i64, v.color.to_array())).collect();
                v.sort_unstable();
                v.dedup();
                v
            };
            assert_eq!(points(&a), points(&b), "{at}");
            continue;
        }
        assert_eq!(a.vertices.len(), b.vertices.len(), "{at}: vertices");
        for (i, (u, v)) in a.vertices.iter().zip(&b.vertices).enumerate() {
            assert!(u.pos.distance(v.pos) < 1e-3, "{at}: vertex {i} at {:?}, the painter's at {:?}", v.pos, u.pos);
            assert_eq!(u.color, v.color, "{at}: colour of vertex {i}");
        }
        assert_eq!(a.indices, b.indices, "{at}: triangles");
    }
}

#[test]
fn lines_are_the_painters() {
    same_as_painter("vertical", &|d| d.line(p(10.0, 10.0), p(10.0, 50.0), 0.25, Ink::Wire, false));
    same_as_painter("horizontal", &|d| d.line(p(40.0, 10.3), p(5.0, 10.3), 0.7, Ink::Line, false));
    same_as_painter("diagonal", &|d| d.line(p(1.0, 2.0), p(30.0, 17.0), 0.5, Ink::Selected, false));
    same_as_painter("dashed", &|d| d.line(p(0.0, 5.0), p(33.0, 5.0), 0.25, Ink::Frame, true));
    same_as_painter("dashed diagonal", &|d| d.line(p(0.0, 5.0), p(20.0, 31.0), 0.5, Ink::Ghost, true));
    same_as_painter("black on dark", &|d| d.line(p(3.0, 3.0), p(3.0, 9.0), 0.25, Ink::Color([0, 0, 0]), false));
}

#[test]
fn outlines_and_fills_are_the_painters() {
    let zig = [p(0.0, 0.0), p(20.0, 0.0), p(20.0, 10.0), p(2.0, 3.0), p(30.0, 40.0)];
    same_as_painter("open with a sharp turn", &|d| d.poly(&zig, false, 0.35, Ink::Line, false));
    same_as_painter("closed", &|d| d.rect(p(5.0, 5.0), p(40.0, 25.0), 0.25, Ink::Frame, false));
    same_as_painter("closed with a spike", &|d| d.poly(&zig, true, 0.25, Ink::Line, false));
    let tri = [p(5.0, 5.0), p(25.0, 8.0), p(12.0, 30.0)];
    same_as_painter("convex fill", &|d| d.poly(&tri, true, 0.0, Ink::Color([30, 140, 220]), true));
    same_as_painter("convex fill turned", &|d| d.poly(&[tri[2], tri[1], tri[0]], true, 0.0, Ink::Fill, true));
    same_as_painter("convex fill with a stroke", &|d| d.rect(p(5.0, 5.0), p(40.0, 25.0), 0.5, Ink::Plate, true));
    let notch = [p(0.0, 0.0), p(30.0, 0.0), p(15.0, 10.0), p(30.0, 30.0), p(0.0, 30.0)];
    same_as_painter("non-convex fill with a stroke", &|d| d.poly(&notch, true, 0.25, Ink::Line, true));
    same_as_painter("circles", &|d| {
        d.circle(p(10.0, 10.0), 3.0, 0.25, Ink::Line, false);
        d.circle(p(20.0, 10.0), 0.4, 0.0, Ink::Wire, true);
    });
}
