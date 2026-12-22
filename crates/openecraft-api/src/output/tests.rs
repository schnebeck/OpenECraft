use super::*;
use openecraft_core::sample::demo_project;

fn args(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn run(name: &str, prj: Option<&mut Project>, a: Value, files: &mut dyn Files) -> Result<Value, String> {
    let plugins = Plugins::new(Vec::<String>::new());
    let tool = find(name).unwrap();
    let a = args(a);
    params::check(tool.params, &a)?;
    (tool.run)(&plugins, prj, &Args(&a), files)
}

#[derive(Default)]
struct Memory(Vec<(String, usize)>);

impl Files for Memory {
    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.0.push((path.to_string(), bytes.len()));
        Ok(())
    }
}

#[test]
fn the_tools_check_report_and_export_the_project() {
    let mut prj = demo_project();
    let checked = run("check", Some(&mut prj), json!({}), &mut NoFiles).unwrap();
    assert!(checked["issues"].is_array());
    let bom = run("report", Some(&mut prj), json!({ "kind": "bill_of_materials" }), &mut NoFiles).unwrap();
    assert!(!bom["rows"].as_array().unwrap().is_empty());
    let svg = run("export", Some(&mut prj), json!({ "format": "svg", "page": "1" }), &mut NoFiles).unwrap();
    assert!(svg.as_str().unwrap().contains("<svg"));
    assert!(run("check", None, json!({}), &mut NoFiles).is_err());
    assert!(run("list_reports", None, json!({}), &mut NoFiles).unwrap().as_array().unwrap().len() > 5);
}

#[test]
fn files_go_through_the_front_end() {
    let mut prj = demo_project();
    let mut files = Memory::default();
    run("report", Some(&mut prj), json!({ "kind": "device_list", "format": "xlsx", "path": "d.xlsx" }), &mut files).unwrap();
    assert_eq!(files.0[0].0, "d.xlsx");
    let refused = run("export", Some(&mut prj), json!({ "format": "dxf", "path": "all.dxf" }), &mut NoFiles).unwrap_err();
    assert!(refused.contains("leave out the path"), "{refused}");
}

#[test]
fn a_report_only_reads_without_a_path() {
    let report = find("report").unwrap();
    assert_eq!(effect_of(report, &args(json!({ "kind": "device_list" }))), Effect::Read);
    assert_eq!(effect_of(report, &args(json!({ "kind": "device_list", "path": "a.xlsx" }))), Effect::Change);
    assert_eq!(effect_of(find("check").unwrap(), &Map::new()), Effect::Read);
}

#[test]
fn prompts_are_listed_and_written() {
    let plugins = Plugins::new(Vec::<String>::new());
    let listed = prompts_json(&plugins);
    assert!(listed.as_array().unwrap().iter().any(|p| p["name"] == "review_project"));
    let prj = demo_project();
    let text = prompt_text(&plugins, &prj, "draw_circuit", &args(json!({ "description": "a motor starter" }))).unwrap();
    assert!(text.contains("a motor starter"));
    assert!(prompt_text(&plugins, &prj, "draw_circuit", &Map::new()).is_err(), "the description is required");
    assert!(prompt_text(&plugins, &prj, "fly", &Map::new()).is_err());
}

#[test]
fn options_keep_the_commas_of_page_lists() {
    let opts = split_options("pages=1-3, 5,harness=-WH1").unwrap();
    assert_eq!(opts, vec![("pages".to_string(), "1-3, 5".to_string()), ("harness".to_string(), "-WH1".to_string())]);
    assert!(split_options("5,pages=1").is_err());
}

#[test]
fn pages_of_report_kinds_are_added() {
    let mut prj = demo_project();
    let pages = prj.pages.len();
    let page = run("add_page", Some(&mut prj), json!({ "kind": "device_list", "name": "DL" }), &mut NoFiles).unwrap();
    assert_eq!(page["kind"], "device_list");
    assert_eq!(prj.pages.len(), pages + 1);
    assert!(run("add_page", Some(&mut prj), json!({ "kind": "bogus" }), &mut NoFiles).unwrap_err().starts_with("Unknown page type: bogus"));
}

