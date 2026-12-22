use super::*;
// uses of the module

#[test]
fn start_draws_and_opening_the_chosen_example_replaces_the_project() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.recent = vec![crate::recent::Recent { path: "C:/projects/plant.oecp".into(), date: "2026-12-08".into(), pinned: true }];
    ctx.run_ui(egui::RawInput::default(), |ui| app.start_page(ui)).textures_delta.clear();
    // The example links of the welcome page set the chosen example, then run the command.
    let key = sample::EXAMPLES[0].key;
    app.pending_example = Some(key);
    app.run(&ctx, Cmd::OpenExample);
    assert_eq!(app.example, Some(key));
    assert_eq!(app.session.prj.info.name, sample::example(key).expect("example").info.name);
}

#[test]
fn an_export_profile_runs_its_export_with_its_settings_and_is_listed_under_export() {
    use openecraft_core::model::integration::ExportProfile;
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let short = openecraft_core::charset::Charset { max_len: Some(8), ..openecraft_core::plc::identifier() };
    let p = ExportProfile { name: "S7 short".into(), exporter: "plc_table".into(), language: "de".into(), charset: Some(short.clone()), ..Default::default() };
    let plc = app.plugins.exporter("plc_table").cloned().unwrap();
    let (lang, args) = profile_run(&p, &plc).unwrap();
    assert_eq!(lang, Some("de"));
    assert_eq!(openecraft_core::interchange::charset_of(&Args(&args), openecraft_core::plc::identifier()), short);
    // An export without characters of its target does not get them; its parameters are read by their kinds.
    let svg = app.plugins.exporter("svg").cloned().unwrap();
    let page = ExportProfile { name: "Page".into(), exporter: "svg".into(), options: [("page".to_string(), "1".to_string())].into(), charset: Some(short), ..Default::default() };
    let (lang, args) = profile_run(&page, &svg).unwrap();
    assert_eq!((lang, args.len(), args["page"].as_str()), (None, 1, Some("1")));
    let wrong = ExportProfile { options: [("colour".to_string(), "x".to_string())].into(), ..page };
    assert!(profile_run(&wrong, &svg).is_err());
    // A parameter the export needs and the editor does not give comes from the profile.
    let nailboard = app.plugins.exporter("nailboard").cloned().unwrap();
    let board = ExportProfile { name: "Board".into(), exporter: "nailboard".into(), ..Default::default() };
    assert!(profile_run(&board, &nailboard).unwrap_err().contains("harness"));
    let board = ExportProfile { options: [("harness".to_string(), "-WH1".to_string())].into(), ..board };
    assert_eq!(profile_run(&board, &nailboard).unwrap().1["harness"], "-WH1");
    // File › Export lists the profiles of the project.
    let mut prj = sample::demo_project();
    prj.integration.export_profiles.push(p);
    app.session = crate::session::Session::new(prj, None);
    app.closed = false;
    ctx.run_ui(egui::RawInput::default(), |ui| app.backstage_export(ui)).textures_delta.clear();
}

#[test]
fn the_backstage_is_worked_by_access_characters_and_arrow_keys() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.backstage = Some(Page::Info);
    let key = |key: Key, modifiers: egui::Modifiers| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let press = |app: &mut App, events: Vec<egui::Event>| {
        let raw = egui::RawInput { events, ..Default::default() };
        ctx.run_ui(raw, |ui| app.backstage_keys(ui.ctx())).textures_delta.clear();
    };
    let entries = crate::ribbon::backstage_entries();
    let keys = crate::ribbon::backstage_keys();
    let of = |p: Page| keys[entries.iter().position(|e| *e == Entry::Page(p)).unwrap()];
    let key_of = |p: Page| Key::from_name(&of(p).to_string()).unwrap();
    // The character alone, or with Alt.
    press(&mut app, vec![key(key_of(Page::Open), egui::Modifiers::NONE)]);
    assert_eq!(app.backstage, Some(Page::Open));
    press(&mut app, vec![key(key_of(Page::Help), egui::Modifiers::ALT)]);
    assert_eq!(app.backstage, Some(Page::Help));
    // Ctrl and a letter are left to the shortcuts.
    press(&mut app, vec![key(key_of(Page::New), egui::Modifiers::COMMAND)]);
    assert_eq!(app.backstage, Some(Page::Help));
    // Up moves the highlight from the entry of the page, Enter opens it.
    press(&mut app, vec![key(Key::ArrowUp, egui::Modifiers::NONE)]);
    let at = app.backstage_cursor.unwrap();
    assert!(at < entries.iter().position(|e| *e == Entry::Page(Page::Help)).unwrap());
    // Back to a page: Up until one is highlighted.
    app.backstage_cursor = Some(1);
    press(&mut app, vec![key(Key::ArrowUp, egui::Modifiers::NONE)]);
    assert_eq!(app.backstage_cursor, Some(0));
    press(&mut app, vec![key(Key::Enter, egui::Modifiers::NONE)]);
    assert_eq!(app.backstage, Some(Page::New));
    // Drawn with the characters.
    ctx.run_ui(egui::RawInput::default(), |ui| app.backstage_ui(ui, Page::New)).textures_delta.clear();
}

