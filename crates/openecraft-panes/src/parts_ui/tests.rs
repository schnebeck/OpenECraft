use super::*;
use openecraft_core::sample::demo_project;

fn read(kind: ModelKind, bytes: &str) -> pe::Model {
    pe::read_model(kind, "C:/models/part.x", bytes.as_bytes()).unwrap()
}

#[test]
fn imported_models_go_to_the_requested_part() {
    let mut prj = demo_project();
    let mut db = PartsDb::default();
    let mut ui = PartsUi::default();
    let svg = r#"<svg width="45mm" height="74mm" viewBox="0 0 45 74"><rect x="0" y="0" width="45" height="74"/></svg>"#;
    // Without a requested target nothing happens.
    assert!(ui.assign_model("front.svg", read(ModelKind::Front2d, svg), &mut db, &mut prj).is_err());

    ui.model_target = Some((Source::Database, "GEN.CT-9A-24DC".into()));
    ui.assign_model("front.svg", read(ModelKind::Front2d, svg), &mut db, &mut prj).unwrap();
    assert_eq!(db.get("GEN.CT-9A-24DC").unwrap().model_2d.as_ref().unwrap().prims.len(), 1);
    assert!(ui.model_target.is_none());

    // Project parts are found as well.
    let obj = "v 0 0 0\nv 30 0 0\nv 30 20 0\nv 0 20 10\nf 1 2 3\nf 1 3 4\n";
    prj.parts.push(Part { number: "NEW.PART".into(), ..Default::default() });
    ui.model_target = Some((Source::Project, "NEW.PART".into()));
    let msg = ui.assign_model("C:/models/part.obj", pe::read_model(ModelKind::Mesh3d, "C:/models/part.obj", obj.as_bytes()).unwrap(), &mut db, &mut prj).unwrap();
    assert!(msg.contains("part.obj"), "{msg}");
    let part = prj.parts.iter().find(|p| p.number == "NEW.PART").unwrap();
    assert_eq!(part.model_3d.as_ref().unwrap().triangles.len(), 2);

    // Files that are no model are rejected when they are read.
    assert!(pe::read_model(ModelKind::Mesh3d, "x.step", b"no step file").is_err());
}

#[test]
fn dropped_parts_come_from_the_project_the_database_the_catalog_or_the_server() {
    let mut prj = Project::default();
    // The default database holds the example catalog; this one is empty.
    let mut db = PartsDb::new(Vec::new());
    assert_eq!(drop_source(&prj, &db, "GEN.LMP-GN-24"), DropSource::Catalog);
    assert_eq!(drop_source(&prj, &db, "SRV.ONLY-1"), DropSource::Server);
    db.push(Part { number: "SRV.ONLY-1".into(), ..Default::default() });
    assert_eq!(drop_source(&prj, &db, "SRV.ONLY-1"), DropSource::Local, "imported into the database");
    prj.parts.push(Part { number: "PRJ.OWN".into(), ..Default::default() });
    assert_eq!(drop_source(&prj, &db, "PRJ.OWN"), DropSource::Local);
}

#[test]
fn part_selection_keeps_its_size() {
    let (prj, db) = (demo_project(), PartsDb::new(parts::default_catalog()));
    let mut parts_ui = PartsUi::default();
    parts_ui.select_for("-K1");
    let ctx = egui::Context::default();
    let mut heights = Vec::new();
    for _ in 0..40 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1600., 1200.))), ..Default::default() };
        ctx.run_ui(input, |ui| {
            parts_ui.selector(&ui.ctx().clone(), &db, &prj);
        })
        .textures_delta
        .clear();
        heights.push(ctx.memory(|m| m.area_rect(egui::Id::unique(SELECTOR))).expect("window shown").height());
    }
    // It grew by its rows above and below the list every frame, up to the screen.
    assert!(heights[39] < 700. && heights[39] == heights[20], "{heights:?}");
}

#[test]
fn the_part_selection_keeps_the_part_it_replaces_until_it_closes() {
    let (prj, db) = (demo_project(), PartsDb::new(parts::default_catalog()));
    let old = prj.devices["-K1"].parts[0].number.clone();
    let mut parts_ui = PartsUi::default();
    parts_ui.replace_for("-K1", &old);
    let ctx = egui::Context::default();
    for _ in 0..3 {
        let chosen = ctx.run_ui(egui::RawInput::default(), |ui| assert!(parts_ui.selector(&ui.ctx().clone(), &db, &prj).is_none()));
        chosen.drop_without_applying_deltas();
    }
    assert_eq!(parts_ui.replacing(), Some(old.as_str()));
    // Opened to add a part, it replaces none.
    parts_ui.select_for("-K1");
    assert!(parts_ui.selector_open() && parts_ui.replacing().is_none());
}

#[test]
fn project_parts_wait_for_a_project() {
    let ctx = egui::Context::default();
    let mut prj = demo_project();
    let mut db = PartsDb::default();
    let mut ui = PartsUi { source: Source::Project, no_project: true, ..Default::default() };
    ctx.run_ui(egui::RawInput::default(), |root| {
        ui.manager(root, &mut db, &mut prj, None);
    })
    .drop_without_applying_deltas();
    assert!(ui.source == Source::Database, "the project parts tab is greyed out");
}

