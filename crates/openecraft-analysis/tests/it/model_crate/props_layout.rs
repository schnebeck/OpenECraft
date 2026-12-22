#![allow(unused_imports)]
use openecraft_core::props::layout::*;
// uses of the module
use openecraft_core::props::*;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_core::model::*;
use openecraft_core::symlib::Symbols;
use std::sync::OnceLock;
use openecraft_core::props::*;
use openecraft_core::frame;
use openecraft_core::geom::R;
use openecraft_core::symbols::{Anchor, SymbolDef};
use openecraft_core::text::{est_width, rotate, TextStyle};
use std::collections::HashMap;
use openecraft_core::geom::{p, P};
use openecraft_core::properties::{self, DataType, ObjectClass, PropDef};
use openecraft_core::render::{Draw, Ink};

fn project(props: Vec<PlacedProp>) -> Project {
    let mut prj = Project::default();
    prj.devices.insert("-K1".into(), DeviceData { description: "Main contactor".into(), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 50, sym: "coil".into(), tag: "-K1".into(), props, ..Default::default() });
    prj
}

fn placed(f: impl FnOnce(&mut PlacedProp)) -> PlacedProp {
    let mut pp = PlacedProp { key: "device.description".into(), offset: p(30.0, 40.0), ..Default::default() };
    f(&mut pp);
    pp
}

/// The `<text>` elements of the page that show something with `needle`.
fn texts(prj: &Project, needle: &str) -> Vec<String> {
    openecraft_core::svg::page_svg_with(prj, &openecraft_core::analysis::Analysis::build(prj), 0).lines().filter(|l| l.starts_with("<text") && l.contains(needle)).map(String::from).collect()
}

fn one(f: impl FnOnce(&mut PlacedProp)) -> Vec<String> {
    texts(&project(vec![placed(f)]), "Main")
}

fn laid_out(prj: &Project) -> Vec<Placed> {
    layout(prj, 0, &prj.pages[0].symbols[0], None).into_iter().flatten().collect()
}

const PLAIN: &str = r##"<text x="30.00" y="40.78" font-size="2.79" text-anchor="start" fill="#000">Main contactor</text>"##;

#[test]
fn a_file_without_the_settings_loads_and_draws_as_before() {
    let old: PlacedProp = serde_json::from_str(r#"{"key":"device.description","offset":{"x":30.0,"y":40.0},"size":2.0}"#).unwrap();
    assert_eq!(old, placed(|_| {}));
    assert_eq!(texts(&project(vec![old.clone()]), "Main"), vec![PLAIN.to_string()]);
    // The defaults are not written, so the file stays as it was.
    let json = serde_json::to_value(&old).unwrap();
    let mut keys: Vec<&String> = json.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["key", "offset", "size"]);
    let prj = Project::from_json(&project(vec![old.clone()]).to_json()).unwrap();
    assert_eq!(prj.pages[0].symbols[0].props, vec![old]);
}

#[test]
fn the_settings_are_saved_and_read_again() {
    let pp = placed(|pp| {
        pp.text = PropText { font: PropFont::Mono, width_factor: 0.8, bold: true, color: Some([1, 2, 3]), layer: "Texts".into(), hidden: true, ..Default::default() };
        pp.format = PropFormat { valign: PropVAlign::Bottom, angle: 45.0, line_spacing: 2.0, dock_gap: 1.5, languages: PropLanguages::One("de".into()) };
        pp.text_box = PropBox { size: PropBoxSize::Fitted, frame: true, fill: true, leader: true };
        pp.fit = PropFit { width: 20.0, height: 8.0, join_lines: true, no_hyphen: true, shrink: true };
        pp.value = PropValueFormat { unit: "W".into(), decimals: Some(2), blank_zero: true, date: DateFormat::Mdy };
        pp.position = PropPosition { dock: Some(Dock { to: "x".into(), side: DockSide::Left }), centring: 2, base: PropBase::Pin(1), x_from_column: true, y_from_row: true };
    });
    let back: PlacedProp = serde_json::from_str(&serde_json::to_string(&pp).unwrap()).unwrap();
    assert_eq!(back, pp);
}

// ---------------------------------------------------------------------- text

