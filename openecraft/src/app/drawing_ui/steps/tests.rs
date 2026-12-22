use super::*;
// uses of the module
use openecraft_core::sample;

fn plugins() -> Plugins {
    Plugins::new(Vec::<String>::new())
}

fn session() -> Session {
    Session::new(sample::demo_project(), None)
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

fn last_command(session: &Session) -> String {
    session.history.log().entries().last().expect("a step").txn.command.clone()
}

/// Runs `f`, checks that it wrote one undo step named `name` that takes the project back exactly, and redoes it.
fn one_step<R>(session: &mut Session, name: &str, f: impl FnOnce(&mut Session) -> R) -> R {
    let before = project(session);
    let rev = session.history.rev;
    let r = f(session);
    let after = project(session);
    assert_ne!(after, before, "{name} changed the project");
    assert_eq!(session.history.rev, rev + 1, "{name}: one undo step");
    assert_eq!(last_command(session), name);
    session.undo();
    assert_eq!(project(session), before, "{name}: undo");
    session.redo();
    assert_eq!(project(session), after, "{name}: redo");
    r
}

/// Runs `step`, which must fail and leave the project, the history and the open edit as they were.
fn refused(session: &mut Session, step: Step) -> String {
    let before = project(session);
    let (rev, open, writes) = (session.history.rev, session.has_open_ops(), session.prj.writes());
    let error = drawing_step(session, &plugins(), step).expect_err("refused");
    assert_eq!(project(session), before);
    assert_eq!((session.history.rev, session.has_open_ops(), session.prj.writes()), (rev, open, writes));
    error
}

/// Changes the project as a step of its own, for what a test sets up.
fn edit(session: &mut Session, f: impl FnOnce(&mut Project)) {
    edit_copy(session, "set_up", |prj| {
        f(prj);
        Ok(())
    })
    .unwrap();
}

fn run(session: &mut Session, step: Step) -> Done {
    drawing_step(session, &plugins(), step).unwrap_or_else(|e| panic!("{e}"))
}

/// A symbol with a tag: its page row, row and a copy.
fn a_symbol(session: &Session) -> (usize, usize, SymbolInst) {
    session.prj.pages.iter().enumerate().find_map(|(p, pg)| pg.symbols.iter().position(|s| !s.tag.is_empty()).map(|i| (p, i, pg.symbols[i].clone()))).expect("a symbol with a tag")
}

fn symbol_object(s: &SymbolInst) -> Object {
    Object::Symbol(Box::new(s.clone()))
}

/// A horizontal wire of the first page that has one: page row, page name, a line across it.
fn crossing(session: &Session) -> (usize, String, serde_json::Value, u64) {
    session
        .prj
        .pages
        .iter()
        .enumerate()
        .find_map(|(p, pg)| {
            pg.wires.iter().find(|w| w.a.y == w.b.y && (w.a.x - w.b.x).abs() > 10.0 && w.cable.is_empty() && w.core.is_empty()).map(|w| {
                let (x, y) = ((w.a.x + w.b.x) / 2.0, w.a.y);
                (p, pg.name.clone(), json!([[x, y - 2.0], [x, y + 2.0]]), w.id)
            })
        })
        .expect("a horizontal wire")
}

/// A cable definition across a wire, for a new cable: page row, definition id and the cable's tag.
fn cable_definition(session: &mut Session) -> (usize, u64, String) {
    let Done::Tag(tag) = run(session, Step::NewCable(String::new())) else { panic!("a tag") };
    let (page, name, points, _) = crossing(session);
    let answer = run_named(session, &plugins(), "add_cable_definition", json!({ "page": name, "points": points, "cable": tag })).unwrap();
    (page, answer["id"].as_u64().unwrap(), tag)
}

#[test]
fn a_click_replaces_an_object_as_one_step_of_its_name() {
    let mut session = session();
    let (page, row, before) = a_symbol(&session);
    let mut after = before.clone();
    after.tag_offset = Some(openecraft_core::geom::p(2.0, 3.0));
    one_step(&mut session, "reset_tag_position", |s| run(s, Step::Replace { page, name: "reset_tag_position", before: symbol_object(&before), after: symbol_object(&after) }));
    assert_eq!(session.prj.pages[page].symbols[row].tag_offset, after.tag_offset);
}

#[test]
fn typing_is_one_step_when_the_gesture_ends_and_what_is_unchanged_writes_nothing() {
    let mut session = session();
    let (page, row, before) = a_symbol(&session);
    let (rev, writes) = (session.history.rev, session.prj.writes());
    run(&mut session, Step::OpenObject { page, before: symbol_object(&before), after: symbol_object(&before) });
    assert_eq!((session.history.rev, session.has_open_ops(), session.prj.writes()), (rev, false, writes));
    let start = project(&session);
    for text in ["F", "Fi", "Fix"] {
        // Every frame draws from what the project holds now.
        let now = session.prj.pages[page].symbols[row].clone();
        let mut next = now.clone();
        next.function_text = text.into();
        run(&mut session, Step::OpenObject { page, before: symbol_object(&now), after: symbol_object(&next) });
    }
    assert_eq!(session.history.rev, rev, "still open");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(session.prj.pages[page].symbols[row].function_text, "Fix");
    session.undo();
    assert_eq!(project(&session), start);
}

#[test]
fn an_object_that_is_gone_or_changed_since_it_was_drawn_is_refused() {
    let mut session = session();
    let (page, _, before) = a_symbol(&session);
    let mut gone = before.clone();
    gone.id = 987_654_321;
    let mut after = gone.clone();
    after.function_text = "x".into();
    refused(&mut session, Step::OpenObject { page, before: symbol_object(&gone), after: symbol_object(&after) });
    refused(&mut session, Step::Replace { page, name: "reset_tag_position", before: symbol_object(&gone), after: symbol_object(&after) });
    // Drawn from a symbol the project does not hold any more.
    let mut stale = before.clone();
    stale.function_text = "other".into();
    let mut next = stale.clone();
    next.function_text = "next".into();
    refused(&mut session, Step::OpenObject { page, before: symbol_object(&stale), after: symbol_object(&next) });
    refused(&mut session, Step::Replace { page, name: "reset_tag_position", before: symbol_object(&stale), after: symbol_object(&next) });
}

#[test]
fn a_value_that_is_no_number_is_the_same_as_itself() {
    let mut text = TextItem { size: f32::NAN, ..Default::default() };
    let drawn = text.clone();
    assert!(text != drawn);
    assert!(same(&text, &drawn));
    text.size = 3.0;
    assert!(!same(&text, &drawn));
}

#[test]
fn layers_only_items_name_are_defined_when_an_edit_sets_the_layers() {
    let mut session = session();
    let page = session.page;
    edit_copy(&mut session, "add_note", |prj| {
        prj.pages[page].texts.push(TextItem { id: 777_001, layer: "Notes".into(), ..Default::default() });
        Ok(())
    })
    .unwrap();
    let start = project(&session);
    // As drawn: the layer only a text names is a row without a definition.
    let mut rows = graphics::layer_rows(&session.prj);
    assert!(rows.iter().any(|l| l.name == "Notes"));
    let notes = rows.iter().position(|l| l.name == "Notes").unwrap();
    rows[notes].visible = false;
    run(&mut session, Step::OpenLayers(rows.clone()));
    rows[notes].weight = 0.5;
    run(&mut session, Step::OpenLayers(rows));
    let rev = session.history.rev;
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    let defined = session.prj.layers.iter().find(|l| l.name == "Notes").expect("defined");
    assert!(!defined.visible && defined.weight == 0.5);
    session.undo();
    assert_eq!(project(&session), start);
}

#[test]
fn the_default_layers_are_one_step_when_the_gesture_ends() {
    let mut session = session();
    let start = project(&session);
    let mut defaults = session.prj.default_layers.clone();
    run(&mut session, Step::OpenDefaultLayers(defaults.clone()));
    assert!(!session.has_open_ops());
    defaults.text = "Texts".into();
    run(&mut session, Step::OpenDefaultLayers(defaults));
    let rev = session.history.rev;
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    assert_eq!(session.prj.default_layers.text, "Texts");
    session.undo();
    assert_eq!(project(&session), start);
}

#[test]
fn a_new_layer_is_one_step_with_the_next_free_name() {
    let mut session = session();
    let n = session.prj.layers.len();
    one_step(&mut session, "add_layer", |s| run(s, Step::AddLayer));
    one_step(&mut session, "add_layer", |s| run(s, Step::AddLayer));
    let names: Vec<&str> = session.prj.layers.iter().skip(n).map(|l| l.name.as_str()).collect();
    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1]);
}

