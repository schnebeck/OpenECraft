use super::*;
use crate::parts_server::Server;
use openecraft_client::{ehttp, Endpoint, PortalKind};
use crate::testing::{new_session, part, run, session_with, temp_dir, FakeServer, URL};
use openecraft_parts::to_csv;

fn server() -> FakeServer {
    let server = FakeServer::default();
    server.parts.borrow_mut().extend([part("ACME.K1", "Contactors"), part("ACME.F1", "Fuses"), part("ACME.K2", "Contactors")]);
    server
}

#[test]
fn search_and_get() {
    let mut s = session_with(&server());
    assert_eq!(run(&mut s, "parts_connect", json!({})).unwrap()["info"]["parts"], 3);
    let hits = run(&mut s, "parts_search", json!({ "group": "Contactors", "limit": 1 })).unwrap();
    assert_eq!(hits["total"], 2);
    assert_eq!(hits["parts"], json!([{ "number": "ACME.K1", "manufacturer": "ACME", "type_number": "", "description": "", "group": "Contactors" }]));
    let full = run(&mut s, "parts_search", json!({ "query": "F1", "full": true })).unwrap();
    assert!(full["parts"][0].get("price").is_some());
    assert_eq!(run(&mut s, "parts_get", json!({ "number": "ACME.F1" })).unwrap()["group"], "Fuses");
    assert_eq!(run(&mut s, "parts_get", json!({ "number": "NOPE" })).unwrap_err(), "Unknown part: NOPE");
}

#[test]
fn save_rename_and_delete() {
    let srv = server();
    let mut s = session_with(&srv);
    run(&mut s, "parts_save", json!({ "part": { "number": "ACME.X1", "description": "New" } })).unwrap();
    assert!(srv.parts.borrow().iter().any(|p| p.number == "ACME.X1" && p.description == "New"));
    assert!(run(&mut s, "parts_save", json!({ "part": { "description": "no number" } })).is_err());
    assert!(run(&mut s, "parts_save", json!({ "part": { "number": "A", "price": "cheap" } })).unwrap_err().starts_with("Not a valid part"));

    assert_eq!(run(&mut s, "parts_rename", json!({ "number": "ACME.X1", "new_number": "ACME.K1" })).unwrap_err(), "Part number already exists");
    run(&mut s, "parts_rename", json!({ "number": "ACME.X1", "new_number": "ACME.X2" })).unwrap();
    let numbers: Vec<String> = srv.parts.borrow().iter().map(|p| p.number.clone()).collect();
    assert!(numbers.contains(&"ACME.X2".to_string()) && !numbers.contains(&"ACME.X1".to_string()));

    run(&mut s, "parts_delete", json!({ "number": "ACME.X2" })).unwrap();
    assert!(run(&mut s, "parts_delete", json!({ "number": "ACME.X2" })).is_err());
}

#[test]
fn changes_need_the_token() {
    let srv = server();
    let mut s = session_with(&srv);
    s.server.endpoint.token = String::new();
    assert_eq!(run(&mut s, "parts_delete", json!({ "number": "ACME.K1" })).unwrap_err(), "invalid token");
    run(&mut s, "parts_connect", json!({ "token": crate::testing::TOKEN })).unwrap();
    run(&mut s, "parts_delete", json!({ "number": "ACME.K1" })).unwrap();
}

#[test]
fn changes_go_only_to_a_server_the_user_chose() {
    let dir = temp_dir("parts-chosen");
    let srv = server();
    let mut s = session_with(&srv);
    s.server.chosen = false;
    let file = dir.join("company.csv");
    std::fs::write(&file, to_csv(&[part("ACME.N1", "New")])).unwrap();
    let path = file.to_str().unwrap();
    let err = run(&mut s, "parts_import", json!({ "path": path })).unwrap_err();
    assert!(err.starts_with("No parts server chosen") && err.contains(URL), "{err}");
    assert!(run(&mut s, "parts_save", json!({ "part": { "number": "ACME.X1" } })).unwrap_err().starts_with("No parts server chosen"));
    assert!(run(&mut s, "parts_delete", json!({ "number": "ACME.K1" })).unwrap_err().starts_with("No parts server chosen"));
    assert!(run(&mut s, "parts_catalog_save", json!({ "catalog": { "name": "ACME 2026" } })).unwrap_err().starts_with("No parts server chosen"));
    assert!(run(&mut s, "parts_compact", json!({ "keep": 1 })).unwrap_err().starts_with("No parts server chosen"));
    assert_eq!(srv.parts.borrow().len(), 3, "nothing was sent");
    assert!(srv.catalogs.borrow().is_empty());
    // Reading keeps the preset server; neither a password nor a token is sent to it.
    assert_eq!(run(&mut s, "parts_search", json!({ "group": "Fuses" })).unwrap()["source"], "server");
    let token = s.server.endpoint.token.clone();
    let err = run(&mut s, "parts_connect", json!({ "user": "admin", "password": "secret" })).unwrap_err();
    assert!(err.starts_with("No parts server chosen: sign-in data") && err.contains(URL), "{err}");
    assert!(run(&mut s, "parts_connect", json!({ "token": "other" })).unwrap_err().starts_with("No parts server chosen: sign-in data"));
    assert_eq!(s.server.endpoint.token, token);
    run(&mut s, "parts_connect", json!({ "url": URL })).unwrap();
    assert_eq!(run(&mut s, "parts_import", json!({ "path": path })).unwrap()["imported"], 1);
    assert_eq!(srv.parts.borrow().len(), 4);
}

#[test]
fn the_url_of_a_sign_in_with_cloudflare_access_names_the_server() {
    let srv = server();
    let mut s = session_with(&srv);
    s.server.chosen = false;
    assert!(run(&mut s, "parts_save", json!({ "part": { "number": "ACME.X6" } })).unwrap_err().starts_with("No parts server chosen"));
    run(&mut s, "parts_sign_out_access", json!({ "url": URL })).unwrap();
    run(&mut s, "parts_save", json!({ "part": { "number": "ACME.X6" } })).unwrap();
    assert!(srv.parts.borrow().iter().any(|p| p.number == "ACME.X6"));
}

#[test]
fn unreachable_server() {
    let mut s = Session::new(Server { endpoint: Endpoint { url: "http://elsewhere".into(), token: String::new() }, kind: PortalKind::OpenECraft, chosen: true, credentials: Box::new(crate::testing::NoCredentials), transport: Box::new(server()) });
    // Without the server the parts of the project and the built-in catalog are searched.
    let hits = run(&mut s, "parts_search", json!({ "query": "CBL 4G1.5" })).unwrap();
    assert_eq!(hits["source"], "local");
    assert!(hits["server_error"].as_str().unwrap().starts_with("connection failed"), "{hits}");
    assert!(hits["parts"].as_array().unwrap().iter().any(|p| p["number"] == "GEN.CBL-4G1.5"), "{hits}");
    assert_eq!(run(&mut s, "parts_get", json!({ "number": "GEN.CBL-4G1.5" })).unwrap()["group"], "Cables");
    assert!(run(&mut s, "parts_get", json!({ "number": "NOPE" })).unwrap_err().starts_with("connection failed"));
    run(&mut s, "parts_connect", json!({ "url": URL })).unwrap();
    assert_eq!(run(&mut s, "parts_search", json!({ "local": true, "query": "ACME" })).unwrap()["total"], 0, "only the project and the catalog");
    assert_eq!(run(&mut s, "parts_search", json!({ "query": "ACME" })).unwrap()["source"], "server");
    // A part the server does not know comes from the built-in catalog.
    assert_eq!(run(&mut s, "parts_get", json!({ "number": "GEN.CBL-4G1.5" })).unwrap()["group"], "Cables");
}

