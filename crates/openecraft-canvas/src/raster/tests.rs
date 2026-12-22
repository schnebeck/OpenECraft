use super::*;
use crate::editor::Editor;
use egui::epaint::Mesh;
use egui::{pos2, vec2, Color32, Pos2, RawInput, Theme, Vec2, ViewportId, ViewportInfo};
use openecraft_core::analysis::Analysis;
use openecraft_core::geom::{p, P};
use openecraft_core::index::Index;
use openecraft_core::model::*;
use openecraft_core::sample::{demo_project, EXAMPLES};

/// The tessellated output of a mesh with one texture over the whole screen.
fn clipped(mesh: Mesh) -> Vec<ClippedPrimitive> {
    vec![ClippedPrimitive { clip_rect: Rect::EVERYTHING, primitive: Primitive::Mesh(mesh) }]
}

/// The font texture as egui sends it first: one white texel is enough for untextured shapes.
fn white_texture() -> Textures {
    let mut t = Textures::default();
    let image = egui::ColorImage::new([1, 1], vec![Color32::WHITE]);
    let mut delta = TexturesDelta::default();
    delta.set.insert(TextureId::default(), [egui::epaint::ImageDelta::full(image, egui::TextureOptions::LINEAR)].into_iter().collect());
    t.set(&delta);
    t.free(&mut delta);
    t
}

fn square(mesh: &mut Mesh, r: Rect, color: Color32) {
    mesh.add_colored_rect(r, color);
}

#[test]
fn two_triangles_of_a_square_cover_each_pixel_once() {
    let mut mesh = Mesh::default();
    // Half transparent: a pixel drawn twice would be darker than the others.
    square(&mut mesh, Rect::from_min_max(pos2(1.0, 1.0), pos2(5.0, 4.0)), Color32::from_white_alpha(128));
    let mut pic = Picture::new(8, 6, [0, 0, 0, 255]);
    pic.paint(&clipped(mesh), &white_texture(), 1.0);
    for y in 0..6 {
        for x in 0..8 {
            let inside = (1..5).contains(&x) && (1..4).contains(&y);
            assert_eq!(pic.pixels[y * 8 + x][0], if inside { 128 } else { 0 }, "pixel ({x}, {y})");
        }
    }
}

#[test]
fn colours_blend_with_premultiplied_alpha() {
    let mut mesh = Mesh::default();
    // Premultiplied red at half coverage over blue.
    square(&mut mesh, Rect::from_min_max(pos2(0.0, 0.0), pos2(2.0, 2.0)), Color32::from_rgba_premultiplied(128, 0, 0, 128));
    let mut pic = Picture::new(2, 2, [0, 0, 200, 255]);
    pic.paint(&clipped(mesh), &white_texture(), 1.0);
    assert_eq!(pic.pixels[0], [128, 0, 100, 255]);
}

#[test]
fn points_scale_to_pixels_and_the_clip_rect_rounds_as_in_egui_glow() {
    let mut mesh = Mesh::default();
    square(&mut mesh, Rect::from_min_max(pos2(0.0, 0.0), pos2(4.0, 4.0)), Color32::WHITE);
    let prims = vec![ClippedPrimitive { clip_rect: Rect::from_min_max(pos2(0.0, 0.0), pos2(1.3, 4.0)), primitive: Primitive::Mesh(mesh) }];
    let mut pic = Picture::new(10, 10, [0, 0, 0, 255]);
    pic.paint(&prims, &white_texture(), 2.0);
    // 1.3 points are 2.6 pixels, rounded to 3; the square is 8 pixels high.
    let lit: Vec<(usize, usize)> = (0..100).filter(|i| pic.pixels[*i][0] == 255).map(|i| (i % 10, i / 10)).collect();
    assert_eq!(lit.len(), 3 * 8);
    assert!(lit.iter().all(|&(x, y)| x < 3 && y < 8));
}

