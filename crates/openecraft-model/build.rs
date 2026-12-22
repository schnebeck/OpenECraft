//! Writes the table of the shipped symbol files that `symbols::shipped` includes: every
//! folder of `library/` with a `symbol/` folder, its `symbol.order.json`, its
//! `symbol.aliases.json` and the files in it (roadmap 3.32). The files are embedded without the white space between their tokens; the
//! files of the folder stay one property per line.

use std::fmt::Write;
use std::path::{Path, PathBuf};

fn sorted(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.map(|entry| entry.expect("library").path()).collect();
    paths.sort();
    paths
}

/// The JSON text `text` without the white space outside its strings; every other byte stays.
fn minified(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut in_string, mut escaped) = (false, false);
    for c in text.chars() {
        if in_string {
            out.push(c);
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
        } else if !c.is_whitespace() {
            in_string = c == '"';
            out.push(c);
        }
    }
    out
}

/// `file` minified into `out` (same path below `root`): the path to include.
fn embedded(root: &Path, out: &Path, file: &Path) -> PathBuf {
    let text = std::fs::read_to_string(file).expect("symbol file");
    let target = out.join(file.strip_prefix(root).expect("below library"));
    std::fs::create_dir_all(target.parent().expect("folder")).expect("folder");
    let text = minified(&text);
    if std::fs::read_to_string(&target).ok().as_deref() != Some(text.as_str()) {
        std::fs::write(&target, text).expect("embedded symbol file");
    }
    target
}

fn main() {
    let root = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir")).join("library");
    let out_dir = Path::new(&std::env::var("OUT_DIR").expect("out dir")).to_path_buf();
    let out = out_dir.join("library");
    println!("cargo:rerun-if-changed=library");
    let mut table = String::from("&[\n");
    for folder in sorted(&root).into_iter().filter(|path| path.join("symbol").is_dir()) {
        let standard = folder.file_name().expect("folder").to_string_lossy().to_string();
        let order = folder.join("symbol.order.json");
        let included = |file: PathBuf| if file.is_file() { format!("include_str!({:?})", embedded(&root, &out, &file)) } else { "\"[]\"".to_string() };
        let (order, aliases) = (included(order), included(folder.join("symbol.aliases.json")));
        writeln!(table, "    ({standard:?}, {order}, {aliases}, &[").unwrap();
        for file in sorted(&folder.join("symbol")) {
            let name = file.file_name().expect("file").to_string_lossy().to_string();
            if let Some(stem) = name.strip_suffix(".json") {
                writeln!(table, "        ({stem:?}, include_str!({:?})),", embedded(&root, &out, &file)).unwrap();
            }
        }
        table.push_str("    ]),\n");
    }
    table.push(']');
    std::fs::write(out_dir.join("symbols.rs"), table).expect("symbols.rs");
}