#[test]
fn font_draws_the_mono_family() {
    assert_eq!(one(|_| {}), vec![PLAIN.to_string()]);
    let mono = one(|pp| pp.text.font = PropFont::Mono);
    // Courier New: capitals 1170/2048 em, so the em of a 2 mm text is 3.5 mm.
    assert!(mono[0].contains("font-family=\"Courier New, Courier, monospace\"") && mono[0].contains("font-size=\"3.50\""), "{mono:?}");
}

#[test]
fn width_factor_stretches_the_letters() {
    let narrow = one(|pp| pp.text.width_factor = 0.8);
    assert!(narrow[0].contains("scale(0.800 1)"), "{narrow:?}");
    let wide = one(|pp| pp.text.width_factor = 1.2);
    assert!(wide[0].contains("scale(1.200 1)"), "{wide:?}");
    // A factor a text cannot have is the usual width.
    assert_eq!(one(|pp| pp.text.width_factor = 0.0), vec![PLAIN.to_string()]);
}

#[test]
fn bold_italic_and_underline_are_drawn() {
    assert!(one(|pp| pp.text.bold = true)[0].contains("font-weight=\"bold\""));
    assert!(one(|pp| pp.text.italic = true)[0].contains("font-style=\"italic\""));
    assert!(one(|pp| pp.text.underline = true)[0].contains("text-decoration=\"underline\""));
}

#[test]
fn colour_is_the_ink_of_the_text() {
    let red = one(|pp| pp.text.color = Some([255, 0, 0]));
    assert!(red[0].contains("fill=\"#ff0000\""), "{red:?}");
}

#[derive(Default)]
struct Layers {
    layers: Vec<Option<String>>,
    texts: Vec<String>,
}

impl Draw for Layers {
    fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
    fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, _: P, text: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {
        self.texts.push(format!("{}:{text}", self.layers.last().cloned().flatten().unwrap_or_default()));
    }
    fn layer(&mut self, name: Option<&str>) {
        self.layers.push(name.map(String::from));
    }
}

#[test]
fn layer_is_set_while_the_text_is_drawn_and_a_hidden_layer_hides_it() {
    let mut prj = project(vec![placed(|pp| pp.text.layer = "Notes".into())]);
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let mut rec = Layers::default();
    openecraft_core::render::draw_page(&mut rec, &prj, &an.index, &an, 0, &Default::default());
    assert!(rec.texts.contains(&"Notes:Main contactor".to_string()), "{:?}", rec.texts);
    assert_eq!(rec.layers.last(), Some(&None));
    prj.layers.push(openecraft_core::graphics::Layer { name: "Notes".into(), visible: false, ..Default::default() });
    assert!(texts(&prj, "Main").is_empty());
}

#[test]
fn hidden_texts_are_placed_but_not_drawn() {
    assert!(one(|pp| pp.text.hidden = true).is_empty());
    let prj = project(vec![placed(|pp| pp.text.hidden = true)]);
    let l = laid_out(&prj);
    assert_eq!(l.len(), 1);
    assert!(!l[0].visible);
}

#[test]
fn the_size_is_the_height_of_the_capitals() {
    let big = one(|pp| pp.size = 3.5);
    assert!(big[0].contains(&format!("font-size=\"{:.2}\"", openecraft_core::text_height::em(3.5, openecraft_core::text_height::ARIAL_CAP))), "{big:?}");
    assert_ne!(big, vec![PLAIN.to_string()]);
}

#[test]
fn the_name_is_shown_in_front_of_the_value() {
    let shown = one(|pp| pp.name = true);
    assert!(shown[0].contains(": Main contactor"), "{shown:?}");
}

// -------------------------------------------------------------------- format

#[test]
fn the_vertical_alignment_moves_the_text_against_its_position() {
    let y = |valign| {
        let t = one(|pp| pp.format.valign = valign);
        let at = t[0].find("y=\"").unwrap() + 3;
        t[0][at..].split('"').next().unwrap().parse::<f32>().unwrap()
    };
    assert_eq!(y(PropVAlign::Middle), 40.78);
    assert_eq!(y(PropVAlign::Top), 42.18);
    assert_eq!(y(PropVAlign::Baseline), 40.0);
    assert_eq!(y(PropVAlign::Bottom), 39.38);
}

#[test]
fn the_horizontal_alignment_is_the_anchor() {
    assert!(one(|pp| pp.anchor = Anchor::Center)[0].contains("text-anchor=\"middle\""));
    assert!(one(|pp| pp.anchor = Anchor::Right)[0].contains("text-anchor=\"end\""));
}

