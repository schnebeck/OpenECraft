use super::*;
use crate::model::revision_style::Rule;
use crate::model::{TextItem, Wire};
use crate::revision::Detail;

const RED: [u8; 3] = [255, 0, 0];

fn change(kind: ChangeKind, what: &'static str, details: &[&'static str]) -> revision::Change {
    let details = details.iter().map(|field| Detail { field, old: "a".into(), new: "b".into() }).collect();
    revision::Change { kind, what, id: 1, label: String::new(), pos: P::default(), details }
}

#[test]
fn a_change_of_the_comparison_has_a_kind_of_change_and_of_object() {
    assert_eq!(classify(&change(ChangeKind::Added, "Wire", &[])), (Change::Added, Object::Wire));
    assert_eq!(classify(&change(ChangeKind::Removed, "Symbol", &[])), (Change::Deleted, Object::Symbol));
    assert_eq!(classify(&change(ChangeKind::Modified, "Text", &["Position"])), (Change::Moved, Object::Text));
    assert_eq!(classify(&change(ChangeKind::Modified, "Text", &["Position", "Text"])), (Change::Changed, Object::Text));
    assert_eq!(classify(&change(ChangeKind::Modified, "Image", &["Other properties"])), (Change::Changed, Object::Graphic));
    assert_eq!(classify(&change(ChangeKind::Modified, "T-junction", &[])), (Change::Changed, Object::Wire));
    assert_eq!(classify(&change(ChangeKind::Added, "Page", &[])), (Change::Page, Object::Page));
}

#[test]
fn a_changed_wire_number_marks_its_wire_as_a_wire() {
    assert_eq!(classify(&change(ChangeKind::Modified, "Wire number", &["Wire number"])), (Change::Changed, Object::Wire));
    let mut style = RevisionStyle::builtin();
    style.rules.get_mut(&Change::Changed).unwrap().objects.insert(Object::Graphic, Mark { color: Some(RED), ..Mark::default() });
    let changes = vec![change(ChangeKind::Modified, "Wire number", &["Wire number"])];
    let mut an = Analysis::default();
    an.changes = vec![revision::PageChanges { page_id: 1, page: Some(0), name: String::new(), changes }];
    assert!(item_marks(&style, &an, 0).is_empty(), "a rule for graphics leaves the wire alone");
}

/// The demo released as revision A, then on page 1 a wire and a text added and a symbol changed.
fn changed_demo() -> Project {
    let mut prj = crate::sample::demo_project();
    revision::create(&mut prj, "A", "2026-10-20", "NS", "first release", false);
    let pg = &mut prj.pages[1];
    pg.symbols[0].function_text = "changed".into();
    pg.wires.push(Wire { id: 9998, a: p(300.0, 200.0), b: p(350.0, 200.0), ..Default::default() });
    pg.texts.push(TextItem { id: 9999, text: "added note".into(), pos: p(300.0, 220.0), ..Default::default() });
    prj
}

/// `prj` using a style whose rule for added objects is `added`.
fn with_style(mut prj: Project, added: Rule) -> Project {
    let was = prj.clone();
    let mut style = RevisionStyle::builtin();
    style.name = "Marked".into();
    style.rules.insert(Change::Added, added);
    prj.revision_marking.styles.push(style);
    prj.sync_library_ids(&was);
    let id = prj.library_id("revision_style", "Marked");
    prj.choose_revision_style(&id).unwrap();
    prj
}

fn red_added_wires() -> Rule {
    let mut rule = Rule { mark: Mark { marker: Some(true), ..Mark::default() }, ..Rule::default() };
    rule.objects.insert(Object::Wire, Mark { color: Some(RED), ..Mark::default() });
    rule
}

/// The lines of `svg` in red, without the revision markers (which take the colour of the mark too).
fn red_items(svg: &str) -> Vec<&str> {
    svg.lines().filter(|l| l.contains("#ff0000") && !l.contains(">B</text>") && !l.contains("stroke-width=\"0.20\"")).collect()
}

