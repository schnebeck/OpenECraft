use super::*;

#[test]
fn every_project_feature_is_documented() {
    let docs=include_str!("../../../../docs/plugins.md");
    for feature in PROJECT_FEATURES {
        assert!(docs.contains(&format!("`{feature}`")),"{feature} is missing in docs/plugins.md");
    }
}

#[test]
fn requests_advertise_directional_contact_support_of_the_actual_host() {
    let transport:Transport=std::sync::Arc::new(|request| {
        assert_eq!(request["project_features"],json!(PROJECT_FEATURES));
        Ok(json!({"result":true}))
    });
    assert_eq!(ask(&transport,json!({"method":"describe"})).unwrap()["result"],true);
}
use crate::{Args, Origin, Plugins};
use serde_json::Map;
use openecraft_core::analysis::Analysis;
use openecraft_core::sample::demo_project;
use std::sync::Mutex;

/// A plugin adding a page of the kind it is given, as JSON of the project file.
fn page_adder() -> External {
    let info = Info { id: "pages".into(), name: Text::Owned("Pages".into()), version: "1".into(), description: Text::Owned(String::new()) };
    External::new(
        info,
        Arc::new(|req: &Value| {
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "commands": [{ "name": "add_kind", "params": [{ "name": "kind", "kind": "object" }], "effect": "add" }] }),
                _ => {
                    let mut prj = req["project"].clone();
                    let mut page = prj["pages"][0].clone();
                    page["id"] = (prj["next_id"].as_u64().unwrap() + 1000).into();
                    page["name"] = "2".into();
                    page["kind"] = req["params"]["kind"]["kind"].clone();
                    prj["pages"].as_array_mut().unwrap().push(page);
                    json!({ "result": null, "project": prj })
                }
            })
        }),
    )
}

#[test]
fn external_plugins_add_report_pages() {
    let mut p = Plugins::default();
    p.add(&page_adder(), Origin::External("pages".into())).unwrap();
    let mut prj = openecraft_core::model::Project::new_default();
    let run = |p: &Plugins, prj: &mut openecraft_core::model::Project, kind: Value| {
        let args = json!({ "kind": { "kind": kind } }).as_object().unwrap().clone();
        p.run(p.command("add_kind").unwrap(), prj, &args)
    };
    run(&p, &mut prj, json!({ "Report": "terminal_diagram" })).unwrap();
    assert_eq!(prj.pages[1].kind, openecraft_core::model::PageKind::Report(openecraft_core::model::ReportKind::TerminalDiagram.into()));
    // The unit form of a report page is refused with the place of the mistake.
    let e = run(&p, &mut prj, json!("Report")).unwrap_err();
    assert!(e.starts_with("Invalid answer of the plugin: Not a valid project file: pages[2].kind.Report: "), "{e}");
    assert_eq!(prj.pages.len(), 2, "the project stays as it was");
}

/// Plugin answering like an external program; records the requests.
fn fake(log: Arc<Mutex<Vec<Value>>>) -> External {
    let info = Info { id: "fake".into(), name: Text::Owned("Fake".into()), version: "1".into(), description: Text::Owned(String::new()) };
    External::new(
        info,
        Arc::new(move |req: &Value| {
            log.lock().unwrap().push(req.clone());
            Ok(match (req["method"].as_str().unwrap(), req["name"].as_str()) {
                ("describe", _) => json!({
                    "commands": [{ "name": "set_title", "help": "Sets the title", "params": [{ "name": "title", "kind": "str" }] }, { "name": "fail", "effect": "read" }],
                    "checks": [{ "name": "titled", "title": "Title set", "explanation": "Give the project a title.", "scope": "local", "trade": "fluid" }, { "name": "global_one" }],
                    "reports": [{ "name": "titles", "title": "Titles", "keywords": ["ISO 7200"] }],
                    "exporters": [{ "name": "title_txt", "title": "Title", "extension": "txt" }],
                    "importers": [
                        { "name": "title_file", "title": "Title file", "extensions": [".TTL"], "params": [{ "name": "upper", "kind": "bool", "required": false }], "notes": true },
                        { "name": "plain_file", "extensions": ["pln"] },
                    ],
                    "mergers": [{ "name": "erp_list", "title": "ERP list", "extensions": ["erp"], "params": [{ "name": "system", "kind": "str", "required": false }] }],
                }),
                ("merge", _) => {
                    let text = String::from_utf8(openecraft_core::document::base64_decode(req["data"].as_str().unwrap()).unwrap()).unwrap();
                    json!({ "system": req["params"]["system"].as_str().unwrap_or("erp"), "records": [{ "foreign": "1", "key": text, "fields": { "part": "3RT2015" } }] })
                }
                ("command", Some("fail")) => json!({ "error": "failed on purpose" }),
                ("command", _) => {
                    let mut prj = req["project"].clone();
                    prj["info"]["name"] = req["params"]["title"].clone();
                    json!({ "result": "ok", "project": prj })
                }
                ("check", _) => json!({ "issues": [
                    { "severity": "error", "message": "no title", "page": 0, "item": 7 },
                    { "message": "hint" },
                    { "message": "page only", "page": 1 },
                    { "message": "no such page", "page": 999 },
                    { "message": "pair 12", "page": 0, "item": 7, "objects": [3], "discriminator": "pair", "fix": { "title": "Name it", "command": "set_title", "args": { "title": "T" } } },
                ] }),
                ("report", _) => json!({ "headers": ["Title"], "rows": [[req["project"]["info"]["name"].clone()]] }),
                ("export", _) => json!({ "content": "title" }),
                ("import_notes", _) => {
                    let name = openecraft_core::document::base64_decode(req["data"].as_str().unwrap()).unwrap();
                    json!({ "notes": [format!("{} letters", name.len())] })
                }
                ("import", _) => {
                    let name = openecraft_core::document::base64_decode(req["data"].as_str().unwrap()).unwrap();
                    let mut prj = serde_json::to_value(Project::default()).unwrap();
                    let name = String::from_utf8(name).unwrap();
                    prj["info"]["name"] = json!(if req["params"]["upper"] == true { name.to_uppercase() } else { name });
                    json!({ "project": prj, "left_out": ["the rest"] })
                }
                _ => json!({}),
            })
        }),
    )
}

#[test]
fn external_plugins_answer_json_requests() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Plugins::default();
    p.add(&fake(log.clone()), Origin::External("fake".into())).unwrap();
    assert_eq!(log.lock().unwrap()[0]["method"], "describe");
    assert_eq!(log.lock().unwrap()[0]["api"], API_VERSION);

    let mut prj = demo_project();
    let args = json!({ "title": "Plant 7" }).as_object().unwrap().clone();
    assert_eq!(p.run(p.command("set_title").unwrap(), &mut prj, &args).unwrap(), "ok");
    assert_eq!(prj.info.name, "Plant 7");
    assert_eq!(p.run(p.command("fail").unwrap(), &mut prj, &Default::default()).unwrap_err(), "failed on purpose");
    // A command that does not say what it does may change the project.
    assert_eq!((p.command("set_title").unwrap().effect, p.command("fail").unwrap().effect), (crate::Effect::Change, crate::Effect::Read));

    let scope = |name: &str| p.checks().find(|c| c.name == name).unwrap().scope;
    assert_eq!((scope("titled"), scope("global_one")), (crate::Scope::Local, crate::Scope::Global));
    let trade = |name: &str| p.checks().find(|c| c.name == name).unwrap().trade.clone();
    assert_eq!((trade("titled"), trade("global_one")), ("fluid".to_string(), String::new()), "a check without a trade is of every trade");
    let titles = p.report("titles").unwrap();
    assert_eq!(titles.keywords, ["ISO 7200"]);
    assert!(titles.matches("Titles", "iso 7200"));

    let issues = p.check(&prj, &Analysis::default());
    assert_eq!(issues[0].severity, Severity::Error);
    assert_eq!(issues[0].target, Some((0, 7)));
    assert_eq!((issues[1].severity, issues[1].target), (Severity::Warning, None));
    // A page without item points at the page; a page the project lacks at nothing.
    assert_eq!(issues[2].target, Some((1, 0)));
    assert_eq!(issues[3].target, None);
    // Further objects and a discriminator make the key: the text does not.
    assert_eq!((issues[4].object_ids(), issues[4].discriminator.as_deref()), (vec![3, 7], Some("pair")));
    assert!(issues[4].finding_key().ends_with(":3+7"), "{}", issues[4].finding_key());
    // A quick fix: a command with its arguments.
    let fix = issues[4].fix.as_ref().unwrap();
    assert_eq!((fix.title(), fix.command.as_str(), &fix.args), ("Name it".to_string(), "set_title", &json!({ "title": "T" })));
    assert!(issues[0].fix.is_none());
    // The explanation of the check goes with each of its messages; a check without one has none.
    assert_eq!(p.explanation(&issues[0]).as_deref(), Some("Give the project a title."));
    assert_eq!(p.explanation(&Issue { check: "global_one".into(), ..issues[0].clone() }), None);
    assert_eq!(issues[4].finding_key(), Issue { text: openecraft_core::issue::IssueText::Plain("pair 13".into()), ..issues[4].clone() }.finding_key());

    let table = (p.report("titles").unwrap().run)(&prj, &Analysis::default()).unwrap();
    assert_eq!(table.rows, [["Plant 7"]]);
    assert_eq!((p.exporter("title_txt").unwrap().run)(&prj, &Analysis::default(), &Args(&Map::new())).unwrap().text().unwrap(), "title");
}

