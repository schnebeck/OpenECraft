use super::*;
use crate::analysis::Analysis;
use crate::geom::p;
use crate::graphics::Layer;
use crate::model::Wire;
use crate::svg::drawing_svg;

const HEAD: &str = "PIAFILEVERSION_2.0,CTBVER1,compress\r\npmzlibcodec";
/// "Use the colour of the object" as the files store it.
const OBJECT: i64 = -1006632961;

fn packed(head: &str, body: &str) -> Vec<u8> {
    let mut out = head.as_bytes().to_vec();
    out.extend_from_slice(&[0, 0, 1, 7]);
    out.extend(miniz_oxide::deflate::compress_to_vec_zlib(body.as_bytes(), 6));
    out
}

/// A colour-dependent table: colour 1 (red) prints blue at 0.5 mm, colour 7 (black)
/// prints red at 0.7 mm, colour 2 (yellow) is screened to 50 %, all others as the object.
fn ctb() -> Vec<u8> {
    let mut body = String::from("description=\"test\"\naci_table{\n 0=\"Color_1\"\n}\nscale_factor=1.0\nlineweight_table{\n 0=0.000\n 1=0.500\n 2=0.700\n}\nplot_style{\n");
    for n in 0..255 {
        let (color, lw, screen) = match n {
            0 => (0xC200_00FF_u32 as i64, 1, 100),
            1 => (OBJECT, 0, 50),
            6 => (0xC2FF_0000_u32 as i64, 2, 100),
            _ => (OBJECT, 0, 100),
        };
        body.push_str(&format!(" {n}{{\n  name=\"Color_{}\"\n  color={color}\n  mode_color={color}\n  screen={screen}\n  lineweight={lw}\n }}\n", n + 1));
    }
    body.push_str("}\n");
    packed(HEAD, &body)
}

fn stb() -> Vec<u8> {
    let body = "lineweight_table{\n 0=0.0\n 1=0.35\n}\nplot_style{\n 0{\n  name=\"Normal\"\n  color=-1006632961\n  screen=100\n  lineweight=0\n }\n 1{\n  name=\"Thick red\"\n  color=3271491584\n  screen=100\n  lineweight=1\n }\n}\n";
    packed("PIAFILEVERSION_2.0,STBVER1,compress\r\npmzlibcodec", body)
}

fn svg(prj: &Project, mode: OutputMode, layer: Option<&str>, ink: Ink) -> String {
    drawing_svg(20.0, 20.0, |d| {
        let mut pd = PlotDraw::new(d, prj, mode);
        pd.layer(layer);
        pd.line(p(0.0, 0.0), p(10.0, 0.0), 0.25, ink, false);
    })
}

#[test]
fn colour_table_is_read() {
    let t = parse(&ctb()).unwrap();
    assert!(t.color_dependent);
    assert_eq!(t.styles.len(), 255);
    assert_eq!(t.styles[0].color, Some([0, 0, 255]));
    assert_eq!(t.styles[0].weight, Some(0.5));
    assert_eq!(t.styles[1].screen, 50);
    assert_eq!(t.styles[1].color, None);
    assert_eq!(t.styles[6].color, Some([255, 0, 0]));
    assert_eq!(t.styles[6].weight, Some(0.7));
}

#[test]
fn named_table_and_plain_text_are_read() {
    let t = parse(&stb()).unwrap();
    assert!(!t.color_dependent);
    assert_eq!(t.styles[1].name, "Thick red");
    assert_eq!(t.styles[1].color, Some([0xff, 0, 0]));
    assert_eq!(t.styles[1].weight, Some(0.35));
    let plain = b"PIAFILEVERSION_2.0,STBVER1\r\nplot_style{\n 0{\n  name=\"A\"\n  screen=100\n }\n}\n";
    assert_eq!(parse(plain).unwrap().styles[0].name, "A");
    assert!(parse(b"not a table").is_err());
    assert!(parse(&packed(HEAD, "nothing=1\n")).is_err());
}

