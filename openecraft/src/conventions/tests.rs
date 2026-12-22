use super::*;
use std::path::Path;

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(rust_files(&path));
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    out
}

/// The split project folder is reached through `store` (`ProjectStore`, `store::split_folder`):
/// only `store` itself and `storage` name the folder module, so storage logic outside fails here.
#[test]
fn the_storage_folder_module_is_named_only_inside_store() {
    let (module, needle) = ("folder", format!("{}::{}", "storage", "folder"));
    let mut found = Vec::new();
    for file in all_rust_files() {
        let text = std::fs::read_to_string(&file).unwrap();
        let inside = file.strip_prefix(core_src()).is_ok_and(|p| p.starts_with("storage") || p.starts_with("store") || p == Path::new("store.rs"));
        let names_it = text.lines().any(|l| !l.trim_start().starts_with("//") && (l.contains(&needle) || (l.contains("storage::{") && l.contains(module))));
        if !inside && names_it {
            found.push(file.display().to_string());
        }
    }
    assert!(found.is_empty(), "use store::split_folder instead of the storage folder module in:\n{}", found.join("\n"));
}

/// Files that still call the folder functions through the `store::split_folder` facade:
/// `is_index` and `place` (paths) and `Tracked` / `save_tracked` / `open_tracked` (a save that
/// compares with the files read). A project folder (`.oecproj`) goes through `ProjectFolderStore`;
/// only the split `.oecp` format keeps these callers until it is retired (roadmap 3.2 PR 5), because
/// `FolderStore` counts no foreign changes yet. This list may only shrink.
const SPLIT_FOLDER_CALLERS: &[&str] = &[
    // split `.oecp` save and open with `Tracked` foreign tracking; also `place` for a new manifest
    "cli/src/session.rs",
    // split `.oecp` save and open with `Tracked` foreign tracking (the editor-neutral session)
    "crates/openecraft-session/src/session.rs",
    // tests of the split `.oecp` foreign tracking of the session
    "crates/openecraft-session/src/session/tests.rs",
    // split `.oecp` open through `open_tracked` (foreign tracking)
    "openecraft/src/app.rs",
    // opens a split `.oecp` through `open_tracked`; `place` for the manifest of a new project folder
    "openecraft/src/app/files.rs",
    // split `.oecp` save through `save_tracked`
    "crates/openecraft-panes/src/io.rs",
    // the project server stores shared projects in the split format
    "project-server/src/store.rs",
];

#[test]
fn the_split_folder_facade_is_used_only_by_the_pinned_callers() {
    let needle = format!("{}{}", "split", "_folder");
    let mut found = Vec::new();
    for file in all_rust_files() {
        let name = display(&file);
        if name.starts_with("crates/openecraft-core/src/store") || name == "openecraft/src/conventions/tests.rs" || SPLIT_FOLDER_CALLERS.contains(&name.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        if text.lines().any(|l| !l.trim_start().starts_with("//") && l.contains(&needle)) {
            found.push(name);
        }
    }
    assert_pins_in_use(SPLIT_FOLDER_CALLERS, |text| text.lines().any(|l| !l.trim_start().starts_with("//") && l.contains(&needle)));
    assert!(found.is_empty(), "load and save through ProjectStore (FolderStore) instead of store::split_folder in:
{}", found.join("
"));
}

/// Plan 2.20 PR 4: the number of a connection is on its definition points. `Wire::number` and
/// `Wire::number_fixed` are deprecated, so a new write warns (and clippy fails); only these files
/// may allow it: the load migration of older files and the wire fallback of the read funnel.
/// This list may only shrink.
const LEGACY_WIRE_NUMBER: &[&str] = &[
    // the load migration (`Project::normalize`) and the clear of the wires of a pasted clip
    "crates/openecraft-model/src/model.rs",
    // the number a wire of a project not normalized gives (`wirenum::wire_number`, `fixed_in`, `numbers_in`)
    "crates/openecraft-design/src/wirenum.rs",
];

#[test]
fn wire_numbers_are_written_only_by_the_load_migration() {
    let mut found = Vec::new();
    for file in all_rust_files().into_iter().filter(|f| !is_test_file(f)) {
        let name = display(&file);
        if LEGACY_WIRE_NUMBER.contains(&name.as_str()) {
            continue;
        }
        if allows_deprecated(&std::fs::read_to_string(&file).unwrap()) {
            found.push(name);
        }
    }
    assert_pins_in_use(LEGACY_WIRE_NUMBER, allows_deprecated);
    let model = std::fs::read_to_string(root().join(LEGACY_WIRE_NUMBER[0])).unwrap().replace("\r\n", "\n");
    for field in ["pub number: String,", "pub number_fixed: bool,"] {
        let held = model.split("pub struct Wire {").nth(1).and_then(|w| w.split(field).next()).is_some_and(|before| before.trim_end().lines().last().is_some_and(|l| l.trim_start().starts_with("#[deprecated")));
        assert!(held, "Wire::{field} stays deprecated");
    }
    assert!(found.is_empty(), "write the number of a connection on its definition points (`connection::set_number`), not on its wires, in:\n{}", found.join("\n"));
}

/// Files that still read and write a project folder through `ProjectFolder` itself (load,
/// save, commit, archive, import) instead of the `ProjectStore` trait (`ProjectFolderStore`,
/// roadmap 3.2). New code goes through the trait; this list may only shrink.
/// What is left is the archive (`.oecz`) of a folder: it packs the `models/` and `library/`
/// files of the folder itself, which are no part of a store's project.
const PROJECT_FOLDER_CALLERS: &[&str] = &["cli/src/tools/management.rs", "openecraft/src/app/projects_ui.rs"];

#[test]
fn project_folders_are_reached_through_the_store_by_new_code() {
    let mut found = Vec::new();
    for file in all_rust_files() {
        let name = display(&file);
        if name.starts_with("crates/openecraft-core/src/store") || name == "openecraft/src/conventions/tests.rs" || is_test_file(&file) || PROJECT_FOLDER_CALLERS.contains(&name.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        if names_project_folder(&text) {
            found.push(name);
        }
    }
    assert!(found.is_empty(), "use ProjectStore (ProjectFolderStore) instead of ProjectFolder in:\n{}", found.join("\n"));
    assert_pins_in_use(PROJECT_FOLDER_CALLERS, names_project_folder);
}

fn names_project_folder(text: &str) -> bool {
    let names_it = |l: &str| l.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "ProjectFolder");
    text.lines().any(|l| !l.trim_start().starts_with("//") && names_it(l))
}

/// The modules of the project store read and write files through the file system layer
/// (`fsys`, roadmap 3.30), so that every store runs on every implementation of it (the
/// desktop, memory, later the browser's private file system and the phone apps).
const STORE_MODULES: &[&str] = &[
    "crates/openecraft-core/src/archive.rs",
    "crates/openecraft-core/src/store.rs",
    "crates/openecraft-core/src/store/",
    "crates/openecraft-core/src/storage/folder.rs",
    "crates/openecraft-core/src/storage/stamps.rs",
    "crates/openecraft-core/src/working_copy.rs",
    // The session opens, saves and journals a project folder on the file system it is given
    // (the browser's mirror; roadmap 3.30 slice 3).
    "crates/openecraft-session/src/session.rs",
    "crates/openecraft-session/src/copies.rs",
];

/// The file calls of the standard library a store module must not make: `std::fs` (named
/// in a path or imported), and the methods of `Path` that ask the file system.
fn file_calls(text: &str) -> Vec<String> {
    const CALLS: &[&str] = &[
        "File::",
        "OpenOptions",
        ".is_file()",
        ".is_dir()",
        ".exists()",
        ".try_exists(",
        ".metadata()",
        ".symlink_metadata()",
        ".read_dir()",
        ".read_link()",
        ".canonicalize()",
        "Path::exists",
        "Path::is_file",
        "Path::is_dir",
    ];
    let mut found = Vec::new();
    for line in text.lines() {
        let code = line.split("//").next().unwrap_or_default();
        // `fs::` of `std`, not `fsys::` or a field `self.fs`.
        let std_fs = code.match_indices("fs::").any(|(at, _)| code[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric() && c != '_' && c != '.'));
        let imports_fs = code.trim_start().trim_start_matches("pub ").starts_with("use std::") && code.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "fs");
        let calls = CALLS.iter().copied().filter(|c| code.contains(c));
        found.extend(std_fs.then_some("fs::").into_iter().chain(imports_fs.then_some("use std::fs")).chain(calls).map(|c| format!("{c} in `{}`", line.trim())));
    }
    found
}

#[test]
fn store_modules_call_files_only_through_the_file_system_layer() {
    let mut found = Vec::new();
    for file in all_rust_files() {
        let name = display(&file);
        if is_test_file(&file) || !STORE_MODULES.iter().any(|m| if m.ends_with('/') { name.starts_with(m) } else { name == *m }) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        found.extend(file_calls(&text).into_iter().map(|c| format!("{name}: {c}")));
    }
    assert!(found.is_empty(), "call files through `fs: &dyn FileSystem` (openecraft_core::fsys) instead:\n{}", found.join("\n"));
}

/// Functions of store modules that may read the clock of std: the writer thread of the
/// operation journal (its batching and flush timers), which runs only where there are
/// threads (not in the browser, where the journal writes inline). The rest of the file is
/// checked, its imports too.
const STD_CLOCK_CALLERS: &[(&str, &str)] = &[("crates/openecraft-core/src/store/journal.rs", "fn run(")];

/// Modules outside the store that it calls and that must not read the clock of std either:
/// the record of the computer the working copy keeps (its temporary file).
const CLOCK_MODULES: &[&str] = &["crates/openecraft-model/src/working_copy.rs"];

/// The calls of std that panic in the browser (`wasm32-unknown-unknown`: no clock, no
/// process) and that a store module must not make: the time comes from the file system
/// (`FileSystem::now`, the page's clock on the browser's mirror), a number of its own
/// from `FileSystem::nonce` (roadmap 3.30 slice 3). Besides the calls: the time since
/// (`elapsed`), std's monotonic clock (`Instant`, whose only source is the clock) and a
/// clock imported under another name.
fn std_clock_calls(text: &str) -> Vec<String> {
    const CALLS: &[&str] = &["SystemTime::now", "process::id", ".elapsed("];
    let words = |code: &str| code.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "Instant");
    let alias = |code: &str| code.trim_start().starts_with("use ") && code.contains(" as ") && (code.contains("SystemTime") || code.contains("time::"));
    text.lines()
        .filter_map(|line| {
            let code = line.split("//").next().unwrap_or_default();
            let call = CALLS.iter().find(|c| code.contains(*c)).copied().or_else(|| words(code).then_some("Instant")).or_else(|| alias(code).then_some("an alias of std's clock"));
            call.map(|c| format!("{c} in `{}`", line.trim()))
        })
        .collect()
}

/// `text` without the function that starts with `function` (to the next `}` at the start of
/// a line) and without the imports, which only that function may need.
fn outside_function(text: &str, function: &str) -> String {
    let mut inside = false;
    let mut kept = String::new();
    for line in text.lines() {
        if line.starts_with(function) {
            inside = true;
        }
        let import = line.starts_with("use ") && !line.contains(" as ");
        if !inside && !import {
            kept.push_str(line);
            kept.push('\n');
        }
        if inside && line.starts_with('}') {
            inside = false;
        }
    }
    kept
}

#[test]
fn store_modules_read_no_clock_or_process_of_std() {
    let mut found = Vec::new();
    for file in all_rust_files() {
        let name = display(&file);
        let in_store = STORE_MODULES.iter().any(|m| if m.ends_with('/') { name.starts_with(m) } else { name == *m });
        if is_test_file(&file) || !(in_store || CLOCK_MODULES.contains(&name.as_str())) {
            continue;
        }
        let mut text = std::fs::read_to_string(&file).unwrap();
        if let Some((_, function)) = STD_CLOCK_CALLERS.iter().find(|(pinned, _)| *pinned == name) {
            text = outside_function(&text, function);
        }
        found.extend(std_clock_calls(&text).into_iter().map(|c| format!("{name}: {c}")));
    }
    for (pinned, function) in STD_CLOCK_CALLERS {
        let text = std::fs::read_to_string(root().join(pinned)).unwrap();
        let body: String = text.lines().skip_while(|l| !l.starts_with(function)).take_while(|l| !l.starts_with('}')).collect::<Vec<_>>().join("\n");
        assert!(!std_clock_calls(&body).is_empty(), "remove {pinned} `{function}` from STD_CLOCK_CALLERS, it no longer reads the clock");
    }
    for module in CLOCK_MODULES {
        assert!(root().join(module).is_file(), "{module} moved: update CLOCK_MODULES");
    }
    assert!(found.is_empty(), "they panic in the browser: take the time from `fs.now()` and a number from `fs.nonce()` instead:\n{}", found.join("\n"));
}

#[test]
fn the_clock_guard_finds_the_calls_of_std() {
    assert_eq!(std_clock_calls("let t = std::time::SystemTime::now();").len(), 1);
    assert_eq!(std_clock_calls("let t = Instant::now();\nlet p = std::process::id();").len(), 2);
    assert!(std_clock_calls("let t = fs.now(); // not SystemTime::now").is_empty());
    // The other ways to the clock: the time since, the type of std's monotonic clock, an alias.
    assert_eq!(std_clock_calls("let age = UNIX_EPOCH.elapsed();\nlet d = t.elapsed();").len(), 2);
    assert_eq!(std_clock_calls("fn wait(until: Option<Instant>) {}").len(), 1);
    assert_eq!(std_clock_calls("use std::time::SystemTime as Clock;").len(), 1);
    assert!(std_clock_calls("let t: SystemTime = fs.now(); // an Instantly kept time").is_empty());
    // A pinned function is let through, not the rest of its file.
    let journal = "use std::time::{Duration, Instant};\nfn inline() {\n    let t = Instant::now();\n}\nfn run(w: Writer) {\n    let t = Instant::now();\n}\n";
    assert_eq!(std_clock_calls(&outside_function(journal, "fn run(")).len(), 1, "the inline path");
    assert!(std_clock_calls(&outside_function("use std::time::Instant;\nfn run() {\n    Instant::now();\n}\n", "fn run(")).is_empty());
}