#[test]
fn manifests_are_read_from_the_plugin_folder() {
    let dir = std::env::temp_dir().join(format!("openecraft-api-manifest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(MANIFEST), r#"{ "id": "x", "name": "X", "api": 99, "run": ["x"] }"#).unwrap();
    assert!(External::open(&dir).err().unwrap().contains("API 99"));
    std::fs::write(dir.join(MANIFEST), r#"{ "id": "x", "name": "X", "run": [] }"#).unwrap();
    assert!(External::open(&dir).is_err());
    std::fs::write(dir.join(MANIFEST), r#"{ "id": "x", "name": "X", "run": ["openecraft-no-such-program"] }"#).unwrap();
    let plugin = External::open(&dir).unwrap();
    assert_eq!(plugin.info().id, "x");
    assert!(Plugins::default().add(&plugin, Origin::External(dir.clone())).unwrap_err().contains("openecraft-no-such-program"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn plugin_programs_talk_utf8_and_python3_falls_back_to_python() {
    let c = command(Path::new("."), Path::new("python3"), &[]);
    let envs: Vec<_> = c.get_envs().map(|(k, v)| (k.to_string_lossy().to_string(), v.map(|v| v.to_string_lossy().to_string()))).collect();
    assert!(envs.contains(&("PYTHONUTF8".to_string(), Some("1".to_string()))));
    assert!(envs.contains(&("PYTHONIOENCODING".to_string(), Some("utf-8".to_string()))));
    assert_eq!(alternative(Path::new("python3")), Some(PathBuf::from("python")));
    assert_eq!(alternative(Path::new("node")), None);
}

/// Not a test: the plugin program of [`plugin_programs_that_hang_are_stopped`].
#[test]
#[ignore]
fn hanging_plugin_program() {
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn plugin_programs_that_hang_are_stopped() {
    // This test binary, running the test above, is a program that does not answer.
    let exe = std::env::current_exe().unwrap();
    let run = vec![exe.display().to_string(), "--ignored".into(), "--exact".into(), "external::tests::hanging_plugin_program".into()];
    let transport = process(std::env::temp_dir(), run, Duration::from_millis(500));
    let start = Instant::now();
    let err = transport(&json!({ "method": "describe" })).unwrap_err();
    assert!(err.contains("did not answer"), "{err}");
    assert!(start.elapsed() < openecraft_base::timing::limit(Duration::from_secs(20)));
}

#[test]
fn external_plugins_import_project_files() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Plugins::default();
    p.add(&fake(log.clone()), Origin::External("fake".into())).unwrap();
    // The importer is found by its name and by the extension of a file.
    assert!(p.importer_for("old.oec").is_none() && p.importer("title_file").is_some());
    let importer = p.importer_for("C:/old/Plant.ttl").unwrap();
    assert_eq!((importer.name.as_str(), importer.extensions.as_slice()), ("title_file", ["ttl".to_string()].as_slice()));
    let got = (importer.run)(b"Plant 9", &Args(&Map::new())).unwrap();
    assert_eq!((got.project.info.name.as_str(), got.left_out.as_slice()), ("Plant 9", ["the rest".to_string()].as_slice()));
    // The parameters the plugin describes go with the request.
    assert_eq!(importer.params[0].name, "upper");
    let options = json!({ "upper": true }).as_object().unwrap().clone();
    assert_eq!((importer.run)(b"Plant 9", &Args(&options)).unwrap().project.info.name, "PLANT 9");
    // What the plugin says about a file before it reads it; an importer that does
    // not say is not asked.
    assert_eq!(importer.notes_of(b"Plant 9").unwrap(), ["7 letters".to_string()]);
    let asked = log.lock().unwrap().len();
    assert!(p.importer("plain_file").unwrap().notes_of(b"Plant 9").unwrap().is_empty());
    assert_eq!(log.lock().unwrap().len(), asked);
    let request = log.lock().unwrap().last().unwrap().clone();
    assert_eq!((&request["method"], &request["name"], &request["data"]), (&json!("import_notes"), &json!("title_file"), &json!("UGxhbnQgOQ==")));
    (importer.run)(b"Plant 9", &Args(&Map::new())).unwrap();
    // The file goes to the plugin as base64, without a project.
    let log = log.lock().unwrap();
    let request = log.last().unwrap();
    assert_eq!((&request["method"], &request["name"], &request["data"]), (&json!("import"), &json!("title_file"), &json!("UGxhbnQgOQ==")));
    assert!(request.get("project").is_none());
}

#[test]
fn external_plugins_add_prompts() {
    let info = Info { id: "tasks".into(), name: Text::Owned("Tasks".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let plugin = External::new(
        info,
        Arc::new(|req: &Value| {
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "prompts": [{ "name": "count_pages", "title": "Count pages", "help": "Counts the pages", "params": [{ "name": "unit", "kind": "str", "required": false }] }] }),
                _ => json!({ "text": format!("Count the {} pages in {}", req["project"]["pages"].as_array().unwrap().len(), req["params"]["unit"].as_str().unwrap_or("numbers")) }),
            })
        }),
    );
    let mut p = Plugins::default();
    p.add(&plugin, Origin::External("tasks".into())).unwrap();
    let prompt = p.prompt("count_pages").unwrap().clone();
    assert_eq!(crate::params::text(&prompt.title), "Count pages");
    let prj = openecraft_core::model::Project::new_default();
    let args = json!({ "unit": "words" }).as_object().unwrap().clone();
    assert_eq!(p.prompt_text(&prompt, &prj, &args).unwrap(), "Count the 1 pages in words");
    let wrong = json!({ "pages": 3 }).as_object().unwrap().clone();
    assert!(p.prompt_text(&prompt, &prj, &wrong).is_err());
}

/// A plugin with a table of contents: a row per page, leading to it; the second
/// row leads to a page the project does not have. Records the requests.
fn contents(log: Arc<Mutex<Vec<Value>>>) -> External {
    let info = Info { id: "toc".into(), name: Text::Owned("Contents".into()), version: "1".into(), description: Text::Owned(String::new()) };
    External::new(
        info,
        Arc::new(move |req: &Value| {
            log.lock().unwrap().push(req.clone());
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "reports": [{ "name": "plugin_contents", "title": "Contents" }] }),
                _ => json!({
                    "headers": ["Page"],
                    "rows": [["Cover sheet"], ["Gone"], ["Circuit"]],
                    "targets": [{ "page": 0 }, { "page": 99, "item": 4 }, { "page": 2, "item": 7 }],
                }),
            })
        }),
    )
}

#[test]
fn rows_of_plugin_reports_lead_to_their_pages_in_the_pdf() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&contents(log.clone()), Origin::External("toc".into())).unwrap();
    let mut prj = openecraft_core::model::Project::new_default();
    let id = prj.new_id();
    prj.pages.push(openecraft_core::model::Page::new(id, "2", "Contents", openecraft_core::model::PageKind::Report(openecraft_core::model::ReportId::new("plugin_contents"))));
    let id = prj.new_id();
    prj.pages.push(openecraft_core::model::Page::new(id, "3", "Circuit", openecraft_core::model::PageKind::Schematic));
    let table = openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || (p.report("plugin_contents").unwrap().run)(&prj, &Analysis::default())).unwrap();
    assert_eq!(table.targets, [Some((0, 0)), None, Some((2, 7))]);
    // The plugin is told the language the texts are generated in.
    assert_eq!(log.lock().unwrap().last().unwrap()["lang"], "de");
    // The export asks the plugin like the editor does: its rows are in the PDF, with
    // a link for each row that leads somewhere.
    let args = json!({ "format": "pdf" }).as_object().unwrap().clone();
    let pdf = openecraft_pdf::pdf::decoded::contents(&crate::output::export_content(&p, Some(&openecraft_core::fsys::MemoryFs::default()), &prj, &Args(&args), None).unwrap().text().unwrap());
    assert!(pdf.contains("(Cover sheet) Tj") && pdf.contains("(Gone) Tj"));
    assert_eq!(pdf.matches("/Subtype /Link").count(), 2);
    assert_eq!(log.lock().unwrap().last().unwrap()["method"], "report");
}

/// A plugin with a report of the pages that declares it reads them, and one that names an area the host does
/// not send (it reads everything). Records the requests.
fn paged(log: Arc<Mutex<Vec<Value>>>) -> External {
    let info = Info { id: "paged".into(), name: Text::Owned("Paged".into()), version: "1".into(), description: Text::Owned(String::new()) };
    External::new(
        info,
        Arc::new(move |req: &Value| {
            log.lock().unwrap().push(req.clone());
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "reports": [{ "name": "page_count", "reads": ["pages"] }, { "name": "netlist_count", "reads": ["pages", "netlist"] }] }),
                _ => json!({
                    "headers": ["Pages", "Name"],
                    "rows": [[req["project"]["pages"].as_array().map_or(0, Vec::len).to_string(), req["project"]["info"]["name"].clone()]],
                    "targets": [{ "page": 0 }],
                }),
            })
        }),
    )
}

#[test]
fn a_plugin_report_that_declares_its_reads_gets_only_those_and_is_kept_while_they_stay() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&paged(log.clone()), Origin::External("paged".into())).unwrap();
    assert_eq!(p.report("page_count").unwrap().areas, [Area::Pages]);
    assert!(p.report("page_count").unwrap().reads.is_some());
    let other = p.report("netlist_count").unwrap();
    assert!(other.reads.is_none() && other.areas.is_empty(), "an area the host does not send: reads everything");

    let mut prj = demo_project();
    prj.info.name = "Plant 7".into();
    let mut cache = openecraft_core::analysis::QueryDb::default();
    let reports = |log: &Arc<Mutex<Vec<Value>>>| log.lock().unwrap().iter().filter(|r| r["method"] == "report").count();
    let ask = |prj: &Project, cache: &mut openecraft_core::analysis::QueryDb| {
        let mut an = cache.analyse(prj);
        an.set_reports(p.reports().cloned());
        an.report(prj, openecraft_core::model::ReportId::new("page_count")).unwrap()
    };
    let table = ask(&prj, &mut cache);
    assert_eq!(table.rows[0][0], prj.pages.len().to_string());
    assert_ne!(table.rows[0][1], "Plant 7", "the pages, not the info");
    assert_eq!(table.targets, [Some((0, 0))]);
    assert_eq!(reports(&log), 1);
    // The info is not read: no request; a page is.
    prj.info.name = "Plant 8".into();
    ask(&prj, &mut cache);
    assert_eq!(reports(&log), 1);
    prj.pages.pop();
    assert_eq!(ask(&prj, &mut cache).rows[0][0], prj.pages.len().to_string());
    assert_eq!(reports(&log), 2);
    // Run on its own the report still gets the whole project.
    let whole = (p.report("page_count").unwrap().run)(&prj, &Analysis::default()).unwrap();
    assert_eq!(whole.rows[0][1], "Plant 8");
}

/// A plugin with a check of the pages that declares it reads them, and one that names an area the host does
/// not send (it reads everything). Records the requests.
fn page_checker(log: Arc<Mutex<Vec<Value>>>) -> External {
    let info = Info { id: "page_checker".into(), name: Text::Owned("Page checker".into()), version: "1".into(), description: Text::Owned(String::new()) };
    External::new(
        info,
        Arc::new(move |req: &Value| {
            log.lock().unwrap().push(req.clone());
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "checks": [{ "name": "page_check", "reads": ["pages"] }, { "name": "netlist_check", "reads": ["pages", "netlist"] }] }),
                _ => json!({ "issues": [{
                    "severity": "info",
                    "message": format!("{} {}", req["project"]["pages"].as_array().map_or(0, Vec::len), req["project"]["info"]["name"].as_str().unwrap_or("")),
                    "page": 0,
                }] }),
            })
        }),
    )
}