#[test]
fn the_backstage_leaves_its_keys_to_a_dialog_in_front_and_to_disabled_entries() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.backstage = Some(Page::New);
    let entries = crate::ribbon::backstage_entries();
    let keys = crate::ribbon::backstage_keys();
    let key_of = |e: Entry| Key::from_name(&keys[entries.iter().position(|x| *x == e).unwrap()].to_string()).unwrap();
    let event = |key: Key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    let press = |app: &mut App, events: Vec<egui::Event>| -> usize {
        let raw = egui::RawInput { events, ..Default::default() };
        let mut left = 0;
        ctx.run_ui(raw, |ui| {
            app.backstage_keys(ui.ctx());
            left = ui.input(|i| i.events.len());
        })
        .textures_delta
        .clear();
        left
    };
    // Settings open over the backstage: its letters, arrows and Enter are the dialog's.
    app.run(&ctx, Cmd::Settings);
    app.dialogs.top = Some(dialog::dialog_id("settings"));
    assert_eq!(press(&mut app, vec![event(key_of(Entry::Page(Page::Open)))]), 1, "the key stays in the queue");
    press(&mut app, vec![event(Key::ArrowDown), event(Key::Enter)]);
    assert_eq!(app.backstage, Some(Page::New));
    assert_eq!(app.backstage_cursor, None);
    app.dialogs.top = None;
    // A disabled entry (Print needs a project; none is open) leaves its key alone.
    app.closed = true;
    assert_eq!(press(&mut app, vec![event(key_of(Entry::Page(Page::Print)))]), 1);
    assert_eq!(app.backstage, Some(Page::New));
    // An Alt access key takes the text it types on macOS too.
    let alt = egui::Event::Key { key: key_of(Entry::Page(Page::Open)), physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::ALT };
    assert_eq!(press(&mut app, vec![alt, egui::Event::Text("o".into())]), 0);
    assert_eq!(app.backstage, Some(Page::Open));
}

#[test]
fn a_wire_machine_profile_gives_the_same_file_in_the_editor_and_on_the_command_line() {
    use openecraft_core::model::integration::ExportProfile;
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let mut prj = sample::demo_project();
    prj.info.id = "0190a8b4-7c1e-7d2a-9f00-123456789abc".into();
    let charset = openecraft_core::charset::Charset { extra: "-".into(), replacement: '-', ..openecraft_core::plc::identifier() };
    for exporter in ["wire_komax", "wire_schleuniger", "wire_rittal"] {
        let p = ExportProfile { name: exporter.into(), exporter: exporter.into(), options: [("harness".to_string(), "-WH1".to_string())].into(), charset: Some(charset.clone()), ..Default::default() };
        openecraft_core::interchange::put_profile(&mut prj, p).unwrap();
    }
    app.replace_project(prj.clone(), None);
    app.session.refresh(&app.plugins, false);
    while app.session.opening().is_some() {
        app.session.opening_shown();
        app.session.refresh(&app.plugins, false);
    }
    for exporter in ["wire_komax", "wire_schleuniger", "wire_rittal"] {
        let p = prj.integration.export_profiles.iter().find(|p| p.name == exporter).unwrap();
        let e = app.plugins.exporter(exporter).cloned().unwrap();
        let (lang, args) = profile_run(p, &e).unwrap();
        let (_, editor) = app.exporter_output(&e, lang, args).unwrap();
        let cli = serde_json::json!({ "profile": exporter });
        let cli = openecraft_api::output::export_content(&app.plugins, None, &prj, &Args(cli.as_object().unwrap()), None).unwrap();
        let cli = cli.text().unwrap();
        assert!(cli.lines().count() > 2, "{cli}");
        assert_eq!(String::from_utf8(editor).unwrap(), cli, "{exporter}");
    }
}