#[test]
fn colour_table_changes_colours_and_weights() {
    let prj = Project { plot_table: Some(parse(&ctb()).unwrap()), ..Default::default() };
    // Black is colour 7: red at 0.7 mm.
    let s = svg(&prj, OutputMode::Colour, None, Ink::Line);
    assert!(s.contains("stroke=\"#ff0000\" stroke-width=\"0.70\""), "{s}");
    // Red is colour 1: blue at 0.5 mm.
    let s = svg(&prj, OutputMode::Colour, None, Ink::Color([255, 0, 0]));
    assert!(s.contains("stroke=\"#0000ff\" stroke-width=\"0.50\""), "{s}");
    // Yellow (colour 2) keeps its colour but is screened to half.
    let s = svg(&prj, OutputMode::Colour, None, Ink::Color([255, 255, 0]));
    assert!(s.contains("stroke=\"#ffff80\" stroke-width=\"0.25\""), "{s}");
    // Paper stays paper.
    assert!(svg(&prj, OutputMode::BlackWhite, None, Ink::Paper).contains("stroke=\"#fff\""));
}

#[test]
fn named_table_follows_the_plot_style_of_the_layer() {
    let prj = Project {
        plot_table: Some(parse(&stb()).unwrap()),
        layers: vec![Layer { plot_style: "thick red".into(), ..Layer::new("Red") }, Layer::new("Other")],
        ..Default::default()
    };
    let s = svg(&prj, OutputMode::Colour, Some("Red"), Ink::Line);
    assert!(s.contains("stroke=\"#ff0000\" stroke-width=\"0.35\""), "{s}");
    let s = svg(&prj, OutputMode::Colour, Some("Other"), Ink::Line);
    assert!(s.contains("stroke=\"#000000\" stroke-width=\"0.25\""), "{s}");
    let s = svg(&prj, OutputMode::Colour, None, Ink::Line);
    assert!(s.contains("stroke=\"#000\" stroke-width=\"0.25\""), "{s}");
}

#[test]
fn output_modes() {
    let prj = Project::default();
    assert!(!PlotDraw::needed(&prj, OutputMode::Colour));
    let red = Ink::Color([255, 0, 0]);
    assert!(svg(&prj, OutputMode::Grey, None, red).contains("stroke=\"#4c4c4c\""));
    assert!(svg(&prj, OutputMode::BlackWhite, None, red).contains("stroke=\"#000000\""));
    assert!(svg(&prj, OutputMode::BlackWhite, None, Ink::Fill).contains("stroke=\"#ffffff\""));
    assert_eq!(OutputMode::parse("Gray"), Some(OutputMode::Grey));
    assert_eq!(OutputMode::parse("bw"), Some(OutputMode::BlackWhite));
    assert_eq!(OutputMode::parse("x"), None);
}

#[test]
fn aci_colours_round_trip() {
    for n in [1u8, 2, 3, 4, 5, 6, 8, 9, 30, 120, 250, 255] {
        assert_eq!(aci_of(aci_rgb(n)), n);
    }
    assert_eq!(aci_of([0, 0, 0]), 7);
    assert_eq!((aci_of([20, 20, 20]), aci_of([128, 128, 128]), aci_of([60, 60, 60])), (7, 8, 250), "a grey takes a grey index");
}

#[test]
fn page_exports_apply_the_table_and_the_mode() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 20, a: p(80., 60.), b: p(80., 140.), ..Default::default() });
    prj.fix_next_id();
    prj.plot_table = Some(parse(&ctb()).unwrap());
    let an = Analysis::build(&prj);
    let s = crate::svg::page_svg_mode(&prj, &an, 0, OutputMode::Colour);
    assert!(s.contains("stroke=\"#ff0000\" stroke-width=\"0.70\""));
    let plain = Project::default();
    let an = Analysis::build(&plain);
    assert!(!crate::svg::page_svg_mode(&plain, &an, 0, OutputMode::Colour).contains("#ff0000"));
}