#[test]
fn a_plugin_check_that_declares_its_reads_gets_only_those_and_is_kept_while_they_stay() {
    use openecraft_core::ext::Reads;
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&page_checker(log.clone()), Origin::External("page_checker".into())).unwrap();
    let check = |name: &str| p.checks().find(|c| c.name == name).unwrap().clone();
    assert!(matches!(&check("page_check").reads, Reads::Declared(d) if d.areas == [Area::Pages]));
    assert!(matches!(check("netlist_check").reads, Reads::Everything), "an area the host does not send: reads everything");

    let mut prj = demo_project();
    prj.info.name = "Plant 7".into();
    let mut cache = openecraft_core::analysis::QueryDb::default();
    let checks = |log: &Arc<Mutex<Vec<Value>>>| log.lock().unwrap().iter().filter(|r| r["method"] == "check" && r["name"] == "page_check").count();
    let page_check = check("page_check");
    let ask = |prj: &Project, cache: &mut openecraft_core::analysis::QueryDb| {
        let an = cache.analyse(prj);
        cache.checks_mut().issues(&page_check, prj, &an).unwrap()
    };
    let issues = ask(&prj, &mut cache);
    let pages = |issues: &[Issue]| issues[0].message().split(' ').next().unwrap().to_string();
    assert_eq!(pages(&issues), prj.pages.len().to_string());
    assert!(!issues[0].message().contains("Plant 7"), "the pages, not the info");
    assert!(issues[0].target.is_some());
    assert_eq!(checks(&log), 1);
    // The info is not read: no request; a page is.
    prj.info.name = "Plant 8".into();
    ask(&prj, &mut cache);
    assert_eq!(checks(&log), 1);
    prj.pages.pop();
    assert_eq!(pages(&ask(&prj, &mut cache)), prj.pages.len().to_string());
    assert_eq!(checks(&log), 2);
    // Run on its own the check still gets the whole project.
    let whole = (page_check.run)(&prj, &Analysis::default()).unwrap();
    assert_eq!(whole[0].message(), format!("{} Plant 8", prj.pages.len()));
}

/// A plugin that answers with the project it got after `change` (on its JSON), and the
/// structures it was sent.
fn project_plugin(change: fn(&mut Value)) -> (External, Arc<Mutex<Vec<Value>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    let info = Info { id: "keep".into(), name: Text::Owned("Keep".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let plugin = External::new(
        info,
        Arc::new(move |req: &Value| {
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "commands": [{ "name": "keep", "params": [], "effect": "add" }] }),
                _ => {
                    log.lock().unwrap().push(req["project"]["structures"].clone());
                    let mut prj = req["project"].clone();
                    change(&mut prj);
                    json!({ "result": null, "project": prj })
                }
            })
        }),
    );
    (plugin, seen)
}

/// Runs the command of a plugin that changes the project JSON with `change`.
fn run_keep(change: fn(&mut Value), prj: &mut openecraft_core::model::Project) -> (Result<Value, String>, Vec<Value>) {
    let (plugin, seen) = project_plugin(change);
    let mut p = Plugins::default();
    p.add(&plugin, Origin::External("keep".into())).unwrap();
    let r = p.run(p.command("keep").unwrap(), prj, &Map::new());
    let seen = seen.lock().unwrap().clone();
    (r, seen)
}

fn structured() -> openecraft_core::model::Project {
    use openecraft_core::model::structure::Aspect;
    let mut prj = demo_project();
    prj.pages[0].function = "A1.P2".into();
    prj.structures.define(Aspect::Function, "A1", "Conveyor");
    prj.structures.define(Aspect::Function, "Z9", "Not used");
    prj.sync_device_ids();
    prj
}

#[test]
fn external_plugins_get_the_structures_in_text_form_and_the_ids_stay_with_the_host() {
    let mut prj = structured();
    let before = prj.clone();
    let (r, seen) = run_keep(|_| {}, &mut prj);
    r.unwrap();
    assert!(seen[0]["entries"].as_array().is_some_and(|e| e.len() == 2) && seen[0].get("segments").is_none(), "{}", seen[0]);
    // A plugin that returns the project unchanged changes nothing, ids included.
    assert_eq!(prj, before);
}

#[test]
fn external_plugins_get_the_texts_of_the_pages_not_the_ids_of_rows_and_may_set_them_by_text() {
    use openecraft_core::model::structure::{Dt, StructureBox};
    let mut prj = structured();
    prj.pages[0].structure_boxes.push(StructureBox { id: 77, structure: Dt { function: "A1.P2".into(), ..Default::default() }, ..Default::default() });
    prj.sync_device_ids();
    let sent = Arc::new(Mutex::new(Value::Null));
    let log = sent.clone();
    let info = Info { id: "keep".into(), name: Text::Owned("Keep".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let plugin = External::new(
        info,
        Arc::new(move |req: &Value| {
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "commands": [{ "name": "keep", "params": [], "effect": "add" }] }),
                _ => {
                    *log.lock().unwrap() = req["project"].clone();
                    let mut p = req["project"].clone();
                    p["pages"][0]["location"] = json!("NEWPLACE");
                    json!({ "result": null, "project": p })
                }
            })
        }),
    );
    let mut p = Plugins::default();
    p.add(&plugin, Origin::External("keep".into())).unwrap();
    p.run(p.command("keep").unwrap(), &mut prj, &Map::new()).unwrap();
    let sent = sent.lock().unwrap().clone();
    assert_eq!(sent["pages"][0]["function"], "A1.P2");
    assert_eq!(sent["pages"][0]["structure_boxes"][0]["structure"]["function"], "A1.P2");
    assert!(sent["pages"][0]["location"].is_string());
    assert_eq!(prj.pages[0].location, "NEWPLACE");
    assert!(prj.structures.segment(openecraft_core::model::structure::Aspect::Location, "NEWPLACE").is_some());
}

#[test]
fn a_plugin_that_removes_an_entry_removes_the_definition_and_the_row_of_a_used_identifier_keeps_its_id() {
    use openecraft_core::model::structure::Aspect::Function;
    let mut prj = structured();
    let id = prj.structures.segment(Function, "A1").unwrap().id;
    let used = prj.structures.segment(Function, "A1.P2").unwrap().id;
    let (r, _) = run_keep(|p| p["structures"]["entries"] = json!([{ "aspect": "Function", "id": "Z9", "description": "Not used" }]), &mut prj);
    r.unwrap();
    assert!(prj.structures.entry(Function, "A1").is_none() && prj.structures.entry(Function, "Z9").is_some());
    assert_eq!((prj.structures.segment(Function, "A1").unwrap().id, prj.structures.segment(Function, "A1.P2").unwrap().id), (id, used));
    // An unused definition that goes is gone.
    let (r, _) = run_keep(|p| p["structures"]["entries"] = json!([]), &mut prj);
    r.unwrap();
    assert!(prj.structures.segment(Function, "Z9").is_none());
}

#[test]
fn a_plugin_that_answers_with_rows_of_levels_still_works() {
    use openecraft_core::model::structure::Aspect::Function;
    let mut prj = structured();
    let (r, _) = run_keep(|p| p["structures"] = json!({ "segments": [{ "id": 900_077, "aspect": 2, "text": "A1" }, { "id": 900_078, "aspect": 2, "parent": 900_077, "text": "P2", "defined": true, "description": "Pump" }] }), &mut prj);
    r.unwrap();
    assert_eq!(prj.structures.entry(Function, "A1.P2").unwrap().description, "Pump");
    assert_eq!(prj.structures.segment(Function, "A1").unwrap().id, 900_077);
    let ids = prj.object_ids();
    assert_eq!(ids.iter().collect::<std::collections::BTreeSet<_>>().len(), ids.len());
}

#[test]
fn external_plugins_declare_device_models() {
    let plugin = |paths: Value| {
        let info = Info { id: "lamps".into(), name: Text::Owned("Lamps".into()), version: "1".into(), description: Text::Owned(String::new()) };
        External::new(info, Arc::new(move |_: &Value| Ok(json!({ "device_models": [{ "name": "beacon", "title": "Beacon", "symbols": ["lamp"], "kind": "Signal", "paths": paths, "power": 12 }] }))))
    };
    let mut p = Plugins::default();
    p.add(&plugin(json!([{ "type": "load", "a": "X1", "b": 1 }])), Origin::External("lamps".into())).unwrap();
    let models: Vec<&str> = p.device_models().map(|m| m.name.as_str()).collect();
    assert_eq!(models, ["beacon"]);
    let mut p = Plugins::default();
    let e = p.add(&plugin(json!([])), Origin::External("lamps".into())).unwrap_err();
    assert!(e.contains("Device model beacon"), "{e}");
}

#[test]
fn a_project_a_plugin_answers_with_goes_on_as_the_working_copy_that_was_sent() {
    let mut sent = demo_project();
    sent.work_as(&openecraft_core::working_copy::Computer::new(|| 1), "p", 4);
    let given = sent.new_id();
    // The plugin's answer is read like a project file: as client 0.
    let mut prj = answered_project(&sent, serde_json::from_str(&sent.to_json()).unwrap(), true).unwrap();
    assert_eq!((prj.client, &prj.clients), (sent.client, &sent.clients));
    assert_eq!(prj.new_id(), given + 1);
}

#[test]
fn the_manual_order_stays_after_a_plugin_command() {
    use openecraft_core::model::structure::Aspect::Function;
    let mut prj = structured();
    for id in ["M1", "M2", "M3"] {
        prj.structures.define(Function, id, "");
    }
    prj.sync_device_ids();
    prj.structures.move_segment(Function, "M3", Some("M1")).unwrap();
    let order = |prj: &openecraft_core::model::Project| prj.structures.segments.iter().filter(|s| s.identifier.starts_with('M')).map(|s| s.identifier.clone()).collect::<Vec<_>>();
    let before = order(&prj);
    assert_eq!(before, ["M3", "M1", "M2"]);
    // A plugin that keeps the keys, and one that drops them from the identifiers it was sent.
    run_keep(|_| {}, &mut prj).0.unwrap();
    assert_eq!(order(&prj), before);
    let (r, seen) = run_keep(
        |p| {
            for e in p["structures"]["entries"].as_array_mut().into_iter().flatten() {
                if let Some(e) = e.as_object_mut() {
                    e.remove("sort_key");
                }
            }
        },
        &mut prj,
    );
    r.unwrap();
    assert!(seen[0]["entries"].as_array().unwrap().iter().any(|e| e.get("sort_key").is_some()), "plugins get the keys");
    assert_eq!(order(&prj), before);
}

