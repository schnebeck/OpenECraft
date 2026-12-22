use super::*;
use crate::builtin::testing::{run, with_project};
use openecraft_core::analysis::Analysis;
use openecraft_core::properties::{self, DataType, ObjectClass, PropDef};

/// A setting of a placed property (`place_property`): an example value, the key of the
/// text it is set on, the other settings of that text it needs to show, the texts placed
/// before it and the test of `openecraft-analysis` (`model_crate/props_layout.rs`) that
/// pins what it draws.
struct Placed {
    name: &'static str,
    value: Value,
    key: &'static str,
    with: Value,
    before: &'static [(&'static str, &'static str)],
    test: &'static str,
}

const DESC: &str = "device.description";

fn row(name: &'static str, value: Value, test: &'static str) -> Placed {
    Placed { name, value, key: DESC, with: json!({}), before: &[], test }
}

/// Every setting of a placed property, by group (`docs/architecture/properties.md`).
fn placed_settings() -> Vec<Placed> {
    let docked: &[(&str, &str)] = &[(DESC, ""), ("user.v", DESC)];
    vec![
        // Text.
        row("font", json!("mono"), "font_draws_the_mono_family"),
        row("width_factor", json!(0.8), "width_factor_stretches_the_letters"),
        row("bold", json!(true), "bold_italic_and_underline_are_drawn"),
        row("italic", json!(true), "bold_italic_and_underline_are_drawn"),
        row("underline", json!(true), "bold_italic_and_underline_are_drawn"),
        row("color", json!("#ff0000"), "colour_is_the_ink_of_the_text"),
        row("layer", json!("Red"), "layer_is_set_while_the_text_is_drawn_and_a_hidden_layer_hides_it"),
        row("hidden", json!(true), "hidden_texts_are_placed_but_not_drawn"),
        row("name", json!(true), "the_name_is_shown_in_front_of_the_value"),
        row("size", json!(3.5), "the_size_is_the_height_of_the_capitals"),
        // Format.
        row("anchor", json!("right"), "the_horizontal_alignment_is_the_anchor"),
        row("valign", json!("top"), "the_vertical_alignment_moves_the_text_against_its_position"),
        row("angle", json!(90), "the_angle_turns_the_text_around_its_position"),
        row("line_spacing", json!(2.0), "line_spacing_sets_the_distance_of_the_lines"),
        Placed { key: "user.t", ..row("languages", json!("stacked"), "languages_are_shown_stacked_side_by_side_one_or_neutral") },
        // Text box.
        Placed { with: json!({ "frame": true }), ..row("box_size", json!("fitted"), "the_text_box_is_the_project_margin_or_fitted") },
        row("frame", json!(true), "frame_and_fill_draw_the_text_box"),
        row("fill", json!(true), "frame_and_fill_draw_the_text_box"),
        Placed { with: json!({ "dx": 30, "dy": 30 }), ..row("leader", json!(true), "the_leader_line_joins_the_box_and_the_symbol") },
        // Alignment box.
        row("box_width", json!(20), "a_fixed_width_wraps_the_text"),
        row("box_height", json!(2.8), "a_fixed_height_leaves_out_the_lines_below_it"),
        row("join_lines", json!(true), "line_breaks_can_be_removed"),
        Placed { with: json!({ "box_width": 12 }), ..row("no_hyphen", json!(true), "long_words_are_divided_unless_hyphenation_is_off") },
        Placed { with: json!({ "box_width": 10 }), ..row("shrink", json!(true), "shrinking_makes_the_text_fit_the_box") },
        // Value and unit.
        Placed { key: "user.v", ..row("unit", json!("W"), "the_unit_and_the_decimal_places_change_the_text") },
        Placed { key: "user.v", ..row("decimals", json!(2), "the_unit_and_the_decimal_places_change_the_text") },
        Placed { key: "user.z", ..row("blank_zero", json!(true), "zero_can_be_blank") },
        Placed { key: "user.d", ..row("date_format", json!("dmy"), "dates_and_times_follow_the_format") },
        // Position.
        row("dx", json!(40), "the_offset_moves_the_text_from_the_base_point"),
        row("dy", json!(40), "the_offset_moves_the_text_from_the_base_point"),
        row("base", json!("pin:1"), "the_offset_moves_the_text_from_the_base_point"),
        row("x_from_column", json!(true), "x_and_y_can_come_from_the_column_and_row_of_the_page_path"),
        row("y_from_row", json!(true), "x_and_y_can_come_from_the_column_and_row_of_the_page_path"),
        Placed { key: "user.v", before: &[(DESC, "")], ..row("dock_to", json!(DESC), "docked_texts_sit_against_the_text_they_are_docked_to") },
        Placed { key: "user.v", before: &[(DESC, "")], with: json!({ "dock_to": DESC }), ..row("dock_side", json!("right"), "docking_works_on_every_side") },
        Placed { key: "user.v", before: &[(DESC, "")], with: json!({ "dock_to": DESC }), ..row("dock_gap", json!(3), "the_gap_between_docked_texts_is_a_setting") },
        Placed { before: docked, ..row("centring", json!(1), "the_first_docked_texts_can_be_centred_on_the_text") },
    ]
}

