use super::*;
use openecraft_core::geom::p;

const PAGE: u64 = 7;

fn based(x: f32, y: f32) -> Coords {
    let mut c = Coords::default();
    c.set_base(PAGE, p(x, y));
    c
}

#[test]
fn the_base_point_is_the_origin_until_one_is_set() {
    let mut c = Coords { picking_base: true, ..Coords::default() };
    assert_eq!(c.origin(PAGE), p(0.0, 0.0));
    c.set_base(PAGE, p(40.0, 20.0));
    assert_eq!(c.base_on(PAGE), Some(p(40.0, 20.0)));
    assert!(!c.picking_base, "setting it ends picking");
    c.set_base(PAGE, p(0.0, 0.0));
    assert_eq!(c.base, None, "the origin is no base point of its own");
}

#[test]
fn the_base_point_belongs_to_its_page() {
    let c = based(40.0, 20.0);
    assert_eq!(c.base_on(8), None);
    assert_eq!(c.origin(8), p(0.0, 0.0));
    assert_eq!(c.readout(8, Some(p(52.0, 12.0)), 4.0, true), "x    52.0  y    12.0 mm", "no Δ on another page");
    assert_eq!(c.parse(8, "8 4", None), Some(p(8.0, 4.0)));
    assert_eq!(c.base_text(8), None);
    assert_eq!(c.base_text(PAGE), Some(("40.0".into(), "20.0".into())));
}

#[test]
fn the_increment_is_the_grid_size_unless_one_is_chosen() {
    let mut c = Coords::default();
    assert_eq!(c.increment(4.0), 4.0);
    c.increment = Some(0.5);
    assert_eq!(c.increment(4.0), 0.5);
    for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        c.increment = Some(bad);
        assert_eq!(c.increment(2.0), 2.0, "{bad}");
    }
}

#[test]
fn positions_are_shown_relative_to_the_base_point() {
    let c = based(40.0, 20.0);
    assert_eq!(c.relative(PAGE, p(52.0, 12.0), 4.0), (12.0, -8.0));
    assert_eq!(c.readout(PAGE, Some(p(52.0, 12.0)), 4.0, true), "Δ x    12.0  y    -8.0 mm");
    assert_eq!(c.readout(PAGE, Some(p(52.0, 12.0)), 4.0, false), "Δ 12 / -8");
    let origin = Coords::default();
    assert_eq!(origin.readout(PAGE, Some(p(52.0, 12.0)), 4.0, true), "x    52.0  y    12.0 mm", "no Δ at the origin");
    assert_eq!(origin.readout(PAGE, None, 4.0, true), "x –  y –");
}

#[test]
fn values_that_round_to_zero_show_no_minus_sign() {
    let mut c = based(40.0, 20.0);
    assert_eq!(c.readout(PAGE, Some(p(39.98, 19.7)), 4.0, false), "Δ 0 / 0");
    assert_eq!(c.readout(PAGE, Some(p(39.98, 20.0)), 4.0, true), "Δ x     0.0  y     0.0 mm");
    c.grid_units = true;
    assert_eq!(c.readout(PAGE, Some(p(39.99, 20.0)), 4.0, true), "Δ x   0.00  y   0.00 × 4 mm");
    assert_eq!(based(-0.01, 5.0).base_text(PAGE), Some(("0.0".into(), "5.0".into())));
    // On the rounding boundary too, where the formatting rounds halves to even.
    let c = based(40.5, 20.0);
    assert_eq!(c.readout(PAGE, Some(p(40.0, 23.0)), 4.0, false), "Δ 0 / 3");
    assert_eq!(shown(-0.005, 2), "0.00");
    assert_eq!(shown(-0.5, 0), "0");
    assert_eq!(shown(-1.5, 0), "-2");
    assert_eq!(shown(-0.06, 1), "-0.1");
}

#[test]
fn grid_units_count_steps_of_the_grid() {
    let mut c = based(40.0, 20.0);
    c.grid_units = true;
    assert_eq!(c.relative(PAGE, p(52.0, 10.0), 4.0), (3.0, -2.5));
    assert_eq!(c.readout(PAGE, Some(p(52.0, 10.0)), 4.0, true), "Δ x   3.00  y  -2.50 × 4 mm");
    assert_eq!(c.readout(PAGE, Some(p(52.0, 10.0)), 4.0, false), "Δ 3.0 / -2.5 ×4", "marked as steps also when narrow");
    // Without a grid size the view stays in mm.
    assert_eq!(c.relative(PAGE, p(52.0, 10.0), 0.0), (12.0, -10.0));
    // Typed values stay mm.
    assert_eq!(c.parse(PAGE, "3 -2", None), Some(p(43.0, 18.0)));
}