#[test]
fn a_new_cable_and_a_renamed_device_are_one_step_each_and_a_refused_rename_changes_nothing() {
    let mut session = session();
    let n = session.prj.cables.len();
    let Done::Tag(tag) = one_step(&mut session, "add_cable", |s| run(s, Step::NewCable(String::new()))) else { panic!("a tag") };
    assert_eq!(session.prj.cables.len(), n + 1);
    assert!(session.prj.cable(&tag).is_some());
    let tags = session.prj.all_tags();
    let (old, other) = (tags[0].clone(), tags[1].clone());
    one_step(&mut session, "rename_device", |s| run(s, Step::RenameDevice(old.clone(), "-Q99".into())));
    assert!(session.prj.all_tags().contains(&"-Q99".to_string()));
    refused(&mut session, Step::RenameDevice("-Q99".into(), other));
    refused(&mut session, Step::RenameDevice("-NOT-THERE".into(), "-Q98".into()));
}

#[test]
fn a_step_of_a_command_whose_plugin_is_off_is_refused() {
    let mut session = session();
    let mut off = plugins();
    let owner = off.list().iter().find(|l| l.registry.commands.iter().any(|c| c.name == "add_cable")).map(|l| l.info.id.clone()).expect("the plugin of add_cable");
    off.set_enabled(&owner, false);
    let before = project(&session);
    let rev = session.history.rev;
    assert!(drawing_step(&mut session, &off, Step::NewCable(String::new())).is_err());
    assert_eq!(project(&session), before);
    assert_eq!(session.history.rev, rev);
}