#[test]
fn the_file_call_guard_finds_std_and_path_calls() {
    assert_eq!(file_calls("let b = std::fs::read(&p)?;").len(), 1);
    assert_eq!(file_calls("if path.is_file() {").len(), 1);
    for call in [
        "use std::{fs, io};",
        "use std::fs;",
        "    fs::remove_file(p)?;",
        "(fs::rename(a, b), fs::create_dir_all(d), fs::copy(a, b))",
        "let m = p.symlink_metadata()?;",
        "let to = p.read_link()?;",
        "if Path::exists(&p) {",
        "paths.filter(|p| Path::is_dir(p))",
        "let x = 1;\nstd::fs::write(p, b)?; // the disk",
    ] {
        assert!(!file_calls(call).is_empty(), "{call}");
    }
    assert!(file_calls("fs.read(&p)?; fs.is_file(&p); fsys::native(); self.fs.write(&p, b); crate::fsys::Native; my_fs::x();").is_empty(), "calls through the layer pass");
    assert!(file_calls("use std::path::{Path, PathBuf};").is_empty());
    assert!(file_calls("    // std::fs::read").is_empty(), "comments pass");
    assert!(file_calls("let n = 1; // std::fs::read").is_empty(), "comments at the end pass");
}

/// Whether `text` allows or expects the lint `deprecated` (`allow(deprecated)`,
/// `expect(unused, deprecated)`, …).
fn allows_deprecated(text: &str) -> bool {
    ["allow(", "expect("].iter().any(|open| {
        text.match_indices(open).any(|(i, _)| {
            let inner = &text[i + open.len()..];
            inner[..inner.find(')').unwrap_or(inner.len())].split(',').any(|lint| lint.trim() == "deprecated")
        })
    })
}

#[test]
fn every_way_to_allow_deprecated_is_found() {
    let lint = "deprecated";
    for text in [format!("#[allow({lint})]"), format!("#[expect({lint})]"), format!("#![allow({lint}, unused)]"), format!("#[allow(unused,\n {lint})]")] {
        assert!(allows_deprecated(&text), "{text}");
    }
    assert!(!allows_deprecated(&format!("#[{lint}] #[allow(unused)] allow(not_{lint})")));
}

/// A pinned file that no longer uses the pinned API has to leave its list: the lists only shrink.
fn assert_pins_in_use(pins: &[&str], uses: impl Fn(&str) -> bool) {
    let stale: Vec<_> = pins.iter().filter(|name| !uses(&std::fs::read_to_string(root().join(name)).unwrap())).collect();
    assert!(stale.is_empty(), "remove from the pinned list, they no longer use the API: {stale:?}");
}

fn all_rust_files() -> Vec<PathBuf> {
    source_dirs().iter().flat_map(|d| rust_files(d)).collect()
}

fn display(path: &Path) -> String {
    path.strip_prefix(root()).unwrap_or(path).display().to_string().replace('\\', "/")
}

fn is_test_file(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()) == Some("tests.rs")
}

/// Unit tests live in `<crate>/src/<module>/tests.rs`, never inline in the module file.
#[test]
fn unit_tests_are_in_separate_files() {
    let mut violations = Vec::new();
    for path in all_rust_files().into_iter().filter(|p| !is_test_file(p)) {
        let text = std::fs::read_to_string(&path).unwrap();
        let name = display(&path);
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let t = line.trim();
            if t.starts_with("//") {
                continue;
            }
            if t.starts_with("#[test]") || t.starts_with("mod tests {") || t.starts_with("mod tests{") {
                violations.push(format!("{name}:{}: inline test code – move it to {}", i + 1, tests_path(&name)));
            }
            if t == "mod tests;" && (i == 0 || lines[i - 1].trim() != "#[cfg(test)]") {
                violations.push(format!("{name}:{}: `mod tests;` must be preceded by `#[cfg(test)]`", i + 1));
            }
        }
    }
    assert!(violations.is_empty(), "test layout violations (see AGENTS.md):\n{}", violations.join("\n"));
}

/// Every `tests.rs` belongs to a module file next to its directory (`foo.rs` + `foo/tests.rs`).
#[test]
fn test_files_belong_to_a_module() {
    let mut orphans = Vec::new();
    for path in all_rust_files().into_iter().filter(|p| is_test_file(p)) {
        let dir = path.parent().unwrap();
        let module_file = dir.with_extension("rs");
        let declared = std::fs::read_to_string(&module_file)
            .map(|t| t.lines().any(|l| l.trim() == "mod tests;"))
            .unwrap_or(false);
        if !declared {
            orphans.push(format!(
                "{} is not declared via `#[cfg(test)] mod tests;` in {}",
                display(&path),
                display(&module_file)
            ));
        }
    }
    assert!(orphans.is_empty(), "{}", orphans.join("\n"));
}

fn tests_path(module_file: &str) -> String {
    format!("{}/tests.rs", module_file.trim_end_matches(".rs"))
}

#[test]
fn all_workspace_crates_are_checked() {
    let dirs = source_dirs();
    for member in ["openecraft/src", "crates/openecraft-parts/src", "crates/openecraft-ui/src", "parts-server/src", "parts-manager/src"] {
        assert!(dirs.iter().any(|d| d.ends_with(member)), "{member} missing in {dirs:?}");
    }
}

/// UI crates (the others have no user-visible texts of their own).
fn ui_source_files() -> Vec<PathBuf> {
    ["openecraft/src", "crates/openecraft-shell/src", "crates/openecraft-canvas/src", "crates/openecraft-ui/src", "parts-manager/src", "website/src"]
        .iter()
        .flat_map(|d| rust_files(&root().join(d)))
        .filter(|p| !is_test_file(p))
        .collect()
}