#[test]
fn an_export_profile_gives_the_export_its_language_parameters_and_characters() {
    let mut prj = demo_project();
    let net = openecraft_core::netlist::Netlist::build(&prj, true);
    let first = openecraft_core::plc::points(&prj, &net).remove(0);
    assert!(openecraft_core::plc::edit_point(&mut prj, &first, &first.address, "Motor_running", &first.function_text).unwrap());
    let plain = run("export", Some(&mut prj), json!({ "format": "plc_table" }), &mut NoFiles).unwrap();
    let plain = plain.as_str().map(str::to_string).unwrap_or_else(|| plain["content"].as_str().unwrap().to_string());
    let longest = plain.lines().skip(1).map(|l| l.split(';').next().unwrap().len()).max().unwrap();
    assert!(longest > 4, "{plain}");
    let charset = openecraft_core::charset::Charset { max_len: Some(4), ..openecraft_core::plc::identifier() };
    let profile = openecraft_core::model::integration::ExportProfile { name: "Short".into(), exporter: "plc_table".into(), charset: Some(charset), ..Default::default() };
    openecraft_core::interchange::put_profile(&mut prj, profile).unwrap();
    let short = run("export", Some(&mut prj), json!({ "profile": "Short" }), &mut NoFiles).unwrap();
    assert!(short["content"].as_str().unwrap().lines().skip(1).all(|l| l.split(';').next().unwrap().chars().count() <= 4), "{short}");
    assert!(!short["changed"].as_array().unwrap().is_empty(), "the names it cut are listed");
    // The parameters given win over the profile's.
    let svg = run("export", Some(&mut prj), json!({ "profile": "Short", "format": "svg", "page": "1" }), &mut NoFiles).unwrap();
    assert!(svg.as_str().unwrap().contains("<svg"));
    assert!(run("export", Some(&mut prj), json!({ "profile": "Long" }), &mut NoFiles).unwrap_err().contains("Long"));
    assert!(run("export", Some(&mut prj), json!({}), &mut NoFiles).is_err(), "neither a format nor a profile");
    let bad = openecraft_core::model::integration::ExportProfile { name: "Bad".into(), exporter: "svg".into(), options: [("colour".to_string(), "x".to_string())].into(), ..Default::default() };
    openecraft_core::interchange::put_profile(&mut prj, bad).unwrap();
    assert!(run("export", Some(&mut prj), json!({ "profile": "Bad", "page": "1" }), &mut NoFiles).unwrap_err().contains("colour"));
}

/// A structure node holds the pages whose identifiers it names, also those of a level below; each
/// aspect is read by its prefix (`==` the assignment, `++` the installation, `-` the product).
#[test]
fn a_structure_node_holds_the_pages_of_its_identifiers() {
    let page = |s: &str| structure::Dt::parse_structure(s);
    let full = page("==PRD=A1++P1+CAB1-U1");
    for node in ["=A1", "+CAB1", "=A1+CAB1", "++P1", "==PRD", "==PRD=A1", "-U1", "+CAB1-U1"] {
        assert!(in_structure_node(&full, node), "{node}");
    }
    for node in ["=PRD", "+P1", "=A1+CAB2", "-U2", "==A1"] {
        assert!(!in_structure_node(&full, node), "{node}");
    }
    assert!(in_structure_node(&page("=A1.2+L1"), "=A1"));
    assert!(in_structure_node(&page("+L1-U1-A2"), "-U1"));
    assert!(!in_structure_node(&page("=A10+L1"), "=A1"));
    assert!(!in_structure_node(&page(""), "=A1"));
    assert!(!in_structure_node(&full, ""));
}

/// The scope of a device is its symbols on every page; an issue of one of them is in it, one of
/// another object is not.
#[test]
fn a_device_scope_holds_the_symbols_of_the_tag() {
    let prj = demo_project();
    let tag = prj.pages.iter().flat_map(|pg| &pg.symbols).find(|s| !s.tag.is_empty()).unwrap().tag.clone();
    let mine: Vec<(usize, u64)> = prj.pages.iter().enumerate().flat_map(|(i, pg)| pg.symbols.iter().filter(|s| s.tag == tag).map(move |s| (i, s.id))).collect();
    let args = json!({ "device": tag }).as_object().unwrap().clone();
    let run = check_run_of(&prj, &Args(&args)).unwrap();
    assert_eq!(run.scope, RunScope::Items(mine.clone()));
    let other = prj.pages.iter().enumerate().flat_map(|(i, pg)| pg.symbols.iter().filter(|s| s.tag != tag).map(move |s| (i, s.id))).next().unwrap();
    let issue = |target| openecraft_core::issue::Issue::plain(Severity::Warning, "x", Some(target));
    assert!(run.covers(&prj, &issue(mine[0])));
    assert!(!run.covers(&prj, &issue(other)));
    let none = json!({ "device": "-NOPE" }).as_object().unwrap().clone();
    assert!(check_run_of(&prj, &Args(&none)).is_err());
}