#[test]
fn a_connection_definition_point_is_one_step_and_its_values_go_to_the_wires_with_the_edit() {
    let mut session = session();
    let (page, _, _, wire) = crossing(&session);
    let Done::Id(id) = one_step(&mut session, "add_connection_definition", |s| run(s, Step::NewConnDef(page, wire))) else { panic!("an id") };
    assert_ne!(id, 0);
    let start = project(&session);
    let before = session.prj.pages[page].conn_defs.iter().find(|c| c.id == id).unwrap().clone();
    // Nothing changed since: the wires take the values already, so no step.
    let rev = session.history.rev;
    run(&mut session, Step::ReapplyConnDef(page, id));
    assert_eq!(session.history.rev, rev);
    for text in ["B", "BU"] {
        let now = session.prj.pages[page].conn_defs.iter().find(|c| c.id == id).unwrap().clone();
        let after = ConnDef { color: text.into(), ..now.clone() };
        run(&mut session, Step::OpenConnDef { page, before: Box::new(now), after: Box::new(after) });
    }
    assert_eq!(session.history.rev, rev, "still open");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    let held = session.prj.pages[page].conn_defs.iter().find(|c| c.id == id).unwrap();
    assert_eq!(held.color, "BU");
    assert!(session.prj.pages[page].wires.iter().any(|w| w.color == "BU"), "the wires of the connection took the colour");
    session.undo();
    assert_eq!(project(&session), start);
    assert_eq!(session.prj.pages[page].conn_defs.iter().find(|c| c.id == id), Some(&before));
    // Unchanged: nothing is written.
    let after = before.clone();
    run(&mut session, Step::OpenConnDef { page, before: Box::new(before), after: Box::new(after) });
    assert!(!session.has_open_ops());
}