/// Texts shown to the user go through `tr` / `tr_fmt!` (see AGENTS.md, languages): a
/// widget call with a plain string literal is an untranslated text.
#[test]
fn ui_texts_are_translated() {
    let calls = [
        ".button(\"", ".small_button(\"", ".label(\"", ".heading(\"", ".weak(\"", ".strong(\"", ".link(\"", ".menu_button(\"",
        ".collapsing(\"", ".on_hover_text(\"", ".hint_text(\"", ".selectable_label(", ".selected_text(\"", ".hyperlink_to(\"",
        "Button::new(\"", "RichText::new(\"", "Window::new(\"",
    ];
    let mut violations = Vec::new();
    for path in ui_source_files() {
        let text = std::fs::read_to_string(&path).unwrap();
        for (i, line) in text.lines().enumerate() {
            let t = line.trim();
            if t.starts_with("//") {
                continue;
            }
            for call in calls {
                let mut rest = t;
                while let Some(at) = rest.find(call) {
                    let after = &rest[at + call.len()..];
                    rest = after;
                    if !call.ends_with('"') {
                        continue;
                    }
                    let literal: String = after.chars().take_while(|c| *c != '"').collect();
                    let letters = literal.chars().filter(|c| c.is_alphabetic()).count();
                    if letters >= 3 {
                        violations.push(format!("{}:{}: {t}", display(&path), i + 1));
                    }
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "texts shown in the UI must be translated: wrap them in `tr(\"…\")` / `tr_fmt!(…)` and add them to crates/openecraft-i18n/src/catalog/<area>/required.tsv (English, German, French, Spanish; `cargo run -p openecraft-i18n --example tidy` places and sorts them):\n{}",
        violations.join("\n")
    );
}

/// A `DragValue` with a range clamps the value it shows into the range by default, also
/// when nobody edits it: a stored value outside the range (an imported form, a value set
/// by the command line) is changed by looking at it (#365). Every ranged one says how it
/// treats existing values: `clamp_existing_to_range(false)` for data, `(true)` only for
/// UI state that must stay in the range (e.g. an index).
#[test]
fn drag_values_keep_the_values_they_show() {
    let mut violations = Vec::new();
    for path in all_rust_files().into_iter().filter(|p| !is_test_file(p)) {
        let text = std::fs::read_to_string(&path).unwrap();
        for (line, methods) in drag_value_chains(&text) {
            if methods.iter().any(|m| m == "range") && !methods.iter().any(|m| m == "clamp_existing_to_range") {
                violations.push(format!("{}:{line}", display(&path)));
            }
        }
    }
    assert!(violations.is_empty(), "a DragValue with a range changes the value it shows: add `.clamp_existing_to_range(false)`:\n{}", violations.join("\n"));
}

#[test]
fn drag_value_chains_are_read_across_lines() {
    let text = "let a = ui.add(egui::DragValue::new(&mut v.x).speed(0.5));\n\
        // ui.add(egui::DragValue::new(&mut old).range(0..=1));\n\
        ui.add(egui::DragValue::new(&mut f(\"(\", ')'))\n    .range(lo..=hi.min(9))\n    // the unit\n    .suffix(\" mm)\"))\n\
        .on_hover_text(tr(\"x\"));\n";
    let chains = drag_value_chains(text);
    assert_eq!(chains, vec![(1, vec!["speed".to_string()]), (3, vec!["range".to_string(), "suffix".to_string()])]);
}

/// Dependency rules inside `openecraft-core` (see `docs/architecture.md`): a module may
/// refer only to the modules listed for it, which pins the current graph so that no new
/// edge appears unnoticed. Remove an entry from a list when you take a dependency away;
/// add one only with a reason. The layers are the target order; entries that point
/// upwards are the known exceptions.
const CORE_RULES: &[(&str, &[&str])] = &[
    // 1 foundations: the modules of `openecraft-base` (see `base_modules`), which cannot
    // refer to core at all; the compiler enforces that
    // 2 symbols
    // the shipped symbols are read as the symbol files of a project (`symlib::to_def`, roadmap 3.32)
    ("symbols", &["geom", "symlib"]),
    ("symlib", &["geom", "model", "symbols", "text"]),
    // 3 the project file format (data only)
    ("model", &["geom", "graphics", "objectid", "phases", "placements", "properties", "sort_key", "structure", "symbols", "symlib", "units", "uuid"]),
    // 4 evaluation of the model
    ("index", &["changes", "frame", "geom", "model", "properties", "references", "sections", "structure", "symbols", "symlib"]),
    ("netlist", &["changes", "device_boxes", "geom", "harness", "issue", "model", "panel", "potentials", "strips", "symbols", "symlib", "wirenum"]),
    ("structure", &["geom", "model", "ops", "sections", "sort_key"]),
    ("sections", &["model"]),
    ("placements", &["engine", "model", "representation", "symbols"]),
    ("points", &["model", "symbols", "symlib"]),
    ("representation", &["model", "settings", "symbols"]),
    ("placement_ops", &["device_boxes", "geom", "model", "ops", "panel", "placements", "properties", "representation", "routing", "symbols"]),
    ("engine", &["geom", "model", "objectid"]),
    ("page_tree", &["model", "sections", "structure"]),
    ("allocation", &["frame", "geom", "model"]),
    ("frame", &["geom", "model"]),
    ("draw", &["geom", "model", "symbols", "text", "text_height"]),
    ("dxf_header", &[]),
    ("text", &["frame", "geom", "model", "symbols", "text_height"]),
    ("numbering", &["allocation", "frame", "index", "model", "ops", "sections", "structure"]),
    ("arrange", &["geom", "model", "ops", "routing", "symlib"]),
    ("search", &["model", "properties", "schema", "symbols"]),
    ("unplaced", &["model", "parts", "plc", "plc_hw", "symbols"]),
    ("mounting", &["model"]),
    ("wirenum", &["frame", "model", "netlist"]),
    ("changes", &["engine", "model"]),
    ("history", &["changes", "model", "engine"]),
    ("translation", &["model"]),
    ("options", &["model"]),
    ("objectid", &[]),
    ("identity", &["model", "objectid", "options", "properties", "schema", "uuid"]),
    ("names", &["issue", "model", "structure"]),
    ("potentials", &["functions", "model", "netlist", "wirenum"]),
    ("functions", &["model", "parts", "properties", "props", "symbols"]),
    ("item_schemes", &["functions", "item_number", "model", "symbols"]),
    // text: device.shown_function_text is the function text a page shows (3.20, E6).
    ("properties", &["block_format", "format_lang", "frame", "functions", "model", "parts", "placements", "props", "references", "schema", "sections", "settings", "sizing", "structure", "symbols", "text", "text_height", "units"]),
    ("settings", &["history", "model", "properties", "representation", "text_height"]),
    ("text_sizes", &["forms", "model", "options", "settings", "symbols", "text_height"]),
    ("block_format", &["format_lang", "model", "properties", "schema"]),
    ("schema", &["block_format", "model", "points", "properties", "units"]),
    ("props", &["draw", "frame", "geom", "model", "properties", "references", "symbols", "symlib", "text", "uuid"]),
    // 5 feature logic and page editing
    ("ops", &["device_boxes", "document", "electrofluid", "engine", "functions", "geom", "graphics", "harness", "letter_codes", "model", "placements", "plc_hw", "properties", "sections", "structure", "symbols", "symlib", "text"]),
    ("letter_codes", &["issue", "model", "ops", "parts", "structure", "symbols"]),
    // panel, installation, electrical, inspection, loads, emc: the kind of a placed symbol by its
    // function definition (`functions::kind_of`, `functions::residual_release`, #1065)
    ("panel", &["climate", "electrofluid", "functions", "geom", "harness", "issue", "model", "netlist", "parts", "production", "raster", "sizing", "strips", "symbols", "wallscan"]),
    ("climate", &["issue", "model", "panel", "parts", "sizing", "table"]),
    ("manufacturing", &["geom", "model", "panel", "parts", "production"]),
    ("routing", &["cabledef", "conndef", "device_boxes", "frame", "geom", "model", "netlist", "ops", "settings", "symbols", "symlib"]),
    ("routing3d", &["fluid", "geom", "harness", "model", "netlist", "panel", "parallel", "parts", "plc_hw", "potentials", "production"]),
    ("field", &["geom", "issue", "model", "netlist", "panel", "parts", "production", "render", "routing3d", "structure", "svg", "symbols"]),
    // strips, plugs, tables: the potential shown, passed on through poles (`potentials::potential_at`)
    ("strips", &["frame", "model", "netlist", "parts", "potentials", "symbols", "text"]),
    // the bill of parts: the parts of the devices as the bill of materials counts them (roadmap 2.22)
    ("bill", &["index", "model", "panel", "parts", "strips", "symbols"]),
    ("plugs", &["frame", "model", "netlist", "parts", "potentials", "symbols", "text"]),
    ("pinout", &["geom", "issue", "model", "netlist", "parts", "plugs", "potentials", "render", "structure", "svg", "symbols"]),
    ("harness", &["analysis", "geom", "model", "netlist", "panel", "plugs", "production", "routing3d", "symbols"]),
    ("nailboard", &["analysis", "geom", "harness", "model", "render", "svg", "symbols"]),
    ("marking", &["index", "model", "netlist", "panel", "strips", "structure", "xlsx"]),
    ("fluid", &["issue", "model", "netlist", "panel", "symbols", "wirenum"]),
    ("references", &["frame", "functions", "index", "model", "netlist", "properties", "representation", "structure", "symbols"]),
    ("electrofluid", &["fluid", "index", "issue", "model", "references", "structure", "symbols"]),
    ("process", &["index", "model", "symbols"]),
    ("plc", &["charset", "frame", "model", "netlist", "plc_hw", "symbols", "symlib", "text"]),
    ("plc_hw", &["devdesc", "issue", "model", "ops", "parts", "plc"]),
    ("devdesc", &["model", "parts", "xml"]),
    ("lighting", &["installation", "issue", "loads", "model", "panel", "parallel", "parts", "table"]),
    ("installation", &["electrical", "frame", "functions", "geom", "issue", "letter_codes", "loads", "model", "netlist", "ops", "panel", "parts", "protection", "rules", "shortcircuit", "sizing", "symbols"]),
    ("grid", &["issue", "model", "panel", "parts", "rules"]),
    ("electrical", &["functions", "model", "netlist", "parts", "potentials", "properties", "protection", "sizing"]),
    ("protection", &["electrical", "model", "parts", "sizing"]),
    // sizing: the pairs of connection points the function definitions declare the current passes (#644)
    ("sizing", &["electrical", "functions", "issue", "model", "netlist", "parts", "potentials", "production", "rules", "symbols", "units", "wirenum"]),
    ("inspection", &["electrical", "functions", "model", "netlist", "parts", "production", "properties", "protection", "rules", "shortcircuit", "sizing", "table", "xlsx"]),
    ("assembly", &["electrical", "issue", "loads", "model", "netlist", "panel", "protection", "shortcircuit", "sizing", "table"]),
    ("shortcircuit", &["electrical", "issue", "loads", "model", "netlist", "panel", "parts", "production", "protection", "rules", "sizing"]),
    ("loads", &["electrical", "functions", "issue", "model", "netlist", "parts", "potentials", "rules", "sizing", "symbols"]),
    ("emc", &["electrical", "functions", "issue", "model", "netlist", "parts", "potentials", "routing3d", "rules"]),
    ("safety", &["issue", "model", "sizing"]),
    ("rules", &["electrical", "issue", "model", "netlist", "parts", "potentials", "production", "routing3d", "sizing", "symbols"]),
    ("singleline", &["fluid", "geom", "index", "issue", "model", "netlist", "ops", "structure", "symbols"]),
    ("simulation", &["analysis", "electrical", "functions", "geom", "issue", "loads", "model", "netlist", "params", "parts", "plc", "production", "properties", "protection", "render", "sizing", "svg", "symbols", "table", "electrofluid", "fluid", "wirenum"]),
    ("snap_lines", &["geom", "model", "symbols"]),
    ("spatial", &["geom", "graphics", "model", "render"]),
    ("cabledef", &["geom", "issue", "model", "ops", "structure"]),
    ("structure_boxes", &["device_boxes", "geom", "issue", "model", "ops", "structure", "symbols"]),
    ("conndef", &["geom", "issue", "model", "netlist", "wirenum"]),
    ("line", &["model", "netlist"]),
    ("wiring", &["model", "panel", "production"]),
    ("production", &["dxf", "dxf_header", "geom", "model", "netlist", "panel", "parts"]),
    ("parts", &["model", "symbols"]),
    ("tables", &["electrical", "index", "inspection", "model", "netlist", "ops", "panel", "parts", "plc", "plugs", "potentials", "properties", "schema", "sizing", "strips", "symbols", "wirenum"]),
    ("revision", &["compare", "geom", "graphics", "model", "properties", "review", "settings", "structure"]),
    ("review", &["geom", "model", "render", "structure", "symbols", "text"]),
    ("compare", &["model", "objectid", "options", "panel", "placements", "properties", "revision", "settings", "structure"]),
    ("config", &["macros", "model"]),
    ("macros", &["device_boxes", "geom", "model", "ops", "properties", "symbols", "symlib"]),
    ("page_templates", &["model", "ops", "structure"]),
    ("subproject", &["model", "objectid", "options", "placements", "properties", "schema", "structure", "symlib"]),
    ("transfer", &["forms", "frame", "geom", "graphics", "model", "ops", "options", "placements", "properties", "ref_drawing", "schema", "sections", "structure", "subproject", "symlib"]),
    ("graphics", &["document", "geom", "model"]),
    ("grips", &["device_boxes", "geom", "graphics", "model", "symbols"]),
    ("text_fields", &["field", "forms", "geom", "index", "model", "netlist", "panel", "properties", "props", "render", "symbols", "tables", "text_height"]),
    ("document", &["draw", "frame", "geom", "model", "ops", "render", "symbols"]),
    ("forms", &["frame", "geom", "graphics", "model", "params", "properties", "qr", "render", "revision", "schema", "structure", "symbols", "table", "text"]),
    ("cover", &["frame", "geom", "model", "ops", "page_templates", "properties", "symbols", "text"]),
    ("report_blocks", &["analysis", "ext", "forms", "model", "ops", "sections", "strips", "symbols", "table"]),
    ("item_numbers", &["forms", "frame", "functions", "issue", "item_number", "item_schemes", "letter_codes", "model", "page_templates", "panel", "properties", "props", "symbols"]),
    ("testkit", &["analysis", "geom", "model", "parts", "symbols"]),
    // 6 derived data, checks, reports, registry
    ("analysis", &["changes", "ext", "field", "frame", "harness", "index", "issue", "model", "netlist", "panel", "parallel", "production", "report_queries", "revision", "routing3d", "table"]),
    ("cross_select", &["analysis", "integration", "model", "netlist", "panel", "placements", "plc", "representation", "symbols"]),
    ("checks", &["issue", "model", "options"]),
    ("maintenance", &["checks", "issue", "model", "parts", "properties", "props", "structure", "translation"]),
    ("ext", &["analysis", "charset", "engine", "interchange", "issue", "model", "options", "params", "report_queries", "simulation", "table"]),
    ("report_queries", &["analysis", "ext", "field", "index", "model", "netlist", "parts", "production", "routing3d", "table"]),
    ("exporters", &["analysis", "charset", "dxf", "ext", "harness", "interchange", "lighting", "marking", "model", "nailboard", "netlist", "page_select", "params", "pinout", "plc", "plotstyle", "plugs", "production", "render", "revision", "svg", "table", "translation", "xlsx"]),
    // 7 output and exchange formats
    ("render", &["analysis", "cabledef", "conndef", "cover", "device_boxes", "document", "draw", "electrofluid", "export3d", "forms", "frame", "geom", "graphics", "index", "installation", "lighting", "macro_boxes", "manufacturing", "model", "modelview", "netlist", "panel", "parts", "potentials", "production", "props", "ref_drawing", "references", "report_blocks", "review", "revision", "settings", "structure", "structure_boxes", "symbols", "symlib", "text", "text_height", "wirenum"]),
    ("plotstyle", &["analysis", "frame", "geom", "graphics", "model", "render", "symbols", "text"]),
    ("svg", &["analysis", "frame", "geom", "model", "ops", "plotstyle", "render", "symbols", "text", "text_height"]),
    ("pdf_comments", &["geom", "model", "review"]),
    ("pdf", &["analysis", "document", "frame", "geom", "model", "page_tree", "plotstyle", "render", "structure", "symbols", "text", "text_height", "ttf"]),
    ("dwg", &["analysis", "dxf", "dxf_import", "frame", "model", "panel", "production", "structure"]),
    ("page_select", &["model", "structure"]),
    ("settings_scheme", &["graphics", "model", "settings"]),
    ("macro_boxes", &["geom", "macros", "model", "ops", "placements", "properties", "routing"]),
    ("device_boxes", &["geom", "model", "ops", "structure", "symbols"]),
    ("preplanning", &["index", "issue", "macros", "model", "structure"]),
    ("dxf", &["analysis", "dxf_header", "frame", "geom", "graphics", "model", "ref_drawing", "render", "symbols", "text", "text_height"]),
    ("dxf_import", &["dxf", "dxf_geometry", "frame", "geom", "model", "ops", "settings", "symbols", "text"]),
    ("ref_drawing", &["document", "dxf_geometry", "frame", "geom", "model", "symbols", "zip"]),
    ("dxf_geometry", &["geom", "model", "symbols"]),
    ("epj", &["cabledef", "frame", "geom", "macros", "model", "ops", "parts", "routing", "structure", "symbols", "symlib"]),
    ("epr", &["frame", "geom", "installation", "model", "panel", "structure", "symbols", "symlib"]),
    ("export3d", &["document", "model", "panel", "parts", "solidcraft"]),
    ("modelview", &["export3d", "model"]),
    ("kbl", &["analysis", "harness", "model", "netlist", "parts", "plugs", "production", "routing3d", "xml", "zip"]),
    ("harness_export", &["analysis", "export3d", "harness", "model", "plugs", "production"]),
    ("wire_machines", &["analysis", "charset", "harness_export", "model", "xml"]),
    ("aml", &["devdesc", "interchange", "model", "netlist", "objectid", "parts", "plc", "plc_hw", "xml"]),
    ("kicad", &["analysis", "device_boxes", "draw", "frame", "geom", "model", "netlist", "ops", "parts", "sexpr", "symbols", "symlib"]),
    ("symbol_image", &["geom", "graphics", "model", "symbols", "symlib"]),
    ("freecad", &["export3d", "model", "panel", "xml", "zip"]),
    ("solidcraft", &["zip"]),
    ("integration", &["analysis", "cross_select", "freecad", "interchange", "issue", "kicad", "model", "netlist", "objectid", "panel", "parts", "structure", "wiring"]),
    // 8 project files, sharing, verification
    ("collab", &["error_kind", "inspection", "model", "placements", "report_blocks", "review"]),
    ("archive", &["analysis", "document", "error_kind", "ext", "fsys", "model", "pdf", "storage", "zip"]),
    ("storage", &["archive", "document", "error_kind", "fsys", "model", "objectid", "parallel", "phases", "properties", "schema"]),
    ("store", &["archive", "changes", "engine", "error_kind", "fsys", "model", "parallel", "phases", "storage", "uuid", "working_copy", "zip"]),
    ("projects", &["archive", "index", "issue", "model", "properties", "storage", "store", "verify"]),
    ("project_copy", &["archive", "model", "projects", "store"]),
    ("share", &["archive", "model", "parts"]),
    ("project_wizard", &["geom", "grid", "model", "panel", "parts", "potentials", "sample", "sections", "sizing", "structure"]),
    ("design_spec", &["geom", "model", "ops", "parts", "potentials", "project_templates", "sample", "structure", "symbols", "transfer", "xlsx"]),
    ("project_templates", &["archive", "config", "formula", "geom", "model", "panel", "parts", "potentials", "sample", "structure", "uuid"]),
    ("verify", &["analysis", "issue", "model", "objectid", "options", "placements", "properties", "structure", "symbols"]),
    ("working_copy", &["fsys", "issue", "model", "objectid"]),
    ("sample", &["checks", "electrofluid", "geom", "harness", "installation", "issue", "lighting", "line", "model", "netlist", "ops", "panel", "parts", "pinout", "potentials", "properties", "ref_drawing", "review", "revision", "sections", "simulation", "sizing", "structure", "symbols", "wirenum"]),
];

#[test]
fn core_modules_respect_the_layer_rules() {
    let deps = core_module_dependencies();
    let mut violations = Vec::new();
    for (module, allowed) in CORE_RULES {
        let Some(found) = deps.get(*module) else {
            violations.push(format!("{module}: no such module in openecraft-core (update CORE_RULES)"));
            continue;
        };
        for dep in found {
            if !allowed.contains(&dep.as_str()) {
                violations.push(format!("{module} must not refer to crate::{dep}"));
            }
        }
    }
    assert!(violations.is_empty(), "layer rule violations in openecraft-core (see docs/architecture.md):
{}", violations.join("
"));
}

/// The rules among the modules of `openecraft-base`, which the compiler does not enforce
/// (it only keeps them from referring to core): each refers to the modules listed, nothing
/// else. Modules without an entry refer to none.
const BASE_RULES: &[(&str, &[&str])] = &[("format_lang", &["units"]), ("formula", &["format_lang"]), ("import_conversion", &["format_lang"]), ("params", &["error_kind"]), ("table", &["params"]), ("tag_format", &["format_lang"]), ("wallscan", &["raster"]), ("xlsx", &["xml", "zip"])];

#[test]
fn base_modules_respect_their_rules() {
    let deps = base_module_dependencies();
    let mut violations = Vec::new();
    for (module, found) in &deps {
        let allowed: &[&str] = BASE_RULES.iter().find(|(m, _)| m == module).map_or(&[], |(_, a)| a);
        violations.extend(found.iter().filter(|d| !allowed.contains(&d.as_str())).map(|d| format!("{module} must not refer to crate::{d}")));
    }
    for (module, _) in BASE_RULES {
        assert!(deps.contains_key(*module), "{module}: no such module in openecraft-base (update BASE_RULES)");
    }
    assert!(violations.is_empty(), "layer rule violations in openecraft-base (see docs/architecture.md):\n{}", violations.join("\n"));
}

/// What the modules of `openecraft-formats` take from `openecraft-core` (by name) and from each
/// other (`crate::name`). They draw and write what core holds, so they sit above it: core
/// never refers back.
const FORMATS_RULES: &[(&str, &[&str])] = &[
    ("export3d", &["analysis", "document", "export3d", "harness_export", "lighting", "model", "panel", "parts", "render", "sample", "solidcraft"]),
    ("exporters", &["analysis", "charset", "crate::export3d", "crate::page_image", "dxf", "exporters", "ext", "model", "page_select", "params", "ref_drawing", "render"]),
    ("page_image", &["analysis", "model", "plotstyle", "projects", "structure", "svg", "zip"]),
    ("simulation", &["analysis", "model", "simulation"]),
];

#[test]
fn format_modules_respect_their_rules() {
    let deps = formats_module_dependencies();
    let mut violations = Vec::new();
    for (module, found) in &deps {
        let allowed: &[&str] = FORMATS_RULES.iter().find(|(m, _)| m == module).map_or(&[], |(_, a)| a);
        violations.extend(found.iter().filter(|d| !allowed.contains(&d.as_str())).map(|d| format!("{module} must not refer to {d}")));
    }
    for (module, _) in FORMATS_RULES {
        assert!(deps.contains_key(*module), "{module}: no such module in openecraft-formats (update FORMATS_RULES)");
    }
    assert!(violations.is_empty(), "layer rule violations in openecraft-formats (see docs/architecture.md):\n{}", violations.join("\n"));
}

/// A server that draws nothing builds without the drawing and exchange formats: the
/// manifest of `openecraft-core` names none of the crates that hold them.
#[test]
fn core_does_not_depend_on_the_heavy_formats() {
    let manifest = std::fs::read_to_string(root().join("crates/openecraft-core/Cargo.toml")).unwrap();
    let normal = manifest.split("[dev-dependencies]").next().unwrap();
    for heavy in ["acadrust", "png", "epaint_default_fonts", "openecraft-fonts", "openecraft-jt", "openecraft-xt", "openecraft-formats"] {
        assert!(!normal.lines().any(|l| l.trim_start().starts_with(&format!("{heavy} "))), "openecraft-core depends on {heavy}");
    }
}

/// `openecraft-analysis` sits directly above core and takes only what core takes itself
/// (the texts and the part model) and the crate whose settings its built-in check
/// `integration` checks: it holds the built-in registries and everything that needs them.
#[test]
fn analysis_depends_only_on_core() {
    let manifest = std::fs::read_to_string(root().join("crates/openecraft-analysis/Cargo.toml")).unwrap();
    let normal = manifest.split("[dev-dependencies]").next().unwrap();
    let deps: Vec<&str> = normal.split("[dependencies]").nth(1).unwrap().lines().filter_map(|l| l.split(" =").next().filter(|_| l.contains('='))).collect();
    assert_eq!(deps, ["openecraft-core", "openecraft-i18n", "openecraft-parts", "openecraft-integration"], "openecraft-analysis may depend on openecraft-core, -i18n, -parts and -integration only");
}

#[test]
fn base_modules_are_declared_in_openecraft_base_and_not_in_core() {
    let base_lib = std::fs::read_to_string(root().join("crates/openecraft-base/src/lib.rs")).unwrap();
    let core_lib = std::fs::read_to_string(core_src().join("lib.rs")).unwrap();
    let modules = base_modules();
    assert!(modules.len() >= 16, "base modules not found in the lib.rs of openecraft-core");
    for m in &modules {
        assert!(base_lib.contains(&format!("pub mod {m};")), "{m} is not declared in openecraft-base");
        assert!(!core_lib.contains(&format!("pub mod {m};")), "{m} is declared in core and re-exported");
        assert!(!core_src().join(format!("{m}.rs")).exists(), "{m}.rs is left in openecraft-core");
    }
}

#[test]
fn crate_references_are_parsed_from_paths_and_lists() {
    let refs = crate_references("use crate::geom::P;
use crate::{model, netlist::Netlist, self};
let x = crate::panel::snap(1.0);");
    let v: Vec<&str> = refs.iter().map(String::as_str).collect();
    assert_eq!(v, ["geom", "model", "netlist", "panel"]);
}

/// The editor names core modules as `openecraft_core::…` instead of re-exporting
/// them as `crate::…`, so that UI code and model code stay distinguishable.
#[test]
fn the_editor_names_core_modules_explicitly() {
    let main = std::fs::read_to_string(root().join("openecraft/src/main.rs")).unwrap();
    let offending: Vec<&str> = main.lines().filter(|l| l.trim_start().starts_with("use openecraft_core::") || l.trim_start().starts_with("pub use openecraft_core::")).collect();
    assert!(offending.is_empty(), "main.rs must not re-export core modules:
{}", offending.join("
"));
}

/// Text files of the repository have no UTF-8 byte order mark: tools reading the
/// manifests or sources (TOML parsers, scripts) need not cope with one.
#[test]
fn text_files_have_no_byte_order_mark() {
    let mut files: Vec<PathBuf> = vec![root().join("Cargo.toml")];
    for dir in source_dirs() {
        let krate = dir.parent().unwrap().to_path_buf();
        files.push(krate.join("Cargo.toml"));
        files.extend(rust_files(&dir));
    }
    for f in ["README.md", "AGENTS.md", ".claude/launch.json"] {
        files.push(root().join(f));
    }
    let marked: Vec<String> = files.iter().filter(|f| std::fs::read(f).is_ok_and(|b| b.starts_with(b"\xef\xbb\xbf"))).map(|f| display(f)).collect();
    assert!(marked.is_empty(), "remove the byte order mark of {marked:?}");
}

/// `mkdir` fails on a directory of the checkout, and a shared one would add its files to
/// the release.
#[test]
fn the_release_workflow_collects_files_in_a_new_directory() {
    let workflow = std::fs::read_to_string(root().join(".github/workflows/release.yml")).unwrap();
    let dirs: Vec<&str> = workflow.lines().filter_map(|l| l.trim().strip_prefix("mkdir ")).collect();
    assert!(!dirs.is_empty(), "no mkdir found in the release workflow");
    for dir in dirs {
        assert!(!root().join(dir).exists(), "{dir} is a directory of the checkout");
    }
}

/// CI compiles the programs once per platform and the pages once; the packages and the
/// Docker images take those builds. The images replace the stages of the Dockerfile
/// that compile with a folder the job `docker` lays out as these stages leave it.
#[test]
fn ci_compiles_once_and_the_images_take_its_builds() {
    let read = |path: &str| std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}")).replace("\r\n", "\n");
    let ci = read(".github/workflows/ci.yml");
    let dockerfile = read("installer/docker/Dockerfile");
    assert!(!ci.contains("cargo build"), "ci.yml compiles through the build scripts");
    for (script, programs) in [
        ("installer\\windows\\build.ps1", "installer\\windows\\build.ps1 -Programs"),
        ("installer/linux/build.sh", "installer/linux/build.sh programs"),
        ("installer/macos/build.sh", "installer/macos/build.sh programs"),
    ] {
        assert_eq!(ci.matches(programs).count(), 1, "ci.yml builds the programs of {script} once");
        assert!(ci.matches(script).count() > 1, "ci.yml packages with {script}");
    }
    let stages = ["build", "web-compressed", "website-build"];
    for stage in stages {
        assert!(dockerfile.contains(&format!(" AS {stage}\n")), "Dockerfile: stage {stage}");
        assert!(ci.contains(&format!("build-contexts: {stage}=${{{{ runner.temp }}}}/docker\n")), "ci.yml replaces {stage}");
    }
    let mut copies = 0;
    for line in dockerfile.lines() {
        let Some((stage, rest)) = line.strip_prefix("COPY --from=").and_then(|rest| rest.split_once(' ')) else { continue };
        if !stages.contains(&stage) {
            continue;
        }
        let source = rest.split(' ').next().unwrap();
        let folder = match source.strip_suffix('/') {
            Some(folder) => folder,
            None => &source[..source.rfind('/').unwrap()],
        };
        assert!(ci.contains(&format!("path: ${{{{ runner.temp }}}}/docker{folder}\n")), "ci.yml lays out {folder} for {line}");
        copies += 1;
    }
    assert_eq!(copies, 6, "the images copy the servers, the licenses and three web folders");
}

/// `snap pack` refuses licenses missing in the list of snapd, which fails the release.
#[test]
fn the_snap_names_only_licenses_snapd_knows() {
    let manifest = std::fs::read_to_string(root().join("installer/linux/snap/snapcraft.yaml")).unwrap();
    let license = manifest.lines().find(|l| l.starts_with("license:")).expect("license of the snap");
    for unknown in ["Ubuntu-font-1.0", "Bitstream-Vera"] {
        assert!(!license.contains(unknown), "snapd does not know {unknown}");
    }
}

/// The legal notice of an operator has the same fields and variables wherever it is
/// set: the website, the web editor, both servers and their Docker images.
#[test]
fn the_legal_notice_is_set_the_same_way_everywhere() {
    let read = |path: &str| std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}")).replace("\r\n", "\n");
    let config = read("openecraft/config.js");
    let website = read("website/src/links.rs");
    let dockerfile = read("installer/docker/Dockerfile");
    let editor_image = dockerfile.split("AS editor-web").nth(1).and_then(|rest| rest.split("\nFROM ").next()).expect("the image of the web editor");
    let compose = read("installer/docker/compose.yaml");
    let examples = [read("parts-server/parts-server.example.toml"), read("project-server/project-server.example.toml")];
    let docs = [read("docs/installation.md"), read("docs/parts-server.md"), read("docs/project-server.md")];
    for (name, variable) in openecraft_parts::legal::FIELDS {
        assert!(config.contains(&format!("\n        {name}: \"")), "openecraft/config.js: {name}");
        assert!(config.contains(variable), "openecraft/config.js names {variable}");
        assert!(website.contains(&format!("(\"{name}\", \"{variable}\")")), "website/src/links.rs: {name}");
        assert!(editor_image.contains(&format!("{variable}=")), "Dockerfile, editor-web: {variable}");
        assert!(compose.contains(&format!("  {variable}: ${{{variable}:-}}")), "compose.yaml: {variable}");
        for example in &examples {
            assert!(example.contains(&format!("\n# {name} = \"")), "example configuration: {name}");
            assert!(example.contains(variable.trim_start_matches("OPENECRAFT_LEGAL")), "example configuration: {variable}");
        }
        for text in &docs {
            assert!(text.contains(variable), "the documentation names {variable}");
        }
    }
    assert_eq!(compose.matches("<<: *legal").count(), 4, "every service of compose.yaml takes the legal notice");
    // The page of the web editor loads the settings before the editor starts; its
    // images write them at every start.
    let page = read("openecraft/index.html");
    assert!(page.contains("rel=\"copy-file\" href=\"config.js\"") && page.contains("<script src=\"config.js\"></script>"));
    let manager = read("parts-manager/index.html");
    assert!(manager.contains("rel=\"copy-file\" href=\"../openecraft/config.js\"") && manager.contains("<script src=\"config.js\"></script>"));
    assert!(editor_image.contains("installer/docker/website-config.sh /docker-entrypoint.d/"));
    assert!(read("installer/docker/editor-web.conf").contains("location = /config.js {\n        alias /tmp/openecraft/config.js;"));
    assert!(read("installer/docker/website.conf").contains("location = /editor/config.js {\n        alias /tmp/openecraft/config.js;"));
}

/// Real bypasses of an operation in a source text, not counting comments and the definitions of the functions
/// counted (the write guard, `docs/roadmap/plans/2-3-operations.md`, D-R3). A real bypass writes the open project
/// outside an engine step, so that its change would be found only by comparing the whole project. Counted are the
/// places that hand the open project out for such a write (`legacy_mut()`, `plugins_and_project()` of the command line,
/// `edit_in_next_revision`), the test setup that records its write as ops (`test_edit()`, `Session::edit`: only tests may
/// use it), the built-in and external commands without a context body (`Spec` entries, `Registry::command`) and the
/// comparisons (`track`, `track_as`, `amend`). `&mut Project` parameters are not counted: they run inside `Ctx::edit`
/// or a command, so they are plumbing.
fn write_sites(text: &str) -> usize {
    let mut n = 0;
    for line in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
        // The open project handed out for a write that the next commit finds by comparison.
        for name in ["legacy_mut", "plugins_and_project", "edit_in_next_revision", "test_edit"] {
            if !line.contains(&format!("fn {name}")) {
                n += line.matches(&format!("{name}(")).count();
            }
        }
        // `Session::edit` (the tests of the editor and the command line) takes the origin or the name of the step
        // first. `Ctx::edit` takes the function alone and is an engine step.
        n += line.split(".edit(").skip(1).filter(|args| more_than_one_argument(args)).count();
        // The comparisons: the change of everything written before is found by them.
        n += [".track(", ".track_as(", ".amend("].iter().map(|m| line.matches(m).count()).sum::<usize>();
        n += commands_without_context(line);
    }
    n
}

/// Commands without a context body on a line: `Spec` entries of a `COMMANDS` table (not
/// `CtxSpec`) and registrations by `Registry::command` (not the lookup `Plugins::command(name)`,
/// which has one argument).
fn commands_without_context(line: &str) -> usize {
    let mut n = 0;
    if !line.contains("struct Spec") {
        let mut rest = line;
        while let Some(i) = rest.find("Spec") {
            let before = rest[..i].chars().next_back();
            let after = rest[i + 4..].trim_start();
            n += usize::from(!before.is_some_and(|c| c.is_alphanumeric() || c == '_') && after.starts_with('{'));
            rest = &rest[i + 4..];
        }
    }
    if !line.contains("fn command") {
        n += line.split(".command(").skip(1).filter(|args| more_than_one_argument(args)).count();
    }
    n
}

/// Whether the arguments after an opening parenthesis hold a comma outside brackets, or continue
/// on the next line (taken as more than one).
fn more_than_one_argument(args: &str) -> bool {
    let mut depth = 0i32;
    for c in args.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => return false,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => return true,
            _ => {}
        }
    }
    args.trim().is_empty()
}

/// Methods of a source text that take `&mut self` and name `mut Project` in their signature (up
/// to its brace or semicolon): whatever their visibility and however the signature wraps. Free
/// functions that take a `&mut Project` are plumbing and not listed.
fn project_handouts(text: &str) -> Vec<String> {
    let text = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find("fn ") {
        let before = rest[..i].chars().next_back();
        rest = &rest[i + 3..];
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let signature = &rest[..rest.find(['{', ';']).unwrap_or(rest.len())];
        if signature.contains("&mut self") && signature.contains("mut Project") {
            out.push(signature.split(['<', '(']).next().unwrap_or_default().trim().to_string());
        }
    }
    out
}

/// The session crate and the command line's session hand the open project out for writing only
/// through the test setup the write guard counts: a new handout (`fn project_mut(&mut self) -> &mut
/// Project`, also `pub(crate)`, in a child module or over several lines) would bypass it.
#[test]
fn the_open_project_is_handed_out_only_through_counted_functions() {
    let sample = "impl S {\n    pub(crate) fn project_mut(\n        &mut self,\n    ) -> &mut Project {\n    fn helper(p: &mut Project) {}\n    // fn old(&mut self) -> &mut Project {\n    pub fn legacy_mut(&mut self) -> &mut Project {\n";
    assert_eq!(project_handouts(sample), ["project_mut", "legacy_mut"]);
    let counted = ["edit"];
    let files: Vec<PathBuf> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p) && !is_test_support(p) && (display(p).starts_with("crates/openecraft-session/src/") || display(p).starts_with("cli/src/session")))
        .collect();
    assert!(files.iter().any(|p| display(p) == "cli/src/session.rs"), "the command line's session not found");
    let support = all_rust_files().into_iter().filter(|p| is_test_support(p)).map(|p| display(&p)).collect::<Vec<_>>();
    assert_eq!(support, ["crates/openecraft-session/src/session/test_support.rs"], "test setup lives in one module");
    let declared = std::fs::read_to_string(root().join("crates/openecraft-session/src/session.rs")).unwrap().replace("\r\n", "\n");
    assert!(declared.contains("#[cfg(any(test, feature = \"test-support\"))]\nmod test_support;"), "the test setup is compiled for tests only");
    for path in files {
        for name in project_handouts(&std::fs::read_to_string(&path).unwrap()) {
            assert!(counted.contains(&name.as_str()), "{}: `{name}` hands out the open project; write through an operation or count it in `write_sites`", display(&path));
        }
    }
}