#[test]
fn the_angle_turns_the_text_around_its_position() {
    let turned = one(|pp| pp.format.angle = 90.0);
    assert!(turned[0].contains("rotate(-90.00 30.00 40.00)"), "{turned:?}");
}

#[test]
fn line_spacing_sets_the_distance_of_the_lines() {
    let ys = |spacing: f32| {
        let mut prj = project(vec![placed(|pp| pp.format.line_spacing = spacing)]);
        prj.devices.get_mut("-K1").unwrap().description = "Main one\nMain two".into();
        let l = laid_out(&prj);
        l[0].lines.iter().map(|(q, _)| q.y).collect::<Vec<_>>()
    };
    let usual = ys(LINE_SPACING);
    assert!((usual[1] - usual[0] - 2.8).abs() < 1e-4, "{usual:?}");
    let wide = ys(2.0);
    assert!((wide[1] - wide[0] - 4.0).abs() < 1e-4, "{wide:?}");
}

fn translated() -> Project {
    let mut prj = project(vec![placed(|_| {})]);
    prj.languages.targets = vec!["de".into()];
    prj.languages.dictionary.insert("Main contactor".into(), [("de".to_string(), "Hauptschuetz".to_string())].into());
    prj
}

#[test]
fn languages_are_shown_stacked_side_by_side_one_or_neutral() {
    let with = |languages: PropLanguages, name: bool| {
        let mut prj = translated();
        prj.pages[0].symbols[0].props[0].format.languages = languages;
        prj.pages[0].symbols[0].props[0].name = name;
        let s = &prj.pages[0].symbols[0];
        openecraft_core::props::text(&prj, 0, s, &s.props[0])
    };
    assert_eq!(with(PropLanguages::Source, false), "Main contactor");
    assert_eq!(with(PropLanguages::Stacked, false), "Main contactor\nHauptschuetz");
    assert_eq!(with(PropLanguages::SideBySide, false), "Main contactor / Hauptschuetz");
    assert_eq!(with(PropLanguages::One("de".into()), false), "Hauptschuetz");
    assert!(with(PropLanguages::Neutral, true) == "Main contactor");
    // The value is translated with the property name in front.
    let named = with(PropLanguages::One("de".into()), true);
    assert!(named.ends_with(": Hauptschuetz"), "{named}");
    assert!(with(PropLanguages::Stacked, true).contains(": Hauptschuetz"));
    // Stacked texts are drawn as two lines.
    let mut prj = translated();
    prj.pages[0].symbols[0].props[0].format.languages = PropLanguages::Stacked;
    assert_eq!(laid_out(&prj)[0].lines.len(), 2);
    assert_eq!(texts(&prj, "Hauptschuetz").len(), 1);
}

// ------------------------------------------------------------------ text box

fn polygons(prj: &Project) -> Vec<String> {
    openecraft_core::svg::page_svg_with(prj, &openecraft_core::analysis::Analysis::build(prj), 0).lines().filter(|l| l.starts_with("<polygon")).map(String::from).collect()
}

#[test]
fn frame_and_fill_draw_the_text_box() {
    let base = polygons(&project(vec![placed(|_| {})])).len();
    let framed = polygons(&project(vec![placed(|pp| pp.text_box.frame = true)]));
    assert_eq!(framed.len(), base + 1);
    let filled = polygons(&project(vec![placed(|pp| pp.text_box.fill = true)]));
    assert_eq!(filled.len(), base + 1);
    assert!(filled.iter().any(|l| l.contains("fill=\"#fff\"")), "{filled:?}");
}

#[test]
fn the_text_box_is_the_project_margin_or_fitted() {
    let area = |size| {
        let prj = project(vec![placed(|pp| {
            pp.text_box = PropBox { size, frame: true, ..Default::default() };
        })]);
        laid_out(&prj)[0].bounds
    };
    let fitted = area(PropBoxSize::Fitted);
    let project_box = area(PropBoxSize::Project);
    assert!((project_box.width() - fitted.width() - 2.0 * 0.25 * 2.0).abs() < 1e-3);
    assert!((project_box.height() - fitted.height() - 2.0 * 0.25 * 2.0).abs() < 1e-3);
}