#[test]
fn rows_that_changed_since_the_frame_are_refused() {
    let mut session = session();
    let (page, id, tag) = cable_definition(&mut session);
    let rows = session.prj.pages.len();
    refused(&mut session, Step::PickCable(page, id + 1, tag.clone()));
    refused(&mut session, Step::PickCable(rows, id, tag.clone()));
    refused(&mut session, Step::NumberCores(page, id + 1));
    refused(&mut session, Step::AssignCrossed(rows, id));
    refused(&mut session, Step::ReapplyConnDef(page, id + 1));
    refused(&mut session, Step::NewConnDef(page, id));
    refused(&mut session, Step::NewConnDef(rows, id));
    let symbols = session.prj.pages[page].symbols.iter().map(|s| s.id).collect::<Vec<_>>();
    if let Some(&first) = symbols.first() {
        let wrong = vec![(0, first + 1)];
        refused(&mut session, Step::InterruptionSide(page, wrong.clone(), TextSide::Above, false));
        refused(&mut session, Step::InterruptionAlong(page, wrong, true));
        refused(&mut session, Step::InterruptionSide(page, vec![(symbols.len(), first)], TextSide::Above, false));
    }
}

#[test]
fn cable_definition_steps_are_one_step_each_and_the_cable_data_follows_the_wire_edit() {
    let mut session = session();
    let (page, id, tag) = cable_definition(&mut session);
    // Typing into the cable of the definition: an open edit of the cables.
    let start = project(&session);
    let mut cables = session.prj.cables.clone();
    let row = cables.iter().position(|c| c.tag == tag).unwrap();
    cables[row].cross_section = "2.5 mm²".into();
    run(&mut session, Step::OpenCables(cables));
    let rev = session.history.rev;
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    session.undo();
    assert_eq!(project(&session), start);
    // The cores assigned to the crossed wires by the command of the plugin, after they were taken from them.
    edit_copy(&mut session, "free_wires", |prj| {
        prj.pages[page].wires.iter_mut().filter(|w| w.cable == tag).for_each(|w| {
            w.set_cable("");
            w.core.clear();
        });
        Ok(())
    })
    .unwrap();
    let Done::Assigned(text, warning) = one_step(&mut session, "apply_cable_definition", |s| run(s, Step::AssignCrossed(page, id))) else { panic!("assigned") };
    assert!(!text.is_empty() && !warning);
    assert!(session.prj.pages[page].wires.iter().any(|w| w.cable == tag && !w.core.is_empty()));
    // Numbering the cores and picking another cable also assign.
    edit_copy(&mut session, "other_cores", |prj| {
        prj.cables.iter_mut().filter(|c| c.tag == tag).for_each(|c| c.cores = "A B".into());
        Ok(())
    })
    .unwrap();
    one_step(&mut session, "number_cable_cores", |s| run(s, Step::NumberCores(page, id)));
    assert!(session.prj.cable(&tag).is_some_and(|c| c.cores.ends_with("GNYE")));
    let Done::Tag(other) = run(&mut session, Step::NewCable(String::new())) else { panic!("a tag") };
    one_step(&mut session, "pick_cable_of_definition", |s| run(s, Step::PickCable(page, id, other.clone())));
    let def = session.prj.pages[page].cable_defs.iter().find(|c| c.id == id).unwrap();
    assert_eq!(def.cable, other);
}

#[test]
fn the_texts_of_interruption_points_are_placed_by_the_command_of_the_plugin() {
    let (mut session, page, rows) = interruption_points();
    let side = |s: &Session| s.prj.pages[page].symbols[rows[0].0].text_side;
    one_step(&mut session, "place_interruption_texts", |s| run(s, Step::InterruptionSide(page, rows.clone(), TextSide::Above, false)));
    assert_eq!(side(&session), TextSide::Above);
    assert!(rows.iter().all(|&(i, _)| session.prj.pages[page].symbols[i].text_side == TextSide::Above));
    one_step(&mut session, "place_interruption_texts", |s| run(s, Step::InterruptionSide(page, rows.clone(), TextSide::Auto, true)));
    assert_eq!(side(&session), TextSide::Auto);
    assert!(rows.iter().all(|&(i, _)| !session.prj.pages[page].symbols[i].text_along));
}