#[test]
fn external_exporters_declare_their_characters_and_list_the_changed_names() {
    let info = Info { id: "tags".into(), name: Text::Owned("Tags".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let plugin = External::new(
        info,
        Arc::new(|req: &Value| {
            Ok(match (req["method"].as_str().unwrap(), req["name"].as_str()) {
                ("describe", _) => json!({ "exporters": [
                    { "name": "tag_list", "extension": "txt", "accepts": { "extra": "_", "max_len": 8 } },
                    { "name": "plain_list", "extension": "txt" }
                ] }),
                ("export", Some("tag_list")) => json!({ "content": "Motor_1\n", "changed": [{ "from": "Motor 1", "to": "Motor_1" }] }),
                _ => json!({ "content": "Motor 1\n" }),
            })
        }),
    );
    let mut p = Plugins::default();
    p.add(&plugin, Origin::External("tags".into())).unwrap();
    let prj = openecraft_core::model::Project::default();
    let an = Analysis::build(&prj);
    let e = p.exporter("tag_list").unwrap();
    assert_eq!(e.accepts.as_ref().map(|c| (c.max_len, c.replacement)), Some((Some(8), '_')));
    let out = (e.run)(&prj, &an, &Args(&Map::new())).unwrap();
    assert_eq!(out.changed, [crate::Changed { from: "Motor 1".into(), to: "Motor_1".into() }]);
    let plain = p.exporter("plain_list").unwrap();
    assert!(plain.accepts.is_none());
    assert!((plain.run)(&prj, &an, &Args(&Map::new())).unwrap().changed.is_empty());
    // The command line and MCP list both: the content with the changed names.
    let args = json!({ "format": "tag_list" }).as_object().unwrap().clone();
    let answer = crate::output::find("export").unwrap();
    let mut files = crate::output::NoFiles;
    let mut prj = prj;
    let got = (answer.run)(&p, Some(&mut prj), &Args(&args), &mut files).unwrap();
    assert_eq!(got, json!({ "content": "Motor_1\n", "changed": [{ "from": "Motor 1", "to": "Motor_1" }] }));
    let plain_args = json!({ "format": "plain_list" }).as_object().unwrap().clone();
    assert_eq!((answer.run)(&p, Some(&mut prj), &Args(&plain_args), &mut files).unwrap(), json!("Motor 1\n"));
}

#[test]
fn external_plugins_import_into_the_open_project() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Plugins::default();
    p.add(&fake(log.clone()), Origin::External("fake".into())).unwrap();
    let merger = p.merger_for("list.ERP").unwrap();
    assert_eq!(merger.name, "erp_list");
    let options = json!({ "system": "sap" }).as_object().unwrap().clone();
    let incoming = (merger.run)(b"-K1", &Args(&options)).unwrap();
    assert_eq!(log.lock().unwrap().last().unwrap()["method"], "merge");
    assert_eq!((incoming.system.as_str(), incoming.records[0].key.as_str(), incoming.records[0].fields["part"].as_str()), ("sap", "-K1", "3RT2015"));
    let proposal = openecraft_core::interchange::propose(&demo_project(), &incoming).unwrap();
    assert_eq!(proposal.rows.len(), 1);
}

#[test]
fn a_command_of_an_external_plugin_is_one_step_with_exact_undo_also_where_page_ids_repeat() {
    use openecraft_core::history::History;
    let (plugin, _) = project_plugin(|p| p["pages"][1]["description"] = json!("Second"));
    let mut p = Plugins::default();
    p.add(&plugin, Origin::External("keep".into())).unwrap();
    assert!(p.command("keep").unwrap().ctx.is_some(), "a context body");
    // Old files repeat page ids (0 in all of them): what worked there still works.
    for repeated in [false, true] {
        let mut prj = demo_project();
        if repeated {
            prj.pages.iter_mut().for_each(|pg| pg.id = 0);
        }
        let before = prj.clone();
        let mut h = History::new(&prj);
        p.run_txn(p.command("keep").unwrap(), &mut h, &mut prj, openecraft_core::engine::Origin::Cli, false, &Map::new()).unwrap();
        assert_eq!(prj.pages[1].description, "Second");
        assert!(h.committed() == &prj && h.undo_steps() == 1, "one step, nothing left uncommitted");
        let after = prj.clone();
        h.undo(&mut prj);
        assert!(prj == before, "undo takes it back exactly");
        h.redo(&mut prj);
        assert!(prj == after, "redo brings it back");
    }
}

#[test]
fn ribbon_buttons_are_read_from_describe() {
    let info = Info { id: "ribbon".into(), name: Text::Owned("Ribbon".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let describe = |ribbon: Value| {
        External::new(info.clone(), Arc::new(move |_: &Value| Ok(json!({ "commands": [{ "name": "count_pages" }], "ribbon": ribbon }))))
    };
    let mut p = Plugins::default();
    p.add(&describe(json!([{ "command": "count_pages", "title": "Count", "group": "Pages" }, { "command": "count_pages" }])), Origin::External("ribbon".into())).unwrap();
    let ribbon = &p.list()[0].registry.ribbon;
    assert_eq!(ribbon.len(), 2);
    assert_eq!((crate::params::text(&ribbon[0].title), crate::params::text(&ribbon[0].group)), ("Count", "Pages"));
    assert_eq!((crate::params::text(&ribbon[1].title), crate::params::text(&ribbon[1].group)), ("count_pages", ""), "the title defaults to the command");
    // A button for a command the plugin does not describe is refused with the plugin.
    let mut p = Plugins::default();
    assert!(p.add(&describe(json!([{ "command": "other" }])), Origin::External("ribbon".into())).is_err());
}

#[test]
fn panes_are_read_from_describe_and_answered_by_pane() {
    let info = Info { id: "panes".into(), name: Text::Owned("Panes".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let plugin = External::new(info, Arc::new(|req: &Value| match req["method"].as_str() {
        Some("describe") => Ok(json!({ "panes": [{ "name": "page_count", "title": "Pages", "help": "How many pages" }] })),
        Some("pane") => {
            assert_eq!(req["name"], "page_count");
            Ok(json!({ "headers": ["Pages"], "rows": [[req["project"]["pages"].as_array().unwrap().len().to_string()]] }))
        }
        m => Err(format!("unexpected {m:?}")),
    }));
    let mut p = Plugins::default();
    p.add(&plugin, Origin::External("panes".into())).unwrap();
    let pane = p.pane("page_count").unwrap();
    assert_eq!((crate::params::text(&pane.title), crate::params::text(&pane.help)), ("Pages", "How many pages"));
    let prj = openecraft_core::sample::demo_project();
    let t = (pane.run)(&prj).unwrap();
    assert_eq!(t.rows, vec![vec![prj.pages.len().to_string()]]);
}

#[test]
fn symbols_are_read_from_describe() {
    let info = Info { id: "symbols".into(), name: Text::Owned("Symbols".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let plugin = External::new(info, Arc::new(|_: &Value| Ok(json!({ "symbols": [{ "key": "user:ext_lamp", "name": "Lamp", "library": "Ext", "letter": "P" }] }))));
    let mut p = Plugins::default();
    p.add(&plugin, Origin::External("symbols".into())).unwrap();
    let s: Vec<_> = p.symbols().collect();
    assert_eq!((s.len(), s[0].key.as_str(), s[0].library.as_str()), (1, "user:ext_lamp", "Ext"));
}

#[test]
fn events_are_sent_with_the_ids_of_what_changed_and_without_the_project() {
    let info = Info { id: "events".into(), name: Text::Owned("Events".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let sent = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = sent.clone();
    let plugin = External::new(info.clone(), Arc::new(move |req: &Value| match req["method"].as_str() {
        Some("describe") => Ok(json!({ "events": ["changed"] })),
        Some("event") => {
            log.lock().unwrap().push(req.clone());
            Ok(json!({}))
        }
        m => Err(format!("unexpected {m:?}")),
    }));
    let mut p = Plugins::default();
    p.add(&plugin, Origin::External("events".into())).unwrap();
    let handler = &p.list()[0].registry.events[0];
    let event = crate::ProjectEvent { revision: 3, pages: vec![7], areas: vec!["layout".into()], ..Default::default() };
    (handler.run)(&openecraft_core::sample::demo_project(), &event).unwrap();
    let req = sent.lock().unwrap()[0].clone();
    assert_eq!((req["event"].clone(), req["revision"].clone(), req["pages"].clone(), req["areas"].clone()), (json!("changed"), json!(3), json!([7]), json!(["layout"])));
    assert!(req.get("project").is_none());
    // An event the host does not know refuses the plugin.
    let unknown = External::new(info, Arc::new(|_: &Value| Ok(json!({ "events": ["saved"] }))));
    assert!(Plugins::default().add(&unknown, Origin::External("events".into())).unwrap_err().contains("saved"));
}

#[test]
fn an_external_plugin_is_told_only_of_the_areas_it_subscribed_to_with_the_steps() {
    let info = Info { id: "layout_events".into(), name: Text::Owned("Layout events".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let sent = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = sent.clone();
    let plugin = External::new(info, Arc::new(move |req: &Value| match req["method"].as_str() {
        Some("describe") => Ok(json!({ "events": [{ "event": "changed", "areas": ["layout"] }] })),
        Some("event") => {
            log.lock().unwrap().push(req.clone());
            Ok(json!({}))
        }
        m => Err(format!("unexpected {m:?}")),
    }));
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&plugin, Origin::External("events".into())).unwrap();
    let mut prj = openecraft_core::sample::demo_project();
    let page = prj.pages.iter().find(|pg| pg.kind == openecraft_core::model::PageKind::Schematic).unwrap().name.clone();
    let mut h = openecraft_core::history::History::new(&prj);
    let args = |v: Value| v.as_object().unwrap().clone();
    let told = crate::Told::at(&h);
    let origin = openecraft_core::engine::Origin::Cli;
    p.run_txn(p.command("place_symbol").unwrap(), &mut h, &mut prj, origin, false, &args(json!({ "page": page, "symbol": "coil", "x": 40, "y": 40 }))).unwrap();
    assert!(p.project_changed(&prj, &h, told).is_empty());
    assert!(sent.lock().unwrap().is_empty(), "a page is no area of the layout");
    let told = crate::Told::at(&h);
    p.run_txn(p.command("add_enclosure").unwrap(), &mut h, &mut prj, origin, false, &args(json!({ "name": "+E1" }))).unwrap();
    assert!(p.project_changed(&prj, &h, told).is_empty());
    let req = sent.lock().unwrap()[0].clone();
    assert_eq!(req["pages"], json!([]));
    assert!(!req["enclosures"].as_array().unwrap().is_empty(), "{req}");
    assert_eq!(req["steps"], json!([{ "seq": req["steps"][0]["seq"], "kind": "do", "origin": "cli", "command": "add_enclosure" }]));
    assert!(req["steps"][0]["seq"].as_u64().unwrap() > 0);
}

#[test]
fn an_external_plugin_subscribes_to_kinds_of_objects_and_gets_their_ids() {
    let plugin = |events: Value, log: Arc<std::sync::Mutex<Vec<Value>>>| {
        let info = Info { id: "object_events".into(), name: Text::Owned("Object events".into()), version: "1".into(), description: Text::Owned(String::new()) };
        External::new(info, Arc::new(move |req: &Value| match req["method"].as_str() {
            Some("describe") => Ok(json!({ "events": events.clone() })),
            Some("event") => {
                log.lock().unwrap().push(req.clone());
                Ok(json!({}))
            }
            m => Err(format!("unexpected {m:?}")),
        }))
    };
    let sent = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&plugin(json!([{ "event": "changed", "kinds": ["created"], "objects": ["symbol"] }]), sent.clone()), Origin::External("events".into())).unwrap();
    let mut prj = openecraft_core::sample::demo_project();
    let page = prj.pages.iter().find(|pg| pg.kind == openecraft_core::model::PageKind::Schematic).unwrap().name.clone();
    let mut h = openecraft_core::history::History::new(&prj);
    let args = |v: Value| v.as_object().unwrap().clone();
    let told = crate::Told::at(&h);
    p.run_txn(p.command("add_enclosure").unwrap(), &mut h, &mut prj, openecraft_core::engine::Origin::Cli, false, &args(json!({ "name": "+E1" }))).unwrap();
    assert!(p.project_changed(&prj, &h, told).is_empty());
    assert!(sent.lock().unwrap().is_empty(), "an enclosure is no symbol");
    let told = crate::Told::at(&h);
    let placed = p.run_txn(p.command("place_symbol").unwrap(), &mut h, &mut prj, openecraft_core::engine::Origin::Cli, false, &args(json!({ "page": page, "symbol": "coil", "x": 40, "y": 40 }))).unwrap().0;
    assert!(p.project_changed(&prj, &h, told).is_empty());
    let req = sent.lock().unwrap()[0].clone();
    assert_eq!(req["objects"], json!({ "created": { "symbol": [placed["id"]] } }), "{req}");
    assert_eq!(req["pages"], json!([]), "no areas asked for");
    // Its undo deletes the symbol: nothing for a subscriber to created ones.
    let told = crate::Told::at(&h);
    assert_eq!(h.undo(&mut prj), None);
    assert_eq!(p.change_event(&h, told).unwrap().objects["deleted"]["symbol"], vec![placed["id"].as_u64().unwrap()]);
    assert!(p.project_changed(&prj, &h, told).is_empty());
    assert_eq!(sent.lock().unwrap().len(), 1);
    // A misspelled kind refuses the plugin.
    let err = Plugins::default().add(&plugin(json!([{ "event": "changed", "objects": ["symbols"] }]), sent), Origin::External("events".into())).unwrap_err();
    assert!(err.contains("symbols"), "{err}");
}

/// An event of the steps `seqs`.
fn stepped(revision: u64, seqs: &[u64]) -> crate::ProjectEvent {
    let steps = seqs.iter().map(|&seq| crate::EventStep { seq, kind: Default::default(), origin: Default::default(), command: "move".into() }).collect();
    crate::ProjectEvent { revision, pages: vec![revision], steps, ..Default::default() }
}

#[test]
fn a_plugin_with_an_interval_gets_quick_edits_as_one_request_in_order() {
    let info = Info { id: "slow_events".into(), name: Text::Owned("Slow events".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let sent = Arc::new(Mutex::new(Vec::new()));
    let log = sent.clone();
    let plugin = External::new(info, Arc::new(move |req: &Value| match req["method"].as_str() {
        Some("describe") => Ok(json!({ "events": [{ "event": "changed", "interval": 1 }] })),
        Some(m) if m.starts_with("event") => {
            log.lock().unwrap().push(req.clone());
            Ok(json!({}))
        }
        m => Err(format!("unexpected {m:?}")),
    }));
    let mut p = Plugins::default();
    p.add(&plugin, Origin::External("events".into())).unwrap();
    let handler = p.list()[0].registry.events[0].clone();
    let prj = openecraft_core::sample::demo_project();
    for n in 1..=10 {
        (handler.run)(&prj, &stepped(n, &[n])).unwrap();
    }
    assert!(sent.lock().unwrap().is_empty());
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while sent.lock().unwrap().is_empty() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let requests = std::mem::take(&mut *sent.lock().unwrap());
    assert_eq!(requests.len(), 1, "{requests:?}");
    let revisions: Vec<u64> = requests[0]["events"].as_array().unwrap().iter().map(|e| e["revision"].as_u64().unwrap()).collect();
    assert_eq!((requests[0]["method"].clone(), requests[0]["since"].clone(), revisions), (json!("events"), json!(0), (1..=10).collect()));
    assert_eq!(requests[0]["events"][9]["steps"][0]["seq"], json!(10));
    // The next request starts after the last step sent; a plugin dropped sends what it gathered.
    (handler.run)(&prj, &stepped(11, &[11])).unwrap();
    drop((handler, p));
    let requests = sent.lock().unwrap().clone();
    assert_eq!((requests.len(), requests[0]["since"].clone(), requests[0]["events"][0]["revision"].clone()), (1, json!(10), json!(11)));
}

#[test]
fn events_a_plugin_failed_to_take_are_sent_again_with_the_next() {
    let fail = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let sent = Arc::new(Mutex::new(Vec::new()));
    let (log, failing) = (sent.clone(), fail.clone());
    let outbox = Outbox::new(
        Arc::new(move |req: &Value| match failing.load(std::sync::atomic::Ordering::SeqCst) {
            true => Err("busy".to_string()),
            false => {
                log.lock().unwrap().push(req.clone());
                Ok(json!({}))
            }
        }),
        Duration::from_secs(3600),
    );
    outbox.push(&stepped(1, &[1, 2])).unwrap();
    outbox.flush();
    // The error comes with the next event, which is sent with the one that failed.
    assert_eq!(outbox.push(&stepped(2, &[3])), Err("busy".to_string()));
    fail.store(false, std::sync::atomic::Ordering::SeqCst);
    outbox.flush();
    outbox.push(&stepped(3, &[4])).unwrap();
    outbox.flush();
    let requests = sent.lock().unwrap().clone();
    let revisions = |r: &Value| r["events"].as_array().unwrap().iter().map(|e| e["revision"].as_u64().unwrap()).collect::<Vec<_>>();
    assert_eq!((revisions(&requests[0]), requests[0]["since"].clone()), (vec![1, 2], json!(0)));
    assert_eq!((revisions(&requests[1]), requests[1]["since"].clone()), (vec![3], json!(3)));
    // More events than the log holds steps become one of everything.
    for n in 0..=MAX_PENDING as u64 {
        outbox.push(&stepped(10 + n, &[10 + n])).unwrap();
    }
    outbox.flush();
    let last = sent.lock().unwrap().last().unwrap().clone();
    assert_eq!((revisions(&last), last["events"][0]["everything"].clone()), (vec![10 + MAX_PENDING as u64], json!(true)));
}

#[test]
fn since_is_the_last_step_sent_also_after_the_log_started_again() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let log = sent.clone();
    let outbox = Outbox::new(
        Arc::new(move |req: &Value| {
            log.lock().unwrap().push(req["since"].clone());
            Ok(json!({}))
        }),
        Duration::from_secs(3600),
    );
    outbox.push(&stepped(1, &[5, 6])).unwrap();
    outbox.flush();
    // Another project: its log counts from 1 again.
    outbox.push(&stepped(2, &[1])).unwrap();
    outbox.flush();
    outbox.push(&stepped(3, &[2])).unwrap();
    outbox.flush();
    assert_eq!(*sent.lock().unwrap(), [json!(0), json!(6), json!(1)]);
}

#[test]
fn an_event_gets_less_time_than_a_command() {
    assert_eq!(time_for(&json!({ "method": "command" }), TIMEOUT), TIMEOUT);
    assert_eq!(time_for(&json!({ "method": "event" }), TIMEOUT), EVENT_TIMEOUT);
    assert_eq!(time_for(&json!({ "method": "event" }), Duration::from_secs(1)), Duration::from_secs(1));
    assert_eq!(time_for(&json!({ "method": "events" }), TIMEOUT), EVENT_TIMEOUT);
}

#[test]
fn hosts_advertise_cross_section_wire_labels() {
    assert!(PROJECT_FEATURES.contains(&"wire_cross_section_labels"));
}

/// A plugin with a check of the pages, a check, a report, an export and a command that sets the
/// description of the second page, each declaring `"graphics": graphics` (none: an old plugin
/// without the field). Records the requests.
fn drawing_plugin(graphics: Option<bool>, log: Arc<Mutex<Vec<Value>>>) -> External {
    let info = Info { id: "drawn".into(), name: Text::Owned("Drawn".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let entry = move |mut e: Value| {
        if let Some(g) = graphics {
            e["graphics"] = g.into();
        }
        e
    };
    External::new(
        info,
        Arc::new(move |req: &Value| {
            log.lock().unwrap().push(req.clone());
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({
                    "checks": [entry(json!({ "name": "page_check", "reads": ["pages"] })), entry(json!({ "name": "whole_check" }))],
                    "reports": [entry(json!({ "name": "page_report" }))],
                    "exporters": [entry(json!({ "name": "page_txt", "extension": "txt" }))],
                    "commands": [entry(json!({ "name": "describe_second" })), entry(json!({ "name": "draw_second" }))],
                }),
                "command" => {
                    let mut prj = req["project"].clone();
                    if req["name"] == "draw_second" {
                        prj["pages"][1]["shapes"] = json!([{ "id": 999_999 }]);
                    } else {
                        prj["pages"][1]["description"] = json!("Second");
                    }
                    json!({ "result": null, "project": prj })
                }
                "check" => json!({ "issues": [{ "message": "seen", "page": 0 }] }),
                "report" => json!({ "headers": ["Pages"], "rows": [[req["project"]["pages"].as_array().map_or(0, Vec::len).to_string()]] }),
                _ => json!({ "content": "pages" }),
            })
        }),
    )
}

/// A plugin whose command fails with the error and code it is given.
fn refuser() -> External {
    let info = Info { id: "refuser".into(), name: Text::Owned("Refuser".into()), version: "1".into(), description: Text::Owned(String::new()) };
    External::new(
        info,
        Arc::new(|req: &Value| {
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "commands": [{ "name": "refuse", "params": [{ "name": "code", "kind": "str", "required": false }], "effect": "change" }] }),
                _ => match req["params"]["code"].as_str() {
                    Some(code) => json!({ "error": format!("Refused with {code}"), "code": code }),
                    None => json!({ "error": "Refused without a code" }),
                },
            })
        }),
    )
}

/// The demo with a line on every page.
fn drawn() -> Project {
    let mut prj = demo_project();
    for i in 0..prj.pages.len() {
        let id = prj.new_id();
        prj.pages[i].graphics_mut().shapes_mut().push(openecraft_core::model::Shape { id, ..Default::default() });
    }
    prj
}

/// A source of drawings that fails the test on any load.
struct Panics;

impl openecraft_core::model::page_graphics::GraphicsSource for Panics {
    fn load(&self, page: u64, _hash: &str) -> Result<(openecraft_core::model::page_graphics::Drawing, String), String> {
        panic!("the drawing of page {page} was loaded")
    }
}

/// Whether the pages of the project of every request that sent one hold drawings.
fn sent_drawings(log: &Arc<Mutex<Vec<Value>>>) -> Vec<bool> {
    let log = log.lock().unwrap();
    log.iter().filter(|r| r.get("project").is_some()).map(|r| r["project"]["pages"].as_array().unwrap().iter().any(|pg| pg.get("shapes").is_some())).collect()
}

/// Plan 3.27 / 3.3, done-when 4 for an external plugin: its checks, reports and exports that
/// declare `"graphics": false` get the engineering form, so that no drawing is loaded.
#[test]
fn an_external_check_that_needs_no_graphics_loads_no_drawing() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&drawing_plugin(Some(false), log.clone()), Origin::External("drawn".into())).unwrap();
    let prj = drawn();
    let mut bare = prj.clone();
    for pg in &mut bare.pages {
        let summary = pg.graphics().summary();
        pg.put_on_disk(Arc::new(Panics), "hash".into(), summary);
    }
    let mut cache = openecraft_core::analysis::QueryDb::default();
    let an = cache.analyse(&bare);
    let page_check = p.checks().find(|c| c.name == "page_check").unwrap().clone();
    assert_eq!(cache.checks_mut().issues(&page_check, &bare, &an).unwrap()[0].message(), "seen");
    assert!(!p.check(&bare, &an).is_empty());
    let table = (p.report("page_report").unwrap().run)(&bare, &an).unwrap();
    assert_eq!(table.rows[0][0], bare.pages.len().to_string());
    assert_eq!((p.exporter("page_txt").unwrap().run)(&bare, &an, &Args(&Map::new())).unwrap().text().unwrap(), "pages");
    assert!(bare.pages.iter().all(|pg| pg.graphics_if_loaded().is_none()));
    let sent = sent_drawings(&log);
    assert!(sent.len() >= 4 && sent.iter().all(|d| !d), "the engineering form: {sent:?}");
    // Loaded drawings are left out too.
    log.lock().unwrap().clear();
    p.check(&prj, &an);
    assert_eq!(sent_drawings(&log), [false, false]);
}

/// An old plugin without the field gets the whole project, drawings included.
#[test]
fn an_old_plugin_without_the_field_gets_the_whole_project() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&drawing_plugin(None, log.clone()), Origin::External("drawn".into())).unwrap();
    let prj = drawn();
    p.check(&prj, &Analysis::default());
    (p.report("page_report").unwrap().run)(&prj, &Analysis::default()).unwrap();
    assert_eq!(sent_drawings(&log), [true, true, true]);
    // `"graphics": false` of the manifest is the default of the plugin's entries; `true` of an entry wins.
    let dir = std::env::temp_dir().join(format!("openecraft-api-graphics-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(MANIFEST), r#"{ "id": "x", "name": "X", "run": ["x"], "graphics": false }"#).unwrap();
    assert!(!External::open(&dir).unwrap().graphics);
    std::fs::write(dir.join(MANIFEST), r#"{ "id": "x", "name": "X", "run": ["x"] }"#).unwrap();
    assert!(External::open(&dir).unwrap().graphics);
    std::fs::remove_dir_all(&dir).unwrap();
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Plugins::new(Vec::<String>::new());
    let mut plugin = drawing_plugin(Some(true), log.clone());
    plugin.graphics = false;
    p.add(&plugin, Origin::External("drawn".into())).unwrap();
    p.check(&prj, &Analysis::default());
    assert_eq!(sent_drawings(&log), [true, true]);
}

/// `"graphics": false` of the manifest holds for a pane and a report source too, which have no
/// field of their own, and for the reports the source lists.
#[test]
fn the_manifest_without_graphics_holds_for_panes_and_report_sources() {
    for graphics in [false, true] {
        let log = Arc::new(Mutex::new(Vec::new()));
        let requests = log.clone();
        let info = Info { id: "drawn".into(), name: Text::Owned("Drawn".into()), version: "1".into(), description: Text::Owned(String::new()) };
        let mut plugin = External::new(
            info,
            Arc::new(move |req: &Value| {
                requests.lock().unwrap().push(req.clone());
                Ok(match req["method"].as_str().unwrap() {
                    "describe" => json!({ "panes": [{ "name": "page_pane" }], "report_source": true }),
                    "list_reports" => json!({ "reports": [{ "name": "listed" }] }),
                    _ => json!({ "headers": ["Pages"], "rows": [] }),
                })
            }),
        );
        plugin.graphics = graphics;
        let mut p = Plugins::new(Vec::<String>::new());
        p.add(&plugin, Origin::External("drawn".into())).unwrap();
        let prj = drawn();
        (p.pane("page_pane").unwrap().run)(&prj).unwrap();
        (p.report_of(&prj, "listed").unwrap().run)(&prj, &Analysis::default()).unwrap();
        assert_eq!(sent_drawings(&log), [graphics; 3]);
    }
}

/// An external command that changes one field of a project folder whose drawings are on disk writes
/// one page file: a plugin without graphics gets none and its answer keeps them on disk, an old
/// plugin's answer is compared by the hash of each graphics file.
#[test]
fn an_external_command_that_changes_one_field_writes_one_page_file() {
    use openecraft_core::store::{ProjectFolderStore, ProjectStore};
    for graphics in [Some(false), None] {
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut p = Plugins::new(Vec::<String>::new());
        p.add(&drawing_plugin(graphics, log.clone()), Origin::External("drawn".into())).unwrap();
        let fs: openecraft_core::fsys::Fs = openecraft_core::fsys::MemoryFs::shared();
        let manifest = std::path::PathBuf::from("/mem/plugins/plant/Plant.oecproj");
        let prj = drawn();
        ProjectFolderStore::create_in(&fs, &manifest, &prj).unwrap();
        let mut store = ProjectFolderStore::open_in(&fs, &manifest).unwrap();
        let loaded = store.load().unwrap().project;
        let mut edited = loaded.clone();
        p.run(p.command("describe_second").unwrap(), &mut edited, &Map::new()).unwrap();
        assert_eq!(edited.pages[1].description, "Second");
        assert_eq!(sent_drawings(&log), [graphics.is_none()]);
        if graphics.is_some() {
            assert_eq!(store.graphics().loaded(), 0, "no drawing is loaded");
        }
        assert!(edited.pages.iter().all(|pg| pg.graphics_on_disk().is_some_and(|cell| !cell.is_loaded())), "the drawings stay on disk: {graphics:?}");
        let changes = store.changes(Some(&loaded), &edited, false).unwrap();
        store.commit(&changes).unwrap();
        assert_eq!(store.saved().changed, 1, "one page file: {graphics:?}");
        let reopened = ProjectFolderStore::open_in(&fs, &manifest).unwrap().load().unwrap().project;
        assert!(reopened == edited, "{graphics:?}");
        assert_eq!(reopened.pages[1].graphics().shapes().len(), 1, "the page keeps its drawing");
    }
}

/// A command without graphics is one step of the history that loads no drawing, nor do its undo and redo.
#[test]
fn a_command_without_graphics_loads_no_drawing_with_its_undo() {
    use openecraft_core::history::History;
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&drawing_plugin(Some(false), Arc::new(Mutex::new(Vec::new()))), Origin::External("drawn".into())).unwrap();
    let mut prj = drawn();
    for pg in &mut prj.pages {
        let summary = pg.graphics().summary();
        pg.put_on_disk(Arc::new(Panics), "hash".into(), summary);
    }
    let before = prj.clone();
    let mut h = History::new(&prj);
    p.run_txn(p.command("describe_second").unwrap(), &mut h, &mut prj, openecraft_core::engine::Origin::Cli, false, &Map::new()).unwrap();
    assert_eq!((prj.pages[1].description.as_str(), h.undo_steps()), ("Second", 1));
    let after = prj.clone();
    h.undo(&mut prj);
    assert!(prj == before);
    h.redo(&mut prj);
    assert!(prj == after);
}

/// The demo with a line on every page, a revision and a baseline of it and a page parked by an
/// option that is off, all of whose drawings are on disk in `source` (`None`: held).
fn drawn_with_snapshots(source: Option<Arc<dyn openecraft_core::model::page_graphics::GraphicsSource>>) -> Project {
    use openecraft_core::model::options::{Item, ModelOption, Parked};
    let mut prj = drawn();
    let mut page = prj.pages.last().unwrap().clone();
    page.id = prj.new_id();
    page.name = "Parked".into();
    prj.model_options.options.push(ModelOption { name: "Off".into(), active: false, parked: vec![Parked { page: 0, index: 0, item: Item::Page(Box::new(page)), order: Vec::new() }], ..Default::default() });
    if let Some(source) = &source {
        for pg in prj.pages.iter_mut().chain(parked_pages(&mut prj.model_options)) {
            let summary = pg.graphics().summary();
            pg.put_on_disk(source.clone(), "hash".into(), summary);
        }
    }
    openecraft_core::revision::create(&mut prj, "A", "", "", "", false);
    openecraft_core::revision::add_checkpoint(&mut prj, "B", "", "", "").unwrap();
    prj
}

fn parked_pages(options: &mut openecraft_core::model::options::ModelOptions) -> impl Iterator<Item = &mut openecraft_core::model::Page> {
    options.options.iter_mut().flat_map(|o| o.parked.iter_mut()).filter_map(|p| match &mut p.item {
        openecraft_core::model::options::Item::Page(pg) => Some(&mut **pg),
        _ => None,
    })
}

/// The shapes of every page of the project: its pages, the parked ones, those of its revisions and their projects.
fn all_shapes(prj: &Project) -> Vec<usize> {
    let mut prj = prj.clone();
    let mut n: Vec<usize> = prj.pages.iter_mut().chain(parked_pages(&mut prj.model_options)).map(|pg| pg.graphics().shapes().len()).collect();
    n.extend(prj.revisions.iter().flat_map(|r| r.pages.0.iter()).map(|pg| pg.graphics().shapes().len()));
    n.extend(prj.revisions.iter().flat_map(|r| r.project.0.pages.iter()).map(|pg| pg.graphics().shapes().len()));
    n
}

/// Review of PR 10: the pages of revisions and their projects made in the session share the disk cells
/// of the pages, and pages parked by an option keep theirs: the engineering form loads none.
#[test]
fn the_engineering_form_loads_no_drawing_of_revisions_or_parked_pages() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&drawing_plugin(Some(false), log.clone()), Origin::External("drawn".into())).unwrap();
    let prj = drawn_with_snapshots(Some(Arc::new(Panics)));
    assert!(!p.check(&prj, &Analysis::default()).is_empty());
    let mut edited = prj.clone();
    p.run(p.command("describe_second").unwrap(), &mut edited, &Map::new()).unwrap();
    assert_eq!(edited.pages[1].description, "Second");
    let mut expected = prj.clone();
    expected.pages[1].description = "Second".into();
    assert!(edited == expected, "the drawings on disk stay there");
    let sent = &log.lock().unwrap()[1]["project"];
    let revisions = sent["revisions"].as_array().unwrap();
    assert_eq!(revisions.len(), 2);
    assert!(revisions.iter().all(|r| r["pages"][0].get("shapes").is_none() && r["project"]["pages"][0].get("shapes").is_none()));
}

/// Review of PR 10: a command without graphics keeps the drawings of the pages parked by an option
/// and of those of revisions and their projects, which it was sent without.
#[test]
fn a_command_without_graphics_keeps_the_drawings_of_parked_and_snapshot_pages() {
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&drawing_plugin(Some(false), Arc::new(Mutex::new(Vec::new()))), Origin::External("drawn".into())).unwrap();
    let prj = drawn_with_snapshots(None);
    let shapes = all_shapes(&prj);
    assert!(shapes.iter().all(|n| *n == 1));
    let mut edited = prj.clone();
    p.run(p.command("describe_second").unwrap(), &mut edited, &Map::new()).unwrap();
    assert_eq!(edited.pages[1].description, "Second");
    assert_eq!(all_shapes(&edited), shapes);
    assert!(edited.model_options == prj.model_options && edited.revisions == prj.revisions);
}

/// Review of PR 10: a command without graphics that answers a drawing for a page it was sent
/// without one is refused instead of replacing the drawing it never saw.
#[test]
fn a_command_without_graphics_that_answers_a_drawing_is_refused() {
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&drawing_plugin(Some(false), Arc::new(Mutex::new(Vec::new()))), Origin::External("drawn".into())).unwrap();
    let prj = drawn();
    let mut edited = prj.clone();
    let e = p.run(p.command("draw_second").unwrap(), &mut edited, &Map::new()).unwrap_err();
    assert!(e.contains(&prj.pages[1].name), "{e}");
    assert!(edited == prj, "nothing changed");
    // A plugin that gets the drawings may change them.
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&drawing_plugin(None, Arc::new(Mutex::new(Vec::new()))), Origin::External("drawn".into())).unwrap();
    p.run(p.command("draw_second").unwrap(), &mut edited, &Map::new()).unwrap();
    assert_eq!(edited.pages[1].graphics().shapes().iter().map(|s| s.id).collect::<Vec<_>>(), [999_999]);
}