fn svg(prj: &Project) -> String {
    crate::svg::page_svg_with(prj, &Analysis::build(prj), 1)
}

#[test]
fn a_style_that_colours_added_wires_red_gives_red_wires_in_svg_and_dxf_and_only_added_ones() {
    let prj = with_style(changed_demo(), red_added_wires());
    let out = svg(&prj);
    let red = red_items(&out);
    assert_eq!(red.len(), 1, "{red:?}");
    assert!(red[0].starts_with(r#"<line x1="300.00" y1="200.00" x2="350.00" y2="200.00""#), "{red:?}");
    assert_eq!(out.lines().filter(|l| l.contains(">B</text>") && l.contains("#ff0000")).count(), 1, "the marker of the wire in the colour of its mark");
    assert!(out.lines().any(|l| l.contains(">added note</text>") && !l.contains("#ff0000")), "the added text keeps its colour");
    // Everything else as without the style: in black, the page is the same line for line.
    assert_eq!(out.replace("#ff0000", "#000"), svg(&changed_demo()));
    // DXF: the added wire, and only it, in red.
    let an = Analysis::build(&prj);
    let dxf = crate::dxf::pages_dxf_with(&prj, &an, &[1], false);
    // (Beside the marker: the triangle and the letter in the colour of the mark too.)
    let lines: Vec<&str> = dxf.split("\n0\n").filter(|e| e.starts_with("LINE\n") && e.contains("\n420\n16711680\n")).collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("\n62\n1\n") && lines[0].contains("\n10\n300.000\n"), "{}", lines[0]);
    assert!(!crate::dxf::pages_dxf_with(&changed_demo(), &Analysis::build(&changed_demo()), &[1], false).contains("\n420\n16711680\n"));
}

#[test]
fn a_rule_for_one_kind_of_object_leaves_the_others_alone() {
    let mut rule = Rule { mark: Mark { marker: Some(true), ..Mark::default() }, ..Rule::default() };
    rule.objects.insert(Object::Text, Mark { color: Some(RED), ..Mark::default() });
    let prj = with_style(changed_demo(), rule);
    let out = svg(&prj);
    let red = red_items(&out);
    assert_eq!(red.len(), 1, "{red:?}");
    assert!(red[0].contains(">added note</text>"), "{red:?}");
    assert_eq!(out.replace("#ff0000", "#000"), svg(&changed_demo()));
}

#[test]
fn a_mark_with_a_layer_puts_the_marked_item_on_it_and_the_others_on_theirs() {
    let mut rule = red_added_wires();
    rule.objects.get_mut(&Object::Wire).unwrap().layer = Some("Revisions".into());
    let prj = with_style(changed_demo(), rule);
    let an = Analysis::build(&prj);
    let dxf = crate::dxf::pages_dxf_with(&prj, &an, &[1], false);
    let on_layer: Vec<&str> = dxf.split("\n0\n").filter(|e| e.starts_with("LINE\n8\nUSER_REVISIONS\n")).collect();
    assert_eq!(on_layer.len(), 1, "{on_layer:?}");
    assert!(on_layer[0].contains("\n10\n300.000\n") && on_layer[0].contains("\n420\n16711680\n"), "{}", on_layer[0]);
    // The SVG has no layers: the same as with the red alone.
    assert_eq!(svg(&prj), svg(&with_style(changed_demo(), red_added_wires())));
}

#[test]
fn the_marker_takes_the_colour_and_the_layer_of_its_mark_and_a_style_can_leave_it_out() {
    let base = changed_demo();
    let plain = svg(&base);
    let markers = |out: &str| out.matches(">B</text>").count();
    assert!(markers(&plain) >= 3, "{}", markers(&plain));
    // Added objects without the marker: the other changes keep theirs.
    let prj = with_style(base.clone(), Rule::default());
    assert_eq!(markers(&svg(&prj)), markers(&plain) - 2);
    let blue = Rule { mark: Mark { marker: Some(true), color: Some([0, 0, 255]), layer: Some("Revisions".into()), ..Mark::default() }, ..Rule::default() };
    let prj = with_style(base, blue);
    let out = svg(&prj);
    assert_eq!(out.lines().filter(|l| l.contains(">B</text>") && l.contains("#0000ff")).count(), 2);
    let mut rec = Recorder::default();
    draw_markers(&mut rec, &prj, &Analysis::build(&prj), 1);
    let layered = rec.0.windows(2).filter(|w| w[0].0 == "layer" && w[1].0 == "poly" && w[1].2 == Ink::Color([0, 0, 255])).count();
    assert_eq!(layered, 2, "the markers of added objects on the layer of their mark");
}

/// What a back end is asked to draw: the kind of element, its width and ink.
#[derive(Default)]
struct Recorder(Vec<(&'static str, f32, Ink)>);

impl Draw for Recorder {
    fn line(&mut self, _a: P, _b: P, width: f32, ink: Ink, _dashed: bool) {
        self.0.push(("line", width, ink));
    }
    fn poly(&mut self, _pts: &[P], _closed: bool, width: f32, ink: Ink, _fill: bool) {
        self.0.push(("poly", width, ink));
    }
    fn circle(&mut self, _c: P, _r: f32, width: f32, ink: Ink, _fill: bool) {
        self.0.push(("circle", width, ink));
    }
    fn text(&mut self, _pos: P, _text: &str, _size: f32, _h: Anchor, _v: VAnchor, ink: Ink) {
        self.0.push(("text", 0.0, ink));
    }
    fn layer(&mut self, name: Option<&str>) {
        if name.is_some() {
            self.0.push(("layer", 0.0, Ink::Ghost));
        }
    }
    fn graphic(&mut self, on: bool) {
        self.0.push(("graphic", on as u8 as f32, Ink::Ghost));
    }
}

#[test]
fn the_wrapper_passes_the_graphics_of_a_symbol_on() {
    let prj = crate::sample::demo_project();
    let marks = HashMap::new();
    let mut rec = Recorder::default();
    let mut d = Restyled::new(&mut rec, &marks, &prj);
    d.graphic(true);
    d.graphic(false);
    assert_eq!(rec.0, [("graphic", 1.0, Ink::Ghost), ("graphic", 0.0, Ink::Ghost)]);
}

#[test]
fn a_marked_item_is_drawn_in_the_line_type_weight_and_colour_of_its_mark_and_others_as_they_are() {
    let prj = crate::sample::demo_project();
    let def = prj.symbol(&prj.pages[1].symbols[0].sym).unwrap();
    let item = Mark { color: Some(RED), line_type: Some("dashed".into()), line_weight: Some(0.7), ..Mark::default() };
    let texts = Mark { color: Some([0, 0, 255]), ..Mark::default() };
    let marks: HashMap<u64, ItemMark> = [(1, ItemMark { item, texts })].into();
    let mut rec = Recorder::default();
    let mut d = Restyled::new(&mut rec, &marks, &prj);
    d.item(Some(2));
    d.line(p(0.0, 0.0), p(10.0, 0.0), 0.25, Ink::Line, false);
    d.item(Some(1));
    d.line(p(0.0, 0.0), p(10.0, 0.0), 0.25, Ink::Line, false);
    d.text(P::default(), "K1", 2.5, Anchor::Left, VAnchor::Middle, Ink::Text);
    d.poly(&[p(0.0, 0.0), p(1.0, 1.0)], true, 0.0, Ink::Fill, true);
    d.line(p(0.0, 0.0), p(1.0, 0.0), 0.25, Ink::Selected, false);
    d.item(None);
    let symbol = SymbolInst { id: 1, ..Default::default() };
    d.begin_symbol(&def, &symbol);
    d.field(Some("TAG"));
    d.text(P::default(), "-K1", 2.5, Anchor::Left, VAnchor::Middle, Ink::Text);
    d.field(None);
    d.end_symbol();
    d.circle(P::default(), 1.0, 0.25, Ink::Line, false);
    let calls = rec.0;
    assert_eq!(calls[0], ("line", 0.25, Ink::Line), "an item without a mark");
    // The dashes of 1.5 mm in 2.5 mm of a 10 mm line: four strokes, 0.7 wide, red.
    let dashes: Vec<_> = calls.iter().skip(1).take_while(|c| c.0 == "poly" && c.2 == Ink::Color(RED)).collect();
    assert_eq!(dashes.len(), 4, "{calls:?}");
    assert!(dashes.iter().all(|c| c.1 == 0.7));
    let rest = &calls[5..];
    assert_eq!(rest[0], ("text", 0.0, Ink::Color(RED)));
    assert_eq!(rest[1], ("poly", 0.0, Ink::Fill), "fills keep their ink");
    assert_eq!(rest[2].2, Ink::Selected, "the selection wins");
    assert_eq!(rest[3], ("text", 0.0, Ink::Color([0, 0, 255])), "the property texts of a symbol by their own mark");
    assert_eq!(rest[4], ("circle", 0.25, Ink::Line), "nothing marked after the symbol");
}

#[test]
fn the_builtin_style_restyles_no_item() {
    let prj = changed_demo();
    let an = Analysis::build(&prj);
    assert!(item_marks(&prj.revision_style(), &an, 1).is_empty());
    let marked = with_style(prj.clone(), red_added_wires());
    let an = Analysis::build(&marked);
    assert_eq!(item_marks(&marked.revision_style(), &an, 1).keys().copied().collect::<Vec<_>>(), [9998]);
}

const BLUE: [u8; 3] = [0, 0, 255];

/// `prj` using a style named "Marked", the built-in one changed by `f`.
fn styled(mut prj: Project, f: impl FnOnce(&mut RevisionStyle)) -> Project {
    let was = prj.clone();
    let mut style = RevisionStyle::builtin();
    style.name = "Marked".into();
    f(&mut style);
    prj.revision_marking.styles.push(style);
    prj.sync_library_ids(&was);
    let id = prj.library_id("revision_style", "Marked");
    prj.choose_revision_style(&id).unwrap();
    prj
}

/// The numbers of the attributes `names` of an SVG element.
fn numbers(line: &str, names: &[&str]) -> Vec<f32> {
    names.iter().filter_map(|n| line.split(&format!(" {n}=\"")).nth(1)?.split('"').next()?.parse().ok()).collect()
}

/// The points of the lines and polygons of `svg` drawn in `color`.
fn points_in(svg: &str, color: &str) -> Vec<P> {
    let mut out = Vec::new();
    for l in svg.lines().filter(|l| l.contains(&format!("stroke=\"{color}\""))) {
        if l.starts_with("<line") {
            let v = numbers(l, &["x1", "y1", "x2", "y2"]);
            out.extend([p(v[0], v[1]), p(v[2], v[3])]);
        } else if let Some(pts) = l.split("points=\"").nth(1).and_then(|s| s.split('"').next()) {
            out.extend(pts.split(' ').filter_map(|xy| xy.split_once(',')).map(|(x, y)| p(x.parse().unwrap(), y.parse().unwrap())));
        }
    }
    out
}

fn bounds_of(pts: &[P]) -> R {
    let mut r = R::nothing();
    pts.iter().for_each(|q| r.extend(*q));
    r
}

/// The demo released as revision A, then a symbol of page 1 deleted: its id and bounds.
fn deleted_symbol() -> (Project, u64, R) {
    let mut prj = crate::sample::demo_project();
    revision::create(&mut prj, "A", "2026-10-20", "NS", "first release", false);
    let s = prj.pages[1].symbols.remove(0);
    let def = prj.symbol(&s.sym).unwrap();
    let r = s.bounds(&def);
    (prj, s.id, r)
}

fn deleted_in_blue(how: Deleted) -> impl FnOnce(&mut RevisionStyle) {
    move |style| {
        style.deleted = how;
        style.rules.get_mut(&Change::Deleted).unwrap().mark.color = Some(BLUE);
    }
}

/// The items a drawing announces.
#[derive(Default)]
struct Items(Vec<u64>);

impl Draw for Items {
    fn line(&mut self, _a: P, _b: P, _width: f32, _ink: Ink, _dashed: bool) {}
    fn poly(&mut self, _pts: &[P], _closed: bool, _width: f32, _ink: Ink, _fill: bool) {}
    fn circle(&mut self, _c: P, _r: f32, _width: f32, _ink: Ink, _fill: bool) {}
    fn text(&mut self, _pos: P, _text: &str, _size: f32, _h: Anchor, _v: VAnchor, _ink: Ink) {}
    fn begin_symbol(&mut self, _def: &SymbolDef, s: &SymbolInst) {
        self.0.push(s.id);
    }
    fn item(&mut self, id: Option<u64>) {
        self.0.extend(id);
    }
}

#[test]
fn a_deleted_symbol_is_drawn_as_an_outline_where_it_was_and_is_no_item_of_the_drawing() {
    let (prj, id, was) = deleted_symbol();
    assert!(!svg(&prj).contains("#0000ff"), "the built-in style hides deleted items");
    let prj = styled(prj, deleted_in_blue(Deleted::Outline));
    let out = svg(&prj);
    let blue: Vec<&str> = out.lines().filter(|l| l.contains("stroke=\"#0000ff\"") && !l.contains("stroke-width=\"0.20\"")).collect();
    assert!(!blue.is_empty());
    assert!(blue.iter().all(|l| l.starts_with("<line") && l.contains("stroke-dasharray")), "{blue:?}");
    let drawn = bounds_of(&points_in(&blue.join("\n"), "#0000ff"));
    let around = R { min: was.min - p(0.5, 0.5), max: was.max + p(0.5, 0.5) };
    assert!(around.contains(drawn.min) && around.contains(drawn.max), "{drawn:?} in {was:?}");
    // Not an item: neither announced to the back end (selection, symbol blocks) nor in the index.
    let an = Analysis::build(&prj);
    let mut items = Items::default();
    crate::render::draw_page(&mut items, &prj, &an.index, &an, 1, &Opts::default());
    assert!(!items.0.contains(&id));
    let near = crate::spatial::PageIndex::of_page(&prj, 1).near(was.center(), 0.5);
    assert!(near.of(crate::spatial::Kind::Symbol).iter().all(|&i| prj.pages[1].symbols[i].id != id));
    let blocks = |prj: &Project| crate::dxf::pages_dxf_with(prj, &Analysis::build(prj), &[1], true).matches("\nINSERT\n").count();
    assert_eq!(blocks(&prj), blocks(&deleted_symbol().0), "no block of the deleted symbol");
}

#[test]
fn a_deleted_symbol_is_drawn_in_a_project_with_wire_colours_and_connections_on_other_pages() {
    // The released page is drawn alone: today's connections, whose page numbers are not its own,
    // must not be read for it.
    let (mut prj, _, _) = deleted_symbol();
    prj.wire_colors = true;
    let an = Analysis::build(&prj);
    assert!(an.open.nets.iter().any(|n| n.wires.iter().any(|w| w.0 >= 1)), "a connection on a page after the first");
    let out = svg(&styled(prj, deleted_in_blue(Deleted::Outline)));
    assert!(out.contains("stroke=\"#0000ff\""));
}

#[test]
fn a_deleted_symbol_struck_through_is_drawn_with_a_line_across_it() {
    let (prj, _, was) = deleted_symbol();
    let out = svg(&styled(prj, deleted_in_blue(Deleted::StruckThrough)));
    let blue: Vec<&str> = out.lines().filter(|l| l.contains("stroke=\"#0000ff\"")).collect();
    assert!(!blue.iter().any(|l| l.contains("stroke-dasharray")), "drawn as it was");
    let strokes: Vec<Vec<f32>> = blue.iter().filter(|l| l.starts_with("<line")).map(|l| numbers(l, &["x1", "y1", "x2", "y2"])).collect();
    // The line across: from the lower left to the upper right of what was drawn, wider than the symbol's box.
    let across = strokes.iter().max_by(|a, b| (a[2] - a[0]).total_cmp(&(b[2] - b[0]))).unwrap();
    assert!(across[0] <= was.min.x + 0.5 && across[2] >= was.max.x - 0.5 && across[1] > across[3], "{across:?} {was:?}");
}

#[test]
fn a_cloud_encloses_a_changed_item_and_no_other() {
    let prj = changed_demo();
    let s = &prj.pages[1].symbols[0];
    let symbol = s.bounds(&prj.symbol(&s.sym).unwrap());
    let prj = styled(prj, |style| {
        let rule = style.rules.get_mut(&Change::Changed).unwrap();
        rule.mark.cloud = Some(true);
        rule.mark.color = Some(BLUE);
    });
    let out = svg(&prj);
    let cloud = bounds_of(&points_in(&out.lines().filter(|l| l.starts_with("<polyline")).collect::<Vec<_>>().join("\n"), "#0000ff"));
    assert!(cloud.contains(symbol.min) && cloud.contains(symbol.max), "{cloud:?} around {symbol:?}");
    assert!(!cloud.contains(p(325.0, 200.0)), "the added wire has no cloud");
}

#[test]
fn a_page_marker_shows_on_a_changed_page_only() {
    let prj = styled(changed_demo(), |style| {
        style.page_marker = PageMarker::Margin;
        style.rules.get_mut(&Change::Page).unwrap().mark.color = Some(BLUE);
    });
    let width = crate::frame::of_page(&prj, 1).size().0;
    let page = |i: usize| crate::svg::page_svg_with(&prj, &Analysis::build(&prj), i);
    let marker = points_in(&page(1), "#0000ff");
    assert_eq!(marker.len(), 3, "one triangle");
    assert!(marker.iter().all(|q| q.dist(p(width - 8.0, 6.0)) < 3.0), "{marker:?}");
    for i in (0..prj.pages.len()).filter(|&i| i != 1) {
        assert!(!page(i).contains("#0000ff"), "page {i} has not changed");
    }
}

/// #1362: the project hides the revision triangles or gives them its own colour and size, over
/// what its style says.
#[test]
fn the_project_recolours_resizes_and_hides_the_revision_markers() {
    let svg_of = |look: MarkerLook| {
        let mut prj = changed_demo();
        prj.revision_marking.marker = look;
        crate::svg::page_svg_with(&prj, &Analysis::build(&prj), 1)
    };
    let triangles = |svg: &str| points_in(svg, "#00ff00").chunks(3).map(bounds_of).collect::<Vec<R>>();
    let normal = triangles(&svg_of(MarkerLook { color: Some([0, 255, 0]), ..MarkerLook::default() }));
    assert!(!normal.is_empty(), "the changed items have markers in the colour of the project");
    assert!(normal.iter().all(|r| (r.height() - MarkerLook::SIZE).abs() < 0.01), "{normal:?}");
    let big = triangles(&svg_of(MarkerLook { color: Some([0, 255, 0]), size: 7.6, ..MarkerLook::default() }));
    assert_eq!(big.len(), normal.len());
    assert!(big.iter().all(|r| (r.height() - 7.6).abs() < 0.01 && (r.width() - 2.0 * normal[0].width()).abs() < 0.01), "{big:?}");
    let hidden = svg_of(MarkerLook { hidden: true, color: Some([0, 255, 0]), ..MarkerLook::default() });
    assert!(triangles(&hidden).is_empty(), "no triangle at all");
    assert_eq!(MarkerLook { size: 100.0, ..MarkerLook::default() }.height(), 20.0, "sizes are kept in their range");
}