/// A completed-only run lists no accepted message of a check that failed as resolved: the check
/// found nothing, so it cannot tell; its failure is reported instead.
#[test]
fn a_failed_check_resolves_none_of_its_accepted_messages() {
    struct Broken;
    impl crate::Plugin for Broken {
        fn info(&self) -> crate::Info {
            crate::Info { id: "broken".into(), name: crate::Text::Borrowed("Broken"), version: "1".into(), description: crate::Text::Borrowed("") }
        }
        fn register(&self, reg: &mut crate::Registry) -> Result<(), String> {
            reg.check("broken_one", "Broken", |_, _| Err("no".into()));
            Ok(())
        }
    }
    let mut p = Plugins::default();
    p.add(&Broken, crate::Origin::BuiltIn).unwrap();
    let mut prj = demo_project();
    prj.check_settings.accepted.push(openecraft_core::model::checks::Accepted { id: "broken_one:0000abcd:0".into(), message: "x".into(), ..Default::default() });
    let found = check_run_json(&p, &prj, &CheckRun { completed_only: true, ..Default::default() });
    assert_eq!(found["resolved"], json!([]), "{found}");
    assert_eq!(found["errors"], json!(1), "the failure is reported: {found}");
}

/// The simplest example whose devices are in a structure, and their tags in order.
fn structured() -> (Project, Vec<String>) {
    let tags = |prj: &Project| openecraft_core::index::Index::build(prj).sorted_tags().into_iter().cloned().collect::<Vec<String>>();
    let examples = openecraft_core::sample::EXAMPLES.iter().map(|e| (e.build)()).map(|prj| (tags(&prj), prj));
    let (tags, prj) = examples.into_iter().find(|(tags, _)| tags.iter().any(|t| !structure::Dt::parse(t).structure().is_empty())).unwrap();
    (prj, tags)
}

/// The groups of a view with their rows, from `path` down, as `run_view` answers one by one.
fn walk(prj: &mut Project, view: &str, path: Value, out: &mut Vec<Value>) -> u64 {
    let v = run("run_view", Some(prj), json!({ "view": view, "group": path }), &mut NoFiles).unwrap();
    let mut count = v["total"].as_u64().unwrap();
    assert_eq!(v["rows"].as_array().unwrap().len() as u64, count);
    out.extend(v["rows"].as_array().unwrap().iter().cloned());
    for g in v["groups"].as_array().unwrap() {
        let below = walk(prj, view, g["path"].clone(), out);
        assert_eq!(g["count"], below, "{g}");
        count += below;
    }
    count
}

#[test]
fn run_view_gives_one_group_and_then_the_rows_of_a_path() {
    let (mut prj, tags) = structured();
    for view in ["devices_by_structure", "devices_by_type"] {
        let top = run("run_view", Some(&mut prj), json!({ "view": view }), &mut NoFiles).unwrap();
        assert_eq!((top["title"].as_str(), top["total"].as_u64(), top["error"].is_null()), (Some(""), Some(0), true), "{top}");
        let first = &top["groups"][0];
        assert_eq!(first["path"].as_array().unwrap().len(), 1);
        let group = run("run_view", Some(&mut prj), json!({ "view": view, "group": first["path"] }), &mut NoFiles).unwrap();
        assert_eq!(group["title"], first["title"]);

        let mut rows = Vec::new();
        walk(&mut prj, view, json!([]), &mut rows);
        let mut listed: Vec<String> = rows.iter().map(|r| r["object"].as_str().unwrap().strip_prefix("device:").unwrap().to_string()).collect();
        listed.sort();
        let mut expected = tags.clone();
        expected.sort();
        assert_eq!(listed, expected, "{view}");
        let placed: Vec<&Value> = rows.iter().filter(|r| !r["item"].is_null()).collect();
        assert!(!placed.is_empty());
        for r in placed {
            let page = prj.pages.iter().find(|p| p.name == r["page"].as_str().unwrap()).unwrap();
            assert!(openecraft_core::options::item_ids(page).contains(&r["item"].as_u64().unwrap()), "{r}");
        }
    }
    let tag = &tags[0];
    let found = run("run_view", Some(&mut prj), json!({ "definition": json!({ "root": "device", "inputs": [{ "name": "text", "of": ["device.tag"] }], "leaf": "device.tag", "columns": [{ "format": "device.tag" }] }).to_string(), "inputs": { "text": tag.to_lowercase() } }), &mut NoFiles).unwrap();
    assert!(found["rows"].as_array().unwrap().iter().any(|r| r["title"] == *tag && r["cells"] == json!([tag])), "{found}");
}