#[test]
fn interruption_points_are_made_incoming_or_outgoing_in_one_step() {
    let (mut session, page, rows) = interruption_points();
    let directions = |s: &Session| rows.iter().map(|&(i, _)| references::chain_direction(&s.prj, &s.prj.pages[page].symbols[i])).collect::<Vec<_>>();
    assert!(directions(&session).iter().all(Option::is_none));
    one_step(&mut session, "set_interruption_direction", |s| run(s, Step::InterruptionDirection(page, rows.clone(), "Incoming".into())));
    assert!(directions(&session).iter().all(|d| *d == Some(false)));
    // The same again writes nothing.
    let rev = session.history.rev;
    run(&mut session, Step::InterruptionDirection(page, rows.clone(), "Incoming".into()));
    assert_eq!(session.history.rev, rev);
    one_step(&mut session, "set_interruption_direction", |s| run(s, Step::InterruptionDirection(page, rows.clone(), "Outgoing".into())));
    assert!(directions(&session).iter().all(|d| *d == Some(true)));
    one_step(&mut session, "set_interruption_direction", |s| run(s, Step::InterruptionDirection(page, rows.clone(), String::new())));
    assert!(directions(&session).iter().all(Option::is_none));
    refused(&mut session, Step::InterruptionDirection(page, vec![(rows[0].0, rows[0].1 + 1)], "Incoming".into()));
}

/// An example with interruption points: the session, the page row and up to two of its points (rows and ids).
fn interruption_points() -> (Session, usize, Vec<(usize, u64)>) {
    let session = Session::new(sample::EXAMPLES.iter().map(|e| (e.build)()).find(|p| p.pages.iter().any(|pg| pg.symbols.iter().any(|s| s.sym == "intr"))).expect("an example with interruption points"), None);
    let (page, rows) = session
        .prj
        .pages
        .iter()
        .enumerate()
        .find_map(|(p, pg)| {
            let rows: Vec<(usize, u64)> = pg.symbols.iter().enumerate().filter(|(_, s)| s.sym == "intr").map(|(i, s)| (i, s.id)).take(2).collect();
            (!rows.is_empty()).then_some((p, rows))
        })
        .unwrap();
    (session, page, rows)
}

#[test]
fn placement_schemes_are_one_step_each() {
    let mut session = session();
    let (page, row, symbol) = a_symbol(&session);
    let id = symbol.id;
    // A property placed beside the symbol, as the click on a key of the picker does.
    let args = json!({ "id": id, "key": "device.rated_power" });
    run_named(&mut session, &plugins(), "place_property", args).unwrap();
    assert!(!session.prj.pages[page].symbols[row].props.is_empty());
    // A name no one gave: the command refuses an empty one.
    refused(&mut session, Step::SaveScheme(id, String::new()));
    one_step(&mut session, "save_property_scheme", |s| run(s, Step::SaveScheme(id, "Mine".into())));
    assert_eq!(session.prj.pages[page].symbols[row].scheme, session.prj.library_id(props::KIND, "Mine"));
    refused(&mut session, Step::ApplyScheme(id, "Not a scheme".into()));
    // Placed again at another symbol it gives that one the properties.
    let other = session.prj.pages[page].symbols.iter().find(|s| s.id != id && s.props.is_empty()).expect("a symbol without placed properties").id;
    one_step(&mut session, "apply_property_scheme", |s| run(s, Step::ApplyScheme(other, "Mine".into())));
    assert!(session.prj.pages[page].symbols.iter().find(|s| s.id == other).is_some_and(|s| !s.props.is_empty()));
    // Taking the settings of a placed property into every scheme that places it.
    let mut placed = session.prj.pages[page].symbols[row].props[0].clone();
    placed.size += 1.5;
    one_step(&mut session, "apply_settings_to_schemes", |s| run(s, Step::TakeSettings(Box::new(placed.clone()))));
    assert!(props::scheme(&session.prj, "Mine").unwrap().entries.iter().any(|p| p.size == placed.size));
    let key = symbol.library_key().to_string();
    one_step(&mut session, "set_default_property_scheme", |s| run(s, Step::DefaultScheme(key.clone(), "Mine".into())));
    refused(&mut session, Step::DefaultScheme(key.clone(), "Not a scheme".into()));
    // A scheme the symbol still has is not removed from it, an unused one goes.
    one_step(&mut session, "set_default_property_scheme", |s| run(s, Step::DefaultScheme(key, String::new())));
    let other = props::capture(&session.prj.symbol_table(), &session.prj.pages[page].symbols[row], "Spare");
    edit_copy(&mut session, "define_scheme", |prj| props::define_scheme(prj, other)).unwrap();
    one_step(&mut session, "remove_property_scheme", |s| run(s, Step::DropScheme("Spare".into())));
    assert!(props::scheme(&session.prj, "Spare").is_none());
}