#[test]
fn the_code_of_a_plugin_error_is_its_kind() {
    let mut p = Plugins::default();
    p.add(&refuser(), Origin::External("refuser".into())).unwrap();
    let command = p.command("refuse").unwrap();
    let mut prj = demo_project();
    let args = |code: Option<&str>| json!({ "code": code }).as_object().unwrap().clone();
    let e = p.run(command, &mut prj, &args(Some("locked"))).unwrap_err();
    assert_eq!((e.as_str(), crate::kind_of(&e)), ("Refused with locked", crate::ErrorKind::Locked));
    let mut history = openecraft_core::history::History::new(&prj);
    let e = p.run_txn(command, &mut history, &mut prj, openecraft_core::engine::Origin::Plugin, false, &args(Some("not_found"))).unwrap_err();
    assert_eq!(crate::kind_of(&e), crate::ErrorKind::NotFound);
    // A code the host does not know and no code at all are plain failures.
    let e = p.run(command, &mut prj, &args(Some("exploded"))).unwrap_err();
    assert_eq!(crate::kind_of(&e), crate::ErrorKind::Failed);
    let e = p.run(command, &mut prj, &Map::new()).unwrap_err();
    assert_eq!((e.as_str(), crate::kind_of(&e)), ("Refused without a code", crate::ErrorKind::Failed));
}