#[test]
fn the_project_tree_filters_through_the_search_index_of_the_parts() {
    use openecraft_core::store::parts_index::{self, Entry, PartsIndex};
    let list: Vec<Part> = ["ACME.K1", "ACME.K2", "ACME.New"].iter().map(|n| Part { number: n.to_string(), description: format!("{n} contactor"), ..Default::default() }).collect();
    let mut index = PartsIndex::default();
    for p in &list[..2] {
        index.files.insert(p.number.clone(), vec![Entry { number: p.number.clone(), text: parts_index::text(p), ..Default::default() }]);
    }
    // An entry whose part differs in memory counts as unknown.
    let mut edited = list.clone();
    edited[1].description = "K1 too".into();
    let narrowing = index.narrowing(&list);
    let numbers = |parts: Vec<&Part>| parts.into_iter().map(|p| p.number.clone()).collect::<Vec<_>>();
    // The part the index does not know stays; the other is left out by its text.
    assert_eq!(numbers(tree_parts(Source::Project, Some(&narrowing), "k1", &list)), ["ACME.K1", "ACME.New"]);
    assert_eq!(numbers(tree_parts(Source::Database, Some(&narrowing), "k1", &list)).len(), 3);
    assert_eq!(numbers(tree_parts(Source::Project, None, "k1", &list)).len(), 3);
    assert_eq!(numbers(tree_parts(Source::Project, Some(&index.narrowing(&edited)), "k1", &edited)), ["ACME.K1", "ACME.K2", "ACME.New"]);
    // Only a text filter of the project's parts asks for the index.
    let mut ui = PartsUi { source: Source::Project, ..Default::default() };
    assert!(!ui.filters_project_text());
    ui.filter.text = "k1".into();
    assert!(ui.filters_project_text());
    ui.source = Source::Database;
    assert!(!ui.filters_project_text());
}

#[test]
fn part_selection_stays_on_a_small_screen() {
    // A part with very long values on a small screen: the window stays inside it, so
    // that its title bar and close button can be reached (#774).
    let long = "Contactor, 3 main contacts, 1 auxiliary contact, coil 24 V DC, screw terminals, AC-3".repeat(4);
    let part = Part { number: "SIE.3RT2015".into(), description: long.clone(), mounting: long.clone(), accessories: vec![long], ..Default::default() };
    let (prj, db) = (demo_project(), PartsDb::new(vec![part]));
    let mut parts_ui = PartsUi::default();
    parts_ui.select_for("-K1");
    parts_ui.sel_matching = false;
    parts_ui.sel_part = Some("SIE.3RT2015".into());
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(700., 450.));
    let ctx = egui::Context::default();
    let mut rect = egui::Rect::NOTHING;
    for _ in 0..10 {
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        ctx.run_ui(input, |ui| {
            parts_ui.selector(&ui.ctx().clone(), &db, &prj);
        })
        .textures_delta
        .clear();
        rect = ctx.memory(|m| m.area_rect(egui::Id::unique(SELECTOR))).expect("window shown");
    }
    assert!(screen.expand(0.5).contains_rect(rect) && rect.width() <= screen.width() * 0.95 + 1.0, "{rect:?} on {screen:?}");
}

#[test]
fn checked_parts_are_deleted_only_from_the_list_they_were_checked_in() {
    let mut prj = demo_project();
    let mut db = PartsDb::default();
    let part = Part { number: "TEST.CHECKED".into(), ..Default::default() };
    db.push(part.clone());
    prj.parts.push(part);
    let mut ui = PartsUi::default();
    // Checked in the database's list, then the project's parts are shown: nothing of them is deleted (#1024).
    ui.checked_parts.insert("TEST.CHECKED".into());
    ui.confirm = Some(Confirm::DeleteChecked);
    ui.source = Source::Project;
    let (in_db, in_prj) = (db.len(), prj.parts.len());
    assert_eq!(ui.delete_checked(&mut db, &mut prj), 0);
    assert_eq!((db.len(), prj.parts.len()), (in_db, in_prj));
    assert!(ui.checked_parts.is_empty() && ui.confirm.is_none());
    // Checked in the project's list, the part goes from there only.
    ui.checked_parts.insert("TEST.CHECKED".into());
    ui.selected = Some("TEST.CHECKED".into());
    assert_eq!(ui.delete_checked(&mut db, &mut prj), 1);
    assert!(prj.parts.iter().all(|p| p.number != "TEST.CHECKED") && db.get("TEST.CHECKED").is_some());
    assert!(ui.selected.is_none() && ui.checked_parts.is_empty());
}

/// The middle of the text `text` drawn in `shapes`.
fn text_at(shapes: &[egui::epaint::ClippedShape], text: &str) -> Option<egui::Pos2> {
    fn find(shape: &egui::Shape, text: &str) -> Option<egui::Pos2> {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos + t.galley.rect.center().to_vec2()),
            egui::Shape::Vec(v) => v.iter().find_map(|s| find(s, text)),
            _ => None,
        }
    }
    shapes.iter().find_map(|c| find(&c.shape, text))
}

#[test]
fn the_confirmation_of_a_bulk_delete_is_drawn_in_the_pane() {
    // The pane draws on a copy of the project; a click outside its rect is no edit (`view_may_edit`), so a
    // confirmation centred on the screen would leave the deletion of project parts on the copy (#1024).
    let (mut prj, mut db) = (demo_project(), PartsDb::default());
    let mut parts_ui = PartsUi::default();
    parts_ui.checked_parts.extend(db.iter().take(2).map(|p| p.number.clone()));
    parts_ui.confirm = Some(Confirm::DeleteChecked);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1400., 900.));
    let pane = egui::Rect::from_min_max(egui::pos2(950., 0.), egui::pos2(1400., 900.));
    let ctx = egui::Context::default();
    let mut at = None;
    for _ in 0..3 {
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
                parts_ui.manager(ui, &mut db, &mut prj, None);
            });
        });
        at = text_at(&out.shapes, "Delete the 2 checked parts?");
        out.textures_delta.clear();
    }
    let at = at.expect("confirmation shown");
    assert!(pane.contains(at), "{at:?} outside {pane:?}");
}
