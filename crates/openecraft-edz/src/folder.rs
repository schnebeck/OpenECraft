//! Loose EPLAN catalogs. Paths from XML only select files indexed under the chosen directory.
//! A parts XML file of an unpacked EDZ file (`items/partxml/`) is read with its connection
//! points and drilling pattern (the files next to it) and the macros and pictures below
//! `items/`.
use crate::archive::{text, MACRO_EXTENSIONS};
use crate::{Edz, EdzFile};
use openecraft_core::symlib::ema;
use openecraft_parts::portal::AttachmentKind;
use openecraft_parts::Part;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Folder {
    pub macros: Vec<PathBuf>,
    xml: Vec<PathBuf>,
    pictures: Vec<PathBuf>,
    /// The other files (data sheets, manuals): attached to the parts that name them.
    documents: Vec<PathBuf>,
}

pub fn index(root: &Path) -> Result<Folder, String> {
    let mut folder = Folder::default();
    let mut dirs = vec![std::path::absolute(root).map_err(|e| e.to_string())?];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let t = entry.file_type().map_err(|e| e.to_string())?;
            let path = entry.path();
            if t.is_dir() {
                dirs.push(path);
            } else if t.is_file() {
                match path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
                    e if MACRO_EXTENSIONS.contains(&e) => folder.macros.push(path),
                    "xml" => folder.xml.push(path),
                    "png" | "jpg" | "jpeg" => folder.pictures.push(path),
                    _ => folder.documents.push(path),
                }
            }
        }
    }
    folder.documents.sort();
    folder.macros.sort();
    folder.xml.sort();
    folder.pictures.sort();
    Ok(folder)
}

/// The values of an attribute in an XML text (without unescaping).
fn attribute_values<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let key = format!("{name}=\"");
    text.match_indices(&key).filter_map(|(i, _)| text[i + key.len()..].split('"').next()).filter(|v| !v.is_empty()).collect()
}

/// The connection point, drilling pattern and accessory list documents the parts XML `text` refers to,
/// also the further drilling patterns of its parts (`constructionPosition` names), from
/// the XML files next to it named after a reference or a part (as in EDZ files:
/// `SIE.LOGO.connectionpoints.xml`, `SIE.LOGO_71.5x90.construction.xml`).
fn companions(path: &Path, source: &str) -> Vec<String> {
    companions_among(path, source, |prefixes| {
        let Some(entries) = path.parent().and_then(|dir| std::fs::read_dir(dir).ok()) else { return Vec::new() };
        entries.flatten().map(|e| e.path()).filter(|c| prefixes.iter().any(|p| lower_name(c).starts_with(p.as_str()))).collect()
    })
}

/// The file name of a path in lower case.
fn lower_name(path: &Path) -> String {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase()
}

/// [`companions`] among the files `candidates` gives for the lower case prefixes of
/// their names.
fn companions_among(path: &Path, source: &str, candidates: impl FnOnce(&[String]) -> Vec<PathBuf>) -> Vec<String> {
    let mut refs: Vec<(&str, &str)> = Vec::new();
    for (reference, definition) in [("P_ARTICLE_REF_TERMINAL_NAME", "P_PART_TERMINAL_NAME"), ("P_ARTICLE_REF_CONSTRUCTION_NAME", "P_PART_CONSTRUCTION_NAME")] {
        refs.extend(attribute_values(source, reference).into_iter().map(|v| (v, definition)));
    }
    refs.extend(pattern_refs(source).into_iter().map(|n| (n, "P_PART_CONSTRUCTION_NAME")));
    // Accessory lists (`<accessoryposition partnr>` names a list or a part).
    refs.extend(accessory_refs(source).into_iter().map(|n| (n, "P_PART_ACCESSORYLIST_NAME")));
    if refs.is_empty() {
        return Vec::new();
    }
    let prefixes: Vec<String> = refs.iter().map(|(r, _)| r.to_lowercase()).chain(attribute_values(source, "P_ARTICLE_PARTNR").into_iter().map(str::to_lowercase)).collect();
    let mut found = Vec::new();
    for candidate in candidates(&prefixes) {
        if candidate == path || !lower_name(&candidate).ends_with(".xml") {
            continue;
        }
        let Ok(data) = bytes(&candidate) else { continue };
        let doc = text(&data);
        // Definitions only: another part file would add its parts.
        if !doc.contains("P_ARTICLE_PARTNR") && refs.iter().any(|(r, definition)| doc.contains(&format!("{definition}=\"{r}\""))) {
            found.push(doc);
        }
    }
    found
}