#[test]
fn run_view_gives_the_rows_of_an_offset_and_a_limit() {
    let mut prj = demo_project();
    let list = json!({ "root": "device" }).to_string();
    let mut part = |more: Value| {
        let mut a = more;
        a["definition"] = json!(list);
        run("run_view", Some(&mut prj), a, &mut NoFiles)
    };
    let all = part(json!({})).unwrap();
    let rows = all["rows"].as_array().unwrap().clone();
    assert!(rows.len() > 4 && all["total"] == rows.len(), "{all}");
    let some = part(json!({ "offset": 1, "limit": 2 })).unwrap();
    assert_eq!((some["rows"].as_array().unwrap().as_slice(), &some["total"]), (&rows[1..3], &all["total"]));
    let after = part(json!({ "offset": rows.len() })).unwrap();
    assert_eq!((&after["rows"], &after["total"]), (&json!([]), &all["total"]));
    for wrong in [json!({ "limit": 0 }), json!({ "limit": -1 }), json!({ "offset": -1 })] {
        assert_eq!(part(wrong).unwrap_err(), "limit must be at least 1 and offset at least 0");
    }
}

#[test]
fn run_view_shows_only_the_devices_of_a_work_area() {
    let (mut prj, tags) = structured();
    let structure = tags.iter().map(|t| structure::Dt::parse(t)).find(|d| !d.structure().is_empty()).unwrap();
    let area = openecraft_core::model::structure::WorkArea { name: "Part".into(), filter: structure::Dt::parse_structure(&structure.structure()) };
    let expected: Vec<String> = tags.iter().filter(|t| area.shows_device(t)).map(|t| format!("device:{t}")).collect();
    assert!(!expected.is_empty());
    prj.structures.work_areas.push(area);
    let v = run("run_view", Some(&mut prj), json!({ "definition": "{\"root\": \"device\"}", "work_area": "Part" }), &mut NoFiles).unwrap();
    assert_eq!(v["rows"].as_array().unwrap().iter().map(|r| r["object"].as_str().unwrap()).collect::<Vec<_>>(), expected);
}

#[test]
fn run_view_refuses_unknown_views_inputs_areas_and_paths() {
    let mut prj = demo_project();
    let mut refused = |a: Value| run("run_view", Some(&mut prj), a, &mut NoFiles).unwrap_err();
    let view = "devices_by_type";
    for (args, message) in [
        (json!({ "view": "nope" }), "Unknown view: nope"),
        (json!({ "view": view, "work_area": "nope" }), "No work area named nope"),
        (json!({ "view": view, "group": ["2:x", "y"] }), "The view devices_by_type has no group 2:x / y"),
    ] {
        let e = refused(args);
        assert_eq!((e.as_str(), crate::kind_of(&e)), (message, crate::ErrorKind::NotFound));
    }
    assert_eq!(refused(json!({})), "Give either view or definition");
    assert_eq!(refused(json!({ "view": view, "definition": "{}" })), "Give either view or definition");
    assert!(refused(json!({ "definition": "{" })).starts_with("Invalid view definition: "));
    assert_eq!(refused(json!({ "definition": "{\"root\": \"function\"}" })), "A view cannot list this kind of object yet");
    assert_eq!(refused(json!({ "view": view, "inputs": { "word": "K" } })), "The view devices_by_type has no input named word");
    assert_eq!(refused(json!({ "view": view, "inputs": { "text": 1 } })), "The value of the input text must be a text");
}