#[test]
fn the_leader_line_joins_the_box_and_the_symbol() {
    let lines = |leader: bool| {
        let prj = project(vec![placed(|pp| {
            pp.offset = p(60.0, 80.0);
            pp.text_box.leader = leader;
        })]);
        openecraft_core::svg::page_svg_with(&prj, &openecraft_core::analysis::Analysis::build(&prj), 0).lines().filter(|l| l.starts_with("<line")).count()
    };
    assert_eq!(lines(true), lines(false) + 1);
}

// -------------------------------------------------------------- alignment box

fn lines_of(f: impl FnOnce(&mut PlacedProp), text: &str) -> Vec<String> {
    let mut prj = project(vec![placed(f)]);
    prj.devices.get_mut("-K1").unwrap().description = text.into();
    laid_out(&prj)[0].lines.iter().map(|(_, t)| t.clone()).collect()
}

#[test]
fn a_fixed_width_wraps_the_text() {
    assert_eq!(lines_of(|_| {}, "Main contactor of the pump").len(), 1);
    let wrapped = lines_of(|pp| pp.fit.width = 20.0, "Main contactor of the pump");
    assert!(wrapped.len() > 1, "{wrapped:?}");
    assert_eq!(wrapped.join(" "), "Main contactor of the pump");
}

#[test]
fn a_fixed_height_leaves_out_the_lines_below_it() {
    let text = "one\ntwo\nthree\nfour";
    assert_eq!(lines_of(|_| {}, text).len(), 4);
    // 2 high lines of 2.8 mm: 2.8 + 2.8 = 5.6.
    assert_eq!(lines_of(|pp| pp.fit.height = 5.6, text), ["one", "two"]);
    assert_eq!(lines_of(|pp| pp.fit.height = 1.0, text), ["one"]);
}

#[test]
fn line_breaks_can_be_removed() {
    assert_eq!(lines_of(|_| {}, "one\ntwo"), ["one", "two"]);
    assert_eq!(lines_of(|pp| pp.fit.join_lines = true, "one\ntwo"), ["one two"]);
}

#[test]
fn long_words_are_divided_unless_hyphenation_is_off() {
    let word = "Supercalifragilistic";
    let divided = lines_of(|pp| pp.fit.width = 12.0, word);
    assert!(divided.len() > 1 && divided[0].ends_with('-'), "{divided:?}");
    assert_eq!(divided.iter().map(|l| l.trim_end_matches('-')).collect::<String>(), word);
    assert_eq!(lines_of(|pp| { pp.fit.width = 12.0; pp.fit.no_hyphen = true; }, word), [word]);
}

#[test]
fn shrinking_makes_the_text_fit_the_box() {
    let size = |f: fn(&mut PlacedProp)| {
        let prj = project(vec![placed(f)]);
        laid_out(&prj)[0].style.size
    };
    assert_eq!(size(|_| {}), 2.0);
    assert_eq!(size(|pp| pp.fit.width = 100.0), 2.0);
    // Without shrinking the text is wrapped, with it the text stays on one line, smaller.
    let narrow = size(|pp| { pp.fit.width = 10.0; pp.fit.shrink = true; });
    assert!(narrow < 2.0, "{narrow}");
    let prj = project(vec![placed(|pp| { pp.fit.width = 10.0; pp.fit.shrink = true; })]);
    let l = &laid_out(&prj)[0];
    assert_eq!(l.lines.len(), 1);
    assert!(l.bounds.width() <= 10.0 + 1e-3);
    let drawn = texts(&prj, "Main");
    assert!(drawn[0].contains(&format!("font-size=\"{:.2}\"", openecraft_core::text_height::em(narrow, openecraft_core::text_height::ARIAL_CAP))), "{drawn:?}");
}

// ------------------------------------------------------------- value and unit

fn value_project(ty: DataType, group: &str, unit: &str, value: &str, f: impl FnOnce(&mut PropValueFormat)) -> (Project, String) {
    let mut prj = project(vec![]);
    let def = PropDef { key: "user.v".into(), name: "Value".into(), class: ObjectClass::Device, ty, unit_group: group.into(), unit: unit.into(), ..Default::default() };
    properties::define(&mut prj, def).unwrap();
    properties::set(&mut prj, &properties::Object::Device("-K1".into()), "user.v", value).unwrap();
    let mut pp = placed(|_| {});
    pp.key = "user.v".into();
    f(&mut pp.value);
    prj.pages[0].symbols[0].props.push(pp);
    let t = openecraft_core::props::text(&prj, 0, &prj.pages[0].symbols[0], &prj.pages[0].symbols[0].props[0]);
    (prj, t)
}