/// The names the accessory positions of an EPLAN parts XML text give (`<accessoryposition
/// partnr="…">`): accessory lists or parts.
fn accessory_refs(text: &str) -> Vec<&str> {
    text.split("<accessoryposition").skip(1).filter_map(|tag| attribute_values(tag.split('>').next()?, " partnr").into_iter().next()).filter(|n| !n.trim().is_empty()).collect()
}

/// The names of the further drilling patterns the parts of an EPLAN parts XML text list
/// (`<constructionPosition name="…">`).
fn pattern_refs(text: &str) -> Vec<&str> {
    text.split("<constructionPosition").skip(1).filter_map(|tag| attribute_values(tag.split('>').next()?, " name").into_iter().next()).filter(|n| !n.trim().is_empty()).collect()
}

/// The directory to look for the macros and pictures of a parts XML file in: the EDZ
/// folder of `items/partxml/`, otherwise the file's own directory.
fn catalog_root(path: &Path) -> Option<&Path> {
    let dir = path.parent()?;
    let named = |p: &Path, n: &str| p.file_name().and_then(|f| f.to_str()).is_some_and(|f| f.eq_ignore_ascii_case(n));
    match dir.parent() {
        Some(items) if named(dir, "partxml") && named(items, "items") => items.parent(),
        _ => Some(dir),
    }
}

/// Whether `name` is one plain folder or file name: not empty, `.` or `..`, and no drive
/// or root (on Windows `C:` replaces the whole path in `join`).
fn plain(name: &str) -> bool {
    matches!(Path::new(name).components().collect::<Vec<_>>().as_slice(), [std::path::Component::Normal(c)] if *c == name)
}

/// The names in the folders [`below`] looks through, each folder listed once: the
/// references of a catalog lead through the same folders again and again, and on a slow
/// file system (a network share, a mounted folder) every listing takes long.
#[derive(Default)]
struct Listings {
    /// The names in a folder; `None` for one that cannot be listed.
    names: HashMap<PathBuf, Option<Vec<String>>>,
    /// How many folders were listed.
    listed: usize,
}

impl Listings {
    /// The entry of `dir` named `name`: of that very name, otherwise the first whose name
    /// differs only in case. In a folder that cannot be listed, only that very name.
    fn child(&mut self, dir: &Path, name: &str) -> Option<PathBuf> {
        if !self.names.contains_key(dir) {
            self.listed += 1;
            let names = std::fs::read_dir(dir).ok().map(|d| d.flatten().filter_map(|e| e.file_name().into_string().ok()).collect());
            self.names.insert(dir.to_path_buf(), names);
        }
        let Some(names) = &self.names[dir] else {
            let exact = dir.join(name);
            return exact.exists().then_some(exact);
        };
        let lower = name.to_lowercase();
        let found = names.iter().find(|n| *n == name).or_else(|| names.iter().find(|n| n.to_lowercase() == lower))?;
        Some(dir.join(found))
    }
}