/// The lines `<path> <count>` of the ratchet file `file` (named in the panics).
fn listed_writes(list: &str, file: &str) -> BTreeMap<String, usize> {
    list.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (path, count) = l.rsplit_once(char::is_whitespace).unwrap_or_else(|| panic!("{file}: `{l}` is not `<path> <count>`"));
            (path.trim_end().to_string(), count.parse().unwrap_or_else(|_| panic!("{file}: `{l}` has no count")))
        })
        .collect()
}

/// What differs between the sites found and the list: new sites, and counts that fell.
fn ratchet_problems(found: &BTreeMap<String, usize>, listed: &BTreeMap<String, usize>) -> Vec<String> {
    let mut problems = Vec::new();
    for (path, &n) in found {
        match listed.get(path) {
            None => problems.push(format!("{path}: {n} write(s) that bypass an operation, not on the list: write through typed ops (`Session::edit_ops`) or a command with a context body (`CtxSpec`, `Ctx::edit`) instead")),
            Some(&l) if n > l => problems.push(format!("{path}: {n} write sites, {l} listed: do not add writes that bypass an operation")),
            Some(&l) if n < l => problems.push(format!("{path}: only {n} write sites, {l} listed: lower the count in the list to {n}")),
            _ => {}
        }
    }
    for (path, &l) in listed {
        if !found.contains_key(path) {
            problems.push(format!("{path}: no write sites left, {l} listed: remove the line from the list"));
        }
    }
    problems
}