/// A finding about several objects is resolved by a run of a part of the project only when every one of
/// its objects lies in it: the run covers it by any one of them.
#[test]
fn a_finding_of_several_objects_is_resolved_only_by_a_scope_of_all_of_them() {
    struct Nothing;
    impl crate::Plugin for Nothing {
        fn info(&self) -> crate::Info {
            crate::Info { id: "nothing".into(), name: crate::Text::Borrowed("Nothing"), version: "1".into(), description: crate::Text::Borrowed("") }
        }
        fn register(&self, reg: &mut crate::Registry) -> Result<(), String> {
            reg.check("pairs", "Pairs", |_, _| Ok(Vec::new()));
            Ok(())
        }
    }
    let mut p = Plugins::default();
    p.add(&Nothing, crate::Origin::BuiltIn).unwrap();
    let mut prj = demo_project();
    prj.check_settings.accepted.push(openecraft_core::model::checks::Accepted { id: "pairs:0000abcd:3+7".into(), message: "x".into(), ..Default::default() });
    let resolved = |items: Vec<(usize, u64)>| check_run_json(&p, &prj, &CheckRun { scope: RunScope::Items(items), completed_only: true, ..Default::default() })["resolved"].as_array().unwrap().len();
    assert_eq!(resolved(vec![(0, 3)]), 0, "one of its objects is out of the scope");
    assert_eq!(resolved(vec![(0, 3), (0, 7)]), 1);
}

#[test]
fn project_info_takes_built_in_quantities_in_si() {
    let mut prj = demo_project();
    let a = args(serde_json::json!({ "properties": { "device.leakage_current": 0.03 } }));
    set_project_info(&mut prj, &Args(&a), None).unwrap();
    assert_eq!(openecraft_core::properties::get(&prj, &openecraft_core::properties::Object::Project, "device.leakage_current"), "0.03");
    prj.normalize();
    assert_eq!(openecraft_core::properties::get(&prj, &openecraft_core::properties::Object::Project, "device.leakage_current"), "0.03");
}

#[test]
fn a_run_takes_a_check_scheme_of_the_project_by_its_name_or_id() {
    use openecraft_core::model::checks::CheckScheme;
    let mut prj = demo_project();
    let all = run("check", Some(&mut prj), json!({}), &mut NoFiles).unwrap();
    let checks = |v: &Value| v["issues"].as_array().unwrap().iter().map(|i| i["check"].as_str().unwrap().to_string()).collect::<std::collections::BTreeSet<_>>();
    let found = checks(&all).into_iter().next().expect("the demo project has a finding");
    let s = &mut prj.check_settings;
    let mut loose = CheckScheme { name: "loose".into(), ..CheckScheme::default() };
    loose.change(&found, |e| e.enabled = false);
    let loose = s.add(loose);
    s.add(CheckScheme { name: "strict".into(), ..CheckScheme::default() });
    let used = s.add(CheckScheme { name: "used".into(), ..CheckScheme::default() });
    s.scheme_id = used.clone();
    let strict = run("check", Some(&mut prj), json!({ "scheme": "strict" }), &mut NoFiles).unwrap();
    let by_id = run("check", Some(&mut prj), json!({ "scheme": loose }), &mut NoFiles).unwrap();
    assert!(checks(&strict).contains(&found));
    assert!(!checks(&by_id).contains(&found), "{found} is switched off in the scheme loose");
    // The project keeps the scheme it uses.
    assert_eq!(prj.check_settings.scheme_id, used);
    // A name no scheme has is a file; without one it is refused, naming the scheme.
    let unknown = run("check", Some(&mut prj), json!({ "scheme": "lax" }), &mut NoFiles).unwrap_err();
    assert!(unknown.contains("lax"), "{unknown}");
    assert_eq!(crate::kind_of(&unknown), crate::ErrorKind::NotFound);
}