/// #685 review: the commands find a page by its full name, so pages of different structures may share a short name.
#[test]
fn pages_that_share_a_name_in_different_structures_are_addressed_by_their_full_name() {
    let mut session = session();
    let n = session.prj.pages.len();
    assert!(n >= 2);
    edit(&mut session, |prj| {
        for (i, code) in ["A1", "A2"].into_iter().enumerate() {
            prj.pages[i].name = "1".into();
            prj.pages[i].function = code.into();
        }
    });
    let names: Vec<String> = (0..2).map(|i| page_name(&session.prj, i).expect("a full name")).collect();
    assert_ne!(names[0], names[1]);
    assert_eq!(structure::find_page(&session.prj, &names[1]), Ok(Some(1)));
    // The same full name twice, or a name with spaces the command does not find, is refused.
    edit(&mut session, |prj| prj.pages[1].function = "A1".into());
    assert!(page_name(&session.prj, 1).is_err());
    edit(&mut session, |prj| {
        prj.pages[1].function.clear();
        prj.pages[1].name = " 1".into();
    });
    assert!(page_name(&session.prj, 1).is_err());
}

/// #685 review: an id held twice must not let an edit delete an object.
#[test]
fn an_id_held_twice_is_refused_and_changes_nothing() {
    let mut session = session();
    let (page, row, before) = a_symbol(&session);
    let other = (page + 1) % session.prj.pages.len();
    let mut twin = before.clone();
    twin.tag = "-TWIN".into();
    edit(&mut session, |prj| prj.pages[other].symbols.push(twin));
    let mut after = before.clone();
    after.tag_offset = Some(openecraft_core::geom::p(2.0, 3.0));
    refused(&mut session, Step::OpenObject { page, before: symbol_object(&before), after: symbol_object(&after) });
    refused(&mut session, Step::Replace { page, name: "reset_tag_position", before: symbol_object(&before), after: symbol_object(&after) });
    assert_eq!(session.prj.pages[page].symbols[row], before);
}

/// #685 review: a tag stored with spaces is renamed as before the command existed.
#[test]
fn a_device_whose_tag_has_spaces_is_renamed() {
    let mut session = session();
    let (page, row, _) = a_symbol(&session);
    let old = session.prj.pages[page].symbols[row].tag.clone();
    edit(&mut session, |prj| {
        for pg in &mut prj.pages {
            for s in pg.symbols.iter_mut().filter(|s| s.tag == old) {
                s.tag = format!("{old} ");
            }
        }
    });
    let new = "-Q98".to_string();
    one_step(&mut session, "rename_device", |s| run(s, Step::RenameDevice(format!("{old} "), new.clone())));
    assert!(session.prj.all_tags().contains(&new));
}

#[test]
fn the_line_type_table_is_one_step_when_the_gesture_ends() {
    let mut session = session();
    let start = project(&session);
    let mut rows = vec![graphics::LineTypeDef { name: "Long".into(), pattern: vec![3.0, -1.0], ..Default::default() }];
    run(&mut session, Step::OpenLineTypes(rows.clone()));
    rows[0].length = 8.0;
    run(&mut session, Step::OpenLineTypes(rows.clone()));
    let rev = session.history.rev;
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    assert_eq!(session.prj.line_types, rows);
    session.undo();
    assert_eq!(project(&session), start);
}

