//! A parts folder as a ZIP archive (plan 3.10, #1071): the export and import of a catalog of the
//! parts server. The archive holds the folder as it is on disk (`catalog.json`, `parts/`,
//! `files/`) without its `.cache/`. [`unpack`] also takes it one folder down (the archive a file
//! manager makes of the folder) and puts it into a [`MemoryFs`], never on a disk.

use super::layout::{rel_path, walk_listed};
use super::parts_folder::{self, FileFinding, CATALOG, FILES, PARTS};
use crate::fsys::{FileSystem, MemoryFs};
use crate::zip::{read_zip, ZipWriter};
use openecraft_i18n::{tr, tr_fmt};
use openecraft_parts::portal::Catalog;
use openecraft_parts::Part;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// Most files an archive holds: the count of a ZIP archive without its 64-bit extension.
pub const MAX_FILES: usize = u16::MAX as usize;

/// The archive of the parts folder `dir`: `catalog.json` and the files below `parts/` and
/// `files/`, in the order of their paths, dated `date` (`YYYY-MM-DD`). Refuses a folder of more
/// than [`MAX_FILES`] files or 4 GB.
pub fn pack(fs: &dyn FileSystem, dir: &Path, date: &str) -> Result<Vec<u8>, String> {
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    if fs.is_file(&dir.join(CATALOG)) {
        files.push((CATALOG.into(), dir.join(CATALOG)));
    }
    for top in [PARTS, FILES] {
        files.extend(walk_listed(fs, &dir.join(top)).into_iter().map(|(path, _)| (rel_path(dir, &path), path)));
    }
    files.sort();
    if files.len() > MAX_FILES {
        return Err(tr_fmt!("The archive would hold {} files, more than {}", files.len(), MAX_FILES));
    }
    let mut zip = ZipWriter::new(date);
    let mut size = 0usize;
    for (rel, path) in files {
        let bytes = fs.read(&path).map_err(|e| format!("{rel}: {e}"))?;
        size += bytes.len();
        if size > u32::MAX as usize {
            return Err(tr("The archive would be larger than 4 GB").into());
        }
        zip.add(&rel, &bytes);
    }
    Ok(zip.finish())
}

/// A parts folder unpacked from an archive into memory.
pub struct Unpacked {
    pub fs: MemoryFs,
    pub dir: PathBuf,
}

#[derive(Deserialize)]
struct Head {
    #[serde(default)]
    catalog: Catalog,
}

impl Unpacked {
    /// The findings of the quality gate over the folder ([`parts_folder::check`]).
    pub fn check(&self, shared: bool) -> Vec<FileFinding> {
        parts_folder::check(&self.fs, &self.dir, shared)
    }

    /// The catalog of its `catalog.json`; none without one or when it does not read.
    pub fn catalog(&self) -> Option<Catalog> {
        let bytes = self.fs.read(&self.dir.join(CATALOG)).ok()?;
        serde_json::from_slice::<Head>(&bytes).ok().map(|head| head.catalog)
    }

    /// The parts with the path of their file, as their files hold them: the files beside them
    /// put in, the licence of the catalog not given to a part that names none (the gate gives
    /// it, [`Unpacked::check`]). A file that holds no part is left out.
    pub fn parts(&self) -> Vec<(String, Part)> {
        let mut out = Vec::new();
        for (path, _) in walk_listed(&self.fs, &self.dir.join(PARTS)) {
            let rel = rel_path(&self.dir, &path);
            if rel.ends_with(".json") {
                out.extend(parts_folder::read_parts(&self.fs, &self.dir, &rel, "").into_iter().map(|part| (rel.clone(), part)));
            }
        }
        // A variant stays after the part whose file it is in.
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Gives `catalog.json` the licence `licence` when it names none (or there is no
    /// `catalog.json`): the licence the gate gives a part that names none ([`Unpacked::check`]),
    /// that of the catalog the parts go into. A `catalog.json` that does not read stays.
    pub fn default_licence(&self, licence: &str) -> Result<(), String> {
        let path = self.dir.join(CATALOG);
        let mut head = match self.fs.read(&path) {
            Ok(bytes) => match serde_json::from_slice::<serde_json::Value>(&bytes) {
                Ok(head) if head.is_object() => head,
                _ => return Ok(()),
            },
            Err(_) => serde_json::json!({}),
        };
        let named = head.pointer("/catalog/licence").and_then(|l| l.as_str()).is_some_and(|l| !l.trim().is_empty());
        if licence.trim().is_empty() || named {
            return Ok(());
        }
        let Some(catalog) = head.as_object_mut().map(|o| o.entry("catalog").or_insert_with(|| serde_json::json!({}))).and_then(|c| c.as_object_mut()) else {
            return Ok(());
        };
        catalog.insert("licence".into(), licence.into());
        self.fs.write(&path, &serde_json::to_vec_pretty(&head).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }

    /// The content of a file of the folder by its path (an attachment's id below `files/`).
    pub fn file(&self, rel: &str) -> Option<Vec<u8>> {
        self.fs.read(&self.dir.join(rel)).ok()
    }
}

/// The parts folder of the archive `bytes`, in memory. The folder is the top of the archive, or
/// its only folder when the top holds no `catalog.json` and no `parts/`. Files of a hidden folder
/// (`.cache/`, `__MACOSX/`) are left out. Refuses a name that leaves the folder (`..`, an
/// absolute path, a drive) and any other file than `catalog.json` and those below `parts/` and
/// `files/`.
pub fn unpack(bytes: &[u8]) -> Result<Unpacked, String> {
    let entries: Vec<(String, Vec<u8>)> = read_zip(bytes)?.into_iter().filter(|(name, _)| !name.ends_with('/')).collect();
    for (name, _) in &entries {
        let unsafe_name = name.contains('\\') || name.starts_with('/') || name.contains(':') || name.split('/').any(|s| s.is_empty() || s == "." || s == "..");
        if unsafe_name {
            return Err(tr_fmt!("The archive holds a file outside its folder: {}", name));
        }
    }
    let hidden = |name: &str| name.split('/').any(|s| s.starts_with('.') || s == "__MACOSX");
    let entries: Vec<(String, Vec<u8>)> = entries.into_iter().filter(|(name, _)| !hidden(name)).collect();
    let at_top = entries.iter().any(|(name, _)| name == CATALOG || name.starts_with(&format!("{PARTS}/")));
    let first = |name: &str| name.split('/').next().unwrap_or_default().to_string();
    let prefix = match entries.first() {
        Some((name, _)) if !at_top && name.contains('/') && entries.iter().all(|(n, _)| n.contains('/') && first(n) == first(name)) => format!("{}/", first(name)),
        _ => String::new(),
    };
    let fs = MemoryFs::new();
    let dir = PathBuf::from("/parts");
    fs.create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (name, data) in entries {
        let rel = &name[prefix.len()..];
        if rel != CATALOG && !rel.starts_with(&format!("{PARTS}/")) && !rel.starts_with(&format!("{FILES}/")) {
            return Err(tr_fmt!("The archive holds a file that is not part of a parts folder: {}", name));
        }
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            fs.create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs.write(&path, &data).map_err(|e| e.to_string())?;
    }
    Ok(Unpacked { fs, dir })
}

#[cfg(test)]
mod tests;