/// The file a reference (`$(MD_MACROS)\Vendor\Group\x.ema`) names below `dir`, its path
/// compared without case; only files with one of the `extensions`. The folders that end
/// `dir` and begin the reference are skipped (`Vendor/Group` for a catalog in
/// `…/Vendor/Group`), so the file found is always below `dir`. The folders are listed
/// through `listings`.
fn below(dir: &Path, reference: &str, prefix: &str, extensions: &[&str], listings: &mut Listings) -> Option<PathBuf> {
    let normalized = reference.replace('\\', "/");
    let relative = normalized.get(..prefix.len()).filter(|p| p.eq_ignore_ascii_case(prefix)).map_or(normalized.as_str(), |_| &normalized[prefix.len()..]);
    let names: Vec<&str> = relative.split('/').collect();
    if !names.iter().all(|n| plain(n)) {
        return None;
    }
    let extension = Path::new(names.last()?).extension()?.to_str()?;
    if !extensions.iter().any(|e| e.eq_ignore_ascii_case(extension)) {
        return None;
    }
    let folders: Vec<&str> = dir
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(name) => name.to_str(),
            _ => None,
        })
        .collect();
    (0..names.len().min(folders.len() + 1))
        .rev()
        .filter(|&skip| folders[folders.len() - skip..].iter().zip(&names[..skip]).all(|(f, n)| f.eq_ignore_ascii_case(n)))
        .find_map(|skip| names[skip..].iter().try_fold(dir.to_path_buf(), |at, name| listings.child(&at, name)).filter(|p| p.is_file()))
}

/// Whether `path` ends with the lowercase path `relative`.
fn ends_with(path: &Path, relative: &str) -> bool {
    path.to_string_lossy().replace('\\', "/").to_lowercase().ends_with(&format!("/{relative}"))
}

/// Adds the file a reference names [`below`] `dir` to `files`, unless one of them has its
/// path already. A file of the same name elsewhere doesn't count: `A\x.ema` and
/// `B\x.ema` are different macros.
fn add_below(files: &mut Vec<PathBuf>, dir: &Path, reference: &str, prefix: &str, extensions: &[&str], listings: &mut Listings) {
    let normalized = reference.replace('\\', "/").to_lowercase();
    let relative = normalized.strip_prefix(prefix).unwrap_or(&normalized);
    if files.iter().any(|p| ends_with(p, relative)) {
        return;
    }
    if let Some(file) = below(dir, reference, prefix, extensions, listings).filter(|f| !files.contains(f)) {
        files.push(file);
    }
}

/// The picture files the parts of an EPLAN parts XML text name (`P_ARTICLE_PICTUREFILE`):
/// part number and picture reference.
fn picture_refs(text: &str) -> Vec<(String, String)> {
    article_refs(text, "P_ARTICLE_PICTUREFILE")
}

/// The documents of the EDZ file the parts of an EPLAN parts XML text name
/// (`P_ARTICLE_EXTERNAL_DOCUMENT_2="$(MD_DOCUMENTS)\\x.pdf"`): part number and reference;
/// links to web pages are read with the part.
fn document_refs(text: &str) -> Vec<(String, String)> {
    let Ok(root) = openecraft_parts::xml::parse(text.trim_start_matches('\u{feff}')) else { return Vec::new() };
    let mut parts = Vec::new();
    root.descendants("part", &mut parts);
    let mut refs = Vec::new();
    for p in parts {
        for (variant, number) in variants(p) {
            for (name, value) in p.attributes.iter().chain(variant.into_iter().flat_map(|v| v.attributes.iter())) {
                let reference = value.split('\n').next().unwrap_or_default().trim();
                if name.starts_with("P_ARTICLE_EXTERNAL_DOCUMENT_") && reference.to_lowercase().starts_with("$(md_documents)") && !refs.iter().any(|(n, r)| *n == number && r == reference) {
                    refs.push((number.clone(), reference.to_string()));
                }
            }
        }
    }
    refs
}

/// Each variant of a `<part>` (none for a part without variants) with the part number the import
/// gives it ([`openecraft_parts::variant_numbers`]).
fn variants(part: &openecraft_parts::xml::Element) -> Vec<(Option<&openecraft_parts::xml::Element>, String)> {
    let numbers = openecraft_parts::variant_numbers(part).into_iter().map(|(_, n)| n);
    let elements: Vec<_> = part.all("variant").map(Some).collect();
    if elements.is_empty() { vec![None] } else { elements }.into_iter().zip(numbers).filter(|(_, n)| !n.is_empty()).collect()
}