#[test]
fn the_unit_and_the_decimal_places_change_the_text() {
    assert_eq!(value_project(DataType::Quantity, "power", "kW", "5,5 kW", |_| {}).1, "5.5 kW");
    assert_eq!(value_project(DataType::Quantity, "power", "kW", "5,5 kW", |f| f.unit = "W".into()).1, "5500 W");
    assert_eq!(value_project(DataType::Quantity, "power", "kW", "5,5 kW", |f| f.decimals = Some(2)).1, "5.50 kW");
    let (prj, _) = value_project(DataType::Quantity, "power", "kW", "5,5 kW", |f| f.unit = "W".into());
    assert_eq!(texts(&prj, "5500 W").len(), 1);
    assert_eq!(value_project(DataType::Real, "", "A", "2.345", |f| f.decimals = Some(1)).1, "2.3 A");
}

#[test]
fn zero_can_be_blank() {
    assert_eq!(value_project(DataType::Quantity, "power", "kW", "0 kW", |_| {}).1, "0 kW");
    assert_eq!(value_project(DataType::Quantity, "power", "kW", "0 kW", |f| f.blank_zero = true).1, "");
    let (prj, _) = value_project(DataType::Real, "", "A", "0", |f| f.blank_zero = true);
    assert!(texts(&prj, "0 A").is_empty());
}

#[test]
fn dates_and_times_follow_the_format() {
    let date = |format| value_project(DataType::Date, "", "", "2026-12-01", |f| f.date = format).1;
    assert_eq!(date(DateFormat::Iso), "2026-12-01");
    assert_eq!(date(DateFormat::Dmy), "01.12.2026");
    assert_eq!(date(DateFormat::Mdy), "12/01/2026");
    let time = value_project(DataType::DateTime, "", "", "2026-12-01T14:30", |f| f.date = DateFormat::Dmy).1;
    assert_eq!(time, "01.12.2026 14:30");
}

// ------------------------------------------------------------------ position

#[test]
fn the_offset_moves_the_text_from_the_base_point() {
    let at = |base: PropBase| {
        let prj = project(vec![placed(|pp| {
            pp.offset = p(1.0, 2.0);
            pp.position.base = base;
        })]);
        laid_out(&prj)[0].anchor
    };
    assert_eq!(at(PropBase::Insertion), p(1.0, 2.0));
    let prj = project(vec![]);
    let symbols = prj.symbol_table();
    let def = symbols.get("coil").unwrap();
    let s = &prj.pages[0].symbols[0];
    let centre = s.bounds(&def).center();
    let pin = def.pin_world(1, s.pos, s.rot, s.mirror);
    let with = |base| {
        let mut prj = project(vec![placed(|pp| {
            pp.offset = p(1.0, 2.0);
            pp.position.base = base;
        })]);
        prj.pages[0].symbols[0].pos = s.pos;
        layout(&prj, 0, &prj.pages[0].symbols[0], Some(&def))[0].clone().unwrap().anchor
    };
    assert_eq!(with(PropBase::Centre), centre + p(1.0, 2.0));
    assert_eq!(with(PropBase::Pin(1)), pin + p(1.0, 2.0));
}

#[test]
fn x_and_y_can_come_from_the_column_and_row_of_the_page_path() {
    let prj = project(vec![placed(|pp| {
        pp.offset = p(0.0, 0.0);
        pp.position.x_from_column = true;
        pp.position.y_from_row = true;
    })]);
    let frame = openecraft_core::frame::of_page(&prj, 0);
    let at = laid_out(&prj)[0].anchor;
    let s = &prj.pages[0].symbols[0];
    let column = frame.column_index(s.pos) as f32;
    let row = frame.row_index(s.pos) as f32;
    assert!((at.x - (frame.area().min.x + (column + 0.5) * frame.column_width())).abs() < 1e-3);
    assert!((at.y - (frame.area().min.y + (row + 0.5) * frame.row_height())).abs() < 1e-3);
    // Only X: Y stays where the offset puts it.
    let prj = project(vec![placed(|pp| pp.position.x_from_column = true)]);
    assert_eq!(laid_out(&prj)[0].anchor.y, 40.0);
}

