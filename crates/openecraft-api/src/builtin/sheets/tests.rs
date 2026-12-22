use super::*;
use crate::Plugins;

#[test]
fn the_sheet_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let prj = step(&p, &prj, "set_frame", json!({ "name": "Low", "title_height": 16.0 }), true, &[]);
    let prj = step(&p, &prj, "set_default_frame", json!({ "name": "Low" }), true, &[]);
    let prj = step(&p, &prj, "set_title_block", json!({ "name": "Mine", "based_on": "Compact" }), true, &[]);
    let prj = step(&p, &prj, "set_default_title_block", json!({ "name": "Mine" }), true, &[]);
    let prj = step(&p, &prj, "set_default_title_block", json!({ "name": "Mine", "page_type": "cover" }), true, &[]);
    let prj = step(&p, &prj, "set_cover_logo", json!({ "x": 10, "y": 20, "width": 40 }), true, &[]);
    let prj = step(&p, &prj, "set_stamp", json!({ "draft": "DRAFT", "angle": 45.0 }), true, &[]);
    let prj = step(&p, &prj, "save_page_template", json!({ "page": "1", "name": "T1" }), true, &[]);
    let prj = step(&p, &prj, "delete_page_template", json!({ "name": "T1" }), true, &[]);
    let prj = step(&p, &prj, "rename_title_block", json!({ "name": "Mine", "new_name": " Ours " }), true, &[]);
    assert_eq!(prj.forms.default_title_block, "Ours");
    let prj = step(&p, &prj, "delete_title_block", json!({ "name": "Ours" }), true, &[]);
    let prj = step(&p, &prj, "set_frame", json!({ "name": "Spare", "title_height": 20.0 }), true, &[]);
    step(&p, &prj, "delete_frame", json!({ "name": "Spare" }), true, &[]);
}

/// The demo with the plan of a wall (layers WALLS and TEXT) under its second page.
fn with_reference() -> (Plugins, Project, u64) {
    use crate::builtin::step_testing::setup;
    let (p, mut prj) = setup();
    let plan = ["0", "SECTION", "2", "ENTITIES", "0", "LINE", "8", "WALLS", "10", "0", "20", "0", "11", "10000", "21", "0", "0", "TEXT", "8", "TEXT", "10", "0", "20", "0", "40", "250", "1", "Hall", "0", "ENDSEC", "0", "EOF", ""].join("\n");
    let (id, _) = ref_drawing::add(&mut prj, Owner::Page(1), "../architect/hall.dxf", &plan).unwrap();
    (p, prj, id)
}

fn run(p: &Plugins, prj: &mut Project, name: &str, args: Value) -> Result<Value, String> {
    let mut h = openecraft_core::history::History::new(prj);
    p.run_txn(p.command(name).unwrap(), &mut h, prj, openecraft_core::engine::Origin::Cli, true, args.as_object().unwrap()).map(|r| r.0)
}

#[test]
fn reference_drawings_are_listed_changed_and_removed_in_typed_steps() {
    use crate::builtin::step_testing::step;
    let (p, prj, id) = with_reference();
    let page = prj.pages[1].name.clone();
    let mut probe = prj.clone();
    let list = run(&p, &mut probe, "list_reference_drawings", json!({ "page": page })).unwrap();
    assert_eq!(list[0]["name"], "hall");
    assert_eq!(list[0]["path"], "../architect/hall.dxf");
    assert_eq!(list[0]["elements"], 2);
    assert_eq!(list[0]["layers"].as_array().unwrap().len(), 2);
    let prj = step(&p, &prj, "set_reference_drawing", json!({ "reference": "HALL", "x": 10.0, "y": 20.0, "scale": 100.0, "angle": 90.0, "fade": 0, "hide": "text", "no_print": "*" }), true, &[]);
    let r = &prj.pages[1].graphics().ref_drawings()[0];
    assert_eq!((r.at.x, r.at.y, r.scale, r.angle, r.fade), (10.0, 20.0, 100.0, 90.0, 0));
    assert!(!r.layer("TEXT").unwrap().visible && r.layer("WALLS").unwrap().visible);
    assert!(r.layers.iter().all(|l| !l.print));
    let mut bad = prj.clone();
    assert!(run(&p, &mut bad, "set_reference_drawing", json!({ "reference": id.to_string(), "hide": "DOORS" })).is_err(), "no such layer");
    assert!(run(&p, &mut bad, "set_reference_drawing", json!({ "reference": "nothing" })).is_err());
    let prj = step(&p, &prj, "delete_reference_drawing", json!({ "reference": id.to_string() }), true, &[]);
    assert!(prj.pages[1].graphics().ref_drawings().is_empty());
}

#[test]
fn reference_drawings_of_levels_are_listed_by_building_and_level() {
    let (p, mut prj, _) = with_reference();
    let mut b = openecraft_core::model::panel::Building { name: "+B1".into(), ..Default::default() };
    b.levels.push(openecraft_core::model::panel::Level { id: 9001, name: "GF".into(), ..Default::default() });
    prj.layout.buildings.push(b);
    let plan = ["0", "SECTION", "2", "ENTITIES", "0", "CIRCLE", "8", "PIPES", "10", "0", "20", "0", "40", "100", "0", "ENDSEC", "0", "EOF", ""].join("\n");
    let (id, _) = ref_drawing::add(&mut prj, Owner::Level(9001), "hvac.dxf", &plan).unwrap();
    let list = run(&p, &mut prj, "list_reference_drawings", json!({ "building": "+B1", "level": "GF" })).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!((list[0]["id"].as_u64(), list[0]["level"].as_str(), list[0]["building"].as_str()), (Some(id), Some("GF"), Some("+B1")));
    assert_eq!(run(&p, &mut prj, "list_reference_drawings", json!({})).unwrap().as_array().unwrap().len(), 2);
    run(&p, &mut prj, "set_reference_drawing", json!({ "reference": "hvac", "x": 500.0 })).unwrap();
    assert_eq!(prj.layout.buildings.last().unwrap().levels[0].ref_drawings[0].at.x, 500.0);
    assert!(run(&p, &mut prj, "list_reference_drawings", json!({ "page": "1", "level": "GF" })).is_err(), "a page or a level, not both");
}