/// A module of test setup, compiled only for tests (`#[cfg(any(test, feature = "test-support"))]`): it may write the
/// open project as tests do (`openecraft-session`'s `session/test_support.rs`).
fn is_test_support(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()) == Some("test_support.rs")
}

/// No write bypasses an operation: every change of the open project is a step of typed ops (plan 2.3).
#[test]
fn no_write_bypasses_an_operation() {
    let found: Vec<String> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p) && !is_test_support(p))
        .map(|p| (display(&p), write_sites(&std::fs::read_to_string(&p).unwrap())))
        .filter(|(_, n)| *n > 0)
        .map(|(path, n)| format!("{path}: {n} write(s) that bypass an operation: write through typed ops (`Session::edit_ops`, `edit_typed`) or a command with a context body (`CtxSpec`, `Ctx::edit`) instead"))
        .collect();
    assert!(found.is_empty(), "write guard:\n{}", found.join("\n"));
}

/// The scanner sees every built-in command without a context body: as many `Spec` entries and
/// `Registry::command` registrations as the built-in plugins have such commands (none left).
#[test]
fn the_write_guard_counts_every_command_without_a_context_body() {
    let found: usize = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p) && display(p).starts_with("crates/openecraft-api/src/builtin"))
        .map(|p| std::fs::read_to_string(&p).unwrap().lines().filter(|l| !l.trim_start().starts_with("//")).map(commands_without_context).sum::<usize>())
        .sum();
    let plugins = openecraft_api::Plugins::new(Vec::<String>::new());
    let registered = plugins.commands().filter(|c| c.ctx.is_none()).count();
    assert_eq!(found, registered, "commands without a context body: {registered} registered, {found} counted");
}

#[test]
fn the_write_guard_counts_every_bypass() {
    // Parameters, `Ctx::edit`, typed ops and lookups are no bypass.
    let plumbing = "fn a(p: &mut Project) {}\nfn e<'a>(p: &'a mut Project) {}\nctx.edit(|p| f(p, 1))?;\nctx.edit(core_fn)?;\nctx.edit(|p| {\nc.on_pages(&x).edit(move |p| g(p))?;\nsession.edit_ops(Origin::Editor, \"x\", ops)?;\npub static CTX: &[CtxSpec] = &[CtxSpec { name: \"x\" }];\nlet c = plugins.command(name);\nh.track_ops(prj, ops, \"x\");";
    assert_eq!(write_sites(plumbing), 0);
    let definitions = "pub fn test_edit(&mut self) -> TestEdit<'_> {\npub fn legacy_mut(&mut self) -> &mut Project {\npub fn plugins_and_project(&mut self) -> (&Plugins, Option<&mut Project>) {\npub struct Spec {\npub fn command(&mut self, name: impl Into<String>, help: Text, params: Vec<Param>, run: F) -> &mut Self {\npub fn edit_in_next_revision<R>(&mut self, origin: Origin) -> R {";
    assert_eq!(write_sites(definitions), 0);
    let bypasses = [
        "self.session.prj.legacy_mut().x = 1;",
        "s.legacy_mut()?.scatter_ids();",
        "session.edit(Origin::Editor, \"x\", |p| f(p));",
        "s.edit(\"x\", |p| f(p))?;",
        "let r = self.session.edit(",
        "self.session.edit_in_next_revision(origin, \"x\", &r, &d, |p| f(p))",
        "let (plugins, prj) = session.plugins_and_project();",
        "    Spec {",
        "pub static C: &[Spec] = &[Spec{ name: \"x\" }];",
        "reg.command(\"x\", tr_const!(\"X\"), vec![], |prj, _| Ok(f(prj)));",
        "reg.command(",
        "h.track(prj, true);",
        "history.track_as(prj, true, &command.name);",
        "self.history.amend(&self.prj);",
        "s.prj.test_edit().info.name = x;",
        "// s.legacy_mut()",
    ];
    assert_eq!(bypasses.map(write_sites), [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0]);
}

/// The ratchets of the text writes below fail a site off their list and a count that fell.
#[test]
fn a_ratchet_fails_a_new_site_and_a_stale_count() {
    let listed = listed_writes("# comment\na.rs 2\nb.rs 1\n", "structure_text.txt");
    let found = BTreeMap::from([("a.rs".to_string(), 3), ("b.rs".to_string(), 1), ("new.rs".to_string(), 1)]);
    let problems = ratchet_problems(&found, &listed);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].starts_with("a.rs") && problems[1].starts_with("new.rs"));
    let fallen = ratchet_problems(&BTreeMap::from([("a.rs".to_string(), 1)]), &listed);
    assert_eq!(fallen.len(), 2, "{fallen:?}");
    assert!(fallen[0].contains("lower the count") && fallen[1].starts_with("b.rs"));
    assert!(ratchet_problems(&BTreeMap::from([("a.rs".to_string(), 2), ("b.rs".to_string(), 1)]), &listed).is_empty());
}

/// The ratchet of the tag texts (`structure_text.txt`, plan 2.2 decision 6): the text of a
/// device tag is derived from its name row, set through the setters of the holder
/// (`SymbolInst::set_tag`); `.tag = …` assignments are counted per file (of every holder of a
/// field `tag`, `&mut x.tag` and `x.tag.clear()` count too; the holders of later pull requests are on the list until they have setters).
const TAG_TEXT_WRITES: &str = include_str!("structure_text.txt");

/// Writes to `x.tag` of a source text, not counting comments: assignments, `&mut x.tag`
/// (a reference that is written through) and `x.tag.clear()` / `push_str(…)` / `push(…)`.
fn tag_text_writes(text: &str) -> usize {
    field_text_writes(text, ".tag", true)
}

/// Writes to the text field `field` (`.tag`, `.cable`) of a source text; `&mut x.field` counts
/// when `count_borrowed` is set. An element of a tuple that is assigned (`(w.cable, w.core) = …`)
/// and `+=` count as assignments, the methods of `String` that change it as edits.
fn field_text_writes(text: &str, field: &str, count_borrowed: bool) -> usize {
    const EDITS: [&str; 14] = [
        ".clear(", ".push_str(", ".push(", ".insert(", ".insert_str(", ".truncate(", ".retain(", ".replace_range(", ".drain(", ".extend(", ".pop(",
        ".remove(", ".make_ascii_uppercase(", ".make_ascii_lowercase(",
    ];
    let mut n = 0;
    for line in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
        let mut at = 0;
        while let Some(i) = line[at..].find(field) {
            let i = at + i;
            at = i + field.len();
            let after = &line[at..];
            if after.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let after = after.trim_start_matches(' ');
            let holder = line[..i].trim_end_matches(|c: char| c.is_alphanumeric() || "_.[]".contains(c));
            let assigned = (after.starts_with('=') && !after.starts_with("==")) || after.starts_with("+=") || in_assigned_tuple(line, i, at);
            let borrowed = count_borrowed && holder.ends_with("&mut ");
            let edited = EDITS.iter().any(|m| after.starts_with(m));
            n += usize::from(assigned || borrowed || edited);
        }
    }
    n
}

/// Whether `line[start..end]` is an element of a tuple on the left of `=`: `(a.x, b) = …`.
fn in_assigned_tuple(line: &str, start: usize, end: usize) -> bool {
    let element = |c: char| c.is_alphanumeric() || " _.,[]".contains(c);
    let before = &line[..start];
    let Some(open) = before.rfind('(') else { return false };
    if !before[open + 1..].chars().all(element) {
        return false;
    }
    let rest = &line[end..];
    let Some(close) = rest.find(')') else { return false };
    if !rest[..close].chars().all(element) || !(before[open + 1..].contains(',') || rest[..close].contains(',')) {
        return false;
    }
    let after = rest[close + 1..].trim_start();
    after.starts_with('=') && !after.starts_with("==")
}

#[test]
fn tag_texts_are_set_through_setters_and_the_rest_is_on_the_list() {
    let found: BTreeMap<String, usize> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p))
        .map(|p| (display(&p), tag_text_writes(&std::fs::read_to_string(&p).unwrap())))
        .filter(|(_, n)| *n > 0)
        .collect();
    let problems = ratchet_problems(&found, &listed_writes(TAG_TEXT_WRITES, "structure_text.txt"));
    assert!(problems.is_empty(), "tag text guard (openecraft/src/conventions/structure_text.txt): set a symbol's tag with `set_tag`, other holders count down as they get setters:\n{}", problems.join("\n"));
}

#[test]
fn the_tag_text_guard_counts_assignments_only() {
    assert_eq!(tag_text_writes("s.tag = x;\nif a.tag == b {}\n// c.tag = 1\nlet d = e.tag.clone();\nf.tag=g;"), 2);
}