#[test]
fn textures_are_sampled_and_patched() {
    let mut t = Textures::default();
    let image = egui::ColorImage::new([2, 1], vec![Color32::RED, Color32::GREEN]);
    let mut delta = TexturesDelta::default();
    delta.set.insert(TextureId::Managed(1), [egui::epaint::ImageDelta::full(image, egui::TextureOptions::NEAREST)].into_iter().collect());
    t.set(&delta);
    delta.clear();
    let mut mesh = Mesh::with_texture(TextureId::Managed(1));
    mesh.add_rect_with_uv(Rect::from_min_max(pos2(0.0, 0.0), pos2(4.0, 1.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let mut pic = Picture::new(4, 1, [0, 0, 0, 255]);
    pic.paint(&clipped(mesh.clone()), &t, 1.0);
    assert_eq!(pic.pixels.iter().map(|p| p[0]).collect::<Vec<_>>(), [255, 255, 0, 0]);
    // A patch of the second texel.
    let mut delta = TexturesDelta::default();
    let patch = egui::ColorImage::new([1, 1], vec![Color32::BLUE]);
    delta.set.insert(TextureId::Managed(1), [egui::epaint::ImageDelta::partial([1, 0], patch, egui::TextureOptions::NEAREST)].into_iter().collect());
    t.set(&delta);
    delta.clear();
    let mut pic = Picture::new(4, 1, [0, 0, 0, 255]);
    pic.paint(&clipped(mesh), &t, 1.0);
    assert_eq!(pic.pixels[3], [0, 0, 255, 255]);
    delta = TexturesDelta::default();
    delta.free.insert(TextureId::Managed(1));
    t.free(&mut delta);
    assert!(t.0.is_empty());
}

fn plain(w: usize, h: usize, c: u8) -> Picture {
    Picture::new(w, h, [c, c, c, 255])
}

#[test]
fn tolerance_takes_small_and_scattered_differences() {
    let (a, mut b) = (plain(100, 100, 100), plain(100, 100, 100));
    assert_eq!(within_tolerance(&a, &b), Ok(()));
    // Every pixel off by the pixel tolerance: still the same.
    b.pixels.iter_mut().for_each(|p| p[0] = 100 + PIXEL_TOLERANCE);
    assert_eq!(within_tolerance(&a, &b), Ok(()));
    // 50 pixels far off (0.5 %), none of them in a block.
    let mut b = plain(100, 100, 100);
    for i in 0..50 {
        b.pixels[i * 197] = [255, 255, 255, 255];
    }
    assert_eq!(within_tolerance(&a, &b), Ok(()));
}

#[test]
fn tolerance_finds_many_differing_pixels() {
    let (a, mut b) = (plain(100, 100, 100), plain(100, 100, 100));
    for i in 0..51 {
        b.pixels[i * 2][1] = 100 + PIXEL_TOLERANCE + 1;
    }
    assert!(within_tolerance(&a, &b).unwrap_err().contains("51 pixels"));
}

#[test]
fn tolerance_finds_a_missing_object() {
    let (a, mut b) = (plain(100, 100, 100), plain(100, 100, 100));
    for (x, y) in (40..43).flat_map(|x| (60..63).map(move |y| (x, y))) {
        b.pixels[y * 100 + x] = [100, 100, 100 + BLOCK_TOLERANCE + 1, 255];
    }
    assert!(within_tolerance(&a, &b).unwrap_err().contains("(41, 61)"));
    // One pixel of the block within the block tolerance: a line, not an object.
    b.pixels[61 * 100 + 41][2] = 100 + BLOCK_TOLERANCE;
    assert_eq!(within_tolerance(&a, &b), Ok(()));
}

#[test]
fn a_failed_comparison_writes_the_pictures() {
    let (a, mut b) = (plain(20, 20, 0), plain(20, 20, 0));
    b.pixels.iter_mut().for_each(|p| *p = [255, 255, 255, 255]);
    // A folder of this run alone, so parallel runs and a read-only source tree do not matter.
    let dir = std::env::temp_dir().join(format!("oec-raster-{}-{:?}", std::process::id(), std::thread::current().id()));
    let e = compare_in(&dir, "selftest", &a, &b).unwrap_err();
    assert!(e.contains("pictures in"), "{e}");
    for suffix in ["a", "b", "diff"] {
        let file = dir.join(format!("selftest.{suffix}.png"));
        assert!(std::fs::read(&file).is_ok_and(|png| png.starts_with(b"\x89PNG")), "{}", file.display());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn pictures_go_to_the_target_folder() {
    assert!(pictures_dir().ends_with("pictures"));
}

/// A project with the index and the analysis the editor draws it with.
struct Shown {
    prj: Project,
    idx: Index,
    an: Analysis,
}

impl Shown {
    fn new(prj: Project) -> Shown {
        let (idx, an) = (Index::build(&prj), Analysis::build(&prj));
        Shown { prj, idx, an }
    }
}

/// How a page is shown: points per millimetre, pixels per point, where the page origin is
/// on the screen and the theme.
#[derive(Clone, Copy, Debug)]
struct View {
    zoom: f32,
    ppp: f32,
    origin: Vec2,
    dark: bool,
}

const SCREEN: Vec2 = vec2(1000.0, 700.0);

/// The page as the window shows it: `Editor::ui` in a new context, tessellated by egui and
/// drawn by the rasteriser with the textures of all frames.
fn picture(s: &mut Shown, page: usize, view: View) -> Picture {
    let Shown { prj, idx, an } = s;
    let ctx = egui::Context::default();
    openecraft_ui::fonts::install(&ctx, &[]);
    ctx.set_theme(if view.dark { Theme::Dark } else { Theme::Light });
    let mut ed = Editor::default();
    let mut textures = Textures::default();
    let size = SCREEN * view.ppp;
    let mut pic = Picture::new(size.x.round() as usize, size.y.round() as usize, [0, 0, 0, 255]);
    for frame in 0..3 {
        let viewports = std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(view.ppp), ..Default::default() })).collect();
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), viewports, time: Some(frame as f64), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            ed.ui(ui, &mut openecraft_core::engine::CopyOnWrite::direct(prj), page, idx, an);
        });
        // The first frame fits the page; the view is set after it.
        (ed.zoom, ed.offset, ed.fit_pending) = (view.zoom, view.origin, false);
        textures.set(&out.textures_delta);
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        if frame == 2 {
            assert_eq!(out.pixels_per_point, view.ppp);
            pic.paint(&prims, &textures, out.pixels_per_point);
        }
        textures.free(&mut out.textures_delta);
    }
    pic
}