/// The files the parts of an EPLAN parts XML text name in `attribute` (on the part or
/// a variant): part number and reference.
fn article_refs(text: &str, attribute: &str) -> Vec<(String, String)> {
    let Ok(root) = openecraft_parts::xml::parse(text.trim_start_matches('\u{feff}')) else { return Vec::new() };
    let mut parts = Vec::new();
    root.descendants("part", &mut parts);
    let mut refs = Vec::new();
    for p in parts {
        for (variant, number) in variants(p) {
            // A variant's own file, otherwise the part's, otherwise that of another variant.
            let file = variant.and_then(|v| v.attribute(attribute)).or_else(|| p.attribute(attribute)).or_else(|| p.all("variant").find_map(|v| v.attribute(attribute)));
            if let Some(file) = file {
                refs.push((number, file.to_string()));
            }
        }
    }
    refs
}

/// Fails for a file [`bytes`] would not read.
fn readable(path: &Path) -> Result<(), String> {
    if path.metadata().map_err(|e| e.to_string())?.len() > 64 << 20 {
        return Err(format!("{} exceeds 64 MiB", path.display()));
    }
    std::fs::File::open(path).map(drop).map_err(|e| format!("{}: {e}", path.display()))
}

/// The content of a file of at most 64 MiB.
pub fn bytes(path: &Path) -> Result<Vec<u8>, String> {
    readable(path)?;
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn decode_file(path: &Path) -> Result<Vec<ema::Variant>, String> {
    ema::decode(&text(&bytes(path)?))
}

/// Read the selected file. Loose catalogs resolve companion EMAs in their own directory.
/// Browser file selections have no local absolute path and use the catalog data alone.
pub fn read_file(path: &Path, data: &[u8]) -> Result<Edz, String> {
    read_with_library(path, data, &[])
}

pub fn read_with_library(path: &Path, data: &[u8], mappings: &[openecraft_core::symlib::UserSymbol]) -> Result<Edz, String> {
    if crate::is_edz(data) {
        return crate::archive::read_with_library(data, mappings);
    }
    let article = Article::new(path, data)?;
    let all: Vec<usize> = (0..article.parts.len()).collect();
    article.load(&all, mappings)
}

/// A parts XML file read in pieces: its parts at once, without their macros, pictures
/// and 3D models, which [`Article::load`] adds to the parts asked for. A catalog of many
/// parts with large macros so never needs to be in memory whole.
pub struct Article {
    path: PathBuf,
    /// The parts of the file without the data of their files.
    pub parts: Vec<Part>,
    catalog: std::sync::Arc<Folder>,
    pictures: Vec<(String, String)>,
    models: Vec<(String, String)>,
    documents: Vec<(String, String)>,
    /// Macros read and decoded by [`Article::load`], the last used at the end: the parts
    /// of a family that share one macro, loaded one number at a time, decode it once.
    macros: std::cell::RefCell<Macros>,
}

/// The macros [`Article::load`] keeps and the symbol mappings they were decoded with.
#[derive(Default)]
struct Macros {
    mappings: Vec<openecraft_core::symlib::UserSymbol>,
    decoded: Vec<Macro>,
}

/// A macro file, the reference that named it (normalised as the identity of its
/// symbols), its bytes and its decoded variants.
type Macro = (PathBuf, String, Vec<u8>, Vec<openecraft_parts::Shared<serde_json::Value>>);
/// Most macros [`Article::load`] keeps decoded between calls.
const CACHED_MACROS: usize = 8;
/// Most bytes of the macro files [`Article::load`] keeps between calls (the last one
/// is always kept). The decoded variants are not counted: as JSON they can be several
/// times larger, which [`CACHED_MACROS`] bounds.
const CACHED_BYTES: usize = 16 * 1024 * 1024;

impl Article {
    /// The parts of a parts XML file (`path`, `data`). Loose catalogs resolve companion
    /// EMAs in their own directory; a macro that cannot be read fails here already.
    /// Browser file selections have no local absolute path and use the catalog data alone.
    pub fn new(path: &Path, data: &[u8]) -> Result<Article, String> {
        let local = path.is_absolute() && path.extension().is_some_and(|s| s.eq_ignore_ascii_case("xml"));
        let source = text(data);
        let parts = if local && openecraft_parts::is_eplan_xml(&source) {
            let docs: Vec<String> = std::iter::once(source.clone()).chain(companions(path, &source)).collect();
            let mut parts = openecraft_parts::from_eplan_documents(&docs.iter().map(String::as_str).collect::<Vec<_>>())?;
            for p in &mut parts {
                p.migrate_tech_data();
            }
            parts
        } else {
            crate::import(data)?
        };
        let pictures = if local { picture_refs(&source) } else { Vec::new() };
        let models = if local { article_refs(&source, "P_ARTICLE_MACRO") } else { Vec::new() };
        let documents = if local { document_refs(&source) } else { Vec::new() };
        let mut catalog = Folder::default();
        if local && (parts.iter().any(|p| !p.eplan_macro.is_empty()) || !pictures.is_empty() || !models.is_empty()) {
            let parent = path.parent().ok_or("Missing catalog directory")?;
            let root = catalog_root(path).unwrap_or(parent);
            if root != parent {
                catalog = index(root)?;
            } else {
                for entry in std::fs::read_dir(parent).map_err(|e| e.to_string())? {
                    let entry = entry.map_err(|e| e.to_string())?;
                    let candidate = entry.path();
                    if entry.file_type().map_err(|e| e.to_string())?.is_file() {
                        match candidate.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
                            e if MACRO_EXTENSIONS.contains(&e) => catalog.macros.push(candidate),
                            "png" | "jpg" | "jpeg" => catalog.pictures.push(candidate),
                            _ => (),
                        }
                    }
                }
                // A catalog of several folders names files in the folders below it: each
                // folder is listed once, each reference looked for once (the parts of a
                // family share theirs).
                let mut listings = Listings::default();
                let key = |r: &str| r.replace('\\', "/").to_ascii_lowercase();
                let mut seen = HashSet::new();
                let macros = parts.iter().map(|p| p.eplan_macro.as_str()).chain(models.iter().map(|(_, r)| r.as_str()));
                for reference in macros.filter(|r| !r.is_empty() && seen.insert(key(r))) {
                    add_below(&mut catalog.macros, parent, reference, "$(md_macros)/", &MACRO_EXTENSIONS, &mut listings);
                }
                let mut seen = HashSet::new();
                for (_, reference) in pictures.iter().filter(|(_, r)| seen.insert(key(r))) {
                    add_below(&mut catalog.pictures, parent, reference, "$(md_img)/", &["png", "jpg", "jpeg"], &mut listings);
                }
            }
        }
        let article = Article { path: path.to_path_buf(), parts, catalog: catalog.into(), pictures, models, documents, macros: Default::default() };
        // The macros and models are read later: one too large to read fails now.
        let macros = article.parts.iter().map(|p| p.eplan_macro.as_str()).filter(|m| !m.is_empty());
        let models = article.models.iter().filter(|(n, _)| article.parts.iter().any(|p| &p.number == n)).map(|(_, r)| r.as_str());
        // Each file once: the parts of a family share their macro.
        let mut checked = std::collections::HashSet::new();
        for reference in macros.chain(models) {
            if let Ok(file) = article.catalog.resolve(reference, path) {
                if checked.insert(file) {
                    readable(file)?;
                }
            }
        }
        Ok(article)
    }

    /// The parts `indices` of [`Article::parts`] (in this order, all parts of a number
    /// at once) with their pictures, 3D models and decoded macros, and their files.
    /// The decoded macros are kept between calls with the same `mappings`.
    pub fn load(&self, indices: &[usize], mappings: &[openecraft_core::symlib::UserSymbol]) -> Result<Edz, String> {
        let (path, catalog) = (self.path.as_path(), &self.catalog);
        let mut parts: Vec<Part> = indices.iter().map(|&i| self.parts[i].clone()).collect();
        let mut files = Vec::new();
        for (number, reference) in &self.pictures {
            let Some(part) = parts.iter_mut().find(|p| &p.number == number) else { continue };
            let Ok(file) = Folder::pick(&catalog.pictures, reference, "$(md_img)/", path) else { continue };
            let Ok(data) = bytes(file) else { continue };
            if let Some(picture) = crate::picture::thumbnail(&data) {
                part.picture = picture;
            }
            files.push(EdzFile { part: number.clone(), name: file.file_name().unwrap_or_default().to_string_lossy().into_owned(), kind: AttachmentKind::Image, data });
        }
        // The documents of the parts (data sheets, manuals), as an EDZ file attaches them.
        for (number, reference) in &self.documents {
            if !parts.iter().any(|p| &p.number == number) {
                continue;
            }
            let Ok(file) = Folder::pick(&catalog.documents, reference, "$(md_documents)/", path) else { continue };
            let Ok(data) = bytes(file) else { continue };
            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if !files.iter().any(|f: &EdzFile| &f.part == number && f.name == name) {
                files.push(EdzFile { part: number.clone(), kind: AttachmentKind::guess(&name), name, data });
            }
        }
        // The 3D macros of the parts give their models and are attached.
        for (number, reference) in &self.models {
            let Some(part) = parts.iter_mut().find(|p| &p.number == number && p.model_3d.is_none()) else { continue };
            let Some(file) = catalog.model(reference, path, part) else { continue };
            let data = match bytes(file) {
                Ok(data) => data,
                Err(error) => {
                    part.eplan_variants.push(serde_json::json!({"source": reference, "error": error}).into());
                    continue;
                }
            };
            match crate::layout::model(&text(&data)) {
                Ok(Some(mesh)) => part.model_3d = Some(mesh.into()),
                Ok(None) => {}
                Err(error) => part.eplan_variants.push(serde_json::json!({"source": reference, "error": error}).into()),
            }
            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if !files.iter().any(|f| &f.part == number && f.name == name) {
                files.push(EdzFile { part: number.clone(), name, kind: AttachmentKind::Other, data });
            }
        }
        let mut macros = self.macros.borrow_mut();
        if macros.mappings != mappings {
            *macros = Macros { mappings: mappings.to_vec(), decoded: Vec::new() };
        }
        let cache = &mut macros.decoded;
        for part in parts.iter_mut().filter(|p| !p.eplan_macro.is_empty()) {
            let source = match catalog.resolve(&part.eplan_macro, path) {
                Ok(source) => source,
                Err(error) => {
                    part.eplan_variants.push(serde_json::json!({"source":part.eplan_macro,"error":error}).into());
                    continue;
                }
            };
            let identity = part.eplan_macro.replace('\\', "/").to_lowercase();
            match cache.iter().position(|m| m.0 == source && m.1 == identity) {
                Some(i) => {
                    let used = cache.remove(i);
                    cache.push(used);
                }
                None => {
                    // A macro too large to read is noted on the part: the others of the
                    // catalog are read.
                    let data = match bytes(source) {
                        Ok(data) => data,
                        Err(error) => {
                            part.eplan_variants.push(serde_json::json!({"source":part.eplan_macro,"error":error}).into());
                            continue;
                        }
                    };
                    let converted = match ema::decode_source(&text(&data), Some(&part.eplan_macro), mappings) {
                        Ok(v) => v.iter().map(|v| openecraft_parts::Shared::new(serde_json::json!(v))).collect(),
                        Err(e) => vec![serde_json::json!({"source":source,"error":e}).into()],
                    };
                    cache.push((source.to_path_buf(), identity, data, converted));
                    while cache.len() > 1 && (cache.len() > CACHED_MACROS || cache.iter().map(|m| m.2.len()).sum::<usize>() > CACHED_BYTES) {
                        cache.remove(0);
                    }
                }
            }
            let (_, _, data, variants) = cache.last().expect("the macro just used");
            // Notes on the 3D macro stay after the representations of the 2D one.
            part.eplan_variants = variants.iter().chain(&part.eplan_variants).cloned().collect();
            part.mounting_data.rail = part.effective_rail_mount();
            files.push(EdzFile {
                part: part.number.clone(),
                name: source.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                kind: AttachmentKind::Other,
                data: data.clone(),
            });
        }
        Ok(Edz { parts, files })
    }
}