#[test]
fn x_and_y_from_the_column_and_row_follow_the_path_areas_of_the_frame() {
    let mut prj = project(vec![placed(|pp| {
        pp.offset = p(0.0, 0.0);
        pp.position.x_from_column = true;
        pp.position.y_from_row = true;
    })]);
    let free = openecraft_core::frame::PlotFrame { name: "Free".into(), column_areas: vec![[0.0, 1000.0]], row_areas: vec![[0.0, 600.0]], ..Default::default() };
    openecraft_core::frame::set(&mut prj, free).unwrap();
    prj.forms.default_frame = "Free".into();
    let at = laid_out(&prj)[0].anchor;
    assert!((at.x - 500.0).abs() < 1e-3 && (at.y - 300.0).abs() < 1e-3, "{at:?}");
}

fn docked(key: &str, side: DockSide, to: &str) -> PlacedProp {
    PlacedProp {
        key: key.into(),
        offset: p(0.0, 0.0),
        position: PropPosition { dock: Some(Dock { to: to.into(), side }), ..Default::default() },
        ..Default::default()
    }
}

fn docking_project(props: Vec<PlacedProp>) -> Project {
    let mut prj = project(props);
    prj.devices.get_mut("-K1").unwrap().description = "Main contactor".into();
    prj
}

#[test]
fn docked_texts_sit_against_the_text_they_are_docked_to() {
    let prj = docking_project(vec![placed(|_| {}), docked("device.type_numbers", DockSide::Below, "device.description")]);
    let mut prj = prj;
    prj.parts.push(Part { number: "P1".into(), type_number: "TYPE".into(), ..Default::default() });
    prj.devices.get_mut("-K1").unwrap().parts = vec![PartRef { number: "P1".into(), count: 1, total: false, ..Default::default() }];
    let l = laid_out(&prj);
    assert_eq!(l.len(), 2);
    assert!((l[1].bounds.min.y - l[0].bounds.max.y - DOCK_GAP).abs() < 1e-3, "{:?}", l.iter().map(|x| x.bounds).collect::<Vec<_>>());
    assert!((l[1].bounds.min.x - l[0].bounds.min.x).abs() < 1e-3);
    // They move together.
    prj.pages[0].symbols[0].props[0].offset = p(50.0, 60.0);
    let moved = laid_out(&prj);
    assert!((moved[1].bounds.min.y - moved[0].bounds.max.y - DOCK_GAP).abs() < 1e-3);
    assert_eq!(moved[1].bounds.min.x, moved[0].bounds.min.x);
}

#[test]
fn docking_works_on_every_side() {
    let mut prj = docking_project(vec![
        placed(|_| {}),
        docked("device.type_numbers", DockSide::Above, "device.description"),
        docked("device.manufacturers", DockSide::Left, "device.description"),
        docked("device.parts", DockSide::Right, "device.description"),
    ]);
    prj.parts.push(Part { number: "P1".into(), type_number: "TYPE".into(), manufacturer: "Maker".into(), ..Default::default() });
    prj.devices.get_mut("-K1").unwrap().parts = vec![PartRef { number: "P1".into(), count: 1, total: false, ..Default::default() }];
    let l = laid_out(&prj);
    assert_eq!(l.len(), 4);
    let root = l[0].bounds;
    assert!((root.min.y - l[1].bounds.max.y - DOCK_GAP).abs() < 1e-3);
    assert!((root.min.x - l[2].bounds.max.x - DOCK_GAP).abs() < 1e-3);
    assert!((l[3].bounds.min.x - root.max.x - DOCK_GAP).abs() < 1e-3);
}

fn overlap(a: &R, b: &R) -> bool {
    a.min.x < b.max.x - 1e-4 && b.min.x < a.max.x - 1e-4 && a.min.y < b.max.y - 1e-4 && b.min.y < a.max.y - 1e-4
}