#[test]
fn import_and_export_files() {
    let dir = temp_dir("parts-files");
    let srv = server();
    let mut s = session_with(&srv);
    let file = dir.join("new.csv");
    std::fs::write(&file, to_csv(&[part("ACME.N1", "New"), part("ACME.N2", "New")])).unwrap();
    assert_eq!(run(&mut s, "parts_import", json!({ "path": file.to_str().unwrap() })).unwrap()["imported"], 2);
    assert_eq!(srv.parts.borrow().len(), 5);

    let csv = run(&mut s, "parts_export", json!({})).unwrap();
    assert!(csv.as_str().unwrap().contains("ACME.N2"));
    let out = dir.join("all.csv");
    run(&mut s, "parts_export", json!({ "path": out.to_str().unwrap() })).unwrap();
    assert_eq!(openecraft_parts::from_csv(&std::fs::read_to_string(out).unwrap()).unwrap().len(), 5);
}

#[test]
fn edz_files_are_imported_with_their_pictures_and_macros() {
    let dir = temp_dir("parts-edz");
    let srv = server();
    let mut s = session_with(&srv);
    let part = r#"<partsmanagement><part P_ARTICLE_PARTNR="SIE.LOGO" P_ARTICLE_DESCR1="en_US@Logic module;" /></partsmanagement>"#;
    let manifest = r#"<manifest><packages><package type="part" key="SIE.LOGO"><items>
        <item type="partxml" locator="SIE.LOGO.part.xml"/><item type="picture" locator="Siemens\logo.png"/><item type="macro" locator="Siemens\logo.ema"/>
        </items></package></packages></manifest>"#;
    let mut w = sevenz_rust2::ArchiveWriter::new(std::io::Cursor::new(Vec::new())).unwrap();
    for (name, data) in [("manifest.xml", manifest.as_bytes()), ("items/partxml/SIE.LOGO.part.xml", part.as_bytes()), ("items/picture/Siemens/logo.png", b"PNG"), ("items/macro/Siemens/logo.ema", b"<EplanPxfRoot/>")] {
        w.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(name), Some(data)).unwrap();
    }
    let file = dir.join("logo.edz");
    std::fs::write(&file, w.finish().unwrap().into_inner()).unwrap();
    let r = run(&mut s, "parts_import", json!({ "path": file.to_str().unwrap() })).unwrap();
    assert_eq!(r["imported"], 1);
    assert_eq!(r["attached"], json!([{ "number": "SIE.LOGO", "file": "logo.png" }, { "number": "SIE.LOGO", "file": "logo.ema" }]));
    let parts = srv.parts.borrow();
    let logo = parts.iter().find(|p| p.number == "SIE.LOGO").unwrap();
    assert_eq!(logo.description, "Logic module");
    let files: Vec<(&str, AttachmentKind)> = logo.attachments.iter().map(|a| (a.name.as_str(), a.kind)).collect();
    assert_eq!(files, [("logo.png", AttachmentKind::Image), ("logo.ema", AttachmentKind::Other)]);
}

#[test]
fn search_with_portal_filters_and_facets() {
    let srv = server();
    {
        let mut parts = srv.parts.borrow_mut();
        parts[0].voltage = "24 V DC".into();
        parts[0].catalog = "acme_2026".into();
        parts[2].lifecycle = openecraft_parts::portal::Lifecycle::Discontinued;
        parts[2].successor = "ACME.K1".into();
    }
    let mut s = session_with(&srv);
    let hits = run(&mut s, "parts_search", json!({ "attributes": { "Voltage": "24 V DC" } })).unwrap();
    assert_eq!(hits["total"], 1);
    assert_eq!(hits["parts"][0]["catalog"], "acme_2026");
    let hits = run(&mut s, "parts_search", json!({ "lifecycle": "discontinued" })).unwrap();
    assert_eq!(hits["parts"][0]["successor"], "ACME.K1");
    let hits = run(&mut s, "parts_search", json!({ "sort": "Number", "descending": true, "facets": true })).unwrap();
    assert_eq!(hits["parts"][0]["number"], "ACME.K2");
    assert_eq!(hits["facets"]["group"], json!([["Contactors", 2], ["Fuses", 1]]));
    assert_eq!(hits["attributes"]["Voltage"], json!([["24 V DC", 1]]));
    let err = run(&mut s, "parts_search", json!({ "lifecycle": "old" })).unwrap_err();
    assert!(err.contains("Active, PhaseOut, Discontinued"), "{err}");
}

#[test]
fn sign_in_favorites_and_users() {
    let srv = server();
    let mut s = session_with(&srv);
    s.server.endpoint.token = String::new();
    assert_eq!(run(&mut s, "parts_connect", json!({ "user": "ann", "password": "no" })).unwrap_err(), "wrong user name or password");
    run(&mut s, "parts_connect", json!({ "user": "ann", "password": "pw" })).unwrap();
    assert_eq!(s.server.endpoint.token, crate::testing::TOKEN);
    assert_eq!(run(&mut s, "parts_favorites", json!({ "add": "ACME.K1" })).unwrap(), json!(["ACME.K1"]));
    assert_eq!(run(&mut s, "parts_favorites", json!({ "add": "ACME.K2", "remove": "ACME.K1" })).unwrap(), json!(["ACME.K2"]));
    assert_eq!(run(&mut s, "parts_favorites", json!({})).unwrap(), json!(["ACME.K2"]));

    let u = run(&mut s, "parts_user_save", json!({ "name": "max", "role": "manufacturer", "manufacturer": "ACME", "password": "x" })).unwrap();
    assert_eq!(u["role"], "Manufacturer");
    assert!(run(&mut s, "parts_user_save", json!({ "name": "max", "role": "boss" })).is_err());
    assert_eq!(run(&mut s, "parts_users", json!({})).unwrap()[0]["name"], "max");
    srv.users.borrow_mut()[0].pending = true;
    assert_eq!(run(&mut s, "parts_user_approve", json!({ "name": "max" })).unwrap()["name"], "max");
    assert!(!srv.users.borrow()[0].pending);
    assert!(run(&mut s, "parts_user_approve", json!({ "name": "nobody" })).is_err());
    run(&mut s, "parts_user_delete", json!({ "name": "max" })).unwrap();
    assert!(srv.users.borrow().is_empty());
}

#[test]
fn roles_and_grants() {
    let srv = server();
    let mut s = session_with(&srv);
    let r = run(&mut s, "parts_role", json!({ "name": "buyer", "rights": "read, edit_parts" })).unwrap();
    assert_eq!(r["policy"]["roles"][0]["rights"], json!(["read", "edit_parts"]));
    assert!(run(&mut s, "parts_role", json!({ "name": "x", "rights": "fly" })).unwrap_err().contains("fly"));
    run(&mut s, "parts_grant", json!({ "subject": "group", "name": "corp:Purchasing", "role": "buyer", "scope": "ACME" })).unwrap();
    run(&mut s, "parts_grant", json!({ "subject": "group", "name": "corp:Purchasing", "role": "buyer", "scope": "acme" })).unwrap();
    run(&mut s, "parts_grant", json!({ "subject": "user", "name": "max", "role": "reader", "deny": true })).unwrap();
    assert!(run(&mut s, "parts_grant", json!({ "subject": "team", "name": "x", "role": "reader" })).is_err());
    assert!(run(&mut s, "parts_grant", json!({ "subject": "user", "name": "x", "role": "nobody" })).unwrap_err().contains("nobody"));
    let grants = srv.policy.borrow().grants.clone();
    assert_eq!(grants.len(), 2, "the same grant once");
    assert!(grants[1].deny && grants[1].scope == "*");
    assert!(run(&mut s, "parts_role", json!({ "name": "buyer", "delete": true })).is_err(), "still granted");
    run(&mut s, "parts_grant", json!({ "subject": "group", "name": "corp:Purchasing", "revoke": true })).unwrap();
    assert!(run(&mut s, "parts_grant", json!({ "subject": "group", "name": "corp:Purchasing", "revoke": true })).is_err());
    run(&mut s, "parts_role", json!({ "name": "buyer", "delete": true })).unwrap();
    assert!(run(&mut s, "parts_role", json!({ "name": "buyer", "delete": true })).is_err());
    let shown = run(&mut s, "parts_registration", json!({})).unwrap();
    assert_eq!((shown["enabled"].clone(), shown["approval"].clone()), (json!(false), json!(true)));
    assert_eq!(run(&mut s, "parts_registration", json!({ "enabled": true })).unwrap()["approval"], true, "kept");
    assert_eq!(run(&mut s, "parts_registration", json!({ "approval": false })).unwrap()["enabled"], true, "kept");
    assert!(srv.registration.borrow().enabled && !srv.registration.borrow().approval);
    let done = run(&mut s, "parts_compact", json!({ "keep": 3, "max_age_days": 30 })).unwrap();
    assert_eq!((done["retention"]["keep"].clone(), done["retention"]["max_age_days"].clone(), done["entries"].clone()), (json!(3), json!(30), json!(4)));
    assert_eq!(run(&mut s, "parts_compact", json!({})).unwrap()["retention"]["keep"], 20);
    run(&mut s, "parts_access", json!({ "anonymous": "none" })).unwrap();
    let shown = run(&mut s, "parts_access", json!({})).unwrap();
    assert_eq!(shown["policy"]["grants"].as_array().unwrap().len(), 1);
    assert!(shown["policy"].get("anonymous").is_none());
}