/// An EDZ archive unpacked to a folder ([`crate::unpack_to`]), read a few of its parts
/// XML files at a time ([`Unpacked::article`]): the folder is listed once, however many
/// parts it holds, and only the parts of one piece with their macros are in memory.
pub struct Unpacked {
    catalog: std::sync::Arc<Folder>,
    /// The XML files with their lower case names, sorted by them.
    names: Vec<(String, PathBuf)>,
}

impl Unpacked {
    pub fn new(root: &Path) -> Result<Unpacked, String> {
        let catalog = index(root)?;
        let mut names: Vec<(String, PathBuf)> = catalog.xml.iter().map(|p| (lower_name(p), p.clone())).collect();
        names.sort();
        Ok(Unpacked { catalog: catalog.into(), names })
    }

    /// The XML files of the folder but the manifest, in the order of their names: the
    /// parts files among them and the connection point and drilling pattern files that
    /// [`Unpacked::article`] skips.
    pub fn files(&self) -> Vec<&Path> {
        self.names.iter().filter(|(n, _)| n != "manifest.xml").map(|(_, p)| p.as_path()).collect()
    }

    /// The parts of the parts XML files `paths` without the data of their files, which
    /// [`Article::load`] adds. Files without parts (connection points, drilling patterns:
    /// read as companions of their parts) and other XML files are skipped.
    pub fn article(&self, paths: &[&Path]) -> Result<Article, String> {
        let mut docs = Vec::new();
        let mut pictures = Vec::new();
        let mut models = Vec::new();
        let mut documents = Vec::new();
        for path in paths {
            let source = text(&bytes(path)?);
            if !source.contains("P_ARTICLE_PARTNR") || !openecraft_parts::is_eplan_xml(&source) {
                continue;
            }
            let found = companions_among(path, &source, |prefixes| {
                let mut found = Vec::new();
                for p in prefixes {
                    let start = self.names.partition_point(|(n, _)| n.as_str() < p.as_str());
                    found.extend(self.names[start..].iter().take_while(|(n, _)| n.starts_with(p.as_str())).map(|(_, path)| path.clone()));
                }
                found.sort();
                found.dedup();
                found
            });
            pictures.extend(picture_refs(&source));
            models.extend(article_refs(&source, "P_ARTICLE_MACRO"));
            documents.extend(document_refs(&source));
            docs.push(source);
            docs.extend(found);
        }
        let mut parts = openecraft_parts::from_eplan_documents(&docs.iter().map(String::as_str).collect::<Vec<_>>())?;
        for p in &mut parts {
            p.migrate_tech_data();
        }
        let path = paths.first().map_or_else(PathBuf::new, |p| p.to_path_buf());
        Ok(Article { path, parts, catalog: self.catalog.clone(), pictures, models, documents, macros: Default::default() })
    }
}

