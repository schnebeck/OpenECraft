use openecraft_core::render::*;

use openecraft_core::geom::P;
use openecraft_core::model::*;
use openecraft_core::symbols::Anchor;

#[derive(Default)]
struct Rec {
    rects: Vec<(P, P)>,
    texts: Vec<(P, String, f32, Anchor)>,
    styled: Vec<(P, String, TextStyle)>,
    polys: Vec<(Vec<P>, Ink, bool)>,
    urls: Vec<(P, P, String)>,
    lines: Vec<Ink>,
    line_positions: Vec<(P,P)>,
    page_links: Vec<(P,P,usize)>,
    images: Vec<(String, [P; 4])>,
    now: Option<String>,
    line_layers: Vec<Option<String>>,
    text_inks: Vec<(String, Ink)>,
}

#[test]
fn graphical_plug_diagram_and_plc_assignment() {
    use openecraft_core::forms::ReportForm;
    use openecraft_core::model::ReportKind;
    let mut prj = openecraft_core::sample::demo_project();
    for kind in [ReportKind::PlugDiagram, ReportKind::PlcAssignment] {
        prj.forms.reports.insert(kind.into(), ReportForm { graphic: true, ..Default::default() });
    }
    let at = prj.pages.len();
    openecraft_core::ops::add_page(&mut prj, PageKind::Report(ReportKind::PlugDiagram.into()), at);
    openecraft_core::ops::add_page(&mut prj, PageKind::Report(ReportKind::PlcAssignment.into()), at + 1);
    let an = openecraft_analysis::builtin_analysis(&prj);
    for (page, heading) in [(at, "Socket side"), (at + 1, "Inputs from")] {
        let table = openecraft_core::report_blocks::page_table(&prj, &an, page).unwrap();
        assert!(table.graphic);
        let mut d = Rec::default();
        draw_page(&mut d, &prj, &an.index, &an, page, &Opts::default());
        let texts: Vec<&str> = d.texts.iter().map(|t| t.1.as_str()).collect();
        assert!(texts.contains(&heading), "{texts:?}");
        if let Some(first) = table.rows.first() {
            assert!(texts.contains(&first[0].as_str()), "group heading {}", first[0]);
        }
    }
    let plc = openecraft_core::report_blocks::page_table(&prj, &an, at + 1).unwrap();
    assert!(!plc.rows.is_empty(), "the demo has PLC points");
    assert!(openecraft_core::report_blocks::has_graphic(ReportKind::PlugDiagram) && openecraft_core::report_blocks::has_graphic(ReportKind::PlcAssignment));
}