/// #768 review: a pattern edited in the Layers pane gives the shapes and layers of the line type the look older versions
/// draw, as `set_line_type` does, so that they keep it when the line type is removed.
#[test]
fn a_pattern_edited_in_the_pane_updates_the_look_of_older_versions() {
    let mut session = session();
    edit(&mut session, |prj| {
        prj.line_types.push(graphics::LineTypeDef { name: "Long".into(), pattern: vec![3.0, -1.5], ..Default::default() });
        let mut layer = Layer::new("Long lines");
        layer.set_line_type("Long", &prj.line_types);
        prj.layers.push(layer);
        let id = prj.new_id();
        let mut s = Shape { id, a: openecraft_core::geom::p(20.0, 20.0), b: openecraft_core::geom::p(60.0, 20.0), ..Default::default() };
        graphics::set_shape_line_type(&mut s, "Long", &prj.line_types);
        prj.pages[0].graphics_mut().shapes_mut().push(s);
    });
    let dashed = |session: &Session| (session.prj.pages[0].graphics().shapes().last().unwrap().dashed, graphics::layer(&session.prj, "Long lines").unwrap().line_type);
    assert_eq!(dashed(&session), (true, graphics::LineType::Dashed));
    let mut rows = session.prj.line_types.clone();
    rows[0].pattern = vec![3.0];
    run(&mut session, Step::OpenLineTypes(rows.clone()));
    session.commit(true);
    assert_eq!(session.prj.line_types, rows);
    assert_eq!(dashed(&session), (false, graphics::LineType::Solid));
    // A length the table refuses changes nothing.
    rows[0].length = graphics::MAX_PATTERN + 1.0;
    refused(&mut session, Step::OpenLineTypes(rows));
}

#[test]
fn a_region_value_is_one_step_of_update_region_and_checked_by_it() {
    use openecraft_core::model::properties::{ObjectClass, PropDef};
    use openecraft_core::model::region::Region;
    let mut session = session();
    let page = session.prj.pages.iter().position(|pg| pg.kind == PageKind::Schematic).expect("a schematic page");
    let id = 987_654_000;
    edit(&mut session, |prj| {
        openecraft_core::properties::define(prj, PropDef { key: "user.zone".into(), name: "Zone".into(), class: ObjectClass::Function, inherit_from_region: true, ..Default::default() }).unwrap();
        let polygon = vec![openecraft_core::geom::p(10.0, 10.0), openecraft_core::geom::p(60.0, 10.0), openecraft_core::geom::p(60.0, 50.0)];
        prj.pages[page].regions.push(Region { id, polygon, ..Default::default() });
    });
    let value = |s: &Session| s.prj.pages[page].regions.iter().find(|r| r.id == id).unwrap().values.get("user.zone").cloned();
    one_step(&mut session, "update_region", |s| run(s, Step::RegionValue { page, id, key: "user.zone".into(), value: "Z1".into() }));
    assert_eq!(value(&session).as_deref(), Some("Z1"));
    // A key that is no property taking region values, and a region that is gone, change nothing.
    refused(&mut session, Step::RegionValue { page, id, key: "user.nothing".into(), value: "x".into() });
    refused(&mut session, Step::RegionValue { page, id: id + 1, key: "user.zone".into(), value: "x".into() });
    // An empty value removes it.
    one_step(&mut session, "update_region", |s| run(s, Step::RegionValue { page, id, key: "user.zone".into(), value: String::new() }));
    assert_eq!(value(&session), None);
}

#[test]
fn a_suggestion_chosen_for_a_free_text_sets_it_and_takes_its_translations_in_one_step() {
    let mut session = session();
    let page = session.page;
    edit(&mut session, |prj| {
        prj.languages.targets = vec!["de".into()];
        prj.pages[page].texts.push(TextItem { id: 777_002, text: "Ma".into(), ..Default::default() });
    });
    let before = session.prj.pages[page].texts.iter().find(|t| t.id == 777_002).unwrap().clone();
    let after = TextItem { text: "Main switch".into(), ..before.clone() };
    let chosen = openecraft_core::translation::Suggestion { text: "Main switch".into(), translations: [("de".to_string(), "Hauptschalter".to_string())].into(), system: true };
    one_step(&mut session, "take_translation_suggestion", |s| run(s, Step::Suggestion { page, before: Object::Text(Box::new(before.clone())), after: Object::Text(Box::new(after.clone())), chosen: chosen.clone() }));
    assert_eq!(session.prj.languages.lookup("Main switch", "de"), Some("Hauptschalter"));
    assert_eq!(session.prj.pages[page].texts.iter().find(|t| t.id == 777_002).unwrap().text, "Main switch");
    refused(&mut session, Step::Suggestion { page, before: Object::Text(Box::new(before)), after: Object::Text(Box::new(after)), chosen });
}