/// The ratchet of the cable texts (`cable_text.txt`, plan 2.2b PR 3): the cable a wire, a connection
/// definition or a cable definition names is derived from the row of its cable (`Cable::id`), set
/// through `set_cable`; `.cable = …`, `&mut x.cable` (a text field) and `x.cable.clear()` are
/// counted per file. What is left are the setters themselves and the side tables of the next pull
/// request (routes, accessories, bus connections).
const CABLE_TEXT_WRITES: &str = include_str!("cable_text.txt");

#[test]
fn cable_texts_are_set_through_setters_and_the_rest_is_on_the_list() {
    let found: BTreeMap<String, usize> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p))
        .map(|p| (display(&p), field_text_writes(&std::fs::read_to_string(&p).unwrap(), ".cable", true)))
        .filter(|(_, n)| *n > 0)
        .collect();
    let problems = ratchet_problems(&found, &listed_writes(CABLE_TEXT_WRITES, "cable_text.txt"));
    assert!(problems.is_empty(), "cable text guard (openecraft/src/conventions/cable_text.txt): set the cable of a wire, connection or cable definition with `set_cable`, other holders count down as they get setters:\n{}", problems.join("\n"));
}

#[test]
fn the_cable_text_guard_counts_assignments_and_borrows() {
    assert_eq!(field_text_writes("w.cable = x;\nif a.cable == b {}\nlet d = &mut e.cable;\nf.cable.clear();\nlet g = &h.cable;", ".cable", true), 3);
}

/// The ratchet of the device texts of the cabinet layouts (`layout_text.txt`, plan 2.2b PR 3): the
/// device and the owner of an enclosure (`device_tag`, `owner_device`) and the owner of a panel item
/// are derived from the name rows of their devices, set through `set_device_tag` and
/// `set_owner_device`; assignments and `clear()` are counted per file (the walks of `identity.rs`
/// and `tag_fields.rs` borrow them). The tag of a panel item is counted with the other tags
/// (`structure_text.txt`). What is left are the setters.
const LAYOUT_TEXT_WRITES: &str = include_str!("layout_text.txt");

#[test]
fn layout_device_texts_are_set_through_setters_and_the_rest_is_on_the_list() {
    let found: BTreeMap<String, usize> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p))
        .map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            (display(&p), field_text_writes(&text, ".device_tag", false) + field_text_writes(&text, ".owner_device", false))
        })
        .filter(|(_, n)| *n > 0)
        .collect();
    let problems = ratchet_problems(&found, &listed_writes(LAYOUT_TEXT_WRITES, "layout_text.txt"));
    assert!(problems.is_empty(), "layout text guard (openecraft/src/conventions/layout_text.txt): set the device and owner of an enclosure or panel item with `set_device_tag` / `set_owner_device`:\n{}", problems.join("\n"));
}

#[test]
fn the_layout_text_guard_counts_writes_only() {
    assert_eq!(field_text_writes("e.device_tag = x;\nif a.device_tag == b {}\nlet d = &mut e.device_tag;\nf.device_tag.clear();", ".device_tag", false), 2);
}

#[test]
fn the_cable_text_guard_counts_tuple_assignments_and_every_change_of_the_string() {
    let writes = |text: &str| field_text_writes(text, ".cable", true);
    assert_eq!(writes("(w.cable, w.core) = Default::default();"), 1);
    assert_eq!(writes("(w.core, w.cable) = (a, b);"), 1);
    assert_eq!(writes("w.cable += \"x\";"), 1);
    assert_eq!(writes("w.cable.truncate(2);\nw.cable.retain(|c| c != ' ');\nw.cable.replace_range(..1, \"-\");\nw.cable.insert_str(0, \"=\");"), 4);
    // Reading in a tuple, a call or a comparison writes nothing.
    assert_eq!(writes("let t = (w.cable, w.core);\nf(w.cable, 1);\nif (a.cable, b) == c {}\nmatch (w.cable, x) {}"), 0);
}

/// The ratchet of the device texts of the harnesses and the cable accessories
/// (`harness_text.txt`, plan 2.2b PR 3): the device of a harness end (`End::device`) and the end
/// of a cable accessory (`Accessory::at`) are derived from the name rows of their devices, set
/// through `End::set_device` and `Accessory::set_at`; assignments, `&mut x.device` / `&mut x.at`
/// (an egui text field) and `clear()` are counted per file, in the files that reach the ends or the
/// accessories ([`reaches_harness_holders`]), as the names are common. The connectors and connection
/// points of a harness are `DeviceText`s, whose text is private.
const HARNESS_TEXT_WRITES: &str = include_str!("harness_text.txt");

/// Whether a source text reaches the ends of a harness or the accessories of a field cable:
/// `.ends`, `.accessories`, `harness::End` or `field::Accessory` as a whole name.
fn reaches_harness_holders(text: &str) -> bool {
    [".ends", ".accessories", "harness::End", "field::Accessory"]
        .iter()
        .any(|name| text.match_indices(name).any(|(i, _)| !text[i + name.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')))
}

#[test]
fn harness_device_texts_are_set_through_setters_and_the_rest_is_on_the_list() {
    let found: BTreeMap<String, usize> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p))
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            reaches_harness_holders(&text).then(|| (display(&p), field_text_writes(&text, ".device", true) + field_text_writes(&text, ".at", true)))
        })
        .filter(|(_, n)| *n > 0)
        .collect();
    let problems = ratchet_problems(&found, &listed_writes(HARNESS_TEXT_WRITES, "harness_text.txt"));
    assert!(problems.is_empty(), "harness text guard (openecraft/src/conventions/harness_text.txt): set the device of a harness end or a cable accessory with `End::set_device` / `Accessory::set_at`:\n{}", problems.join("\n"));
}

#[test]
fn the_harness_text_guard_counts_writes_and_borrows() {
    assert_eq!(field_text_writes("e.at = x;\nif a.at == b {}\nlet d = &mut e.at;\nf.at.clear();\ng.device = y;", ".at", true), 3);
    assert_eq!(field_text_writes("e.device = x;\nif a.device == b {}\nlet d = &mut e.device;\nf.device.clear();\ng.device_ref = r;", ".device", true), 3);
}

/// The ratchet of the drawn fields of a page (`graphics_fields.txt`, plan 3.27 / 3.3, PR 7):
/// the document, shapes, dimensions, images and reference drawings are read and written through
/// `Page::graphics`, `graphics_mut`, `graphics_ready`, `graphics_if_loaded`, `has_graphics` and
/// `with_graphics`, so that they can stay on disk until a page is shown. Counted per file: every
/// `.document`, `.shapes`, `.dimensions`, `.images` and `.ref_drawings` that is not a method call
/// and whose holder is not one of [`OTHER_HOLDERS`], and the five names passed to a macro of the
/// same file (`take_list!(shapes, …)` would expand to `pg.shapes`). The readers moved crate by crate;
/// the last part made the fields private, so only the accessors themselves name them.
const GRAPHICS_FIELD_USES: &str = include_str!("graphics_fields.txt");

/// Names of the drawn fields of a page.
const GRAPHICS_FIELDS: [&str; 5] = ["document", "shapes", "dimensions", "images", "ref_drawings"];

/// Holders of fields of the same names that are no page (the last name before the field):
/// the clipboard (`clip`, `m.clip`, `t.content`, `c` of a macro), levels (`l`, `lv`, `level`),
/// model views (`m`, `model`, `view`), import results (`r`, `import`), the PDF writer and the
/// clipboard's own methods (`self`, `d`).
const OTHER_HOLDERS: [&str; 13] = ["c", "clip", "content", "d", "import", "l", "level", "lv", "m", "model", "r", "self", "view"];

/// A line without its comment and with its string literals emptied.
fn code_of(line: &str) -> String {
    let mut out = String::new();
    let (mut in_string, mut escaped) = (false, false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => {
                    in_string = false;
                    out.push('"');
                }
                _ => {}
            }
        } else if c == '\'' && (chars.clone().take(2).eq(['"', '\'']) || chars.clone().take(3).eq(['\\', '"', '\''])) {
            // A quote as a char literal (`'"'`, `'\"'`) opens no string.
            for c in chars.by_ref() {
                if c == '\'' {
                    break;
                }
            }
            out.push_str("''");
        } else if c == '"' {
            in_string = true;
            out.push('"');
        } else if c == '/' && chars.peek() == Some(&'/') {
            break;
        } else {
            out.push(c);
        }
    }
    out
}

/// The last name of the holder that ends at `end` of `code`: `pg` of `pg`, `pages` of
/// `prj.pages[i]`, `clip` of `m.clip`; empty when the line starts with the field.
fn holder_name(code: &str, end: usize) -> &str {
    let mut depth = 0;
    let mut start = end;
    for (i, c) in code[..end].char_indices().rev() {
        match c {
            ']' => depth += 1,
            '[' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            c if c.is_alphanumeric() || c == '_' => {}
            _ => break,
        }
        start = i;
    }
    let holder = &code[start..end];
    let last = holder.rsplit('.').next().unwrap_or_default();
    &last[..last.find('[').unwrap_or(last.len())]
}

/// Names of the macros a source text defines (`macro_rules! name`).
fn local_macros(text: &str) -> Vec<String> {
    text.split("macro_rules!").skip(1).filter_map(|rest| rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).find(|w| !w.is_empty())).map(str::to_string).collect()
}

/// Direct uses of the drawn fields of a page in a source text (see [`GRAPHICS_FIELD_USES`]).
fn graphics_field_uses(text: &str) -> usize {
    let macros: Vec<String> = local_macros(text).into_iter().map(|m| format!("{m}!")).collect();
    let mut n = 0;
    let mut in_macro = 0usize;
    for line in text.lines() {
        let code = code_of(line);
        for field in GRAPHICS_FIELDS {
            let dotted = format!(".{field}");
            n += code
                .match_indices(&dotted)
                .filter(|(i, _)| {
                    let after = &code[i + dotted.len()..];
                    !after.starts_with(|c: char| c.is_alphanumeric() || c == '_') && !after.trim_start().starts_with('(') && !OTHER_HOLDERS.contains(&holder_name(&code, *i))
                })
                .count();
        }
        // The names passed to a macro of the file, from its call to its closing bracket.
        let mut rest = code.as_str();
        if in_macro == 0 {
            let Some(at) = macros.iter().filter_map(|m| code.find(m.as_str()).filter(|&i| !code[..i].ends_with("macro_rules! ")).map(|i| i + m.len())).min() else { continue };
            rest = &code[at..];
        }
        for c in rest.chars() {
            match c {
                '(' | '[' | '{' => in_macro += 1,
                ')' | ']' | '}' => in_macro = in_macro.saturating_sub(1),
                _ => {}
            }
        }
        n += rest
            .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
            .filter(|w| GRAPHICS_FIELDS.contains(w))
            .count();
    }
    n
}

/// What differs between the uses of the drawn fields found and `graphics_fields.txt`.
fn graphics_field_problems(found: &BTreeMap<String, usize>, listed: &BTreeMap<String, usize>) -> Vec<String> {
    let mut problems = Vec::new();
    for (path, &n) in found {
        match listed.get(path) {
            None => problems.push(format!("{path}: {n} direct use(s) of the drawn fields of a page, not on the list: use `graphics()`, `graphics_mut()` or `graphics_ready()` instead; a field of the same name of another type: add its holder to `OTHER_HOLDERS` or the file with its count to graphics_fields.txt")),
            Some(&l) if n > l => problems.push(format!("{path}: {n} direct uses, {l} listed: do not add direct uses of the drawn fields of a page; a field of the same name of another type: add its holder to `OTHER_HOLDERS` or raise the count in graphics_fields.txt")),
            Some(&l) if n < l => problems.push(format!("{path}: only {n} direct uses, {l} listed: lower the count in graphics_fields.txt to {n}")),
            _ => {}
        }
    }
    for (path, &l) in listed {
        if !found.contains_key(path) {
            problems.push(format!("{path}: no direct uses left, {l} listed: remove the line from graphics_fields.txt"));
        }
    }
    problems
}

#[test]
fn drawn_fields_of_pages_are_reached_through_the_accessors_and_the_rest_is_on_the_list() {
    let found: BTreeMap<String, usize> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p))
        .map(|p| (display(&p), graphics_field_uses(&std::fs::read_to_string(&p).unwrap())))
        .filter(|(_, n)| *n > 0)
        .collect();
    let problems = graphics_field_problems(&found, &listed_writes(GRAPHICS_FIELD_USES, "graphics_fields.txt"));
    assert!(problems.is_empty(), "drawn fields guard (openecraft/src/conventions/graphics_fields.txt):\n{}", problems.join("\n"));
}

#[test]
fn the_drawn_fields_guard_fails_a_new_direct_use_and_a_stale_count() {
    let text = "for s in &pg.shapes {}\npg.images.push(i);\nlet d = page.document.as_ref();\n// pg.shapes.clear();\nlet g = pg.graphics().shapes();\nx.documents.len();\nlet n = r.shapes_len;\npg.graphics_mut().images_mut().push(i);\nlet r = &mut pg.ref_drawings;\nprj.pages[i].dimensions.clear();";
    assert_eq!(graphics_field_uses(text), 5, "fields count, accessors and other names do not");
    let listed = listed_writes("a.rs 1", "graphics_fields.txt");
    let more = BTreeMap::from([("a.rs".to_string(), graphics_field_uses("pg.shapes.len();\npg.images.len();"))]);
    assert!(graphics_field_problems(&more, &listed)[0].contains("2 direct uses, 1 listed"));
    let new = BTreeMap::from([("b.rs".to_string(), graphics_field_uses("let n = page.dimensions.len();"))]);
    let problem = &graphics_field_problems(&new, &BTreeMap::new())[0];
    assert!(problem.contains("not on the list") && problem.contains("another type"), "{problem}");
    let fewer = BTreeMap::from([("a.rs".to_string(), 1)]);
    assert!(graphics_field_problems(&fewer, &listed_writes("a.rs 2", "graphics_fields.txt"))[0].contains("lower the count"));
    assert_eq!(graphics_field_uses("pg.graphics().shapes().len();"), 0);
    assert!(graphics_field_problems(&BTreeMap::new(), &listed)[0].contains("no direct uses left"));
    assert!(graphics_field_problems(&BTreeMap::from([("a.rs".to_string(), 1)]), &listed).is_empty());
}