impl Folder {
    fn resolve(&self, reference: &str, article: &Path) -> Result<&Path, String> {
        Self::pick(&self.macros, reference, "$(md_macros)/", article).map_err(|missing| if missing { format!("Missing EMA {reference}") } else { format!("Ambiguous EMA {reference}") })
    }

    /// The 3D macro a part names (`P_ARTICLE_MACRO`); one that is not found is noted on
    /// the part like a missing macro.
    fn model(&self, reference: &str, article: &Path, part: &mut openecraft_parts::Part) -> Option<&Path> {
        self.resolve(reference, article).map_err(|error| part.eplan_variants.push(serde_json::json!({"source": reference, "error": error}).into())).ok()
    }

    /// The file of `files` a reference (`$(MD_MACROS)\Siemens\x.ema`) names: by its
    /// path, otherwise the only one of that name next to the article or anywhere. The
    /// error tells a missing file (true) from an ambiguous name.
    fn pick<'a>(files: &'a [PathBuf], reference: &str, prefix: &str, article: &Path) -> Result<&'a Path, bool> {
        let normalized = reference.replace('\\', "/").to_lowercase();
        let relative = normalized.strip_prefix(prefix).unwrap_or(&normalized);
        let file = relative.rsplit('/').next().unwrap_or(relative);
        let matching: Vec<_> =
            files.iter().filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(file))).collect();
        let exact: Vec<_> = matching.iter().filter(|p| ends_with(p, relative)).collect();
        if let [p] = exact.as_slice() {
            return Ok(p.as_path());
        }
        let sibling: Vec<_> = matching.iter().filter(|p| p.parent() == article.parent()).collect();
        if let [p] = sibling.as_slice() {
            return Ok(p.as_path());
        }
        match matching.as_slice() {
            [p] => Ok(p.as_path()),
            [] => Err(true),
            _ => Err(false),
        }
    }

    /// Load only a selected article. Per-product XML takes priority over aggregate catalogs.
    pub fn part(&self, number: &str) -> Result<Edz, String> {
        self.part_with_library(number, &[])
    }

    pub fn part_with_library(&self, number: &str, mappings: &[openecraft_core::symlib::UserSymbol]) -> Result<Edz, String> {
        let mut found = Vec::new();
        for path in &self.xml {
            let source = text(&bytes(path)?);
            // A further variant's number (`<part number>-V2`) is in no file.
            let named = number.rsplit_once("-V").map_or(number, |(partnr, _)| partnr);
            if !source.contains(named) || !openecraft_parts::is_eplan_xml(&source) {
                continue;
            }
            let parts = openecraft_parts::from_eplan_xml(&source).map_err(|e| format!("{}: {e}", path.display()))?;
            let count = parts.len();
            for p in parts.into_iter().filter(|p| p.number == number) {
                found.push((count, path, p, source.clone()));
            }
        }
        found.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
        let mut iter = found.into_iter();
        let (_, source, mut part, article) = iter.next().ok_or_else(|| format!("Unknown part {number}"))?;
        let conflicting: Vec<_> = iter.filter(|(_, _, p, _)| p != &part).map(|(_, path, _, _)| path.display().to_string()).collect();
        // The connection points and drilling pattern of the chosen article.
        let others = companions(source, &article);
        if !others.is_empty() {
            let docs: Vec<&str> = std::iter::once(article.as_str()).chain(others.iter().map(String::as_str)).collect();
            let parts = openecraft_parts::from_eplan_documents(&docs).map_err(|e| format!("{}: {e}", source.display()))?;
            if let Some(p) = parts.into_iter().find(|p| p.number == number) {
                part = p;
            }
        }
        let mut files = Vec::new();
        if !part.eplan_macro.is_empty() {
            let path = self.resolve(&part.eplan_macro, source)?;
            let data = bytes(path)?;
            let variants = ema::decode_source(&text(&data), Some(&part.eplan_macro), mappings)?;
            part.eplan_variants = variants.iter().map(|v| serde_json::json!(v).into()).collect();
            part.mounting_data.rail = part.effective_rail_mount();
            files.push(EdzFile {
                part: number.into(),
                name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                kind: AttachmentKind::Other,
                data,
            });
        }
        if let Some((_, reference)) = picture_refs(&article).into_iter().find(|(n, _)| n == number) {
            if let Some(data) = Self::pick(&self.pictures, &reference, "$(md_img)/", source).ok().and_then(|p| bytes(p).ok()) {
                part.picture = crate::picture::thumbnail(&data).unwrap_or_default();
            }
        }
        if let Some((_, reference)) = article_refs(&article, "P_ARTICLE_MACRO").into_iter().find(|(n, _)| n == number).filter(|_| part.model_3d.is_none()) {
            if let Some(file) = self.model(&reference, source, &mut part) {
                match crate::layout::model(&text(&bytes(file)?)) {
                    Ok(Some(mesh)) => part.model_3d = Some(mesh.into()),
                    Ok(None) => {}
                    Err(error) => part.eplan_variants.push(serde_json::json!({"source": reference, "error": error}).into()),
                }
            }
        }
        if !conflicting.is_empty() {
            part.eplan_variants.push(serde_json::json!({"article":source,"conflicting_catalogs":conflicting}).into());
        }
        part.migrate_tech_data();
        Ok(Edz { parts: vec![part], files })
    }
}

#[cfg(test)]
mod tests;