#[test]
fn run_view_lists_the_numbering_units_and_the_cables() {
    let mut prj = demo_project();
    let units = openecraft_view::wire_units(&prj, &Analysis::build(&prj));
    let found = run("run_view", Some(&mut prj), json!({ "view": "connections", "inputs": { "text": "" } }), &mut NoFiles).unwrap();
    assert_eq!(found["total"].as_u64(), Some(units.len() as u64), "{found}");
    let first = &found["rows"][0];
    assert_eq!((first["title"].as_str(), first["object"].as_str()), (Some(units[0].title().as_str()), Some(format!("wire:{}", units[0].wires[0].1).as_str())));
    assert_eq!((first["page"].as_str(), first["item"].as_u64()), (Some(prj.pages[units[0].wires[0].0].name.as_str()), Some(units[0].wires[0].1)));
    let cables = run("run_view", Some(&mut prj), json!({ "view": "cables" }), &mut NoFiles).unwrap();
    assert_eq!(cables["rows"].as_array().unwrap().iter().map(|r| r["object"].as_str().unwrap().to_string()).collect::<Vec<_>>(), prj.cables.iter().map(|c| format!("cable:{}", c.tag)).collect::<Vec<_>>());
}

#[test]
fn run_view_lists_the_messages_of_the_check_and_the_comments() {
    let mut prj = demo_project();
    let checked = run("check", Some(&mut prj), json!({}), &mut NoFiles).unwrap();
    let issues = checked["issues"].as_array().unwrap().len();
    assert!(issues > 0);
    let mut rows = Vec::new();
    assert_eq!(walk(&mut prj, "messages", json!([]), &mut rows), issues as u64);
    assert!(rows.iter().all(|r| r["object"].as_str().unwrap().starts_with("issue:") && r["cells"].as_array().unwrap().len() == 4), "{rows:?}");
    let page = prj.pages[0].id;
    let id = openecraft_core::review::add_comment(&mut prj, page, openecraft_core::geom::p(1.0, 1.0), "ann", "2026-12-21", "Check the fuse");
    let comments = run("run_view", Some(&mut prj), json!({ "view": "comments" }), &mut NoFiles).unwrap();
    assert_eq!(comments["rows"][0]["object"].as_str(), Some(format!("comment:{id}").as_str()), "{comments}");
    assert_eq!(comments["rows"][0]["cells"][4].as_str(), Some("Check the fuse"));
}

fn add_texts(page: &str, n: usize) -> Vec<Value> {
    (0..n).map(|i| json!({ "command": "add_text", "args": { "page": page, "x": 20 + (i % 90) * 4, "y": 20 + (i / 90) * 4, "text": format!("T{i}") } })).collect()
}

fn schematic_page(prj: &Project) -> String {
    prj.pages.iter().find(|p| p.kind == PageKind::Schematic).unwrap().name.clone()
}

#[test]
fn a_dry_batch_lists_the_ops_the_real_batch_records() {
    let plugins = Plugins::new(Vec::<String>::new());
    let prj = demo_project();
    let page = schematic_page(&prj);
    let mut steps = add_texts(&page, 2);
    steps.push(json!({ "command": "set_page", "args": { "page": page, "description": "Dry run" } }));
    let batch = plugins.batch(&steps).unwrap();
    let out = preview_batch(&plugins, &prj, &batch, openecraft_core::engine::Origin::Mcp, false).unwrap();
    let (mut real, mut history) = (prj.clone(), openecraft_core::history::History::new(&prj));
    plugins.run_batch(&batch, &mut history, &mut real, openecraft_core::engine::Origin::Mcp, false, false).unwrap();
    let recorded = &history.next_undo().unwrap().ops;
    assert!(!recorded.is_empty());
    assert_eq!(out["ops"], ops_json(recorded), "{out}");
    assert_eq!((out["op_count"].clone(), out["ops_limited"].clone(), out["changes_limited"].clone()), (json!(recorded.len()), json!(false), json!(false)));
}

/// One command that adds 10,000 texts: a batch of 10,000 `add_text` steps takes minutes in a test build.
struct Many;

impl crate::Plugin for Many {
    fn info(&self) -> crate::Info {
        crate::Info { id: "many".into(), name: crate::Text::Borrowed("Many"), version: "1".into(), description: crate::Text::Borrowed("") }
    }
    fn register(&self, reg: &mut crate::Registry) -> Result<(), String> {
        reg.command("add_many_texts", "Adds 10,000 texts", vec![], |prj, _| {
            let at = prj.pages.iter().position(|p| p.kind == PageKind::Schematic).ok_or("no schematic")?;
            for i in 0..10_000 {
                let id = prj.new_id();
                let pos = openecraft_core::geom::p(20.0 + (i % 90) as f32 * 4.0, 20.0 + (i / 90) as f32 * 2.0);
                prj.pages[at].texts.push(openecraft_core::model::TextItem { id, pos, text: format!("T{i}"), size: 3.5, ..Default::default() });
            }
            Ok(Value::Null)
        });
        Ok(())
    }
}