#[test]
fn reference_drawings_are_inserted_and_updated_from_dxf_text() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let page = prj.pages[1].name.clone();
    let plan = ["0", "SECTION", "2", "ENTITIES", "0", "LINE", "8", "WALLS", "10", "0", "20", "0", "11", "10000", "21", "0", "0", "ENDSEC", "0", "EOF", ""].join("\n");
    let prj = step(&p, &prj, "insert_reference_drawing", json!({ "dxf": plan, "file": "../architect/hall.dwg", "page": page, "modified": 1700000000, "size": 1234 }), true, &[]);
    let r = prj.pages[1].graphics().ref_drawings()[0].clone();
    assert_eq!((r.name.as_str(), r.path.as_str(), r.modified, r.size), ("hall", "../architect/hall.dwg", 1700000000, 1234));
    let revision = plan.replace("10000", "12000").replace("WALLS", "DOORS");
    let prj = step(&p, &prj, "update_reference_drawing", json!({ "reference": "hall", "dxf": revision, "modified": 1700000500 }), true, &[]);
    let r2 = &prj.pages[1].graphics().ref_drawings()[0];
    assert_eq!((r2.at, r2.scale, r2.modified), (r.at, r.scale, 1700000500));
    assert_eq!(r2.file.name, "hall.zip");
    assert!(r2.layer("DOORS").is_some());
    let mut bad = prj.clone();
    assert!(run(&p, &mut bad, "update_reference_drawing", json!({ "reference": "hall", "dxf": "nonsense" })).is_err());
}

#[test]
fn set_frame_chooses_how_the_columns_are_numbered() {
    use crate::builtin::step_testing::setup;
    let (p, mut prj) = setup();
    run(&p, &mut prj, "set_frame", json!({ "name": "Paths", "column_numbering": "function" })).unwrap();
    assert_eq!(frame::find(&prj, "Paths").column_numbering, ColumnNumbering::Structure(openecraft_core::structure::Aspect::Function));
    let listed = run(&p, &mut prj, "list_frames", json!({})).unwrap();
    assert!(listed["frames"].as_array().unwrap().iter().any(|f| f["name"] == "Paths" && f["column_numbering"] == "function"));
    run(&p, &mut prj, "set_frame", json!({ "name": "Paths", "column_numbering": "project" })).unwrap();
    assert_eq!(frame::find(&prj, "Paths").column_numbering, ColumnNumbering::Project);
    assert!(run(&p, &mut prj, "set_frame", json!({ "name": "Paths", "column_numbering": "sheet" })).is_err());
}

/// #1362: the built-in cover sheet is copied as a template to edit and laid out on its page as
/// items; a frame numbers its rows as ladder rungs.
#[test]
fn cover_sheets_are_edited_and_frames_number_rungs_by_commands() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let copied = step(&p, &prj, "copy_page_template", json!({ "name": "Cover sheet", "new_name": "ACME cover" }), true, &[]);
    let t = copied.page_templates.iter().find(|t| t.name == "ACME cover").unwrap();
    assert!(t.content.texts.iter().any(|x| x.text == "{company}"));
    let laid_out = step(&p, &prj, "edit_cover_layout", json!({ "page": "1" }), true, &[]);
    assert!(openecraft_core::cover::own_layout(&laid_out, &laid_out.pages[0]));
    assert!(laid_out.pages[0].texts.iter().any(|x| x.text == "{sheets}"));
    let run = |name: &str, prj: &Project, args: Value| p.run(p.command(name).unwrap(), &mut prj.clone(), args.as_object().unwrap());
    assert!(run("edit_cover_layout", &laid_out, json!({ "page": "1" })).is_err(), "once only");
    assert!(run("edit_cover_layout", &prj, json!({ "page": "2" })).is_err(), "no cover sheet");
    assert!(run("copy_page_template", &copied, json!({ "name": "Cover sheet", "new_name": "ACME cover" })).is_err(), "name taken");
    let ladder = step(&p, &prj, "set_frame", json!({ "name": "Rungs", "ladder": true, "first_rung": 0, "rungs_after_page": false }), true, &[]);
    let f = ladder.forms.frames.iter().find(|f| f.name == "Rungs").unwrap();
    assert_eq!(f.ladder, Some(openecraft_core::frame::Ladder { first: 0, page_prefix: false }));
    let listed = run("list_frames", &ladder, json!({})).unwrap();
    assert!(listed.to_string().contains("\"rungs_after_page\":false"), "{listed}");
    assert!(run("set_frame", &prj, json!({ "name": "Rungs", "first_rung": 0 })).is_err(), "rungs need a ladder");
    assert!(run("set_frame", &prj, json!({ "name": "Rungs", "ladder": true, "first_rung": 5 })).is_err());
}