/// A page with what the drawing interface draws: wires, overlapping symbols, dashed and
/// black lines, a non-convex fill, circles and arcs, styled, rotated and narrowed texts,
/// Chinese and Japanese text and a reference drawing on a black layer.
fn fixture() -> Project {
    let mut prj = Project::default();
    let pg = &mut prj.pages[0];
    for (i, (sym, x)) in [("coil", 60.0), ("no", 100.0), ("lamp", 140.0), ("no", 144.0)].into_iter().enumerate() {
        pg.symbols.push(SymbolInst { id: 10 + i as u64, sym: sym.into(), pos: p(x, 100.0), tag: format!("-K{i}"), rot: (i % 2) as u8, ..Default::default() });
    }
    for (i, (a, b)) in [(p(20.0, 40.0), p(300.0, 40.0)), (p(60.0, 40.0), p(60.0, 96.0)), (p(100.0, 40.0), p(100.0, 96.0))].into_iter().enumerate() {
        pg.wires.push(Wire { id: 20 + i as u64, a, b, ..Default::default() });
    }
    let shape = |id, kind, a, b, pts: Vec<P>| Shape { id, kind, a, b, pts, ..Default::default() };
    pg.graphics_mut().shapes_mut().extend([
        Shape { dashed: true, width: 0.5, ..shape(30, ShapeKind::Line, p(20.0, 150.0), p(200.0, 170.0), vec![]) },
        Shape { color: Some([0, 0, 0]), width: 0.7, ..shape(31, ShapeKind::Line, p(20.0, 160.0), p(200.0, 180.0), vec![]) },
        Shape { fill: true, color: Some([30, 140, 220]), ..shape(32, ShapeKind::Polygon, P::default(), P::default(), vec![p(220.0, 150.0), p(280.0, 150.0), p(250.0, 170.0), p(280.0, 200.0), p(220.0, 200.0)]) },
        shape(33, ShapeKind::Circle, p(320.0, 170.0), p(335.0, 170.0), vec![]),
        Shape { sweep: 120.0, ..shape(34, ShapeKind::Arc, p(360.0, 170.0), p(375.0, 170.0), vec![]) },
        shape(35, ShapeKind::Polyline, P::default(), P::default(), vec![p(20.0, 200.0), p(60.0, 220.0), p(40.0, 200.0), p(80.0, 230.0)]),
    ]);
    let text = |id, x, y, s: &str| TextItem { id, pos: p(x, y), text: s.into(), size: 4.0, ..Default::default() };
    pg.texts.push(TextItem { bold: true, ..text(40, 200.0, 60.0, "Bold text") });
    pg.texts.push(TextItem { italic: true, underline: true, ..text(41, 200.0, 70.0, "Italic underlined") });
    pg.texts.push(TextItem { width_factor: 0.7, frame: true, ..text(42, 200.0, 80.0, "Narrow framed") });
    pg.texts.push(TextItem { angle: 90.0, ..text(43, 300.0, 120.0, "Rotated") });
    pg.texts.push(text(44, 200.0, 100.0, "配电柜 制御盤"));
    let dxf = "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\nWALLS\n70\n0\n62\n7\n0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
               0\nLINE\n8\nWALLS\n10\n0\n20\n0\n11\n100\n21\n0\n0\nLINE\n8\nWALLS\n10\n100\n20\n0\n11\n100\n21\n60\n\
               0\nCIRCLE\n8\nWALLS\n10\n50\n20\n30\n40\n10\n0\nENDSEC\n0\nEOF\n";
    let mut r = RefDrawing { id: 50, name: "Plan".into(), at: p(300.0, 260.0), fade: 0, ..Default::default() };
    openecraft_core::ref_drawing::load(&mut r, "plan.dxf", dxf).expect("drawing");
    pg.graphics_mut().ref_drawings_mut().push(r);
    prj.fix_next_id();
    prj
}