#[test]
fn graphical_terminal_and_cable_diagrams() {
    use openecraft_core::forms::ReportForm;
    use openecraft_core::model::ReportKind;
    let mut prj = openecraft_core::sample::demo_project();
    for t in ["1", "2"] {
        openecraft_core::strips::set_jumper(&mut prj, "-X1", t, 1);
    }
    for kind in [ReportKind::TerminalDiagram, ReportKind::CableDiagram] {
        prj.forms.reports.insert(kind.into(), ReportForm { graphic: true, ..Default::default() });
    }
    let at = prj.pages.len();
    openecraft_core::ops::add_page(&mut prj, PageKind::Report(ReportKind::TerminalDiagram.into()), at);
    openecraft_core::ops::add_page(&mut prj, PageKind::Report(ReportKind::CableDiagram.into()), at + 1);
    let an = openecraft_analysis::builtin_analysis(&prj);
    let table = openecraft_core::report_blocks::page_table(&prj, &an, at).unwrap();
    assert!(table.graphic);
    assert_eq!(table.per_page, openecraft_core::report_blocks::GRAPHIC_ROWS_PER_PAGE);

    let mut d = Rec::default();
    draw_page(&mut d, &prj, &an.index, &an, at, &Opts::default());
    let texts: Vec<&str> = d.texts.iter().map(|t| t.1.as_str()).collect();
    assert!(texts.contains(&"-X1"), "strip heading");
    for label in ["1", "2", "3", "PE"] {
        assert!(texts.contains(&label), "terminal {label}");
    }
    assert!(texts.iter().any(|t| t.starts_with("Plug-in jumper")), "jumper listed below: {texts:?}");
    // A box per terminal (4) and a bar per end bracket / end plate (4), and the frame.
    assert!(d.rects.len() >= 8, "{} boxes", d.rects.len());
    assert!(!texts.contains(&"External (top)"), "no table header");

    let mut d = Rec::default();
    draw_page(&mut d, &prj, &an.index, &an, at + 1, &Opts::default());
    let texts: Vec<&str> = d.texts.iter().map(|t| t.1.as_str()).collect();
    assert!(texts.iter().any(|t| t.starts_with("-W1")), "cable band heading: {texts:?}");

    // Without the switch the table is drawn.
    prj.forms.reports.clear();
    let an = openecraft_analysis::builtin_analysis(&prj);
    assert!(!openecraft_core::report_blocks::page_table(&prj, &an, at).unwrap().graphic);
    assert!(openecraft_core::report_blocks::has_graphic(ReportKind::CableDiagram) && !openecraft_core::report_blocks::has_graphic(ReportKind::DeviceList));
}

impl Draw for Rec {
    fn line(&mut self, a: P, b: P, _: f32, ink: Ink, _: bool) {
        self.lines.push(ink);
        self.line_positions.push((a,b));
        self.line_layers.push(self.now.clone());
    }
    fn poly(&mut self, pts: &[P], _: bool, _: f32, ink: Ink, fill: bool) {
        self.polys.push((pts.to_vec(), ink, fill));
    }
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, _: VAnchor, _: Ink) {
        self.texts.push((pos, text.into(), size, h));
    }
    fn styled_text(&mut self, pos: P, text: &str, style: &TextStyle, ink: Ink) {
        self.styled.push((pos, text.into(), *style));
        self.text_inks.push((text.into(), ink));
        self.text(pos, text, style.size, style.h, style.v, ink);
    }
    fn rect(&mut self, a: P, b: P, _: f32, _: Ink, _: bool) {
        self.rects.push((a, b));
    }
    fn link_url(&mut self, min: P, max: P, url: &str) {
        self.urls.push((min, max, url.into()));
    }
    fn link(&mut self, min:P, max:P, page:usize) { self.page_links.push((min,max,page)); }
    fn layer(&mut self, name: Option<&str>) { self.now = name.map(String::from); }
    fn image_quad(&mut self, img: &ImageItem, corners: &[P; 4]) {
        self.images.push((img.file.name.clone(), *corners));
    }
}

/// The demo project with a graphical terminal diagram page (colours on or off) and the
/// recording of its drawing.
fn terminal_diagram_drawing(colors: bool, jumpers: &[(&str, u32)], kinds: &[(u32, openecraft_core::model::JumperKind)]) -> Rec {
    use openecraft_core::model::ReportKind;
    let mut prj = openecraft_core::sample::demo_project();
    for (t, j) in jumpers {
        openecraft_core::strips::set_jumper(&mut prj, "-X1", t, *j);
    }
    for (j, k) in kinds {
        openecraft_core::strips::set_jumper_kind(&mut prj, "-X1", *j, *k).unwrap();
    }
    let at = prj.pages.len();
    openecraft_core::ops::add_page(&mut prj, PageKind::Report(ReportKind::TerminalDiagram.into()), at);
    let view = &mut prj.pages[at].report.get_or_insert_with(Default::default).view;
    view.graphic = Some(true);
    view.colors = colors;
    let an = openecraft_analysis::builtin_analysis(&prj);
    let mut d = Rec::default();
    draw_page(&mut d, &prj, &an.index, &an, at, &Opts::default());
    d
}