#[test]
fn nested_docked_texts_never_overlap() {
    let all = [
        docked("device.type_numbers", DockSide::Below, "device.description"),
        docked("device.manufacturers", DockSide::Below, "device.type_numbers"),
        docked("device.parts", DockSide::Below, "device.description"),
        docked("function.pins", DockSide::Right, "device.description"),
    ];
    for order in [[0, 1, 2, 3], [2, 0, 3, 1], [3, 2, 1, 0]] {
        let mut props = vec![placed(|_| {})];
        props.extend(order.iter().map(|&k| all[k].clone()));
        let mut prj = docking_project(props);
        prj.parts.push(Part { number: "P1".into(), type_number: "TYPE".into(), manufacturer: "Maker".into(), ..Default::default() });
        prj.devices.get_mut("-K1").unwrap().parts = vec![PartRef { number: "P1".into(), count: 1, total: false, ..Default::default() }];
        prj.pages[0].symbols[0].pins = vec!["A1".into(), "A2".into()];
        let l = laid_out(&prj);
        assert_eq!(l.len(), 5);
        for (i, a) in l.iter().enumerate() {
            for b in &l[i + 1..] {
                assert!(!overlap(&a.bounds, &b.bounds), "{order:?} {:?} {:?}", a.bounds, b.bounds);
            }
        }
    }
}

#[test]
fn texts_docked_to_the_same_text_never_overlap() {
    let mut prj = docking_project(vec![
        placed(|_| {}),
        docked("device.type_numbers", DockSide::Below, "device.description"),
        docked("device.manufacturers", DockSide::Below, "device.description"),
        docked("device.parts", DockSide::Below, "device.description"),
        docked("function.pins", DockSide::Right, "device.description"),
        docked("device.technical", DockSide::Right, "device.description"),
    ]);
    prj.parts.push(Part { number: "P1".into(), type_number: "TYPE".into(), manufacturer: "Maker".into(), ..Default::default() });
    prj.devices.get_mut("-K1").unwrap().parts = vec![PartRef { number: "P1".into(), count: 1, total: false, ..Default::default() }];
    prj.devices.get_mut("-K1").unwrap().values.insert("device.technical".into(), "24 V".into());
    prj.pages[0].symbols[0].pins = vec!["A1".into(), "A2".into()];
    let l = laid_out(&prj);
    assert!(l.len() >= 5);
    assert!(l.iter().all(|x| x.visible));
    for (i, a) in l.iter().enumerate() {
        for b in &l[i + 1..] {
            assert!(!overlap(&a.bounds, &b.bounds), "{:?} {:?}", a.bounds, b.bounds);
        }
    }
}

#[test]
fn the_first_docked_texts_can_be_centred_on_the_text() {
    let mut prj = docking_project(vec![
        placed(|pp| pp.position.centring = 2),
        docked("device.type_numbers", DockSide::Below, "device.description"),
        docked("device.manufacturers", DockSide::Below, "device.description"),
        docked("device.parts", DockSide::Below, "device.description"),
    ]);
    prj.parts.push(Part { number: "P1".into(), type_number: "T".into(), manufacturer: "Maker".into(), ..Default::default() });
    prj.devices.get_mut("-K1").unwrap().parts = vec![PartRef { number: "P1".into(), count: 1, total: false, ..Default::default() }];
    let l = laid_out(&prj);
    let centre = l[0].bounds.center().x;
    assert!((l[1].bounds.center().x - centre).abs() < 1e-3);
    assert!((l[2].bounds.center().x - centre).abs() < 1e-3);
    assert!((l[3].bounds.min.x - l[0].bounds.min.x).abs() < 1e-3);
}

#[test]
fn the_gap_between_docked_texts_is_a_setting() {
    let mut prj = docking_project(vec![placed(|_| {}), docked("device.type_numbers", DockSide::Below, "device.description")]);
    prj.parts.push(Part { number: "P1".into(), type_number: "TYPE".into(), ..Default::default() });
    prj.devices.get_mut("-K1").unwrap().parts = vec![PartRef { number: "P1".into(), count: 1, total: false, ..Default::default() }];
    prj.pages[0].symbols[0].props[1].format.dock_gap = 3.0;
    let l = laid_out(&prj);
    assert!((l[1].bounds.min.y - l[0].bounds.max.y - 3.0).abs() < 1e-3);
}

#[test]
fn a_ring_of_docked_texts_is_placed_where_the_offsets_put_them() {
    let mut a = docked("device.description", DockSide::Below, "device.type_numbers");
    a.offset = p(10.0, 10.0);
    let mut b = docked("device.type_numbers", DockSide::Below, "device.description");
    b.offset = p(20.0, 20.0);
    let prj = docking_project(vec![a, b]);
    // The ring is opened where it is entered: the second keeps its own position.
    let l = laid_out(&prj);
    assert_eq!(l.len(), 2);
    assert_eq!(l[1].anchor, p(20.0, 20.0));
}