#[test]
fn catalogs_files_and_history() {
    let dir = temp_dir("parts-portal");
    let srv = server();
    let mut s = session_with(&srv);
    let c = run(&mut s, "parts_catalog_save", json!({ "catalog": { "name": "ACME 2026", "manufacturer": "ACME" } })).unwrap();
    assert_eq!(c["id"], "acme_2026");
    assert!(run(&mut s, "parts_catalog_save", json!({ "catalog": {} })).is_err());
    assert_eq!(run(&mut s, "parts_catalogs", json!({})).unwrap()[0]["name"], "ACME 2026");
    run(&mut s, "parts_catalog_delete", json!({ "id": "acme_2026" })).unwrap();
    assert!(srv.catalogs.borrow().is_empty());

    let sheet = dir.join("k1 sheet.pdf");
    std::fs::write(&sheet, b"%PDF").unwrap();
    let r = run(&mut s, "parts_attach", json!({ "number": "ACME.K1", "path": sheet.to_str().unwrap() })).unwrap();
    assert_eq!(r["attachments"][0]["name"], "k1 sheet.pdf");
    assert_eq!(r["attachments"][0]["kind"], "Datasheet");
    let id = r["attachments"][0]["id"].as_str().unwrap().to_string();
    let out = dir.join("copy.pdf");
    assert_eq!(run(&mut s, "parts_file", json!({ "id": id, "path": out.to_str().unwrap() })).unwrap()["bytes"], 4);
    assert_eq!(std::fs::read(&out).unwrap(), b"%PDF");
    let r = run(&mut s, "parts_attach", json!({ "number": "ACME.K1", "path": sheet.to_str().unwrap(), "kind": "manual" })).unwrap();
    assert_eq!(r["attachments"][1]["kind"], "Manual");
    let r = run(&mut s, "parts_detach", json!({ "number": "ACME.K1", "id": id })).unwrap();
    assert_eq!(r["attachments"].as_array().unwrap().len(), 1);

    assert_eq!(run(&mut s, "parts_history", json!({ "number": "ACME.K1" })).unwrap()[0]["change"], "Created");
    assert_eq!(run(&mut s, "parts_history", json!({ "number": "ACME.K1", "revision": 1 })).unwrap()["number"], "ACME.K1");
    assert!(run(&mut s, "parts_history", json!({ "number": "ACME.K1", "revision": 7 })).is_err());
}

#[test]
fn project_parts_are_checked_for_updates() {
    let srv = server();
    let mut s = session_with(&srv);
    run(&mut s, "new_project", json!({})).unwrap();
    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "coil", "x": 100, "y": 100 })).unwrap();
    run(&mut s, "assign_part", json!({ "tag": "-K1", "number": "ACME.K2" })).unwrap();
    assert_eq!(run(&mut s, "parts_check_updates", json!({})).unwrap()["updates"], json!([]));
    {
        let mut parts = srv.parts.borrow_mut();
        let k2 = parts.iter_mut().find(|p| p.number == "ACME.K2").unwrap();
        k2.description = "newer".into();
        k2.lifecycle = openecraft_parts::portal::Lifecycle::PhaseOut;
        k2.successor = "ACME.K1".into();
        k2.revision = 5;
    }
    let r = run(&mut s, "parts_check_updates", json!({})).unwrap();
    assert_eq!(r["updates"][0]["kind"], "PhaseOut");
    assert_eq!(r["updates"][0]["successor"], "ACME.K1");
    assert_eq!(r["applied"], 0);
    assert_eq!(run(&mut s, "parts_check_updates", json!({ "apply": true })).unwrap()["applied"], 1);
    let k2 = s.project().unwrap().parts.iter().find(|p| p.number == "ACME.K2").unwrap().clone();
    assert_eq!(k2.description, "newer");
    assert_eq!(run(&mut s, "parts_check_updates", json!({})).unwrap()["updates"], json!([]));
}

#[test]
fn devices_get_parts_from_the_server() {
    let mut s = session_with(&server());
    run(&mut s, "new_project", json!({})).unwrap();
    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "coil", "x": 100, "y": 100 })).unwrap();
    run(&mut s, "assign_part", json!({ "tag": "-K1", "number": "ACME.K2" })).unwrap();
    assert!(s.project().unwrap().parts.iter().any(|p| p.number == "ACME.K2"));
    assert_eq!(run(&mut s, "assign_part", json!({ "tag": "-K1", "number": "NOPE" })).unwrap_err(), "Unknown part: NOPE");
}

/// Public metadata accepts any credentials; the download gateway checks the PAT.
struct Portal;