#[test]
fn a_dry_batch_of_ten_thousand_changes_answers_with_counts_only() {
    let mut plugins = Plugins::default();
    plugins.add(&Many, crate::Origin::BuiltIn).unwrap();
    let prj = demo_project();
    let batch = plugins.batch(&[json!({ "command": "add_many_texts" })]).unwrap();
    let out = preview_batch(&plugins, &prj, &batch, openecraft_core::engine::Origin::Mcp, false).unwrap();
    assert_eq!((out["changes"]["added"].clone(), out["changes_limited"].clone()), (json!(10_000), json!(true)), "{}", out["changes"]);
    assert_eq!(out["changes"]["changes"], json!([]));
    let ops = out["op_count"].as_u64().unwrap();
    assert!(ops > 0);
    let listed = out["ops"].as_array().unwrap().len() as u64;
    assert_eq!((listed, out["ops_limited"].clone()), if ops > PREVIEW_LIMIT as u64 { (0, json!(true)) } else { (ops, json!(false)) });
}

/// Each message of a check gives its explanation (roadmap 6.10), and the list of checks gives it too.
#[test]
fn check_messages_give_the_explanation_of_their_check() {
    struct Explained;
    impl crate::Plugin for Explained {
        fn info(&self) -> crate::Info {
            crate::Info { id: "explained".into(), name: crate::Text::Borrowed("Explained"), version: "1".into(), description: crate::Text::Borrowed("") }
        }
        fn register(&self, reg: &mut crate::Registry) -> Result<(), String> {
            reg.check("always", "Always", |_, _| Ok(vec![openecraft_core::issue::Issue::plain(Severity::Warning, "x", None)])).explain("Why and how to fix it.");
            reg.check("unexplained", "Unexplained", |_, _| Ok(vec![openecraft_core::issue::Issue::plain(Severity::Warning, "y", None)]));
            Ok(())
        }
    }
    let mut p = Plugins::default();
    p.add(&Explained, crate::Origin::BuiltIn).unwrap();
    let found = check_run_json(&p, &demo_project(), &CheckRun::default());
    let explanation = |check: &str| found["issues"].as_array().unwrap().iter().find(|i| i["check"] == check).unwrap()["explanation"].clone();
    assert_eq!((explanation("always"), explanation("unexplained")), (json!("Why and how to fix it."), Value::Null));
    let mut prj = demo_project();
    let list = run("list_checks", Some(&mut prj), json!({}), &mut NoFiles).unwrap();
    let pages = list.as_array().unwrap().iter().find(|c| c["name"] == "page_numbers").unwrap().clone();
    assert!(pages["explanation"].as_str().is_some_and(|t| t.contains("same name")), "{pages}");
}

/// Roadmap 4.11: every tool that puts something of the project outside asks for the right to export.
#[test]
fn what_leaves_the_project_needs_the_right_to_export() {
    use openecraft_core::collab::Rights;
    let mut plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut call = |plugins: &Plugins, name: &str, a: Value| {
        let mut files = Memory::default();
        let result = super::run(find(name).unwrap(), plugins, Some(&mut prj), &Args(&args(a)), &mut files);
        (result, files.0.len())
    };
    let page = demo_project().pages[0].name.clone();
    let outside = [("export", json!({ "format": "pdf" })), ("export", json!({ "format": "pdf", "path": "a.pdf" })), ("report", json!({ "kind": "device_list", "path": "a.csv" })), ("preview", json!({ "page": page }))];
    for (name, a) in &outside {
        assert!(call(&plugins, name, a.clone()).0.is_ok(), "{name} {a}");
    }
    plugins.set_rights(Rights { project: None, functions: Some(Default::default()) });
    for (name, a) in outside {
        let (result, written) = call(&plugins, name, a);
        assert_eq!((crate::kind_of(&result.unwrap_err()), written), (crate::ErrorKind::Refused, 0), "{name}");
    }
    assert!(call(&plugins, "report", json!({ "kind": "device_list" })).0.is_ok(), "reading a report is no export");
    assert!(export_content(&plugins, None, &demo_project(), &Args(&args(json!({ "format": "pdf" }))), None).is_err());
}
