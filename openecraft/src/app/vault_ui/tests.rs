use super::*;
use openecraft_core::model::Project;

#[test]
fn the_upload_of_a_connector_file_is_one_export_step() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx));
    app.replace_project(openecraft_core::sample::demo_project(), None);
    let i = CONNECTORS.iter().position(|c| c.id == "pdm").unwrap();
    let (before, rev) = (Project::clone(&app.session.prj), app.session.history.rev);
    let bytes = app.vault_content(&What::Connector(i)).unwrap();
    assert!(String::from_utf8(bytes).unwrap().contains("documents"));
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    assert_eq!(app.session.prj.integration.log.len(), 1);
    assert!(app.session.prj.integration.baseline.contains_key("pdm"));
    app.session.undo();
    assert_eq!(Project::clone(&app.session.prj), before);
}

#[test]
fn a_model_from_the_vault_is_one_step_for_a_project_part_and_none_for_a_database_part() {
    use super::super::test_steps::{one_step, refused};
    use openecraft_core::parts::{Part, PartsDb};
    let mut prj = openecraft_core::sample::demo_project();
    prj.parts.push(Part { number: "PRJ.MODEL".into(), ..Default::default() });
    let mut session = crate::session::Session::new(prj, None);
    let mut db = PartsDb::new(vec![Part { number: "DB.MODEL".into(), ..Default::default() }]);
    let obj = "v 0 0 0\nv 30 0 0\nv 30 20 0\nv 0 20 10\nf 1 2 3\nf 1 3 4\n";
    let msg = one_step(&mut session, "assign_model", |s| import_part_model(s, &mut db, "PRJ.MODEL", ModelKind::Mesh3d, "part.obj", obj.as_bytes()).unwrap());
    assert!(msg.contains("part.obj"), "{msg}");
    assert!(session.prj.parts.iter().find(|p| p.number == "PRJ.MODEL").unwrap().model_3d.is_some());
    // A file that is no model, a part nowhere: nothing changes.
    refused(&mut session, |s| import_part_model(s, &mut db, "PRJ.MODEL", ModelKind::Mesh3d, "bad.stl", b"garbage"));
    refused(&mut session, |s| import_part_model(s, &mut db, "NOWHERE", ModelKind::Mesh3d, "part.obj", obj.as_bytes()));
    // A part of the database only: the database takes the model, the project does not change.
    let (before, rev, writes) = (Project::clone(&session.prj), session.history.rev, session.prj.writes());
    import_part_model(&mut session, &mut db, "DB.MODEL", ModelKind::Mesh3d, "part.obj", obj.as_bytes()).unwrap();
    assert!(db.iter().next().unwrap().model_3d.is_some());
    assert_eq!((Project::clone(&session.prj), session.history.rev, session.prj.writes()), (before, rev, writes));
}

#[test]
fn the_pane_draws_without_the_app_writes_nothing_and_names_the_file_by_the_offer() {
    let mut session = crate::session::Session::new(openecraft_core::sample::demo_project(), None);
    let db = openecraft_core::parts::PartsDb::new(Vec::new());
    let (before, rev) = (Project::clone(&session.prj), session.history.rev);
    let offers = vec![
        Offer { what: What::Project, title: "Project file".into(), name: "Plant.oec".into() },
        Offer { what: What::Connector(0), title: "ERP".into(), name: "Plant_erp.csv".into() },
    ];
    let mut vault = crate::vault::Vault::default();
    let mut st = VaultUi::default();
    let ctx = egui::Context::default();
    let draw = |vault: &mut crate::vault::Vault, st: &mut VaultUi, offers: &[Offer]| {
        let mut actions = Vec::new();
        ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
            actions = vault_pane(vault, st, &session.prj, &db, offers, ui);
        })
        .drop_without_applying_deltas();
        assert!(actions.is_empty());
    };
    // Signed out: the sign-in form only, the offers are not read.
    draw(&mut vault, &mut st, &[]);
    assert!(st.name.is_empty());
    // Signed in: the upload takes the file name of the offer chosen.
    vault.signed_in = true;
    draw(&mut vault, &mut st, &offers);
    assert_eq!(st.name, "Plant.oec");
    st.what = What::Connector(0);
    st.name.clear();
    draw(&mut vault, &mut st, &offers);
    assert_eq!(st.name, "Plant_erp.csv");
    assert_eq!((Project::clone(&session.prj), session.history.rev), (before, rev));
    session.commit(true);
    assert_eq!(session.history.rev, rev);
}