impl crate::parts_server::Transport for Portal {
    fn fetch(&self, request: &ehttp::Request) -> ehttp::Result<ehttp::Response> {
        let public = request.url.starts_with("https://dataportal.eplan.com/api/parts");
        let download = request.url == "https://dataportal.eplan.com/api/token/fileprovider";
        let authorized = request.headers.get("Authorization") == Some("Bearer PAT:secret");
        let (status, body) = match (public, download, authorized) {
            (true, _, _) => (200, r#"{"data":[{"type":"parts","id":"9","attributes":{"part_number":"RIT.1","designation":"Enclosure"}}],"meta":{"total":1}}"#),
            (_, true, true) => {
                assert_eq!(request.method, ehttp::Method::GET);
                assert!(request.body.is_empty());
                (200, r#"{"data":{"attributes":{"token":"provider-fixture"}}}"#)
            }
            (_, true, false) => (401, "{}"),
            _ => (404, "{}"),
        };
        Ok(ehttp::Response { url: request.url.clone(), ok: status == 200, status, status_text: String::new(), headers: ehttp::Headers::default(), bytes: body.as_bytes().to_vec() })
    }
}

#[test]
fn eplan_data_portal() {
    let mut s = Session::new(Server { endpoint: Endpoint { url: URL.into(), token: "admin".into() }, kind: PortalKind::OpenECraft, chosen: true, credentials: Box::new(crate::testing::NoCredentials), transport: Box::new(Portal) });
    assert!(run(&mut s, "parts_connect", json!({ "kind": "Eplan" })).is_err(), "no token");
    let v = run(&mut s, "parts_connect", json!({ "kind": "eplan", "token": "secret" })).unwrap();
    assert_eq!((v["kind"].as_str(), v["url"].as_str(), v["info"]["parts"].as_u64()), (Some("Eplan"), Some("https://dataportal.eplan.com/api"), Some(1)));
    let v = run(&mut s, "parts_search", json!({ "query": "enclosure" })).unwrap();
    assert_eq!((v["total"].as_u64(), v["parts"][0]["number"].as_str()), (Some(1), Some("RIT.1")));
    let v = run(&mut s, "parts_get", json!({ "number": "RIT.1" })).unwrap();
    assert_eq!(v["description"].as_str(), Some("Enclosure"));
    assert!(run(&mut s, "parts_catalogs", json!({})).unwrap_err().contains("EPLAN Data Portal"));
}

#[test]
fn company_forms_are_published_and_added_to_projects() {
    let srv = server();
    let mut s = session_with(&srv);
    run(&mut s, "new_project", json!({})).unwrap();
    assert!(run(&mut s, "parts_company_forms", json!({})).unwrap_err().contains("no form library"));
    assert!(run(&mut s, "parts_company_forms", json!({ "publish": true })).unwrap_err().contains("no title blocks"));
    run(&mut s, "set_title_block", json!({ "name": "Company", "based_on": "Compact" })).unwrap();
    run(&mut s, "set_frame", json!({ "name": "Company A4", "based_on": "A4 portrait" })).unwrap();
    let sent = run(&mut s, "parts_company_forms", json!({ "publish": true })).unwrap();
    assert_eq!((sent["title_blocks"].as_u64(), sent["frames"].as_u64()), (Some(1), Some(1)));
    assert!(srv.libraries.borrow()["forms"].contains("Company A4"));

    run(&mut s, "new_project", json!({ "discard": true })).unwrap();
    let got = run(&mut s, "parts_company_forms", json!({})).unwrap();
    assert_eq!((got["title_blocks"].as_u64(), got["frames"].as_u64()), (Some(1), Some(1)));
    let prj = s.project().unwrap();
    assert_eq!((prj.forms.title_blocks[0].name.as_str(), prj.forms.frames[0].name.as_str()), ("Company", "Company A4"));
}

#[test]
fn grid_operator_profiles_are_shared_on_the_parts_server() {
    let srv = server();
    let mut s = session_with(&srv);
    run(&mut s, "new_project", json!({})).unwrap();
    assert!(run(&mut s, "parts_company_forms", json!({ "library": "grid_operators" })).unwrap_err().contains("no grid operator profiles"));
    assert!(run(&mut s, "parts_company_forms", json!({ "library": "grid_operators", "publish": true })).unwrap_err().contains("no grid operator profiles"));
    let check = json!({ "scope": "Enclosure", "require": { "field": "apz", "op": "Equals", "value": "yes" }, "message": "APZ" });
    let mine = json!([{ "id": "de-local", "name": "Local grid", "country": "DE", "rules": { "apz": false }, "checks": [check] }]);
    run(&mut s, "import_grid_profiles", json!({ "json": mine.to_string() })).unwrap();
    run(&mut s, "parts_company_forms", json!({ "library": "grid_operators", "publish": true })).unwrap();
    assert!(srv.libraries.borrow()["grid_operators"].contains("de-local"));
    run(&mut s, "new_project", json!({ "discard": true })).unwrap();
    let got = run(&mut s, "parts_company_forms", json!({ "library": "grid_operators" })).unwrap();
    assert_eq!(got["imported"], json!(["de-local"]));
    assert_eq!(s.project().unwrap().grid.profiles[0].name, "Local grid");
    assert_eq!(s.project().unwrap().grid.profiles[0].checks[0].message, "APZ");
}

#[test]
fn eplan_uses_shared_pat_without_caching_it_or_requiring_a_token_argument() {
    struct SharedCredentials(std::sync::Arc<std::sync::Mutex<String>>);
    impl openecraft_client::credentials::CredentialStore for SharedCredentials {
        fn load(&self, url: &str) -> Result<Option<String>, openecraft_client::credentials::CredentialError> {
            assert_eq!(url, "https://dataportal.eplan.com/api");
            let token = self.0.lock().unwrap().clone();
            Ok((!token.is_empty()).then_some(token))
        }
        fn save(&self, _: &str, _: &str) -> Result<bool, openecraft_client::credentials::CredentialError> { panic!("MCP must not save credentials") }
        fn forget(&self, _: &str) -> Result<bool, openecraft_client::credentials::CredentialError> { panic!("MCP must not delete credentials") }
    }
    let saved = std::sync::Arc::new(std::sync::Mutex::new("secret".to_string()));
    let mut s = Session::new(Server { endpoint: Endpoint { url: URL.into(), token: String::new() }, kind: PortalKind::OpenECraft, chosen: true, transport: Box::new(Portal), credentials: Box::new(SharedCredentials(saved.clone())) });
    run(&mut s, "parts_connect", json!({ "kind": "Eplan" })).unwrap();
    assert!(s.server.endpoint.token.is_empty(), "the shared PAT is not cached as an explicit override");
    *saved.lock().unwrap() = "rotated-invalid-pat".into();
    assert!(run(&mut s, "parts_connect", json!({})).is_err());
    *saved.lock().unwrap() = "secret".into();
    run(&mut s, "parts_connect", json!({})).unwrap();
    saved.lock().unwrap().clear();
    assert!(run(&mut s, "parts_connect", json!({})).is_err());
    run(&mut s, "parts_connect", json!({ "token": "secret" })).unwrap();
    assert!(saved.lock().unwrap().is_empty(), "MCP does not persist explicit session credentials");
}

#[test]
fn symbol_definitions_of_a_project_export_are_added_and_refreshed() {
    let dir = temp_dir("eplan-definitions");
    let export = |y: &str| {
        format!(
            r#"<EplanPxfRoot Name="Plant" Type="Project"><ESymLib Name="LAMPS" ID="0"/>
<O46 A1="46/1"><O20 A1="20/1" A241="LMP" A242="5"><O45 A1="45/1"><S48x823 A861="0" A862="0/{y}" A863="1"/><S48x823 A861="1" A862="0/-4" A863="4"/></O45></O20></O46></EplanPxfRoot>"#
        )
    };
    let file = dir.join("plant.epj");
    std::fs::write(&file, export("4")).unwrap();
    let mut s = new_session();
    let path = file.to_str().unwrap();
    // Without a list: the symbols the project names, here none.
    assert!(run(&mut s, "import_eplan_symbols", json!({ "path": path })).is_err());
    let r = run(&mut s, "import_eplan_symbols", json!({ "path": path, "symbols": "LAMPS/5,LAMPS/9" })).unwrap();
    assert_eq!((r["added"].clone(), r["replaced"].clone()), (json!(1), json!([])));
    assert_eq!(r["keys"], json!(["user:eplan-lib:LAMPS:5:0"]));
    assert_eq!(r["not_found"], json!(["LAMPS/9"]));
    // The definitions of the project are kept unless they are read again on request; a
    // changed definition then replaces the one of its key.
    std::fs::write(&file, export("6")).unwrap();
    assert!(run(&mut s, "import_eplan_symbols", json!({ "path": path })).is_err());
    let r = run(&mut s, "import_eplan_symbols", json!({ "path": path, "refresh": true })).unwrap();
    assert_eq!((r["added"].clone(), r["replaced"].clone()), (json!(0), json!(["user:eplan-lib:LAMPS:5:0"])));
    let symbols = &s.project().unwrap().symbols;
    let lamp: Vec<_> = symbols.iter().filter(|d| d.key == "user:eplan-lib:LAMPS:5:0").collect();
    assert_eq!(lamp.len(), 1);
    assert_eq!(lamp[0].pins[0].pos, openecraft_core::geom::p(0.0, -6.0));
    assert!(run(&mut s, "import_eplan_symbols", json!({ "path": path, "symbols": "LAMPS" })).is_err());
    // Known by its content: the same export saved as XML, in UTF-16 as EPLAN writes it.
    let xml = dir.join("plant.xml");
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain(export("4").encode_utf16().flat_map(u16::to_le_bytes)).collect();
    std::fs::write(&xml, utf16).unwrap();
    let r = run(&mut s, "import_eplan_symbols", json!({ "path": xml.to_str().unwrap(), "symbols": "LAMPS/5" })).unwrap();
    assert_eq!((r["replaced"].clone(), r["keys"].clone()), (json!(["user:eplan-lib:LAMPS:5:0"]), json!(["user:eplan-lib:LAMPS:5:0"])));
    // The export of the symbol library alone (`.esl`): its root names the library.
    let esl = dir.join("LAMPS.esl");
    let library = export("4").replace(r#"Name="Plant" Type="Project"><ESymLib Name="LAMPS" ID="0"/>"#, r#"Name="LAMPS" Type="SymbolLibrary">"#);
    std::fs::write(&esl, library).unwrap();
    let r = run(&mut s, "import_eplan_symbols", json!({ "path": esl.to_str().unwrap(), "symbols": "LAMPS/5" })).unwrap();
    assert_eq!(r["keys"], json!(["user:eplan-lib:LAMPS:5:0"]));
}

#[test]
fn a_folder_of_eplan_macros_is_imported_file_by_file() {
    struct Remove(Vec<std::path::PathBuf>);
    impl Drop for Remove {
        fn drop(&mut self) {
            for dir in &self.0 {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }
    let dir = temp_dir("eplan-macros");
    let empty = temp_dir("eplan-no-macros");
    let _remove = Remove(vec![dir.clone(), empty.clone()]);
    let write = |name: &str, text: &str| {
        let file = dir.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    let coil = r#"<EplanPxfRoot Name="Coil" Type="WindowMacro"><MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0"><O4><O26><S31x5 A532="4/0"/></O26></O4></MacroVariant></EplanPxfRoot>"#;
    write("a/coil.ema", coil);
    // A body of 214 x 158 x 40 mm.
    let stream = "#,1,1{20,2,16,1>{}{}9,4,0/0/-36,214/0/-36,214/158/4,0/158/4,0,1,84,2,16842751,*,2,0,3,1,4,2,5,0,3,2,5,3,6,2,0,0,0,0,0,0,0,0,0,0,0,0,0}";
    let box_3d = format!(r#"<EplanPxfRoot Name="Box_3D" Type="WindowMacro"><MacroVariant MacroFuncType="10" VariantId="0" ReferencePoint="0/0/0"><O161 A1="161/1"><Stream Id="62491">{stream}</Stream></O161><O180 A1="180/2" R9="161/1" A2482="0/0/0" A2483="1/0/0" A2484="0/1/0"/></MacroVariant></EplanPxfRoot>"#);
    write("b/box_3D.ema", &box_3d);
    // A macro of the same name in another folder is a symbol of its own.
    write("z/coil.ema", &coil.replace("A532=\"4/0\"", "A532=\"8/0\""));
    write("bad.ema", "not a macro");
    // Above 64 MiB a file is not read (a sparse file: nothing is written).
    std::fs::File::create(dir.join("big.ema")).unwrap().set_len(65 << 20).unwrap();
    let mut s = new_session();
    let r = run(&mut s, "import_eplan_symbols", json!({ "path": dir.to_str().unwrap() })).unwrap();
    assert_eq!(r["added"], 2);
    let files = r["files"].as_array().unwrap();
    assert_eq!(files.iter().map(|f| f["file"].as_str().unwrap()).collect::<Vec<_>>(), ["a/coil.ema", "b/box_3D.ema", "bad.ema", "big.ema", "z/coil.ema"]);
    assert_eq!((files[0]["added"].clone(), files[0]["variants"][0]["graphics"].clone()), (json!(1), json!(1)));
    assert_eq!(files[1]["model_3d"]["size"], json!([214.0, 158.0, 40.0]));
    assert!(files[2]["error"].is_string());
    assert!(files[3]["error"].as_str().unwrap().contains("64 MiB"));
    assert_eq!(files[4]["added"], 1);
    let keys = [&files[0], &files[4]].map(|f| f["variants"][0]["key"].as_str().unwrap().to_owned());
    assert_ne!(keys[0], keys[1]);
    let symbols = &s.project().unwrap().symbols;
    assert!(keys.iter().all(|key| symbols.iter().any(|sym| &sym.key == key && sym.name.starts_with("Coil"))));
    // A single macro above 64 MiB is not read either.
    let big = dir.join("big.ema");
    let error = run(&mut s, "import_eplan_symbols", json!({ "path": big.to_str().unwrap() })).unwrap_err();
    assert!(error.contains("64 MiB"));
    // A window macro saved as .ems (EPLAN 2025) is read on its own like an .ema one.
    write("c/servo.ems", &coil.replace("Name=\"Coil\"", "Name=\"Servo\""));
    let r = run(&mut s, "import_eplan_symbols", json!({ "path": dir.join("c/servo.ems").to_str().unwrap() })).unwrap();
    assert_eq!((r["added"].clone(), r["variants"][0]["graphics"].clone()), (json!(1), json!(1)));
    // On its own with a part of the project, the 3D macro gives the part its model.
    s.edit("", |p| { p.parts.push(part("ACME.BOX", "Enclosures")); }).unwrap();
    let path = dir.join("b/box_3D.ema");
    let r = run(&mut s, "import_eplan_symbols", json!({ "path": path.to_str().unwrap(), "part": "ACME.BOX" })).unwrap();
    assert_eq!(r["model_3d"]["part"], "ACME.BOX");
    let model = s.project().unwrap().parts[0].model_3d.clone().expect("the part has the model");
    assert_eq!(model.size(), [214.0, 158.0, 40.0]);
    assert!(run(&mut s, "import_eplan_symbols", json!({ "path": path.to_str().unwrap(), "part": "ACME.OTHER" })).is_err());
    // A folder without window macros says so.
    let error = run(&mut s, "import_eplan_symbols", json!({ "path": empty.to_str().unwrap() })).unwrap_err();
    assert_eq!(error, "The folder has no EPLAN window macros");
}

#[test]
fn changes_use_the_sign_in_saved_by_the_editor() {
    struct SavedSignIn;
    impl openecraft_client::credentials::CredentialStore for SavedSignIn {
        fn load(&self, _: &str) -> Result<Option<String>, openecraft_client::credentials::CredentialError> { Ok(None) }
        fn save(&self, _: &str, _: &str) -> Result<bool, openecraft_client::credentials::CredentialError> { Ok(false) }
        fn forget(&self, _: &str) -> Result<bool, openecraft_client::credentials::CredentialError> { Ok(false) }
        fn load_sign_in(&self, url: &str) -> Result<Option<String>, openecraft_client::credentials::CredentialError> {
            assert_eq!(url, URL);
            Ok(Some(crate::testing::TOKEN.into()))
        }
        fn save_sign_in(&self, _: &str, _: &str) -> Result<bool, openecraft_client::credentials::CredentialError> { panic!("MCP must not save credentials") }
    }
    let srv = server();
    let mut s = Session::new(Server { endpoint: Endpoint { url: URL.into(), token: String::new() }, kind: PortalKind::OpenECraft, chosen: true, credentials: Box::new(SavedSignIn), transport: Box::new(srv.clone()) });
    run(&mut s, "parts_save", json!({ "part": { "number": "ACME.X2", "description": "Saved sign-in" } })).unwrap();
    assert!(srv.parts.borrow().iter().any(|p| p.number == "ACME.X2"));
    assert!(s.server.endpoint.token.is_empty(), "the saved sign-in is not cached as an explicit token");
}

#[test]
fn requests_use_the_sign_in_with_cloudflare_access() {
    use openecraft_client::credentials::{CredentialError, CredentialStore};
    #[derive(Default)]
    struct AccessGrant(std::sync::Mutex<Option<String>>);
    impl CredentialStore for AccessGrant {
        fn load(&self, _: &str) -> Result<Option<String>, CredentialError> { Ok(None) }
        fn save(&self, _: &str, _: &str) -> Result<bool, CredentialError> { Ok(false) }
        fn forget(&self, _: &str) -> Result<bool, CredentialError> { Ok(false) }
        fn load_access(&self, _: &str) -> Result<Option<String>, CredentialError> { Ok(self.0.lock().unwrap().clone()) }
        fn forget_access(&self, _: &str) -> Result<bool, CredentialError> { Ok(self.0.lock().unwrap().take().is_some()) }
    }
    let grant = openecraft_client::access::Grant {
        client_id: "client".into(),
        token_endpoint: format!("{URL}/token"),
        resource: URL.into(),
        // Access swaps its token for the user's; the fake server takes it as a session.
        access_token: crate::testing::TOKEN.into(),
        expires_at: openecraft_client::access::now() + 600,
        refresh_token: String::new(),
    };
    let store = AccessGrant(std::sync::Mutex::new(Some(serde_json::to_string(&grant).unwrap())));
    let srv = server();
    // A token of the server itself (OPENECRAFT_TOKEN) gives way to the sign-in.
    let mut s = Session::new(Server { endpoint: Endpoint { url: URL.into(), token: "from-the-environment".into() }, kind: PortalKind::OpenECraft, chosen: true, credentials: Box::new(store), transport: Box::new(srv.clone()) });
    run(&mut s, "parts_save", json!({ "part": { "number": "ACME.X3", "description": "Cloudflare Access" } })).unwrap();
    assert!(srv.parts.borrow().iter().any(|p| p.number == "ACME.X3"));
    assert_eq!(run(&mut s, "parts_sign_out_access", json!({})).unwrap()["removed"], true);
    assert!(run(&mut s, "parts_save", json!({ "part": { "number": "ACME.X4" } })).is_err(), "signed out");
}

#[test]
fn a_refusal_of_cloudflare_access_says_how_to_sign_in() {
    struct Access;
    impl crate::parts_server::Transport for Access {
        fn fetch(&self, request: &ehttp::Request) -> ehttp::Result<ehttp::Response> {
            let mut headers = ehttp::Headers::default();
            headers.insert("WWW-Authenticate", "Bearer error=\"invalid_token\"");
            Ok(ehttp::Response { url: request.url.clone(), ok: false, status: 401, status_text: String::new(), headers, bytes: b"Missing or invalid access token".to_vec() })
        }
    }
    let mut s = Session::new(Server { endpoint: Endpoint { url: URL.into(), token: "from-the-environment".into() }, kind: PortalKind::OpenECraft, chosen: true, credentials: Box::new(crate::testing::NoCredentials), transport: Box::new(Access) });
    let err = run(&mut s, "parts_save", json!({ "part": { "number": "ACME.X5" } })).unwrap_err();
    assert!(err.contains("parts_sign_in_access"), "{err}");
    let found = run(&mut s, "parts_search", json!({ "query": "x" })).unwrap();
    assert!(found["server_error"].as_str().unwrap_or_default().contains("parts_sign_in_access"), "{found}");
}

/// An EPLAN macro of one symbol.
fn ema(name: &str) -> String {
    format!(
        r#"<EplanPxfRoot Name="{name}" Type="WindowMacro"><MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0">
        <ESymLib ID="0" Name="SPECIAL"/><O4><O26>
        <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="4" A185="1" A186="U1+"><S61x183 A1061="1"/><P11 P20405="INT" P20407="AI Standard Channel 1.Value"/></O17>
        </O26></O4></MacroVariant></EplanPxfRoot>"#
    )
}

/// A folder with an EPLAN parts XML of several parts, each with its macro (two share
/// one): `known` (order number, manufacturer) is a part of a shipped catalog under
/// another number, one number is listed twice.
fn article(dir: &std::path::Path, known: (&str, &str)) -> std::path::PathBuf {
    for name in ["a", "b", "c"] {
        std::fs::write(dir.join(format!("{name}.ema")), ema(name)).unwrap();
    }
    std::fs::write(dir.join("a.png"), b"PNG").unwrap();
    let part = |number: &str, (order, maker): (&str, &str), macro_file: &str, extra: &str| {
        format!(r#"<part P_ARTICLE_PARTNR="{number}" P_ARTICLE_ORDERNR="{order}" P_ARTICLE_MANUFACTURER="{maker}" P_ARTICLE_DESCR1="en_US@{number};" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\{macro_file}" {extra}/>"#)
    };
    let xml = [
        part("NEW.A", ("ORDER-A1", "ACME"), "a.ema", r#"P_ARTICLE_PICTUREFILE="$(MD_IMG)\a.png""#),
        part("NEW.K1", known, "b.ema", ""),
        part("NEW.B", ("ORDER-B1", "ACME"), "b.ema", ""),
        part("NEW.C", ("ORDER-C1", "ACME"), "c.ema", ""),
        part("NEW.A", ("ORDER-A1", "ACME"), "a.ema", r#"P_ARTICLE_NOTE="en_US@Twice;""#),
    ]
    .concat();
    let file = std::path::absolute(dir.join("Article_Data.xml")).unwrap();
    std::fs::write(&file, format!(r#"<?xml version="1.0" encoding="utf-8"?><EplanPxfRoot><partsmanagement>{xml}</partsmanagement></EplanPxfRoot>"#)).unwrap();
    file
}

#[test]
fn an_article_is_imported_in_pieces_as_it_was_at_once() {
    let bundles = openecraft_parts::bundled::all().unwrap();
    let catalogs: Vec<_> = bundles.iter().map(|b| b.catalog.clone()).collect();
    let shipped: Vec<Part> = bundles.into_iter().flat_map(|b| b.parts).collect();
    let known = shipped.iter().find(|p| p.order_number.chars().filter(char::is_ascii_alphanumeric).count() >= 6 && !p.manufacturer.is_empty()).unwrap();
    // The server has the shipped part with a file of its own.
    let on_server = Part { note: "On the server".into(), ..known.clone() };
    let dir = temp_dir("parts-article");
    let file = article(&dir, (&known.order_number, &known.manufacturer));
    let content = std::fs::read(&file).unwrap();
    let import = |piece: usize| {
        let srv = server();
        srv.parts.borrow_mut().push(on_server.clone());
        // The server has the shipped catalogs: their parts keep them.
        srv.catalogs.borrow_mut().extend(catalogs.iter().cloned());
        let mut s = session_with(&srv);
        let r = import_article(&mut s, openecraft_edz::folder::Article::new(&file, &content).unwrap(), piece, None, &mut Default::default()).unwrap();
        let all = srv.files.borrow();
        let mut files: Vec<(String, String, Vec<u8>)> = srv
            .parts
            .borrow()
            .iter()
            .flat_map(|p| p.attachments.iter().map(|a| (p.number.clone(), a.name.clone(), all.iter().find(|f| f.0 == a.id).unwrap().2.clone())))
            .collect();
        files.sort();
        let parts: Vec<Part> = srv.parts.borrow().iter().map(|p| Part { attachments: Vec::new(), ..p.clone() }).collect();
        (r, parts, files)
    };
    let (whole, parts, files) = import(usize::MAX);
    assert_eq!(whole["renamed"], json!([{ "imported": "NEW.K1", "number": known.number }]));
    let k = parts.iter().find(|p| p.number == known.number).unwrap();
    assert_eq!(k.note, "On the server");
    assert!(!k.eplan_variants.is_empty(), "the macros are decoded");
    assert!(files.iter().any(|f| f.1 == "a.png") && files.iter().any(|f| f.0 == known.number && f.1 == "b.ema"));
    // As the parts read at once were merged before.
    let edz = openecraft_edz::folder::read_file(&file, &content).unwrap();
    let merged = openecraft_parts::merge::merge_imported(edz.parts, std::iter::once(&on_server).chain(&shipped));
    assert_eq!(whole["imported"], merged.parts.len());
    for expected in &merged.parts {
        assert_eq!(parts.iter().find(|p| p.number == expected.number), Some(expected), "{}", expected.number);
    }
    // One piece for every part: the same parts and files.
    let (pieces, in_pieces, pieces_files) = import(0);
    assert_eq!((&pieces["imported"], &pieces["merged"], &pieces["renamed"]), (&whole["imported"], &whole["merged"], &whole["renamed"]));
    assert_eq!(in_pieces, parts);
    assert_eq!(pieces_files, files);
}

#[test]
fn a_catalog_of_many_small_parts_is_imported_with_few_requests() {
    // A family of parts sharing one macro, as vendor catalogs list them.
    let dir = temp_dir("parts-family");
    // 100 kB: the macros of the family come to more than a piece of the parts.
    std::fs::write(dir.join("family.ema"), ema("family") + &format!("<!--{}-->", "x".repeat(100_000))).unwrap();
    let xml: String = (0..300)
        .map(|i| format!(r#"<part P_ARTICLE_PARTNR="FAM.{i:03}" P_ARTICLE_ORDERNR="FAMILY-{i:03}" P_ARTICLE_MANUFACTURER="ACME" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\family.ema"/>"#))
        .collect();
    let file = std::path::absolute(dir.join("Article_Data.xml")).unwrap();
    std::fs::write(&file, format!(r#"<?xml version="1.0" encoding="utf-8"?><EplanPxfRoot><partsmanagement>{xml}</partsmanagement></EplanPxfRoot>"#)).unwrap();
    let srv = server();
    let mut s = session_with(&srv);
    let article = openecraft_edz::folder::Article::new(&file, &std::fs::read(&file).unwrap()).unwrap();
    let r = import_article(&mut s, article, PIECE, None, &mut Default::default()).unwrap();
    assert_eq!(r["imported"], 300);
    let requests = srv.requests.borrow();
    let count = |what: &str| requests.iter().filter(|r| r.contains(what)).count();
    // One search for the server's copies, one for its catalogs, one upload of the parts, a
    // file for each part.
    assert_eq!((count("POST /search"), count("GET /catalogs"), count("POST /import"), count("GET /parts")), (1, 1, 1, 0), "{requests:?}");
    assert_eq!(count("/attachments"), 300);
    assert_eq!(requests.len(), 303);
}

#[test]
fn project_changes_of_the_parts_tools_are_one_named_step() {
    use crate::testing::{one_step, refused};
    let srv = server();
    let mut s = session_with(&srv);
    run(&mut s, "new_project", json!({})).unwrap();
    refused(&mut s, "parts_company_forms", json!({}));
    refused(&mut s, "parts_company_forms", json!({ "library": "grid_operators" }));
    run(&mut s, "set_title_block", json!({ "name": "Company", "based_on": "Compact" })).unwrap();
    run(&mut s, "parts_company_forms", json!({ "publish": true })).unwrap();
    let check = json!({ "scope": "Enclosure", "require": { "field": "apz", "op": "Equals", "value": "yes" }, "message": "APZ" });
    let mine = json!([{ "id": "de-local", "name": "Local grid", "country": "DE", "rules": { "apz": false }, "checks": [check] }]);
    run(&mut s, "import_grid_profiles", json!({ "json": mine.to_string() })).unwrap();
    run(&mut s, "parts_company_forms", json!({ "library": "grid_operators", "publish": true })).unwrap();

    run(&mut s, "new_project", json!({ "discard": true })).unwrap();
    let r = one_step(&mut s, "parts_company_forms", json!({}), "parts_company_forms");
    assert_eq!((r["title_blocks"].as_u64(), r["frames"].as_u64()), (Some(1), Some(0)));
    let r = one_step(&mut s, "parts_company_forms", json!({ "library": "grid_operators" }), "import_grid_operators");
    assert_eq!(r, json!({ "imported": ["de-local"] }));

    run(&mut s, "place_symbol", json!({ "page": "1", "symbol": "coil", "x": 100, "y": 100 })).unwrap();
    run(&mut s, "assign_part", json!({ "tag": "-K1", "number": "ACME.K2" })).unwrap();
    {
        let mut parts = srv.parts.borrow_mut();
        let k2 = parts.iter_mut().find(|p| p.number == "ACME.K2").unwrap();
        k2.description = "newer".into();
        k2.revision = 5;
    }
    let steps = s.steps();
    assert_eq!(run(&mut s, "parts_check_updates", json!({})).unwrap()["applied"], 0);
    assert_eq!(s.steps(), steps, "a check without apply makes no step");
    let r = one_step(&mut s, "parts_check_updates", json!({ "apply": true }), "parts_check_updates");
    assert_eq!(r["applied"], 1);
}

#[test]
fn eplan_symbols_are_one_named_step_and_a_failed_import_changes_nothing() {
    use crate::testing::{one_step, refused};
    let dir = temp_dir("eplan-symbols-step");
    let file = dir.join("plant.epj");
    std::fs::write(
        &file,
        r#"<EplanPxfRoot Name="Plant" Type="Project"><ESymLib Name="LAMPS" ID="0"/>
<O46 A1="46/1"><O20 A1="20/1" A241="LMP" A242="5"><O45 A1="45/1"><S48x823 A861="0" A862="0/4" A863="1"/><S48x823 A861="1" A862="0/-4" A863="4"/></O45></O20></O46></EplanPxfRoot>"#,
    )
    .unwrap();
    let mut s = new_session();
    let path = file.to_str().unwrap();
    refused(&mut s, "import_eplan_symbols", json!({ "path": path }));
    let r = one_step(&mut s, "import_eplan_symbols", json!({ "path": path, "symbols": "LAMPS/5" }), "import_eplan_symbols");
    assert_eq!(r["keys"], json!(["user:eplan-lib:LAMPS:5:0"]));
    let junk = dir.join("junk.bin");
    std::fs::write(&junk, b"no archive").unwrap();
    assert!(refused(&mut s, "import_eplan_symbols", json!({ "path": junk.to_str().unwrap() })).contains("EPLAN archive"));
}

#[test]
fn a_part_with_a_value_that_is_no_number_is_imported_with_zero() {
    let dir = temp_dir("eplan-symbols-nan");
    let xml = dir.join("acme.xml");
    std::fs::write(&xml, r#"<partsmanagement><part P_ARTICLE_PARTNR="ACME.NAN" P_ARTICLE_TYPENR="NAN" P_ARTICLE_MANUFACTURER="ACME" P_ARTICLE_WIDTH="NaN"/></partsmanagement>"#).unwrap();
    let mut s = new_session();
    // NaN is read as 0 (`eplan::num`), so the part equals itself and undo takes the step back exactly.
    let out = crate::testing::one_step(&mut s, "import_eplan_symbols", json!({ "path": xml.to_str().unwrap() }), "import_eplan_symbols");
    assert_eq!(out["parts"], json!(["ACME.NAN"]));
    let part = s.project().unwrap().parts.iter().find(|p| p.number == "ACME.NAN").unwrap();
    assert_eq!(part.width, 0.0);
}

#[test]
fn the_parts_of_a_project_folder_are_searched_through_its_index() {
    let dir = temp_dir("parts-index");
    let manifest = dir.join("plant.oecproj");
    let mut s = crate::testing::session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    s.edit("", |p| { p.parts.extend([part("ACME.CB-16", "Breakers"), part("ACME.Relay-24", "Relays")]); }).unwrap();
    run(&mut s, "save_project", json!({ "path": manifest.to_str().unwrap() })).unwrap();
    let mut s = crate::testing::session();
    run(&mut s, "open_project", json!({ "path": manifest.to_str().unwrap() })).unwrap();
    let search = |s: &mut Session, query: &str| run(s, "parts_search", json!({ "local": true, "query": query, "full": true })).unwrap();
    let index = dir.join(".cache/parts-index.json");
    let hits = search(&mut s, "acme breakers");
    assert!(index.is_file());
    assert_eq!(hits["parts"].as_array().unwrap().iter().map(|p| p["number"].as_str().unwrap()).collect::<Vec<_>>(), ["ACME.CB-16"]);
    let all = search(&mut s, "");
    std::fs::remove_file(&index).unwrap();
    run(&mut s, "open_project", json!({ "path": manifest.to_str().unwrap() })).unwrap();
    assert_eq!(search(&mut s, ""), all);
    assert!(!index.is_file(), "a search without words needs no index");
    assert_eq!(search(&mut s, "acme breakers"), hits);
    assert!(index.is_file(), "rebuilt");
    // An edit not written yet is searched without the index.
    s.edit("", |p| { p.parts.iter_mut().find(|p| p.number == "ACME.Relay-24").unwrap().group = "Wombat relays".into(); }).unwrap();
    assert_eq!(search(&mut s, "wombat")["total"], 1);
}

#[test]
fn a_part_file_another_program_changed_is_searched_as_the_open_project_holds_it() {
    let dir = temp_dir("parts-index-foreign");
    let manifest = dir.join("plant.oecproj");
    let mut s = crate::testing::session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    s.edit("", |p| { p.parts.extend([part("ACME.CB-16", "Breakers"), part("ACME.Relay-24", "Relays")]); }).unwrap();
    run(&mut s, "save_project", json!({ "path": manifest.to_str().unwrap() })).unwrap();
    let mut s = crate::testing::session();
    run(&mut s, "open_project", json!({ "path": manifest.to_str().unwrap() })).unwrap();
    // Another program (a pull) changes the part file behind the open session, before the
    // first search reads the index.
    let mut theirs = openecraft_core::store::ProjectFolderStore::open(&manifest).unwrap().peek().unwrap().project;
    theirs.parts.iter_mut().find(|p| p.number == "ACME.CB-16").unwrap().group = "Kiwis".into();
    openecraft_core::store::ProjectFolderStore::save_to(&manifest, &theirs, None).unwrap();
    let numbers = |hits: Value| hits["parts"].as_array().unwrap().iter().map(|p| p["number"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let search = |s: &mut Session, query: &str| run(s, "parts_search", json!({ "local": true, "query": query })).unwrap();
    assert_eq!(numbers(search(&mut s, "acme breakers")), ["ACME.CB-16"], "the old text, as the session holds it");
    assert!(numbers(search(&mut s, "kiwis")).is_empty());
    assert!(dir.join(".cache/parts-index.json").is_file());
}

#[test]
fn the_symbols_macros_only_name_are_taken_from_the_eplan_master_data() {
    let dir = temp_dir("parts-master-data");
    let master = dir.join("master");
    std::fs::create_dir_all(&master).unwrap();
    // A T-node, which needs the directions of its SPECIAL definition.
    let tee = r#"<O42 A1="42/1" A1261="0" A1262="64" A1263="0"><S40x1201 A762="20/90"/></O42></O26>"#;
    std::fs::write(dir.join("a.ema"), ema("a").replace("</O26>", tee)).unwrap();
    let xml = r#"<part P_ARTICLE_PARTNR="NEW.A" P_ARTICLE_ORDERNR="ORDER-A1" P_ARTICLE_MANUFACTURER="ACME" P_ARTICLE_DESCR1="en_US@A;" P_ARTICLE_GROUPSYMBOLMACRO="$(MD_MACROS)\a.ema"/>"#;
    let file = dir.join("Article_Data.xml");
    std::fs::write(&file, format!(r#"<?xml version="1.0" encoding="utf-8"?><EplanPxfRoot><partsmanagement>{xml}</partsmanagement></EplanPxfRoot>"#)).unwrap();
    let import = |args: Value| {
        let srv = server();
        let mut s = session_with(&srv);
        let r = run(&mut s, "parts_import", args).unwrap();
        let unresolved = srv.parts.borrow().iter().find(|p| p.number == "NEW.A").unwrap().eplan_variants.iter().filter_map(|v| v["unresolved"].as_array()).map(Vec::len).sum::<usize>();
        (r, unresolved)
    };
    let path = file.to_str().unwrap();
    let (r, unresolved) = import(json!({ "path": path }));
    assert_eq!((unresolved, r.get("symbol_definitions")), (1, None));
    // SPECIAL 64 (TLRU): left, right, down.
    let export = r#"<?xml version="1.0" encoding="utf-8" ?><EplanPxfRoot Name="SPECIAL" Type="SymbolLibrary"><O46 A1="46/1">
        <O20 A1="20/1" A241="TLRU" A242="64"><O45 A1="45/1"><S48x823 A861="0" A863="8"/><S48x823 A861="1" A863="2"/><S48x823 A861="2" A863="4"/></O45></O20>
        </O46></EplanPxfRoot>"#;
    std::fs::write(master.join("SPECIAL.esl"), export).unwrap();
    let (r, unresolved) = import(json!({ "path": path, "master_data": master.to_str().unwrap() }));
    assert_eq!((unresolved, &r["symbol_definitions"], &r["not_in_master_data"]), (0, &json!(1), &json!([])));
    let srv = server();
    let mut s = session_with(&srv);
    assert!(run(&mut s, "parts_import", json!({ "path": path, "master_data": dir.join("gone").to_str().unwrap() })).is_err(), "a folder that is not there");
}

#[test]
fn a_part_merged_into_a_shipped_catalog_the_server_lacks_is_imported_without_it() {
    let shipped = openecraft_parts::bundled::all().unwrap().into_iter().flat_map(|b| b.parts).find(|p| !p.catalog.is_empty() && !p.type_number.is_empty()).unwrap();
    let dir = temp_dir("parts-missing-catalog");
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><partsmanagement><part P_ARTICLE_PARTNR="{}" P_ARTICLE_TYPENR="{}" P_ARTICLE_MANUFACTURER="{}" P_ARTICLE_DESCR1="en_US@Imported;"/></partsmanagement>"#,
        shipped.number, shipped.type_number, shipped.manufacturer
    );
    let file = dir.join("Article_Data.xml");
    std::fs::write(&file, xml).unwrap();
    let catalog_of = |with_catalog: bool| {
        let srv = server();
        if with_catalog {
            srv.catalogs.borrow_mut().push(openecraft_parts::portal::Catalog { id: shipped.catalog.clone(), ..Default::default() });
        }
        let mut s = session_with(&srv);
        run(&mut s, "parts_import", json!({ "path": file.to_str().unwrap() })).unwrap();
        let parts = srv.parts.borrow();
        parts.iter().find(|p| p.number == shipped.number).unwrap().catalog.clone()
    };
    assert_eq!(catalog_of(false), "");
    assert_eq!(catalog_of(true), shipped.catalog);
}

#[test]
fn check_parts_of_a_folder_and_a_catalog_file() {
    use openecraft_core::store::parts_folder;
    let mut s = new_session();
    let dir = temp_dir("check-parts");
    let good = Part { description: "Contactor".into(), manufacturer: "ACME".into(), licence: "Datasheet of ACME".into(), ..part("ACME.K1", "Contactors") };
    parts_folder::write(&openecraft_core::fsys::Native, &dir, std::slice::from_ref(&good)).unwrap();
    let path = dir.to_string_lossy().to_string();
    assert_eq!(run(&mut s, "check_parts", json!({ "path": path })).unwrap(), json!({ "errors": 0, "warnings": 0, "findings": [] }));
    // A warning alone passes; an error fails with the findings as JSON on the last line.
    let warned = Part { number: "ACME.K2".into(), voltage: "24 V".into(), current: "50 A".into(), power: "40 W".into(), ..good.clone() };
    let refused = Part { number: "acme.k1".into(), ..good.clone() };
    let catalog = dir.join("catalog.json");
    std::fs::write(&catalog, json!({ "catalog": { "id": "acme" }, "parts": [good, warned] }).to_string()).unwrap();
    let file = catalog.to_string_lossy().to_string();
    let found = run(&mut s, "check_parts", json!({ "path": file })).unwrap();
    assert_eq!((found["errors"].clone(), found["findings"][0]["check"].clone()), (json!(0), json!("current_power")));
    parts_folder::write(&openecraft_core::fsys::Native, &dir, &[refused]).unwrap();
    let err = run(&mut s, "check_parts", json!({ "path": path })).unwrap_err();
    let last: Value = serde_json::from_str(err.lines().last().unwrap()).unwrap();
    assert_eq!((last["errors"].clone(), last["findings"][0]["check"].clone()), (json!(1), json!("number_case")));
    // One check alone.
    assert_eq!(run(&mut s, "check_parts", json!({ "path": path, "check": "part" })).unwrap()["findings"], json!([]));
    // Only parts meant for the shared parts of OpenECraft need a licence.
    let own = temp_dir("check-parts-own");
    parts_folder::write(&openecraft_core::fsys::Native, &own, &[Part { licence: String::new(), ..good }]).unwrap();
    let own = own.to_string_lossy().to_string();
    assert_eq!(run(&mut s, "check_parts", json!({ "path": own })).unwrap()["errors"], json!(0));
    assert!(run(&mut s, "check_parts", json!({ "path": own, "shared": true })).unwrap_err().contains("licence"));
    // A folder without parts/ (one level too deep) and a check that does not exist fail instead
    // of passing with nothing checked.
    let deep = dir.join("parts").to_string_lossy().to_string();
    assert!(run(&mut s, "check_parts", json!({ "path": deep })).unwrap_err().contains("parts/"));
    assert!(run(&mut s, "check_parts", json!({ "path": path, "check": "duplicates" })).unwrap_err().contains("number_case"));
}

/// The findings of the gate are English in `openecraft-parts` and translated where they are shown.
#[test]
fn the_texts_of_the_quality_gate_are_translated() {
    for &text in openecraft_parts::quality::TEXTS {
        assert_ne!(openecraft_i18n::translate(text, openecraft_i18n::Lang::De), text, "catalog/cli/required.tsv lacks {text:?}");
    }
}