#[test]
fn the_drawn_fields_guard_skips_comments_strings_and_other_holders() {
    assert_eq!(graphics_field_uses("let n = pg.graphics().shapes().len(); // was pg.shapes.len()"), 0);
    assert_eq!(graphics_field_uses("r(\"page.document\", \"x // y\"); let u = \"http://a.images\";"), 0);
    assert_eq!(graphics_field_uses("let s = \"a\\\" .shapes\"; pg.images.len();"), 1, "an escaped quote stays in the string");
    assert_eq!(graphics_field_uses("if c == '\"' || c == '\\\"' { pg.shapes.clear(); }"), 1, "a quote as a char literal opens no string");
    let others = "for s in &clip.shapes {}\nm.clip.shapes = v;\nt.content.shapes.len();\nlevel.ref_drawings.push(r);\nlv.ref_drawings.iter();\nm.dimensions.clear();\nself.images.push(i);\nr.shapes";
    assert_eq!(graphics_field_uses(others), 0);
    assert_eq!(graphics_field_uses("prj.pages[page_i].shapes.push(s);\nold.shapes.iter();\n    .shapes\n"), 3);
    let nested = "x(&prj.pages[a[0]].shapes";
    assert_eq!(holder_name(nested, nested.find(".shapes").unwrap()), "pages");
}

#[test]
fn the_drawn_fields_guard_counts_the_names_passed_to_a_macro_of_the_file() {
    let renumber = "macro_rules! renumber {\n    ($($list:ident),*) => { $(for x in &mut pg.$list {})* };\n}\nrenumber!(symbols, wires, shapes, dimensions, images, conn_defs);";
    assert_eq!(graphics_field_uses(renumber), 3);
    let table = "macro_rules! page_objects { () => {} }\npage_objects!(\n    Symbol(SymbolInst) => symbols,\n    Shape(Shape) => shapes,\n    RefDrawing(RefDrawing) => ref_drawings,\n);\nlet shapes = 1;";
    assert_eq!(graphics_field_uses(table), 2, "inside the call only");
    // Macros of other files (`vec!`, `json!`, `format!`) are not followed.
    assert_eq!(graphics_field_uses("let v = vec![shapes, images];\nformat!(\"{}\", document);"), 0);
}

#[test]
fn the_harness_text_guard_reads_the_files_that_reach_ends_or_accessories() {
    assert!(reaches_harness_holders("for e in &mut h.ends {"));
    assert!(reaches_harness_holders("prj.field.accessories.push(a);"));
    assert!(reaches_harness_holders("fn f(e: &mut crate::model::harness::End) {}"));
    assert!(!reaches_harness_holders("if s.ends_with(':') { gesture.at = p; }"));
    assert!(!reaches_harness_holders("use openecraft_parts::field::AccessoryKind;"));
}

/// The ratchet of the query form of reports (`reads_everything.txt`): a built-in report
/// without `Report::reads` is wrapped and counts as reading everything. One that is not
/// on the list fails the test, so does one on the list that declares its reads now.
const READS_EVERYTHING: &str = include_str!("reads_everything.txt");

/// The entries of the list: kind, name and the measured time in milliseconds (`check cable_sizing 1199.6`).
fn ratchet_entries(list: &str) -> Vec<(String, String, Option<f64>)> {
    let words = |l: &str| l.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(words).map(|w| (w[0].clone(), w.get(1).cloned().unwrap_or_default(), w.get(2).and_then(|t| t.parse().ok()))).collect()
}

fn listed_wrapped(list: &str, kind: &str) -> BTreeSet<String> {
    ratchet_entries(list).into_iter().filter(|e| e.0 == kind).map(|e| e.1).collect()
}

/// What is wrong with the shape of the list: a line that is not `check|report <name> <ms>`, an entry twice, a
/// faster entry before a slower one.
fn ratchet_shape_problems(list: &str) -> Vec<String> {
    let entries = ratchet_entries(list);
    let mut problems = Vec::new();
    for (kind, name, ms) in &entries {
        if !matches!(kind.as_str(), "check" | "report") || name.is_empty() || ms.is_none_or(|t| t < 0.0 || !t.is_finite()) {
            problems.push(format!("{kind} {name}: a line is `check <name> <milliseconds>` or `report <name> <milliseconds>`"));
        }
    }
    for (i, e) in entries.iter().enumerate() {
        if entries[..i].iter().any(|o| o.0 == e.0 && o.1 == e.1) {
            problems.push(format!("{} {}: listed twice", e.0, e.1));
        }
    }
    // A line without a time has its own problem above; the order is of the lines with times.
    for w in entries.windows(2) {
        if matches!((w[0].2, w[1].2), (Some(a), Some(b)) if a < b) {
            problems.push(format!("{} {} is listed before the slower {} {}: slowest first", w[0].0, w[0].1, w[1].0, w[1].1));
        }
    }
    problems
}

fn wrapped_problems(found: &BTreeSet<String>, listed: &BTreeSet<String>, kind: &str) -> Vec<String> {
    let mut problems: Vec<String> = found.difference(listed).map(|n| format!("{kind} {n}: reads everything, not on the list: declare its reads (`Report::reads`) instead of wrapping it")).collect();
    problems.extend(listed.difference(found).map(|n| format!("{kind} {n}: no longer reads everything: remove the line from reads_everything.txt")));
    problems
}

#[test]
fn built_in_reports_that_read_everything_are_on_the_list() {
    let plugins = openecraft_api::Plugins::new(Vec::<String>::new());
    let found: BTreeSet<String> = plugins.reports().filter(|r| r.reads.is_none()).map(|r| r.name.clone()).collect();
    let problems = wrapped_problems(&found, &listed_wrapped(READS_EVERYTHING, "report"), "report");
    assert!(problems.is_empty(), "reads-everything ratchet (openecraft/src/conventions/reads_everything.txt):\n{}", problems.join("\n"));
    let shape = ratchet_shape_problems(READS_EVERYTHING);
    assert!(shape.is_empty(), "reads_everything.txt:\n{}", shape.join("\n"));
}

#[test]
fn the_ratchet_reads_times_and_wants_them_slowest_first() {
    let list = "# c\nreport a 12.5\ncheck b 3\nreport c 3.0\n";
    assert_eq!(listed_wrapped(list, "report"), BTreeSet::from(["a".to_string(), "c".to_string()]));
    assert!(ratchet_shape_problems(list).is_empty());
    let problems = ratchet_shape_problems("report a 1.0\ncheck b 3.0\nreport a 0.5\ncheck c\nother d 1\n");
    assert_eq!(problems.len(), 4, "{problems:?}");
    assert!(problems.iter().any(|p| p.starts_with("report a: listed twice")));
    assert_eq!(problems.iter().filter(|p| p.contains("slowest first")).count(), 1, "only `report a 1.0` before `check b 3.0`: {problems:?}");
}

#[test]
fn the_reads_everything_ratchet_fails_a_new_wrapper_and_a_migrated_report() {
    let listed = listed_wrapped("# c\nreport a\ncheck b\nreport c\n", "report");
    assert_eq!(listed, BTreeSet::from(["a".to_string(), "c".to_string()]));
    let found = BTreeSet::from(["a".to_string(), "new".to_string()]);
    let problems = wrapped_problems(&found, &listed, "report");
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].starts_with("report new") && problems[1].starts_with("report c"));
}

/// The checks half of the same ratchet (B6): a built-in check that is a plain function reads
/// everything and runs again after every change; one that declares what it reads
/// (`Check::reading` or `Registry::check_reads` with its areas, or `Check::declared`) leaves the list.
fn listed_reads(list: &str, kind: &str) -> Vec<String> {
    ratchet_entries(list).into_iter().filter(|e| e.0 == kind).map(|e| format!("{} {}", e.0, e.1)).collect()
}

/// The lines of the checks that read everything (`check <name>`, without times), for the comparison with the
/// list; `built_in_reports_that_read_everything_are_on_the_list` checks the shape of the list.
fn wrapped_checks() -> Vec<String> {
    let plugins = openecraft_api::Plugins::new(Vec::<String>::new());
    let mut found: Vec<String> = plugins.checks().filter(|c| matches!(c.reads, openecraft_api::Reads::Everything)).map(|c| format!("check {}", c.name)).collect();
    found.sort();
    found
}

fn reads_everything_problems(found: &[String], listed: &[String]) -> Vec<String> {
    let mut problems: Vec<String> = found.iter().filter(|l| !listed.contains(l)).map(|l| format!("{l}: reads everything and is not listed: declare its reads (`Check::declared`)")).collect();
    problems.extend(listed.iter().filter(|l| !found.contains(l)).map(|l| format!("{l}: no longer reads everything (or is gone): remove the line from reads_everything.txt")));
    problems
}

#[test]
fn checks_that_read_everything_are_on_the_list() {
    let (found, listed) = (wrapped_checks(), listed_reads(READS_EVERYTHING, "check"));
    let problems = reads_everything_problems(&found, &listed);
    assert!(problems.is_empty(), "reads_everything.txt (openecraft/src/conventions; a line is `check <name> <milliseconds>`, slowest first, the times from `cargo bench -p openecraft-analysis --bench reads`):
{}", problems.join("
"));
}

#[test]
fn the_reads_guard_fails_an_unlisted_wrapper_and_a_stale_line() {
    let found = vec!["check a".to_string(), "check b".to_string()];
    let problems = reads_everything_problems(&found, &["check b".to_string(), "check c".to_string()]);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].starts_with("check a") && problems[1].starts_with("check c"));
    assert!(reads_everything_problems(&found, &found).is_empty());
    assert_eq!(listed_reads("# x
report r
check a
", "check"), ["check a"]);
}

/// The built-in checks and reports are registries of `openecraft-analysis`
/// (`docs/roadmap`, 2.45): the non-test code of core takes the reports and the analysis
/// it draws from its caller and names none of them.
#[test]
fn core_code_does_not_call_the_builtin_checks_and_reports() {
    const NAMES: [&str; 5] = ["with_builtin", "checks::builtin", "reports::builtin", "run_builtin", "Analysis::checked"];
    let src = core_src();
    let mut found = Vec::new();
    for file in rust_files(&src) {
        let rel = file.strip_prefix(&src).unwrap();
        let name = file.file_name().unwrap().to_string_lossy().to_string();
        if name == "tests.rs" || name == "testkit.rs" || rel.components().any(|c| c.as_os_str() == "tests") {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
            if let Some(name) = NAMES.iter().find(|name| line.contains(**name)) {
                found.push(format!("{}:{}: {name}", rel.display(), n + 1));
            }
        }
    }
    assert!(found.is_empty(), "core code must take the checks and reports from its caller:
{}", found.join("
"));
}

/// The ratchet of panes on `App` (`panes_on_app.txt`, roadmap 2.46): a pane takes the session and its own
/// state, not `&mut App`. A pane function on `App` that is not on the list fails the test, so does a count
/// that rose or fell (lower the number).
const PANES_ON_APP: &str = include_str!("panes_on_app.txt");

/// Pane functions of a source text that are methods of the app: `fn <name>_pane(&mut self, ui: &mut egui::Ui`.
/// Pane functions on `App`: `fn <name>_pane`, plus the two `pane_content` arms with other names
/// (`navigator`, `start_page`), whatever the line breaks and the spelling of `egui::Ui`.
fn app_panes(text: &str) -> usize {
    let code: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join(" ");
    let code = code.split_whitespace().collect::<Vec<_>>().join(" ").replace("( ", "(");
    code.split("fn ")
        .skip(1)
        .filter(|rest| {
            let name = rest.split('(').next().unwrap_or("");
            (name.ends_with("_pane") || name == "navigator" || name == "start_page")
                && (rest[name.len()..].starts_with("(&mut self, ui: &mut egui::Ui") || rest[name.len()..].starts_with("(&mut self, ui: &mut Ui"))
        })
        .count()
}

fn pane_problems(found: &BTreeMap<String, usize>, listed: &BTreeMap<String, usize>) -> Vec<String> {
    let mut problems = Vec::new();
    for (path, &n) in found {
        match listed.get(path) {
            None => problems.push(format!("{path}: {n} pane function(s) taking `&mut App`, not on the list: take the `Session` and the pane's own state instead")),
            Some(&l) if n > l => problems.push(format!("{path}: {n} pane functions on App, {l} listed: do not add panes that take `&mut App`")),
            Some(&l) if n < l => problems.push(format!("{path}: only {n} pane functions on App, {l} listed: lower the count in panes_on_app.txt to {n}")),
            _ => {}
        }
    }
    problems.extend(listed.iter().filter(|(p, _)| !found.contains_key(*p)).map(|(p, l)| format!("{p}: no pane function on App left, {l} listed: remove the line from panes_on_app.txt")));
    problems
}

#[test]
fn panes_taking_the_app_are_on_the_list() {
    let found: BTreeMap<String, usize> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p) && display(p).starts_with("openecraft/src/app"))
        .map(|p| (display(&p), app_panes(&std::fs::read_to_string(&p).unwrap())))
        .filter(|(_, n)| *n > 0)
        .collect();
    let problems = pane_problems(&found, &listed_writes(PANES_ON_APP, "panes_on_app.txt"));
    assert!(problems.is_empty(), "panes on App (openecraft/src/conventions/panes_on_app.txt):\n{}", problems.join("\n"));
}