/// A check that declares `pages` is asked about the pages of a scoped run in one request (and keeps
/// only what lies on the pages asked about); one without it (an older plugin) runs whole and its
/// issues are kept in the scope (roadmap F15.3).
#[test]
fn a_scoped_run_asks_a_per_page_check_of_a_plugin_about_its_pages_only() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let info = Info { id: "paged".into(), name: Text::Owned("Paged".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let seen = log.clone();
    let plugin = External::new(
        info,
        Arc::new(move |req: &Value| {
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "checks": [{ "name": "per_page", "pages": true }, { "name": "older" }] }),
                _ => {
                    seen.lock().unwrap().push((req["name"].clone(), req["pages"].clone()));
                    // Also a message of page 0, which the host leaves out of an answer about other pages.
                    let pages = req["project"]["pages"].as_array().unwrap().len();
                    json!({ "issues": (0..pages).map(|p| json!({ "message": format!("p{p}"), "page": p })).collect::<Vec<_>>() })
                }
            })
        }),
    );
    let mut p = Plugins::default();
    p.add(&plugin, Origin::External("paged".into())).unwrap();
    assert_eq!(p.checks().find(|c| c.name == "per_page").unwrap().scope, crate::Scope::Local);
    assert!(p.checks().find(|c| c.name == "older").unwrap().pages.is_none());
    let prj = demo_project();
    let run = crate::CheckRun { scope: crate::RunScope::Pages(vec![1]), ..Default::default() };
    let found = p.check_run(&prj, &Analysis::default(), &run, &[]);
    let mut asked = log.lock().unwrap().clone();
    asked.sort_by_key(|(name, _)| name.to_string());
    assert_eq!(asked, [(json!("older"), Value::Null), (json!("per_page"), json!([1]))]);
    let got: Vec<(String, String)> = found.iter().map(|i| (i.check.clone(), i.message())).collect();
    assert_eq!(got.len(), 2);
    assert!(got.contains(&("per_page".into(), "p1".into())) && got.contains(&("older".into(), "p1".into())), "{got:?}");
}