/// Draws a page twice in two contexts and compares the pictures, which must also show more
/// than the empty canvas.
fn same_twice(name: &str, s: &mut Shown, page: usize, view: View) -> Result<(), String> {
    let (a, b) = (picture(s, page, view), picture(s, page, view));
    let background = a.pixels[0];
    let drawn = a.pixels.iter().filter(|p| **p != background).count();
    if drawn * 1000 < a.pixels.len() {
        return Err(format!("{name}: only {drawn} pixels drawn"));
    }
    // Two drawings of one page in one run must be identical; the tolerance is for the painter
    // against the scene (plan step 2). Any difference writes the pictures.
    if a != b {
        return Err(format!("{name}: the two pictures differ ({})", write_pictures(&pictures_dir(), name, &a, &b)));
    }
    Ok(())
}

#[test]
fn the_fixture_page_draws_the_same_twice() {
    let view = View { zoom: 2.0, ppp: 1.25, origin: vec2(20.3, 10.6), dark: true };
    same_twice("fixture", &mut Shown::new(fixture()), 0, view).unwrap();
}

#[test]
fn the_painter_picture_shows_the_fixture() {
    let view = View { zoom: 2.0, ppp: 1.0, origin: vec2(20.0, 10.0), dark: false };
    let mut shown = Shown::new(fixture());
    let pic = picture(&mut shown, 0, view);
    // The filled polygon in its own colour, at (240, 185) mm of the page.
    let at = |x: f32, y: f32| pic.pixels[((10.0 + y * 2.0) as usize) * pic.width + (20.0 + x * 2.0) as usize];
    let fill = at(240.0, 185.0);
    assert!(fill[..3].iter().zip([30, 140, 220]).all(|(c, e)| c.abs_diff(e) < 8), "{fill:?}");
    // Light paper away from everything, a darker pixel on the wire.
    let paper = at(330.0, 20.0);
    assert!(paper[..3].iter().all(|c| *c > 200), "{paper:?}");
    assert!(at(250.0, 40.0)[..3].iter().zip(&paper[..3]).any(|(w, p)| w < p), "the wire is drawn");
}