/// The terminal diagram names the conductor of every terminal, so that a black and white
/// print loses nothing; in colours its wires follow IEC 60445 (PE green and yellow), else
/// everything is black.
#[test]
fn terminal_diagram_shows_conductors_black_or_in_colours() {
    let black = terminal_diagram_drawing(false, &[], &[]);
    let texts: Vec<&str> = black.texts.iter().map(|t| t.1.as_str()).collect();
    assert!(texts.contains(&"PE"), "the conductor written at the terminal: {texts:?}");
    assert!(!black.lines.iter().any(|i| matches!(i, Ink::Color(_))), "black as printed");
    let colours = terminal_diagram_drawing(true, &[], &[]);
    assert!(colours.lines.contains(&Ink::Color([0, 140, 60])) && colours.lines.contains(&Ink::Color([230, 200, 0])), "PE green and yellow");
}

/// Two jumpers of one strip (1 – 3 and 2 – PE) lie on the boxes on tracks of their own,
/// and the legend names their kind.
#[test]
fn jumpers_lie_on_the_terminals_on_tracks_of_their_own() {
    use openecraft_core::model::JumperKind;
    let d = terminal_diagram_drawing(false, &[("1", 1), ("3", 1), ("2", 2), ("PE", 2)], &[(1, JumperKind::Wire), (2, JumperKind::Busbar)]);
    // The vertical lines of the jumpers: one x per jumper.
    let mut xs: Vec<i32> = d.lines.iter().zip(&d.line_positions).filter(|(ink, (a, b))| **ink == Ink::Line && (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() > 3.0).map(|(_, (a, _))| (a.x * 10.0) as i32).collect();
    xs.sort();
    xs.dedup();
    assert!(xs.len() >= 2, "two jumpers on two tracks: {xs:?}");
    // On the boxes: between the left and right edge of a terminal box.
    let boxes: Vec<(f32, f32)> = d.rects.iter().map(|(a, b)| (a.x.min(b.x), a.x.max(b.x))).filter(|(l, r)| (r - l - 18.0).abs() < 0.1).collect();
    assert!(!boxes.is_empty());
    assert!(xs.iter().all(|x| boxes.iter().any(|(l, r)| (*x as f32 / 10.0) > *l && (*x as f32 / 10.0) < *r)), "{xs:?} {boxes:?}");
    let texts: Vec<&str> = d.texts.iter().map(|t| t.1.as_str()).collect();
    assert!(texts.contains(&"Wire jumper") && texts.contains(&"Busbar bridge"), "legend: {texts:?}");
}

/// Plan 4.6 PR 3: a new prefix rewrites every tag shown on every page at once; the tags
/// stay stored in the default notation, so no page file changes.
#[test]
fn the_notation_of_the_project_rewrites_every_tag_shown_but_no_page_file() {
    use openecraft_core::structure::Aspect;
    let before = openecraft_core::sample::demo_project();
    let tagged: Vec<usize> = (0..before.pages.len()).filter(|&i| before.pages[i].kind == PageKind::Schematic && before.pages[i].symbols.iter().any(|s| !s.tag.is_empty())).collect();
    assert!(!tagged.is_empty());
    let mut prj = before.clone();
    prj.structures.notation.set(Aspect::Product, Some("!"), None);
    for &i in &tagged {
        let (old, new) = (openecraft_analysis::page_svg(&before, i), openecraft_analysis::page_svg(&prj, i));
        assert!(!old.contains(">!") && new.contains(">!"), "page {}", before.pages[i].name);
    }
    let (changed, _) = openecraft_core::storage::split_since(&prj, Some(&before)).unwrap();
    assert!(!changed.is_empty() && changed.keys().all(|f| !f.starts_with("pages/")), "{:?}", changed.keys().collect::<Vec<_>>());
    assert_eq!(prj.pages, before.pages);
}