#[test]
fn table_is_saved_with_the_project() {
    let prj = Project { plot_table: Some(parse(&stb()).unwrap()), ..Default::default() };
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(back.plot_table, prj.plot_table);
}

#[test]
fn explicit_colours_of_real_tables_are_read() {
    // Black as the monochrome tables store it, an index colour, and the object colour.
    assert_eq!(color_of("-16777216"), Some([0, 0, 0]));
    assert_eq!(color_of("-1"), None);
    assert_eq!(color_of(&OBJECT.to_string()), None);
    assert_eq!(color_of(&(0xC300_0001_u32 as i64).to_string()), Some([255, 0, 0]));
    assert_eq!(color_of(&(0xC200_00FF_u32 as i64).to_string()), Some([0, 0, 255]));
}

#[test]
fn colour_table_leaves_light_fills_to_the_mode() {
    let mut body = String::from("lineweight_table{\n 0=0.0\n}\naci_table{\n}\nplot_style{\n");
    for n in 0..255 {
        body.push_str(&format!(" {n}{{\n  name=\"Color_{}\"\n  color=-16777216\n  screen=100\n  lineweight=0\n }}\n", n + 1));
    }
    body.push_str("}\n");
    let prj = Project { plot_table: Some(parse(&packed(HEAD, &body)).unwrap()), ..Default::default() };
    assert!(svg(&prj, OutputMode::Colour, None, Ink::Color([255, 0, 0])).contains("stroke=\"#000000\""));
    assert!(svg(&prj, OutputMode::Colour, None, Ink::Plate).contains("stroke=\"#f2f2f2\""));
    assert!(svg(&prj, OutputMode::Colour, None, Ink::Fill).contains("stroke=\"#dcdcdc\""));
    assert!(svg(&prj, OutputMode::BlackWhite, None, Ink::Fill).contains("stroke=\"#ffffff\""));
}

#[test]
fn print_document_takes_the_mode() {
    let prj = Project::default();
    let an = Analysis::build(&prj);
    let colour = crate::svg::print_document_pages(&prj, &an, &[0], OutputMode::Colour);
    let bw = crate::svg::print_document_pages(&prj, &an, &[0], OutputMode::BlackWhite);
    assert!(colour.contains("#555") && !bw.contains("#555"));
}

#[test]
fn a_table_of_a_standard_is_drawn_with_and_not_edited_in_general() {
    let mut prj = Project::default();
    assert!(!PlotDraw::needed(&prj, OutputMode::Colour));
    prj.standards.libraries.entry("acme".into()).or_default().plot_style_table = Some(crate::model::graphics::PlotTable::default());
    prj.standards.order = vec!["acme".into()];
    assert!(PlotDraw::needed(&prj, OutputMode::Colour), "the table of a standard counts");
    let refused = prj.refuse_shadowed("plot_style_table", crate::model::standards::ONE).unwrap_err();
    assert!(refused.contains("acme") && refused.contains("plot style table"), "{refused}");
    prj.standards.order.clear();
    assert!(!PlotDraw::needed(&prj, OutputMode::Colour) && prj.refuse_shadowed("plot_style_table", crate::model::standards::ONE).is_ok());
}

#[test]
fn items_and_sizes_reach_the_drawing_below() {
    #[derive(Default)]
    struct Marks(Vec<(Option<u64>, Option<f32>)>);
    impl Draw for Marks {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, _: P, _: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {}
        fn item(&mut self, id: Option<u64>) {
            self.0.push((id, None));
        }
        fn detail(&mut self, size: Option<f32>) {
            self.0.push((None, size));
        }
    }
    let prj = Project::default();
    let mut m = Marks::default();
    let mut pd = PlotDraw::new(&mut m, &prj, OutputMode::Grey);
    pd.item(Some(7));
    pd.detail(Some(2.5));
    assert_eq!(m.0, [(Some(7), None), (None, Some(2.5))]);
}