/// The sweep: the fixture at every scale, pixels per point, origin and theme of the plan, and
/// every page of the demo and the example projects. It takes many minutes in a debug build, so it
/// runs nightly in release (`bench.yml`) and by hand.
#[test]
#[ignore = "slow: cargo test -p openecraft-canvas --release -- --ignored"]
fn every_page_draws_the_same_twice() {
    let mut failed = Vec::new();
    let mut fx = Shown::new(fixture());
    for zoom in [0.5, 2.0, 8.0] {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            for origin in [vec2(20.0, 10.0), vec2(20.3, 10.6)] {
                for dark in [false, true] {
                    let view = View { zoom, ppp, origin, dark };
                    let name = format!("fixture-{zoom}-{ppp}-{}-{}", origin.x, if dark { "dark" } else { "light" });
                    failed.extend(same_twice(&name, &mut fx, 0, view).err());
                }
            }
        }
    }
    let projects = std::iter::once(("demo".to_string(), demo_project())).chain(EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    for (key, prj) in projects {
        let mut prj = Shown::new(prj);
        for page in 0..prj.prj.pages.len() {
            let view = View { zoom: 2.0, ppp: 1.0, origin: vec2(40.0, 20.0), dark: true };
            failed.extend(same_twice(&format!("{key}-{page}"), &mut prj, page, view).err());
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The page alone on its paper, drawn by the painter or recorded into the retained scene and
/// drawn from it (plan step 2: its texts and pictures still go to the painter).
fn page_picture(s: &Shown, page: usize, view: View, scene: bool) -> Picture {
    use crate::editor::{EguiDraw, Palette};
    use crate::scene2d::{SceneBuilder, View as SceneView};
    use openecraft_core::render::{draw_page_with_core_labels, Opts};
    let Shown { prj, idx, an } = s;
    let opts = Opts { screen: true, ..Default::default() };
    let recorded = scene.then(|| {
        let mut b = SceneBuilder::default();
        draw_page_with_core_labels(&mut b, prj, idx, an, page, &opts, &[]);
        b.finish(None)
    });
    let ctx = egui::Context::default();
    openecraft_ui::fonts::install(&ctx, &[]);
    let pal = Palette::with_sheet(view.dark, view.dark);
    let mut textures = Textures::default();
    let size = SCREEN * view.ppp;
    let mut pic = Picture::new(size.x.round() as usize, size.y.round() as usize, [0, 0, 0, 255]);
    for frame in 0..2 {
        let viewports = std::iter::once((ViewportId::ROOT, ViewportInfo { native_pixels_per_point: Some(view.ppp), ..Default::default() })).collect();
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), viewports, time: Some(frame as f64), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let painter = ui.painter();
            painter.rect_filled(Rect::from_min_size(Pos2::ZERO, SCREEN), 0.0, pal.paper);
            let origin = Pos2::ZERO + view.origin;
            match &recorded {
                Some(scene) => scene.paint(painter, &SceneView { origin, zoom: view.zoom, ppp: view.ppp, pal: &pal }, None),
                None => {
                    let mut d = EguiDraw { painter, origin, zoom: view.zoom, pal: &pal, force: None, mirror: None, textures: None, links: Vec::new() };
                    draw_page_with_core_labels(&mut d, prj, idx, an, page, &opts, &[]);
                }
            }
        });
        textures.set(&out.textures_delta);
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        if frame == 1 {
            pic.paint(&prims, &textures, out.pixels_per_point);
        }
        textures.free(&mut out.textures_delta);
    }
    pic
}

/// The painter's picture of a page and the scene's within the tolerance.
fn scene_as_painter(name: &str, s: &Shown, page: usize, view: View) -> Result<(), String> {
    compare_in(&pictures_dir(), &format!("scene-{name}"), &page_picture(s, page, view, false), &page_picture(s, page, view, true))
}

#[test]
fn the_scene_draws_the_fixture_as_the_painter() {
    let shown = Shown::new(fixture());
    for view in [View { zoom: 2.0, ppp: 1.25, origin: vec2(20.3, 10.6), dark: true }, View { zoom: 0.5, ppp: 1.0, origin: vec2(20.0, 10.0), dark: false }] {
        scene_as_painter("fixture", &shown, 0, view).unwrap();
    }
}

/// The sweep of the scene: the fixture at every scale, pixels per point, origin and theme of the
/// plan, and every page of the demo and the example projects; slow as the painter's sweep.
#[test]
#[ignore = "slow: cargo test -p openecraft-canvas --release -- --ignored"]
fn the_scene_draws_every_page_as_the_painter() {
    let mut failed = Vec::new();
    let fx = Shown::new(fixture());
    for zoom in [0.5, 2.0, 8.0] {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            for origin in [vec2(20.0, 10.0), vec2(20.3, 10.6)] {
                for dark in [false, true] {
                    let name = format!("fixture-{zoom}-{ppp}-{}-{}", origin.x, if dark { "dark" } else { "light" });
                    failed.extend(scene_as_painter(&name, &fx, 0, View { zoom, ppp, origin, dark }).err());
                }
            }
        }
    }
    let projects = std::iter::once(("demo".to_string(), demo_project())).chain(EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    for (key, prj) in projects {
        let prj = Shown::new(prj);
        for page in 0..prj.prj.pages.len() {
            let view = View { zoom: 2.0, ppp: 1.0, origin: vec2(40.0, 20.0), dark: true };
            failed.extend(scene_as_painter(&format!("{key}-{page}"), &prj, page, view).err());
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
