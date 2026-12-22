use openecraft_analysis::pages_dxf;

/// (group code, value) pairs of a DXF file.
fn pairs(dxf: &str) -> Vec<(i32, &str)> {
    let lines: Vec<&str> = dxf.lines().collect();
    assert_eq!(lines.len() % 2, 0, "odd number of lines");
    lines.chunks(2).map(|c| (c[0].trim().parse().expect("group code"), c[1])).collect()
}

#[test]
fn project_layers_and_hidden_ones() {
    use openecraft_core::model::*;
    let mut prj = Project::default();
    prj.layers.push(openecraft_core::graphics::Layer::new("Notes 1"));
    prj.layers.push(openecraft_core::graphics::Layer { print: false, ..openecraft_core::graphics::Layer::new("Draft") });
    let pg = &mut prj.pages[0];
    pg.graphics_mut().shapes_mut().push(Shape { id: 90, kind: ShapeKind::Circle, a: openecraft_core::geom::p(50.0, 50.0), b: openecraft_core::geom::p(60.0, 50.0), layer: "Notes 1".into(), ..Default::default() });
    pg.texts.push(TextItem { id: 91, pos: openecraft_core::geom::p(50.0, 80.0), text: "only on screen".into(), layer: "Draft".into(), ..Default::default() });
    pg.graphics_mut().dimensions_mut().push(Dimension { id: 92, a: openecraft_core::geom::p(20.0, 100.0), b: openecraft_core::geom::p(60.0, 100.0), ..Default::default() });
    let dxf = pages_dxf(&prj, &[0]);
    let p = pairs(&dxf);
    assert!(p.contains(&(2, "USER_NOTES_1")));
    assert!(p.contains(&(8, "USER_NOTES_1")));
    assert!(p.contains(&(1, "40")), "dimension text");
    assert!(!dxf.contains("only on screen"));
}

#[test]
fn rotated_and_styled_texts() {
    use openecraft_core::model::*;
    let mut prj = Project::default();
    prj.pages[0].texts.push(TextItem {
        id: 90,
        pos: openecraft_core::geom::p(100.0, 100.0),
        text: "Up".into(),
        angle: 90.0,
        italic: true,
        underline: true,
        align: openecraft_core::symbols::Anchor::Center,
        ..Default::default()
    });
    let dxf = pages_dxf(&prj, &[0]);
    let p = pairs(&dxf);
    let at = p.iter().position(|x| *x == (1, "%%uUp")).expect("underlined text");
    let after: Vec<(i32, &str)> = p[at + 1..at + 6].to_vec();
    assert!(after.contains(&(50, "90.000")), "{after:?}");
    assert!(after.contains(&(51, "15.0")), "{after:?}");
    assert!(after.contains(&(72, "1")) && after.contains(&(73, "0")), "{after:?}");
}

#[test]
fn layers_that_become_equal_stay_apart() {
    use openecraft_core::model::*;
    let mut prj = Project::default();
    for (id, name) in [(90, "Layer A"), (91, "layer_a")] {
        prj.layers.push(openecraft_core::graphics::Layer::new(name));
        prj.pages[0].graphics_mut().shapes_mut().push(Shape { id, kind: ShapeKind::Circle, a: openecraft_core::geom::p(50.0, 50.0), b: openecraft_core::geom::p(60.0, 50.0), layer: name.into(), ..Default::default() });
    }
    let dxf = pages_dxf(&prj, &[0]);
    let p = pairs(&dxf);
    let table: Vec<&str> = p.iter().filter(|(c, v)| *c == 2 && v.starts_with("USER_")).map(|(_, v)| *v).collect();
    assert_eq!(table, ["USER_LAYER_A", "USER_LAYER_A_2"]);
    assert!(p.contains(&(8, "USER_LAYER_A")) && p.contains(&(8, "USER_LAYER_A_2")));
}
