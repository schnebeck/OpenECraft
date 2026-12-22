use super::*;
use crate::session::Session;
use crate::testing::{run, session, temp_dir};
use openecraft_api::{kind_of, ErrorKind};
use openecraft_core::collab::{ProjectRight, ProjectRole};
use serde_json::json;

const URL: &str = "http://projects.test";

/// A project server that holds the project "Plant" and grants `0` on it.
struct Fake(Vec<ProjectRight>);

impl Transport for Fake {
    fn fetch(&self, req: &ehttp::Request) -> ehttp::Result<ehttp::Response> {
        assert_eq!(req.headers.get("Authorization"), Some("Bearer secret"));
        let bytes = match req.url.strip_prefix(URL).unwrap() {
            "/api/v1/projects" => serde_json::to_vec(&[ProjectSummary { name: "Plant".into(), rights: self.0.clone(), ..Default::default() }]),
            "/api/v1/projects/Plant" => serde_json::to_vec(&Snapshot { revision: 3, project: openecraft_core::sample::demo_project(), ..Default::default() }),
            "/api/v1/info" => serde_json::to_vec(&ServerInfo::default()),
            other => panic!("unexpected request: {other}"),
        };
        Ok(ehttp::Response { url: req.url.clone(), ok: true, status: 200, status_text: String::new(), headers: Default::default(), bytes: bytes.unwrap() })
    }
}

fn connected(granted: &[ProjectRight]) -> Session {
    let mut s = session();
    s.project_server = Some(ProjectServer { endpoint: ProjectEndpoint { url: URL.into(), token: "secret".into() }, transport: Box::new(Fake(granted.to_vec())) });
    s
}

fn refused(result: Result<serde_json::Value, String>) {
    let e = result.unwrap_err();
    assert_eq!(kind_of(&e), ErrorKind::Refused, "{e}");
}

#[test]
fn the_server_is_the_one_the_user_named() {
    let env = |k: &str| match k {
        "OPENECRAFT_PROJECT_SERVER" => Some(URL.to_string()),
        "OPENECRAFT_PROJECT_TOKEN" => Some("secret".to_string()),
        _ => None,
    };
    assert!(ProjectServer::from_settings(&Options::default(), |_| None).is_none());
    assert_eq!(ProjectServer::from_settings(&Options::default(), env).unwrap().endpoint, ProjectEndpoint { url: URL.into(), token: "secret".into() });
    let words = ["--project-server", "http://other", "--project-token", "t", "--project", "Plant", "list_pages"].map(String::from);
    let o = crate::args::parse(&words).unwrap().options;
    assert_eq!(ProjectServer::from_settings(&o, env).unwrap().endpoint, ProjectEndpoint { url: "http://other".into(), token: "t".into() });
    assert!(run(&mut session(), "open_shared_project", json!({ "name": "Plant" })).is_err(), "no server named");
}

/// `--as-role` takes rights away and never adds one to what the server grants.
#[test]
fn a_role_never_gives_more_than_the_server_grants() {
    let mut s = connected(ProjectRole::Viewer.rights());
    s.set_role(ProjectRole::Admin);
    run(&mut s, "open_shared_project", json!({ "name": "Plant" })).unwrap();
    assert!(run(&mut s, "list_pages", json!({})).is_ok());
    refused(run(&mut s, "add_page", json!({ "name": "9" })));
    refused(run(&mut s, "set_project_info", json!({ "company": "ACME" })));
    assert!(!s.unsaved());

    let mut s = connected(ProjectRole::Manager.rights());
    s.set_role(ProjectRole::Viewer);
    run(&mut s, "open_shared_project", json!({ "name": "Plant" })).unwrap();
    refused(run(&mut s, "add_page", json!({ "name": "9" })));

    // The limit of the server goes with its project, that of the role stays.
    let mut s = connected(ProjectRole::Viewer.rights());
    run(&mut s, "open_shared_project", json!({ "name": "Plant" })).unwrap();
    let other = connected(&[]).lend();
    s.give_back(other);
    refused(run(&mut s, "add_page", json!({ "name": "9" })));
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    assert!(run(&mut s, "add_page", json!({ "name": "9" })).is_ok());
}

#[test]
fn a_change_of_a_shared_project_is_never_lost_silently() {
    let mut s = connected(ProjectRole::Editor.rights());
    s.open_shared("Plant").unwrap();
    assert!(s.write_back().is_ok(), "nothing changed");
    run(&mut s, "set_project_info", json!({ "company": "ACME" })).unwrap();
    assert!(s.write_back().unwrap_err().contains("Plant"));
    assert!(run(&mut s, "open_shared_project", json!({ "name": "Plant" })).is_err(), "unsaved changes");
    let e = s.open_shared("Other").unwrap_err();
    assert_eq!(kind_of(&e), ErrorKind::NotFound, "{e}");
    assert!(s.unsaved(), "a project that did not open leaves the open one");
}

/// Files are copies that leave the project: with the right to export only, and a copy is not limited any more.
#[test]
fn a_copy_of_a_shared_project_needs_the_right_to_export() {
    let dir = temp_dir("shared-copy");
    let path = dir.join("copy.oec").display().to_string();
    let mut s = connected(ProjectRole::Viewer.rights());
    s.open_shared("Plant").unwrap();
    s.plugins.set_rights(Rights { project: None, functions: Some(Default::default()) });
    refused(run(&mut s, "save_project", json!({ "path": path })));
    refused(run(&mut s, "archive_project", json!({ "path": dir.join("a.oecz").display().to_string() })));
    refused(run(&mut s, "export_settings", json!({ "path": dir.join("s.json").display().to_string() })));
    refused(run(&mut s, "export", json!({ "format": "pdf" })));
    refused(run(&mut s, "share_link", json!({})));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "nothing was written");
    s.open_shared("Plant").unwrap();
    run(&mut s, "save_project", json!({ "path": path })).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