/// Plugin with one fixed report that offers a report per project it is asked about; it
/// fails to list them for a project named `broken`.
fn project_reporter() -> External {
    let info = Info { id: "per_project".into(), name: Text::Owned("Per project".into()), version: "1".into(), description: Text::Owned(String::new()) };
    External::new(
        info,
        Arc::new(|req: &Value| {
            let name = req["project"]["info"]["name"].as_str().unwrap_or_default().to_string();
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "reports": [{ "name": "fixed", "title": "Fixed" }], "report_source": true }),
                "list_reports" if name == "broken" => json!({ "error": "cannot list" }),
                "list_reports" => json!({ "reports": [{ "name": format!("of_{name}"), "title": name }, { "name": "fixed", "title": "Shadow" }, { "name": "Not Snake" }] }),
                "report" => json!({ "headers": ["Report"], "rows": [[req["name"].clone()]] }),
                _ => json!({}),
            })
        }),
    )
}

#[test]
fn a_report_run_asks_the_plugin_once_for_the_reports_of_the_project() {
    let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (n, inner) = (asked.clone(), project_reporter().transport);
    let counting = External::new(
        project_reporter().info,
        Arc::new(move |req: &Value| {
            if req["method"] == "list_reports" {
                n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            inner(req)
        }),
    );
    let mut p = Plugins::default();
    p.add(&counting, Origin::External("per_project".into())).unwrap();
    let mut prj = Project::default();
    prj.info.name = "line".into();
    let args = json!({ "kind": "of_line" });
    (crate::output::find("report").unwrap().run)(&p, Some(&mut prj), &Args(args.as_object().unwrap()), &mut crate::output::NoFiles).unwrap();
    assert_eq!(asked.load(std::sync::atomic::Ordering::Relaxed), 1);
}

#[test]
fn a_plugin_lists_reports_for_the_project_asked_about_beside_its_fixed_ones() {
    let mut p = Plugins::default();
    p.add(&project_reporter(), Origin::External("per_project".into())).unwrap();
    let mut prj = Project::default();
    prj.info.name = "line".into();
    let names = |prj: &Project| p.reports_of(prj).into_iter().map(|r| r.name).collect::<Vec<_>>();
    assert_eq!(names(&prj), ["fixed", "of_line"], "a name already listed and one that is not snake_case are left out");
    assert_eq!(p.reports().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["fixed"]);
    let r = p.report_of(&prj, "of_line").unwrap();
    assert_eq!(crate::params::text(&r.title), "line");
    let table = (r.run)(&prj, &Analysis::build(&prj)).unwrap();
    assert_eq!(table.rows, [["of_line"]]);
    assert_eq!(crate::params::text(&p.report_of(&prj, "fixed").unwrap().title), "Fixed", "the fixed report wins");
    prj.info.name = "broken".into();
    assert_eq!(names(&prj), ["fixed"], "a plugin that fails to list them lists none");
}

#[test]
fn report_blocks_take_the_reports_a_plugin_offers_for_the_project_while_it_is_on() {
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&project_reporter(), Origin::External("per_project".into())).unwrap();
    let mut prj = demo_project();
    prj.info.name = "line".into();
    let run = |p: &Plugins, prj: &mut Project, name: &str, args: Value| p.run(p.command(name).unwrap(), prj, args.as_object().unwrap());
    let block = run(&p, &mut prj, "set_report_block", json!({ "name": "Line", "kind": "of_line" })).unwrap();
    assert_eq!(block["kind"], "of_line");
    let scheme = run(&p, &mut prj, "set_report_scheme", json!({ "name": "Own", "kind": "of_line", "form": { "columns": ["Report", "Nope"] } })).unwrap();
    assert_eq!(scheme["unknown_columns"], json!(["Nope"]), "the columns of the plugin's table are known");
    let pages = |prj: &Project| prj.pages.iter().filter(|pg| pg.report.as_ref().is_some_and(|r| r.block == "Line")).count();
    for args in [json!({ "name": "Line" }), json!({})] {
        let done = run(&p, &mut prj, "generate_report_blocks", args).unwrap();
        assert!(pages(&prj) > 0);
        assert_eq!(done["pages"], pages(&prj));
    }
    // Without the plugin its report is unknown, and the block keeps the pages it has.
    p.set_enabled("per_project", false);
    let before = prj.clone();
    assert_eq!(run(&p, &mut prj, "set_report_block", json!({ "name": "B", "kind": "of_line" })).unwrap_err(), "Unknown report: of_line");
    run(&p, &mut prj, "generate_report_blocks", json!({})).unwrap();
    assert!(prj == before);
}

/// A folder whose graphics files cannot be read.
struct Damaged;

impl openecraft_core::model::page_graphics::GraphicsSource for Damaged {
    fn load(&self, _page: u64, _hash: &str) -> Result<(openecraft_core::model::page_graphics::Drawing, String), String> {
        Err("damaged".into())
    }
}

#[test]
fn a_plugin_is_not_sent_a_project_with_a_drawing_that_cannot_be_read() {
    let mut prj = demo_project();
    assert!(project_value(&prj, true).unwrap().is_object());
    let summary = prj.pages[0].graphics().summary();
    prj.pages[0].put_on_disk(Arc::new(Damaged), "h".into(), summary);
    assert!(project_value(&prj, true).is_err_and(|e| e.contains("damaged")), "it would get null");
}

#[test]
fn a_report_step_of_a_plugin_gets_the_table_of_a_definition_and_answers_the_table_shown() {
    let info = Info { id: "stepper".into(), name: Text::Owned("Stepper".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    let plugin = External::new(
        info,
        Arc::new(move |req: &Value| {
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "report_steps": [{ "name": "upper", "title": "Upper case" }] }),
                "report_step" => {
                    log.lock().unwrap().push(req.clone());
                    let rows: Vec<Vec<String>> = req["rows"].as_array().unwrap().iter().map(|r| r.as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_uppercase()).collect()).collect();
                    json!({ "headers": req["headers"], "rows": rows, "targets": req["targets"] })
                }
                _ => json!({}),
            })
        }),
    );
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&plugin, Origin::External("stepper".into())).unwrap();
    assert_eq!(p.report_steps().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["upper"]);
    assert!(p.report_steps().all(|s| s.reads.is_none()), "a description without reads: the step reads everything");
    let mut prj = demo_project();
    prj.forms.report_defs.push(openecraft_core::forms::ReportDef {
        name: "pages_upper".into(),
        root: openecraft_core::forms::ReportRoot::Page,
        columns: vec![openecraft_core::forms::ReportColumn { header: "Page".into(), format: "page.name".into(), ..Default::default() }],
        code: "upper".into(),
        ..Default::default()
    });
    let plain = openecraft_analysis::report_def::run_alone(&prj, &prj.forms.report_defs[0]).unwrap();
    let r = p.report_of(&prj, "pages_upper").unwrap();
    let table = (r.run)(&prj, &Analysis::build(&prj)).unwrap();
    assert_eq!(table.rows.len(), plain.rows.len());
    assert!(table.rows.iter().zip(&plain.rows).all(|(a, b)| a[0] == b[0].to_uppercase()));
    assert_eq!(table.targets, plain.targets, "the targets go to the plugin and back");
    let req = asked.lock().unwrap()[0].clone();
    assert_eq!((req["name"].as_str(), req["headers"].clone()), (Some("upper"), json!(["Page"])));
}