#[test]
fn a_scheme_keeps_docked_texts_with_the_text_they_are_docked_to() {
    let mut prj = docking_project(vec![
        placed(|_| {}),
        docked("device.type_numbers", DockSide::Below, "device.description"),
    ]);
    let symbols = prj.symbol_table();
    let scheme = openecraft_core::props::capture(&symbols, &prj.pages[0].symbols[0], "Docked");
    assert_eq!(scheme.entries[1].offset, p(0.0, 0.0));
    openecraft_core::props::define_scheme(&mut prj, scheme).unwrap();
    openecraft_core::props::apply_to(&mut prj, "Docked", &[50]).unwrap();
    assert_eq!(prj.pages[0].symbols[0].props[1].offset, p(0.0, 0.0));
    assert!(prj.pages[0].symbols[0].props[1].position.dock.is_some());
}

#[test]
fn the_width_factor_reaches_the_dxf_export() {
    let dxf = |factor: f32| openecraft_core::dxf::pages_dxf_with(&project(vec![placed(|pp| pp.text.width_factor = factor)]), &openecraft_core::analysis::Analysis::build(&project(vec![placed(|pp| pp.text.width_factor = factor)])), &[0], true);
    assert!(dxf(0.8).contains("41
0.800
"));
    assert!(!dxf(1.0).contains("41
0.800
"));
}

#[test]
fn the_mono_font_reaches_the_dxf_export() {
    let dxf = |font| openecraft_core::dxf::pages_dxf_with(&project(vec![placed(|pp| pp.text.font = font)]), &openecraft_core::analysis::Analysis::build(&project(vec![placed(|pp| pp.text.font = font)])), &[0], true);
    assert!(dxf(PropFont::Mono).contains("7\nMONO\n"));
    assert!(!dxf(PropFont::Default).contains("7\nMONO\n"));
}

#[derive(Default)]
struct Inks(Vec<(String, Ink)>);

impl Draw for Inks {
    fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
    fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, _: P, text: &str, _: f32, _: Anchor, _: VAnchor, ink: Ink) {
        self.0.push((text.to_string(), ink));
    }
}

fn drawn_with(prj: &Project, opts: &openecraft_core::render::Opts) -> Vec<(String, Ink)> {
    let an = openecraft_core::analysis::Analysis::build(prj);
    let mut rec = Inks::default();
    openecraft_core::render::draw_page(&mut rec, prj, &an.index, &an, 0, opts);
    rec.0.into_iter().filter(|(t, _)| t.contains("Main")).collect()
}

#[test]
fn a_text_on_a_layer_that_is_not_printed_is_left_out_of_exports_only() {
    let mut prj = project(vec![placed(|pp| pp.text.layer = "Notes".into())]);
    prj.layers.push(openecraft_core::graphics::Layer { name: "Notes".into(), visible: true, print: false, ..Default::default() });
    assert!(drawn_with(&prj, &openecraft_core::render::Opts { screen: false, ..Default::default() }).is_empty());
    assert_eq!(drawn_with(&prj, &openecraft_core::render::Opts { screen: true, ..Default::default() }).len(), 1);
}

#[test]
fn an_own_colour_does_not_hide_the_selection() {
    let prj = project(vec![placed(|pp| pp.text.color = Some([255, 0, 0]))]);
    let normal = drawn_with(&prj, &Default::default());
    assert_eq!(normal[0].1, Ink::Color([255, 0, 0]));
    let opts = openecraft_core::render::Opts { selected: [50].into(), ..Default::default() };
    assert_eq!(drawn_with(&prj, &opts)[0].1, Ink::Selected);
}

#[test]
fn the_bounds_of_all_texts_come_from_one_layout() {
    let prj = project(vec![placed(|_| {}), placed(|pp| pp.offset = p(30.0, 60.0))]);
    let s = &prj.pages[0].symbols[0];
    let all = openecraft_core::render::props_bounds(&prj, 0, s, None);
    assert_eq!(all.len(), 2);
    for (i, r) in all.iter().enumerate() {
        assert_eq!(*r, openecraft_core::render::prop_bounds(&prj, 0, s, &s.props[i]));
    }
    assert!(all[0].max.x - all[0].min.x > 5.0);
}