/// Every setting of the arrangement entries of the connection point designations and
/// the contact image (`arrange_symbol_text`), with the example value; the test of
/// `openecraft-core` (`render/tests.rs`) that pins what an entry draws.
const ARRANGED: &[(&str, &str)] = &[
    ("font", "\"mono\""),
    ("width_factor", "0.8"),
    ("bold", "true"),
    ("italic", "true"),
    ("underline", "true"),
    ("color", "\"#ff0000\""),
    ("layer", "\"Red\""),
    ("hidden", "true"),
    ("size", "3.5"),
    ("angle", "90"),
    ("dx", "5"),
    ("dy", "5"),
];

const ARRANGED_TESTS: &[&str] = &[
    "the_arrangement_entry_of_the_connection_point_designations_changes_their_drawing",
    "the_arrangement_entry_of_the_contact_image_changes_its_drawing",
];

const LAYOUT_TESTS: &str = include_str!("../../../../../openecraft-analysis/tests/it/model_crate/props_layout.rs");
const RENDER_TESTS: &str = include_str!("../../../../../openecraft-core/src/render/tests.rs");

fn has_test(source: &str, name: &str) -> bool {
    source.replace('\r', "").contains(&format!("#[test]\nfn {name}()"))
}

#[test]
fn every_setting_of_place_property_is_in_the_table_with_its_test() {
    let rows = placed_settings();
    let names: Vec<&str> = rows.iter().map(|r| r.name).collect();
    for p in PARAMS.iter().filter(|p| p.name != "id" && p.name != "key") {
        assert_eq!(names.iter().filter(|n| **n == p.name).count(), 1, "the setting {} needs one row in the table", p.name);
    }
    for r in &rows {
        assert!(PARAMS.iter().any(|p| p.name == r.name), "{} is no parameter of place_property", r.name);
        assert!(has_test(LAYOUT_TESTS, r.test), "no test {} for {}", r.test, r.name);
    }
}

#[test]
fn every_setting_of_an_arrangement_entry_is_in_the_table_with_its_test() {
    let s = with_project(Project::default());
    let cmd = s.plugins.command("arrange_symbol_text").unwrap();
    let help = &cmd.params.iter().find(|p| p.name == "settings").unwrap().help;
    let listed: Vec<&str> = help.split(',').map(str::trim).collect();
    assert_eq!(listed, ARRANGED.iter().map(|(n, _)| *n).collect::<Vec<_>>(), "the help of the settings and the table name the same");
    for (name, _) in ARRANGED {
        assert!(PARAMS.iter().any(|p| p.name == *name), "{name} is read as a parameter of place_property");
    }
    for t in ARRANGED_TESTS {
        assert!(has_test(RENDER_TESTS, t), "no test {t}");
    }
}

fn define(prj: &mut Project, key: &str, ty: DataType, group: &str, unit: &str, value: &str) {
    let def = PropDef { key: key.into(), name: key.into(), class: ObjectClass::Device, ty, unit_group: group.into(), unit: unit.into(), ..Default::default() };
    properties::define(prj, def).unwrap();
    properties::set(prj, &properties::Object::Device("-K1".into()), key, value).unwrap();
}