#[test]
fn typed_points_start_from_the_base_point_the_last_point_or_the_page_origin() {
    let c = based(40.0, 20.0);
    let last = Some(p(100.0, 100.0));
    assert_eq!(c.parse(PAGE, "8 4", last), Some(p(48.0, 24.0)));
    assert_eq!(c.parse(PAGE, "@8 4", last), Some(p(108.0, 104.0)));
    assert_eq!(c.parse(PAGE, "!8 4", last), Some(p(8.0, 4.0)));
    assert_eq!(c.parse(PAGE, " ! 8, 4 ", last), Some(p(8.0, 4.0)));
    let near = |a: Option<P>, b: P| a.is_some_and(|a| a.dist(b) < 1e-3);
    assert!(near(c.parse(PAGE, "10<0", last), p(50.0, 20.0)), "polar from the base point");
    assert!(near(c.parse(PAGE, "@10<90", last), p(100.0, 90.0)), "polar from the last point");
    assert!(near(c.parse(PAGE, "!10<180", last), p(-10.0, 0.0)));
    // Without a base point `x y` is a page coordinate.
    assert_eq!(Coords::default().parse(PAGE, "8 4", None), Some(p(8.0, 4.0)));
    assert_eq!(c.parse(PAGE, "@8 4", None), None, "relative needs a last point");
    assert_eq!(c.parse(PAGE, "!", last), None);
    assert_eq!(c.parse(PAGE, "8", last), None);
    assert_eq!(based(f32::MAX, 0.0).parse(PAGE, "1e38 0", None), None, "an overflow gives no point");
}

#[test]
fn a_typed_new_base_point_starts_from_the_old_one_as_the_status_bar_showed() {
    let mut c = based(40.0, 20.0);
    c.picking_base = true;
    // The status bar showed Δ 60 / 30 at page point (100, 50): typing that reaches it.
    let q = c.parse(PAGE, "60 30", None).unwrap();
    assert_eq!(q, p(100.0, 50.0));
    c.set_base(PAGE, q);
    assert_eq!(c.base_on(PAGE), Some(p(100.0, 50.0)));
    // `!x y` gives a page point.
    c.picking_base = true;
    let q = c.parse(PAGE, "!10 10", None).unwrap();
    c.set_base(PAGE, q);
    assert_eq!(c.base_on(PAGE), Some(p(10.0, 10.0)));
}

#[test]
fn another_editor_takes_the_settings_but_not_the_base_point() {
    let from = Coords { base: Some((PAGE, p(4.0, 4.0))), picking_base: true, increment: Some(1.0), grid_units: true, entry: Some("1 2".into()), entry_focus: true, finish: true, inches: false };
    let mut to = Coords::default();
    to.take_settings(&from);
    assert_eq!(to, Coords { increment: Some(1.0), grid_units: true, ..Coords::default() });
}

#[test]
fn handing_over_moves_picking_and_the_window() {
    let mut from = Coords { base: Some((PAGE, p(4.0, 4.0))), picking_base: true, increment: Some(1.0), entry: Some("1 2".into()), ..Coords::default() };
    let mut to = Coords::default();
    from.hand_over(&mut to);
    assert!(to.picking_base && !from.picking_base);
    assert_eq!((to.entry.as_deref(), from.entry.as_deref()), (Some("1 2"), None));
    assert_eq!(to.increment, None, "the settings come with take_settings");
    assert_eq!((to.base, from.base), (None, Some((PAGE, p(4.0, 4.0)))), "the base point stays with its view");
}

#[test]
fn a_new_project_forgets_the_base_point_picking_and_the_window() {
    let mut c = Coords { base: Some((PAGE, p(4.0, 4.0))), picking_base: true, increment: Some(1.0), grid_units: true, entry: Some(String::new()), entry_focus: false, finish: true, inches: false };
    c.project_replaced();
    assert_eq!(c, Coords { increment: Some(1.0), grid_units: true, ..Coords::default() });
}

#[test]
fn a_comma_separates_x_and_y_decimals_take_a_point() {
    let c = Coords::default();
    assert_eq!(c.parse(PAGE, "2,5", None), Some(p(2.0, 5.0)));
    assert_eq!(c.parse(PAGE, "12.5 7.5", None), Some(p(12.5, 7.5)));
    assert_eq!(c.parse(PAGE, "12,5 7,5", None), None, "four numbers");
}

#[test]
fn a_project_in_inches_shows_and_takes_inches() {
    let c = Coords { inches: true, ..based(25.4, 0.0) };
    assert_eq!(c.readout(PAGE, Some(p(76.2, 12.7)), 4.0, true), "Δ x    2.00  y    0.50 in");
    assert_eq!(c.readout(PAGE, Some(p(76.2, 12.7)), 4.0, false), "Δ 2.00 / 0.50");
    assert_eq!(c.base_text(PAGE), Some(("1.00".to_string(), "0.00".to_string())));
    let typed = c.parse(PAGE, "2 1", None).unwrap();
    assert!((typed - p(76.2, 25.4)).len() < 1e-3, "2 in right and 1 in down of the base point: {typed:?}");
    let relative = c.parse(PAGE, "@1 0", Some(p(50.8, 25.4))).unwrap();
    assert!((relative - p(76.2, 25.4)).len() < 1e-3, "from the last point: {relative:?}");
    let grid = Coords { grid_units: true, ..c.clone() };
    assert!(grid.readout(PAGE, Some(p(76.2, 12.7)), 4.0, true).ends_with("× 4 mm"), "steps of the grid stay steps");
}