#[test]
fn the_pane_ratchet_fails_a_new_pane_and_a_stale_count() {
    let text = "impl App {\n    pub(super) fn a_pane(&mut self, ui: &mut egui::Ui) {}\n    // fn b_pane(&mut self, ui: &mut egui::Ui)\n}\npub(super) fn c_pane(session: &mut Session, ui: &mut egui::Ui) {}
fn navigator(
    &mut self,
    ui: &mut Ui,
    idx: &Index) {}
fn start_page(&mut self, ui: &mut egui::Ui) {}
fn navigator_header(&mut self, ui: &mut egui::Ui) {}";
    assert_eq!(app_panes(text), 3);
    let listed = listed_writes("a.rs 2\nb.rs 1\n", "panes_on_app.txt");
    let found = BTreeMap::from([("a.rs".to_string(), 3), ("new.rs".to_string(), 1)]);
    assert_eq!(pane_problems(&found, &listed).len(), 3);
    assert!(pane_problems(&BTreeMap::from([("a.rs".to_string(), 1), ("b.rs".to_string(), 1)]), &listed)[0].contains("lower the count"));
    assert!(pane_problems(&listed, &listed).is_empty());
}

/// The servers a web editor starts with are set like the legal notice: in config.js
/// beside the page, by the Docker images and in the documentation.
#[test]
fn the_servers_of_a_web_editor_are_set_the_same_way_everywhere() {
    let read = |path: &str| std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}")).replace("\r\n", "\n");
    let writer = read("installer/docker/website-config.sh");
    let dockerfile = read("installer/docker/Dockerfile");
    let editor_image = dockerfile.split("AS editor-web").nth(1).and_then(|rest| rest.split("\nFROM ").next()).expect("the image of the web editor");
    let compose = read("installer/docker/compose.yaml");
    let docs = read("docs/installation.md");
    for (name, variable) in [("partsServer", "OPENECRAFT_PARTS_SERVER_URL"), ("projectServer", "OPENECRAFT_PROJECT_SERVER_URL")] {
        for config in ["openecraft/config.js", "website/config.js"] {
            let text = read(config);
            assert!(text.contains(&format!("\n    {name}: \"")) && text.contains(variable), "{config}: {name}");
        }
        assert!(writer.contains(&format!("setting(\"    \", \"{name}\", \"{variable}\")")), "website-config.sh: {name}");
        assert!(editor_image.contains(&format!("{variable}=")), "Dockerfile, editor-web: {variable}");
        assert!(compose.contains(&format!("{variable}: ${{{variable}:-}}")), "compose.yaml: {variable}");
        assert!(docs.contains(name) && docs.contains(variable), "docs/installation.md: {name}");
    }
}

/// JSON files are the one project store (ADR 0015, roadmap 3.24): no member keeps a
/// project in SQLite; only the parts server has a SQLite storage of its own.
#[test]
fn the_workspace_has_no_sqlite_project_store() {
    for src in source_dirs() {
        let krate = src.parent().unwrap();
        let manifest = std::fs::read_to_string(krate.join("Cargo.toml")).unwrap();
        assert!(!manifest.contains("openecraft-store-sqlite"), "{}", krate.display());
        if krate.ends_with("parts-server") {
            continue;
        }
        assert!(!manifest.lines().any(sqlite_dependency), "{} depends on SQLite", krate.display());
    }
}

/// A manifest line outside comments that names `rusqlite` or `libsqlite3-sys`.
fn sqlite_dependency(line: &str) -> bool {
    let code = line.split('#').next().unwrap_or_default();
    code.contains("rusqlite") || code.contains("libsqlite3-sys")
}

#[test]
fn sqlite_dependencies_are_found_in_every_manifest_form() {
    for line in ["rusqlite = \"0.32\"", "  rusqlite = { version = \"0.32\" }", "[dependencies.rusqlite]", "[target.'cfg(unix)'.dependencies.rusqlite]", "db = { package = \"rusqlite\", version = \"0.32\" }", "libsqlite3-sys = \"0.30\""] {
        assert!(sqlite_dependency(line), "{line}");
    }
    for line in ["# rusqlite was removed", "serde = \"1\"", "name = \"x\" # no rusqlite here"] {
        assert!(!sqlite_dependency(line), "{line}");
    }
}

#[test]
fn a_ratchet_list_names_its_file_and_takes_a_tab() {
    assert_eq!(listed_writes("a.rs\t3", "graphics_fields.txt")["a.rs"], 3);
    let panic = std::panic::catch_unwind(|| listed_writes("crates/x/src/a.rs", "graphics_fields.txt")).unwrap_err();
    let message = panic.downcast_ref::<String>().unwrap();
    assert!(message.starts_with("graphics_fields.txt: "), "{message}");
}

/// The ratchet of the function data read and written at a symbol (`function_fields.txt`, roadmap 2.19): a further placement
/// keeps none, so a reader goes through `Project::function_of` and a writer through `editable_function`. Counted per file:
/// `.function_text` and `.function_def` of any holder, `.values` of the holders [`SYMBOL_HOLDERS`].
const FUNCTION_FIELD_USES: &str = include_str!("function_fields.txt");

/// Names symbols usually go by (the last name before the field).
const SYMBOL_HOLDERS: [&str; 6] = ["s", "sym", "symbol", "inst", "edited", "symbols"];

/// The uses in a source text; `function_of(s).function_text` is read at the function and not counted.
fn function_field_uses(text: &str) -> usize {
    let uses = |code: &str, field: &str, holders: Option<&[&str]>| {
        code.match_indices(field)
            .filter(|(i, _)| !code[i + field.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '('))
            .filter(|(i, _)| !code[..*i].ends_with(')') && holders.is_none_or(|h| h.contains(&holder_name(code, *i))))
            .count()
    };
    text.lines().map(code_of).map(|code| uses(&code, ".function_text", None) + uses(&code, ".function_def", None) + uses(&code, ".values", Some(&SYMBOL_HOLDERS))).sum()
}

fn function_field_problems(found: &BTreeMap<String, usize>, listed: &BTreeMap<String, usize>) -> Vec<String> {
    let mut problems = Vec::new();
    for path in found.keys().chain(listed.keys()).collect::<BTreeSet<_>>() {
        let (n, l) = (found.get(path).copied().unwrap_or(0), listed.get(path).copied().unwrap_or(0));
        if n > l {
            problems.push(format!("{path}: {n} uses of function data at a symbol, {l} listed: a further placement holds none, so read through `Project::function_of(s)` and write to `Project::editable_function(id)`; a field of the same name of another type: raise the count in function_fields.txt"));
        } else if n < l {
            problems.push(format!("{path}: only {n} uses of function data at a symbol, {l} listed: lower the count in function_fields.txt (no line for 0)"));
        }
    }
    problems
}

#[test]
fn function_data_is_read_at_the_function_and_the_rest_is_on_the_list() {
    let found: BTreeMap<String, usize> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p))
        .map(|p| (display(&p), function_field_uses(&std::fs::read_to_string(&p).unwrap())))
        .filter(|(_, n)| *n > 0)
        .collect();
    let problems = function_field_problems(&found, &listed_writes(FUNCTION_FIELD_USES, "function_fields.txt"));
    assert!(problems.is_empty(), "function data guard (openecraft/src/conventions/function_fields.txt):\n{}", problems.join("\n"));
}

#[test]
fn the_function_data_guard_counts_symbols_and_skips_resolved_ones() {
    let text = "let t = &s.function_text;\nprj.pages[i].symbols[k].values.get(key);\nrow.function_def.clear();\n// s.function_text\nlet a = prj.function_of(s).function_text.clone();\ndevice.values.len();\ns.function_texts();";
    assert_eq!(function_field_uses(text), 3);
    let count = |n| BTreeMap::from([("a.rs".to_string(), n)]);
    assert!(function_field_problems(&count(2), &count(2)).is_empty());
    assert!(function_field_problems(&count(3), &count(2))[0].contains("3 uses"));
    assert!(function_field_problems(&BTreeMap::new(), &count(2))[0].contains("lower the count"));
}

/// The symbol of a further placement is no function: whether one is an overview is asked of the placed symbol.
#[test]
fn overviews_are_asked_of_the_placed_symbol() {
    let raw = |line: &str| line.contains("Func::Overview") && ["def.func", "d.func"].iter().any(|f| line.match_indices(f).any(|(i, _)| !line[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_')));
    let problems: Vec<String> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p))
        .flat_map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            text.lines().enumerate().filter(|(_, l)| raw(&code_of(l)) && !l.contains(".func(&")).map(|(i, _)| format!("{}:{}", display(&p), i + 1)).collect::<Vec<_>>()
        })
        .collect();
    assert!(problems.is_empty(), "use `s.func(&def)` instead of `def.func` to find overviews:\n{}", problems.join("\n"));
}

/// Roadmap 2.21 decision 5: the order of a strip or a plug and the blocks of a strip are on its
/// terminals and pins (`SymbolInst::sort_key`, `level`, `block`). `StripData::order`,
/// `StripData::levels` and `PlugData::order` of older files and clips are read where they are
/// upgraded alone: a line that names a strip or plug and reads `.order` or `.levels`, or builds
/// the row with `order:` or `levels:`.
#[test]
fn the_order_of_strips_and_plugs_is_read_by_the_upgrade_alone() {
    const UPGRADE: [&str; 5] = [
        "crates/openecraft-model/src/model.rs",
        "crates/openecraft-model/src/model/ops.rs",
        "crates/openecraft-model/src/model/terminal_order.rs",
        "crates/openecraft-model/src/model/terminal_blocks.rs",
        "crates/openecraft-design/src/macros.rs",
    ];
    let problems: Vec<String> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p) && !UPGRADE.contains(&display(p).as_str()))
        .flat_map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            text.lines().enumerate().filter(|(_, l)| reads_strip_order(&code_of(l))).map(|(i, _)| format!("{}:{}", display(&p), i + 1)).collect::<Vec<_>>()
        })
        .collect();
    assert!(problems.is_empty(), "the order of a strip or plug and the blocks of a strip are on its symbols: use `strips::terminals`, `move_before`, `set_order`, `set_level` or `plugs::pins`, `move_pin`:\n{}", problems.join("\n"));
}

/// Whether a line of code reads the order of a strip or plug row or the levels of a strip row
/// ([`the_order_of_strips_and_plugs_is_read_by_the_upgrade_alone`]).
fn reads_strip_order(code: &str) -> bool {
    let field = |name: &str| code.match_indices(name).any(|(i, _)| !code[i + name.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'));
    let names = |rows: &[&str]| rows.iter().any(|t| code.contains(t));
    (field(".order") && names(&["strips", "plugs", "StripData", "PlugData"]))
        || (field(".levels") && names(&["strips", "StripData"]))
        || (code.contains("order:") && names(&["StripData {", "PlugData {"]))
        || (field("levels") && names(&["StripData {"]))
}

/// Roadmap 2.21 decision 5, PR 4: the jumpers of a strip are links between its terminals
/// (`StripData::links`). `StripData::jumpers` and `StripData::jumper_kinds` of older files and clips
/// are read where they are upgraded alone.
#[test]
fn the_jumpers_by_number_are_read_by_the_upgrade_alone() {
    const UPGRADE: [&str; 3] = ["crates/openecraft-model/src/model/jumper_links.rs", "crates/openecraft-model/src/model/terminal_blocks.rs", "crates/openecraft-design/src/macros.rs"];
    let problems: Vec<String> = all_rust_files()
        .into_iter()
        .filter(|p| !is_test_file(p) && !UPGRADE.contains(&display(p).as_str()))
        .flat_map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            text.lines().enumerate().filter(|(_, l)| reads_jumper_numbers(&code_of(l))).map(|(i, _)| format!("{}:{}", display(&p), i + 1)).collect::<Vec<_>>()
        })
        .collect();
    assert!(problems.is_empty(), "the jumpers of a strip are links: use `strips::chains`, `jumper_numbers`, `set_jumper` or `set_jumper_kind`:\n{}", problems.join("\n"));
}

/// Whether a line of code reads the jumpers by number of a strip row ([`the_jumpers_by_number_are_read_by_the_upgrade_alone`]).
fn reads_jumper_numbers(code: &str) -> bool {
    [".jumpers", ".jumper_kinds"].iter().any(|f| code.match_indices(f).any(|(i, _)| !code[i + f.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')))
}

#[test]
fn the_jumper_guard_finds_the_fields_alone() {
    assert!(reads_jumper_numbers("for (k, n) in &data.jumpers {"));
    assert!(reads_jumper_numbers("data.jumper_kinds.get(&n)"));
    assert!(!reads_jumper_numbers("let jumpers = strips::strip_jumpers(prj, strip);"));
    assert!(!reads_jumper_numbers("jumpers.iter().map(|j| j.number)"));
}

#[test]
fn the_strip_order_guard_finds_reads_and_rows_only() {
    assert!(reads_strip_order("let o = &prj.strips[t].order;"));
    assert!(reads_strip_order("plugs.insert(t, PlugData { order: v });"));
    assert!(!reads_strip_order("let order: Vec<String> = crate::plugs::designations(prj, plug);"));
    assert!(!reads_strip_order("prj.strips.get(t).map(|d| d.order_number)"));
    assert!(reads_strip_order("prj.strips.entry(t).or_default().levels.insert(l, 2);"));
    assert!(reads_strip_order("strips.insert(t, StripData { levels, ..d });"));
    assert!(!reads_strip_order("let top = e.levels.iter().max();"));
    assert!(!reads_strip_order("bld::level_index(b, key).map(|li| b.levels[li].id)"));
}
