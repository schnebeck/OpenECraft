use super::*;
use crate::testing::temp_dir;

#[test]
fn json_parameters_can_be_read_from_a_file() {
    let dir = temp_dir("json-argument");
    let path = dir.join("parameters.json");
    std::fs::write(&path, r#"{"macro":"large portable drawing"}"#).unwrap();
    assert_eq!(read_json_argument(Some(&format!("@{}", path.display()))).unwrap(), Some(r#"{"macro":"large portable drawing"}"#.into()));
    assert_eq!(read_json_argument(Some("{} ")).unwrap(), Some("{} ".into()));
    assert!(read_json_argument(Some("@does-not-exist.json")).is_err());
}

/// Runs the command line in English (the tests do not follow the system language).
fn cli(words: &[&str]) -> Result<String, String> {
    let argv: Vec<String> = ["--lang", "en"].iter().chain(words).map(|s| s.to_string()).collect();
    run(&argv)
}

#[test]
fn version_and_help_of_the_session_words() {
    let v = format!("openecraft-cli {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(cli(&["--version"]).unwrap(), v);
    assert_eq!(cli(&["-V"]).unwrap(), v);
    assert_eq!(cli(&["version"]).unwrap(), v);
    assert!(cli(&["help", "mcp"]).unwrap().starts_with("openecraft-cli mcp"));
    assert!(cli(&["help", "version"]).unwrap().contains("--version"));
    assert!(cli(&["help", "help"]).unwrap().starts_with("Usage:"));
}

#[test]
fn version_after_a_command_with_a_version_parameter_reaches_the_command() {
    let v = format!("openecraft-cli {}\n", env!("CARGO_PKG_VERSION"));
    // vault_download has a parameter `version`: the command runs (and fails, without a
    // vault) instead of the command line answering with its own version
    let out = cli(&["vault_download", "--version", "7", "--path", "out.oec"]);
    assert_ne!(out.as_deref(), Ok(v.as_str()));
    assert!(out.is_err());
    assert_ne!(cli(&["vault_open", "--version", "7"]).as_deref(), Ok(v.as_str()));
    // `--version -h` asks for the help of the command, not for -h as the version id
    assert!(cli(&["vault_download", "--version", "-h"]).unwrap().contains("vault_download"));
    // before the command, and after a command without such a parameter, it is the option
    assert_eq!(cli(&["--version", "vault_download"]).unwrap(), v);
    assert_eq!(cli(&["list_exports", "--version"]).unwrap(), v);
}

#[test]
fn help_lists_the_commands_in_one_column() {
    let help = cli(&["help"]).unwrap();
    let starts: std::collections::BTreeSet<usize> = help
        .lines()
        .filter(|l| l.starts_with("  ") && !l.starts_with("   "))
        .map(|l| {
            let name_end = 2 + l[2..].find(' ').unwrap();
            name_end + l[name_end..].find(|c: char| c != ' ').unwrap()
        })
        .collect();
    assert_eq!(starts.len(), 1, "descriptions start in different columns: {starts:?}");
    assert!(help.lines().any(|l| l.trim_start().starts_with("undo") && l.ends_with("(MCP server only)")));
}

#[test]
fn undo_is_refused_on_the_command_line() {
    let dir = temp_dir("cli-undo");
    let file = dir.join("p.oec").display().to_string();
    cli(&["new_project", "--path", &file]).unwrap();
    let err = cli(&["-p", &file, "undo"]).unwrap_err();
    assert!(err.contains("MCP session only"), "{err}");
    // Its help is still shown.
    assert!(cli(&["undo", "--help"]).unwrap().contains("undo"));
}

#[test]
fn changes_of_an_archive_are_refused_not_lost() {
    let dir = temp_dir("cli-archive");
    let file = dir.join("p.oec").display().to_string();
    let archive = dir.join("p.oecz").display().to_string();
    cli(&["new_project", "--name", "Original", "--path", &file]).unwrap();
    cli(&["-p", &file, "archive_project", "--path", &archive]).unwrap();
    // Reading and exporting work.
    assert!(cli(&["-p", &archive, "list_pages"]).is_ok());
    // A change would not reach the archive: it is an error.
    let err = cli(&["-p", &archive, "set_project_info", "--name", "Changed"]).unwrap_err();
    assert!(err.contains("is an archive"), "{err}");
    let info = cli(&["archive_info", "--path", &archive]).unwrap();
    assert!(info.contains("Original"), "{info}");
    // Saving it as a project file is the way.
    let copy = dir.join("copy.oec").display().to_string();
    cli(&["-p", &archive, "save_project", "--path", &copy]).unwrap();
    assert!(std::path::Path::new(&copy).exists());
}

#[test]
fn numbers_are_printed_without_float_noise() {
    let dir = temp_dir("cli-numbers");
    let file = dir.join("p.oec").display().to_string();
    cli(&["new_project", "--example", "cabinet_lineup", "--path", &file]).unwrap();
    let strips = cli(&["-p", &file, "list_strips"]).unwrap();
    assert!(!strips.contains("99999"), "{strips}");
}

/// A project folder of the demo whose second page got the id of the first in a merge; its manifest.
fn merged_folder(name: &str) -> std::path::PathBuf {
    let dir = temp_dir(name).join("plant");
    openecraft_core::store::layout::ProjectFolder::create(&dir, &openecraft_core::sample::demo_project()).unwrap();
    let mut pages: Vec<_> = std::fs::read_dir(dir.join("pages")).unwrap().flatten().map(|e| e.path()).filter(|p| !p.to_string_lossy().ends_with(".graphics.json")).collect();
    pages.sort();
    let id = |text: &str| text.split(',').next().unwrap().to_string();
    let (first, second) = (std::fs::read_to_string(&pages[0]).unwrap(), std::fs::read_to_string(&pages[1]).unwrap());
    std::fs::write(&pages[1], second.replacen(&id(&second), &id(&first), 1)).unwrap();
    std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| openecraft_core::store::layout::is_manifest(p)).unwrap()
}

#[test]
fn a_command_on_a_merged_folder_reports_the_changed_files_it_writes() {
    let manifest = merged_folder("one-shot-merged");
    let path = manifest.to_str().unwrap();
    let out: serde_json::Value = serde_json::from_str(&cli(&["--project", path, "set_project_info", "--description", "after the merge"]).unwrap()).unwrap();
    assert_eq!(out["changed_files"].as_array().map(Vec::len), Some(1), "{out}");
    assert_eq!(out["data_check"]["passed"], false, "{out}");
    // Written by this app now: the next command reports nothing.
    let next: serde_json::Value = serde_json::from_str(&cli(&["--project", path, "project_info"]).unwrap()).unwrap();
    assert!(next.get("changed_files").is_none(), "{next}");
}

#[test]
fn the_changes_found_on_open_do_not_replace_those_the_command_reports() {
    let found = json!({ "changed_files": ["pages/a.json"], "data_check": { "passed": false } });
    let own = json!({ "path": "p.oecproj", "changed_files": ["pages/b.json"], "data_check": { "passed": true } });
    let mut saved = own.clone();
    add_found_changes(&mut saved, found.clone());
    assert_eq!(saved, own);
    let mut info = json!({ "pages": 3 });
    add_found_changes(&mut info, found);
    assert_eq!(info["changed_files"], json!(["pages/a.json"]));
    let mut text = json!("done");
    add_found_changes(&mut text, json!({}));
    assert_eq!(text, json!("done"));
}

#[test]
fn an_export_that_changed_names_prints_the_file_as_it_is() {
    let answer = json!({ "content": "Motor_1\n", "changed": [{ "from": "Motor 1", "to": "Motor_1" }] });
    assert_eq!(file_content(answer), json!("Motor_1\n"));
    assert!(changed_names(&json!([{ "from": "Motor 1", "to": "Motor_1" }])).ends_with("\nMotor 1 -> Motor_1\n"));
    // Written to a file, or a plain text: the answer stays.
    let written = json!({ "path": "p.sdf", "bytes": 3, "changed": [] });
    assert_eq!(file_content(written.clone()), written);
    assert_eq!(file_content(json!("Motor 1\n")), json!("Motor 1\n"));
}

#[test]
fn a_failing_command_gives_the_kind_of_its_error_and_its_exit_status() {
    let dir = temp_dir("cli-error-kinds");
    let file = dir.join("p.oec").display().to_string();
    cli(&["new_project", "--path", &file]).unwrap();
    let kind = |e: String| openecraft_api::kind_of(&e);
    assert_eq!(kind(cli(&["-p", &file, "rename_device", "--tag", "-NOPE", "--new_tag", "-K99"]).unwrap_err()), openecraft_api::ErrorKind::NotFound);
    assert_eq!(kind(cli(&["no_such_command"]).unwrap_err()), openecraft_api::ErrorKind::NotFound);
    let e = cli(&["-p", &file, "set_page", "--page", "1", "--scale", "0"]).unwrap_err();
    assert_eq!((kind(e.clone()), kind(e).exit_code()), (openecraft_api::ErrorKind::OutOfRange, 14));
    // Any other error keeps the exit status 1.
    let e = cli(&["-p", &file, "undo"]).unwrap_err();
    assert_eq!(kind(e).exit_code(), 1);
}

/// The answer of a `run_script` that a project failed in: the line that counts them and the report.
fn failed_run(e: &str) -> (&str, serde_json::Value) {
    let (summary, report) = e.split_once('\n').unwrap();
    (summary, serde_json::from_str(report).unwrap())
}

fn company(file: &str) -> String {
    let info: serde_json::Value = serde_json::from_str(&cli(&["-p", file, "project_info"]).unwrap()).unwrap();
    info["company"].as_str().unwrap().to_string()
}

#[test]
fn a_script_runs_on_three_projects_past_a_damaged_one_and_exits_non_zero() {
    let dir = temp_dir("cli-run-script");
    let projects = dir.join("projects");
    std::fs::create_dir_all(&projects).unwrap();
    let file = |name: &str| projects.join(name).display().to_string();
    for name in ["a.oec", "c.oec"] {
        cli(&["new_project", "--path", &file(name)]).unwrap();
    }
    // Sorted between the two others, so that what comes after it shows whether the run went on.
    std::fs::write(projects.join("b.oec"), "no project").unwrap();
    let folder = projects.display().to_string();
    let logs = dir.join("logs");
    let steps = r#"[{"command": "set_project_info", "args": {"company": "ACME {project}"}}, {"command": "project_info"}]"#;
    let e = cli(&["run_script", "--folder", &folder, "--steps", steps, "--on_error", "continue", "--output", &logs.display().to_string()]).unwrap_err();
    // Exit status 1, also when an error of a project has a code of its own.
    assert_eq!(openecraft_api::kind_of(&e).exit_code(), 1);
    let (summary, report) = failed_run(&e);
    assert_eq!(summary, "1 of 3 projects failed");
    let results = report["results"].as_array().unwrap();
    assert_eq!(results.iter().map(|r| r["ok"].as_bool()).collect::<Vec<_>>(), [Some(true), Some(false), Some(true)]);
    assert!(results[1]["step"].is_null(), "the damaged project did not open: {}", results[1]);
    assert_eq!(results[1]["code"], "failed");
    assert_eq!(results[2]["results"][1]["company"], "ACME c");
    assert_eq!((company(&file("a.oec")), company(&file("c.oec"))), ("ACME a".into(), "ACME c".into()));
    let log = std::fs::read_to_string(logs.join("b.oec.log")).unwrap();
    assert!(log.starts_with("open ") && log.contains("failed (failed)"), "{log}");
    assert!(std::fs::read_to_string(logs.join("c.oec.log")).unwrap().contains("set_project_info: ok\nproject_info: ok\nwritten"));

    // Without on_error continue the run stops at the damaged project: the one after it is skipped and stays.
    let steps = r#"[{"command": "set_project_info", "args": {"company": "Stopped"}}]"#;
    let e = cli(&["run_script", "--folder", &folder, "--steps", steps]).unwrap_err();
    let (summary, report) = failed_run(&e);
    assert_eq!(summary, "1 of 3 projects failed");
    assert_eq!(report["results"][2]["skipped"], true);
    let e = cli(&["run_script", "--folder", &folder, "--steps", steps, "--output", &logs.display().to_string()]).unwrap_err();
    assert!(failed_run(&e).1["results"][2]["log"][0].as_str().unwrap().starts_with("skipped: the run stopped at "));
    // The log of the run before does not stay as if the project had run again.
    assert!(std::fs::read_to_string(logs.join("c.oec.log")).unwrap().starts_with("skipped"));
    assert_eq!((company(&file("a.oec")), company(&file("c.oec"))), ("Stopped".into(), "ACME c".into()));
}

#[test]
fn a_script_file_runs_and_a_failing_step_writes_nothing() {
    let dir = temp_dir("cli-run-script-file");
    let (a, b) = (dir.join("a.oec").display().to_string(), dir.join("b.oec").display().to_string());
    for f in [&a, &b] {
        cli(&["new_project", "--path", f]).unwrap();
    }
    let script = dir.join("script.json");
    std::fs::write(&script, r#"{"steps": [{"command": "set_project_info", "args": {"creator": "NS"}}]}"#).unwrap();
    let files = format!("{a};{b}");
    let out: serde_json::Value = serde_json::from_str(&cli(&["run_script", "--files", &files, "--script", &script.display().to_string()]).unwrap()).unwrap();
    assert_eq!((out["projects"].as_u64(), out["failed"].as_u64()), (Some(2), Some(0)));
    assert!(out["results"].as_array().unwrap().iter().all(|r| r["ok"] == true && r["log"][2] == "written"));
    // A step that fails leaves the project as it was, though a step before it changed it; the error names the step.
    let steps = r#"[{"command": "set_project_info", "args": {"company": "Half"}}, {"command": "rename_device", "args": {"tag": "-NOPE", "new_tag": "-K1"}}]"#;
    let e = cli(&["run_script", "--files", &a, "--steps", steps]).unwrap_err();
    let (_, report) = failed_run(&e);
    assert_eq!((report["results"][0]["step"].as_u64(), report["results"][0]["code"].as_str()), (Some(1), Some("not_found")));
    assert_eq!(company(&a), "");
    // Steps are checked before any project is opened.
    let e = cli(&["run_script", "--files", &a, "--steps", r#"[{"command": "no_such_command"}]"#]).unwrap_err();
    assert_eq!(openecraft_api::kind_of(&e), openecraft_api::ErrorKind::NotFound);
    assert!(cli(&["run_script", "--files", &a, "--steps", r#"[{"command": "run_script"}]"#]).is_err());
    assert!(cli(&["run_script", "--files", &a]).is_err());
    assert!(cli(&["run_script", "--steps", r#"[{"command": "project_info"}]"#]).is_err());
}

/// The files of a folder with their content, without those of `.cache`.
fn files_of(dir: &std::path::Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let path = e.path();
        if path.is_dir() {
            if e.file_name() != ".cache" {
                out.extend(files_of(&path));
            }
        } else {
            out.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
    out
}

#[test]
fn a_dry_run_writes_no_project_folder_and_refuses_to_save() {
    let manifest = merged_folder("cli-run-script-dry-folder");
    let folder = manifest.parent().unwrap().to_path_buf();
    let before = files_of(&folder);
    let steps = r#"[{"command": "set_project_info", "args": {"company": "Dry"}}, {"command": "project_info"}]"#;
    let out: serde_json::Value = serde_json::from_str(&cli(&["run_script", "--files", &manifest.display().to_string(), "--steps", steps, "--dry_run"]).unwrap()).unwrap();
    assert_eq!(out["results"][0]["results"][1]["company"], "Dry", "{out}");
    assert!(out["results"][0]["changes"]["changes"].as_array().unwrap().iter().any(|c| c["object"] == "Settings" && c["name"] == "Project properties"), "the dry run lists its changes: {out}");
    assert!(files_of(&folder) == before, "a dry run changed the files of the project folder");
    let save = r#"[{"command": "save_project", "args": {"path": "x.oec"}}]"#;
    assert!(cli(&["run_script", "--files", &manifest.display().to_string(), "--steps", save, "--dry_run"]).is_err());
}

#[test]
fn a_failing_step_leaves_a_project_folder_unwritten() {
    let dir = temp_dir("cli-run-script-folder-failing").join("plant");
    openecraft_core::store::layout::ProjectFolder::create(&dir, &openecraft_core::sample::demo_project()).unwrap();
    let manifest = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| openecraft_core::store::layout::is_manifest(p)).unwrap();
    let file = manifest.display().to_string();
    let before = files_of(&dir);
    // The first step changes the project, the second fails: nothing of the first is in the folder.
    let steps = r#"[{"command": "set_project_info", "args": {"company": "Half"}}, {"command": "rename_device", "args": {"tag": "-NOPE", "new_tag": "-K1"}}]"#;
    let e = cli(&["run_script", "--files", &file, "--steps", steps]).unwrap_err();
    assert_eq!(failed_run(&e).1["results"][0]["step"].as_u64(), Some(1));
    assert!(files_of(&dir) == before, "a failing step left a change in the project folder");
    assert_ne!(company(&file), "Half");
    // Steps that all pass write the folder.
    let steps = r#"[{"command": "set_project_info", "args": {"company": "Whole"}}, {"command": "project_info"}]"#;
    let out: serde_json::Value = serde_json::from_str(&cli(&["run_script", "--files", &file, "--steps", steps]).unwrap()).unwrap();
    assert_eq!(out["failed"], 0, "{out}");
    assert_eq!(company(&file), "Whole");
}

#[test]
fn a_folder_run_leaves_out_kept_originals_hidden_folders_and_archives() {
    let dir = temp_dir("cli-run-script-folder");
    let projects = dir.join("projects");
    for sub in ["A", "B", "plan.format3.bak", ".git"] {
        std::fs::create_dir_all(projects.join(sub)).unwrap();
        cli(&["new_project", "--path", &projects.join(sub).join("plan.oec").display().to_string()]).unwrap();
    }
    cli(&["-p", &projects.join("A").join("plan.oec").display().to_string(), "archive_project", "--path", &projects.join("plan.oecz").display().to_string()]).unwrap();
    let logs = dir.join("logs");
    let steps = r#"[{"command": "set_project_info", "args": {"description": "{project}"}}]"#;
    let out: serde_json::Value = serde_json::from_str(&cli(&["run_script", "--folder", &projects.display().to_string(), "--steps", steps, "--output", &logs.display().to_string()]).unwrap()).unwrap();
    let files: Vec<&str> = out["results"].as_array().unwrap().iter().map(|r| r["file"].as_str().unwrap()).collect();
    assert_eq!(files.len(), 2, "{files:?}");
    assert!(files.iter().all(|f| !f.contains(".bak") && !f.contains(".git") && !f.ends_with(".oecz")), "{files:?}");
    // Projects of the same name keep their own logs, and the run says that {project} is the same for them.
    assert!(logs.join("A").join("plan.oec.log").exists() && logs.join("B").join("plan.oec.log").exists());
    assert!(out["warning"].as_str().unwrap().contains("plan"), "{out}");
}

#[test]
fn a_script_with_a_byte_order_mark_runs_and_a_failed_write_names_the_step() {
    let dir = temp_dir("cli-run-script-bom");
    let a = dir.join("a.oec").display().to_string();
    cli(&["new_project", "--path", &a]).unwrap();
    let script = dir.join("script.json");
    std::fs::write(&script, "\u{feff}[{\"command\": \"project_info\"}]").unwrap();
    let out: serde_json::Value = serde_json::from_str(&cli(&["run_script", "--files", &a, "--script", &script.display().to_string()]).unwrap()).unwrap();
    assert_eq!(out["failed"], 0, "{out}");
    // An archive stays unchanged: the change of a step is not written, and the step is the write.
    let archive = dir.join("a.oecz").display().to_string();
    cli(&["-p", &a, "archive_project", "--path", &archive]).unwrap();
    let steps = r#"[{"command": "set_project_info", "args": {"company": "ACME"}}]"#;
    let e = cli(&["run_script", "--files", &archive, "--steps", steps]).unwrap_err();
    let (_, report) = failed_run(&e);
    assert_eq!(report["results"][0]["step"], "write", "{report}");
    assert!(report["results"][0]["log"].as_array().unwrap().last().unwrap().as_str().unwrap().starts_with("write: failed"));
}

/// Roadmap 4.11: `--as-role` runs the commands with the rights of a role; a viewer reads but changes nothing.
#[test]
fn as_role_limits_the_commands_to_the_rights_of_the_role() {
    assert!(cli(&["--as-role", "nobody", "list_pages"]).unwrap_err().contains("nobody"));
    let inv = crate::args::parse(&["--as-role".to_string(), "viewer".to_string(), "list_pages".to_string()]).unwrap();
    assert_eq!(inv.options.role.as_deref(), Some("viewer"));
    let mut s = crate::testing::session();
    crate::testing::run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    s.set_role(openecraft_core::collab::ProjectRole::Viewer);
    assert!(crate::testing::run(&mut s, "list_pages", json!({})).is_ok());
    let refused = crate::testing::run(&mut s, "add_page", json!({ "name": "9" })).unwrap_err();
    assert_eq!(openecraft_api::kind_of(&refused), openecraft_api::ErrorKind::Refused, "{refused}");
}