/// A coil -K1 (id 50) with a contact (id 51), a description of two lines with a long
/// word, a text with its translation, a power, a zero power and a date, and a red layer.
fn project() -> Project {
    let mut prj = Project::default();
    let text = "Main contactor Supercalifragilistic\nof the pump";
    prj.devices.insert("-K1".into(), DeviceData { description: text.into(), ..Default::default() });
    prj.languages.targets = vec!["de".into()];
    prj.languages.dictionary.insert("Pump".into(), [("de".to_string(), "Pumpe".to_string())].into());
    let sym = |id, sym: &str, pos, pins: [&str; 2]| SymbolInst { id, sym: sym.into(), pos, tag: "-K1".into(), pins: pins.map(String::from).into(), ..Default::default() };
    prj.pages[0].symbols.push(sym(50, "coil", p(200.0, 100.0), ["A1", "A2"]));
    prj.pages[0].symbols.push(sym(51, "no", p(100.0, 60.0), ["13", "14"]));
    define(&mut prj, "user.t", DataType::Text, "", "", "Pump");
    define(&mut prj, "user.v", DataType::Quantity, "power", "kW", "5,5 kW");
    define(&mut prj, "user.z", DataType::Quantity, "power", "kW", "0 kW");
    define(&mut prj, "user.d", DataType::Date, "", "", "2026-12-01");
    prj.layers.push(openecraft_core::graphics::Layer { name: "Red".into(), visible: true, print: true, color: Some([255, 0, 0]), ..Default::default() });
    prj
}

/// The SVG and the PDF (content decoded) of the first page.
fn drawn(prj: &Project) -> (String, String) {
    let an = Analysis::build(prj);
    (openecraft_core::svg::page_svg_with(prj, &an, 0), openecraft_pdf::pdf::decoded::contents(&openecraft_pdf::pdf::document_pages(prj, &an, &[0])))
}

fn merged(a: &Value, b: Value) -> Value {
    let mut out = a.clone();
    out.as_object_mut().unwrap().extend(b.as_object().unwrap().clone());
    out
}

/// The drawing after the commands `calls`, each a command and its arguments.
fn after(calls: &[(&str, Value)]) -> (String, String) {
    let mut s = with_project(project());
    for (cmd, args) in calls {
        run(&mut s, cmd, args.clone()).unwrap_or_else(|e| panic!("{cmd} {args}: {e}"));
    }
    drawn(s.project_mut().unwrap())
}

fn assert_changes(what: &str, plain: &[(&str, Value)], set: &[(&str, Value)]) {
    let base = after(plain);
    assert!(base == after(plain), "{what}: the drawing is the same each time");
    let changed = after(set);
    assert!(base.0 != changed.0, "{what} changes the SVG");
    assert!(base.1 != changed.1, "{what} changes the PDF");
}

#[test]
fn every_setting_of_a_placed_property_changes_the_svg_and_the_pdf() {
    for r in placed_settings() {
        let mut calls: Vec<(&str, Value)> = r
            .before
            .iter()
            .map(|(key, to)| ("place_property", if to.is_empty() { json!({ "id": 50, "key": key }) } else { json!({ "id": 50, "key": key, "dock_to": to }) }))
            .collect();
        let plain = merged(&json!({ "id": 50, "key": r.key }), r.with.clone());
        let mut set = calls.clone();
        calls.push(("place_property", plain.clone()));
        set.push(("place_property", merged(&plain, json!({ r.name: r.value }))));
        assert_changes(r.name, &calls, &set);
    }
}

#[test]
fn every_setting_of_an_arrangement_entry_changes_the_svg_and_the_pdf() {
    for kind in ArrangedKind::ALL {
        let target = kind.key();
        // The contact image is drawn upright whatever the angle.
        for (name, value) in ARRANGED.iter().filter(|(n, _)| !(kind == ArrangedKind::ContactImage && *n == "angle")) {
            let value: Value = serde_json::from_str(value).unwrap();
            let set = [("arrange_symbol_text", json!({ "id": 50, "target": target, "settings": { *name: value } }))];
            assert_changes(&format!("{target} {name}"), &[], &set);
        }
    }
}