#[test]
fn the_answer_of_a_report_step_keeps_the_total_row_and_the_widths_unless_it_says_otherwise() {
    let mut sent = Table::new(["Part", "Qty"]);
    sent.widths = vec![3.0, 1.0];
    sent.push(vec!["A".into(), "2".into()], None);
    sent.push(vec![String::new(), "2".into()], None);
    (sent.sum_rows, sent.not_summed) = (1, vec![0]);
    (sent.tag_columns, sent.device_link_columns) = (vec![0], vec![0]);
    let answer = |more: Value| {
        let mut a = json!({ "headers": ["Part", "Qty"], "rows": [["A", "2"], ["", "2"]] });
        a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        step_table(&sent, a, 1)
    };
    let t = answer(json!({ "tag_columns": [1] })).unwrap();
    assert_eq!((t.tag_columns, t.device_link_columns), (vec![1], vec![0]), "the links of the tags stay");
    let t = answer(json!({})).unwrap();
    assert_eq!((t.sum_rows, t.widths, t.not_summed), (1, vec![3.0, 1.0], vec![0]), "a form would add the total to its own");
    let t = answer(json!({ "sum_rows": 0, "widths": [1, 2], "not_summed": [] })).unwrap();
    assert_eq!((t.sum_rows, t.widths, t.not_summed), (0, vec![1.0, 2.0], Vec::new()));
    let t = answer(json!({ "headers": ["Part", "Price"] })).unwrap();
    assert_eq!((t.sum_rows, t.widths), (0, vec![1.0, 1.0]), "other columns: a table of its own");
    assert!(t.tag_columns.is_empty() && t.device_link_columns.is_empty());
    assert!(answer(json!({ "sum_rows": "one" })).is_err());
}

#[test]
fn a_report_step_that_fails_gives_its_reason_as_a_failed_table() {
    let info = Info { id: "stepper".into(), name: Text::Owned("Stepper".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let plugin = External::new(
        info,
        Arc::new(|req: &Value| match req["method"].as_str().unwrap() {
            "describe" => Ok(json!({ "report_steps": [{ "name": "broken" }] })),
            _ => Err("no answer".to_string()),
        }),
    );
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&plugin, Origin::External("stepper".into())).unwrap();
    let mut prj = demo_project();
    prj.forms.report_defs.push(openecraft_core::forms::ReportDef { name: "pages".into(), code: "broken".into(), ..Default::default() });
    let t = (p.report_of(&prj, "pages").unwrap().run)(&prj, &Analysis::build(&prj)).unwrap();
    assert!(t.failed && t.rows == [["no answer"]], "{:?}", t.rows);
}

#[test]
fn a_report_step_of_a_plugin_that_declares_its_reads_gets_only_those_and_keeps_the_table() {
    use openecraft_core::analysis::QueryDb;
    use openecraft_core::model::ReportId;
    use openecraft_core::report_queries::Area;
    let info = Info { id: "stepper".into(), name: Text::Owned("Stepper".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = asked.clone();
    let plugin = External::new(
        info,
        Arc::new(move |req: &Value| {
            Ok(match req["method"].as_str().unwrap() {
                "describe" => json!({ "report_steps": [{ "name": "parts_too", "title": "With parts", "reads": ["parts"] }, { "name": "unknown", "reads": ["netlist"] }] }),
                "report_step" => {
                    log.lock().unwrap().push(req.clone());
                    let mut rows = req["rows"].as_array().unwrap().clone();
                    rows.push(json!(["Parts", req["project"]["parts"].as_array().map_or(0, |p| p.len()).to_string()]));
                    let mut targets = req["targets"].as_array().unwrap().clone();
                    targets.push(Value::Null);
                    // A row may not have more values than the table has columns.
                    let mut headers = req["headers"].as_array().unwrap().clone();
                    headers.push(json!("Count"));
                    json!({ "headers": headers, "rows": rows, "targets": targets })
                }
                _ => json!({}),
            })
        }),
    );
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&plugin, Origin::External("stepper".into())).unwrap();
    let reads: Vec<Option<Vec<Area>>> = p.report_steps().map(|s| s.reads.as_ref().map(|r| r.areas.clone())).collect();
    assert_eq!(reads, [Some(vec![Area::Parts]), None], "a name the host does not send to plugins reads everything");

    let mut prj = demo_project();
    prj.forms.report_defs.push(openecraft_core::forms::ReportDef {
        name: "pages_parts".into(),
        root: openecraft_core::forms::ReportRoot::Page,
        columns: vec![openecraft_core::forms::ReportColumn { header: "Page".into(), format: "page.name".into(), ..Default::default() }],
        code: "parts_too".into(),
        ..Default::default()
    });
    let plain = openecraft_analysis::report_def::run_alone(&prj, &prj.forms.report_defs[0]).unwrap();
    let analyse = |prj: &Project, cache: &mut QueryDb| {
        let mut an = cache.analyse(prj);
        an.set_reports(p.reports_of(prj));
        an
    };
    let (id, mut cache) = (ReportId::new("pages_parts"), QueryDb::default());
    let first = analyse(&prj, &mut cache);
    let table = first.report(&prj, id).unwrap();
    assert_eq!(table.rows.len(), plain.rows.len() + 1);
    assert_eq!(table.targets[..plain.rows.len()], plain.targets[..], "the targets lead to the pages although the step reads none");
    assert_eq!(table.rows.last().unwrap(), &vec!["Parts".to_string(), prj.parts.len().to_string()]);
    let req = asked.lock().unwrap()[0].clone();
    let sent_symbols: usize = req["project"]["pages"].as_array().into_iter().flatten().map(|p| p["symbols"].as_array().map_or(0, Vec::len)).sum();
    assert_eq!(sent_symbols, 0, "the plugin gets the project with only the parts, not the pages");
    assert!(["widths", "sum_rows", "not_summed", "tag_columns", "device_link_columns"].iter().all(|f| !req[*f].is_null()), "{req}");
    assert!(first.reports_undeclared().is_empty(), "{:?}", first.reports_undeclared());

    prj.revisions.push(Default::default());
    let an = analyse(&prj, &mut cache);
    assert!(Arc::ptr_eq(&table, &an.report(&prj, id).unwrap()), "kept after an edit it does not read");
    assert_eq!(asked.lock().unwrap().len(), 1);

    prj.parts.push(prj.parts[0].clone());
    let an = analyse(&prj, &mut cache);
    let after = an.report(&prj, id).unwrap();
    assert!(!Arc::ptr_eq(&table, &after), "asked again after an edit of the parts it reads");
    assert_eq!(asked.lock().unwrap().len(), 2);
    assert_eq!(after.rows.last().unwrap(), &vec!["Parts".to_string(), prj.parts.len().to_string()]);
}

/// Plugin that declares the view `cabinets` with `filter`.
fn viewer(filter: &'static str) -> External {
    let info = Info { id: "viewer".into(), name: Text::Owned("Viewer".into()), version: "1".into(), description: Text::Owned(String::new()) };
    External::new(
        info,
        Arc::new(move |req: &Value| {
            assert_eq!(req["method"], "describe", "a view is data only");
            Ok(json!({ "views": [{
                "name": "cabinets",
                "title": "Cabinets",
                "root": "device",
                "filter": filter,
                "levels": [{ "by": "structure" }, { "by": { "format": "device.tag" } }],
                "inputs": [{ "name": "text", "label": "Search", "of": ["device.tag"] }]
            }] }))
        }),
    )
}

#[test]
fn an_external_plugin_declares_a_view() {
    let mut p = Plugins::default();
    p.add(&viewer(""), Origin::External("viewer".into())).unwrap();
    let prj = demo_project();
    let def = p.view_of(&prj, "cabinets").unwrap();
    assert_eq!((def.title.as_ref(), def.levels.len(), p.views_of(&prj).len()), ("Cabinets", 2, 1));
    let idx = openecraft_core::index::Index::build(&prj);
    let rows = openecraft_view::rows(&prj, &idx, &def).unwrap();
    assert_eq!((rows.rows.len(), rows.error), (idx.sorted_tags().len(), None));
}

#[test]
fn an_external_plugin_with_a_broken_view_is_refused() {
    let mut p = Plugins::default();
    let e = p.add(&viewer("device.tag &"), Origin::External("viewer".into())).unwrap_err();
    assert!(e.contains("viewer") && e.contains("The formula ends too early"), "{e}");
    assert!(p.list().is_empty() && p.views().next().is_none());
}

#[test]
fn translators_are_read_from_describe_and_answered_by_translate() {
    let info = Info { id: "translate".into(), name: Text::Owned("Translate".into()), version: "1".into(), description: Text::Owned(String::new()) };
    let plugin = External::new(info, Arc::new(|req: &Value| match req["method"].as_str() {
        Some("describe") => Ok(json!({ "translators": [{ "name": "upper", "title": "Upper case", "help": "Capitals" }] })),
        Some("translate") => {
            assert_eq!((req["name"].as_str(), req["source"].as_str(), req["target"].as_str()), (Some("upper"), Some("en"), Some("de")));
            assert!(req.get("project").is_none(), "only the lines leave the host");
            let lines: Vec<Value> = req["lines"].as_array().unwrap().iter().map(|l| l.as_str().map_or(Value::Null, |l| l.to_uppercase().into())).collect();
            Ok(json!({ "translations": lines }))
        }
        m => Err(format!("unexpected {m:?}")),
    }));
    let mut p = Plugins::new(Vec::<String>::new());
    p.add(&plugin, Origin::External("translate".into())).unwrap();
    let t = p.translators().next().unwrap();
    assert_eq!((crate::params::text(&t.title), crate::params::text(&t.help)), ("Upper case", "Capitals"));
    let mut prj = demo_project();
    prj.languages.source = "en".into();
    prj.languages.targets = vec!["de".into()];
    let missing = openecraft_core::translation::missing(&prj, "de");
    let c = p.command("machine_translate").unwrap().clone();
    let v = p.run(&c, &mut prj, json!({ "language": "de" }).as_object().unwrap()).unwrap();
    assert_eq!(v["filled"].as_u64(), Some(missing.len() as u64));
    assert_eq!(prj.languages.lookup(&missing[0], "de"), Some(missing[0].to_uppercase().as_str()));
}
