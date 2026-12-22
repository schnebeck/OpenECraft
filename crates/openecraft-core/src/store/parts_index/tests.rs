use super::*;
use crate::fsys::{self, Fs, MemoryFs, Stat};
use crate::model::Project;
use crate::sample::demo_project;
use crate::store::{ProjectFolderStore, ProjectStore};
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("openecraft-parts-index-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn part(number: &str, description: &str) -> Part {
    Part { number: number.into(), description: description.into(), manufacturer: "ACME".into(), ..Default::default() }
}

fn with_parts() -> Project {
    let mut prj = demo_project();
    prj.parts.push(part("ACME.CB-16", "Quokka breaker 16 A"));
    prj.parts.push(part("ACME.Relay-24", "Wombat relay 24 V"));
    prj.parts.push(part("CON", "Reserved name"));
    prj
}

/// The demo with parts of its own, in a new folder; the manifest and the project as read.
fn folder(name: &str) -> (PathBuf, Project) {
    let manifest = temp_dir(name).join("Plant.oecproj");
    ProjectFolderStore::create(&manifest, &with_parts()).unwrap();
    let prj = ProjectFolderStore::open(&manifest).unwrap().load().unwrap().project;
    (manifest, prj)
}

fn index_of(manifest: &Path) -> (PartsIndex, Refresh) {
    ProjectFolderStore::open(manifest).unwrap().parts_index().unwrap()
}

fn index_file(manifest: &Path) -> PathBuf {
    manifest.parent().unwrap().join(CACHE).join(FILE)
}

fn queries() -> Vec<PartQuery> {
    let q = |text: &str| PartQuery { q: Some(text.into()), ..Default::default() };
    vec![
        PartQuery::default(),
        q("acme"),
        q("QUOKKA 16"),
        q("wombat"),
        q("reserved"),
        q("no such part"),
        PartQuery { q: Some("acme".into()), manufacturer: Some("acme".into()), ..Default::default() },
    ]
}

/// The search of `prj` through `index` and without it, for every query.
fn assert_same_hits(index: &PartsIndex, prj: &Project) {
    let local = crate::parts::local_parts(Some(prj));
    let others = &local[prj.parts.len()..];
    let all: Vec<Part> = local.iter().map(|p| (*p).clone()).collect();
    let narrowing = index.narrowing(&prj.parts);
    for query in queries() {
        assert_eq!(narrowing.search(&query, &prj.parts, others, 0), query.search(&all, 0), "{:?}", query.q);
    }
}

fn numbers(index: &PartsIndex) -> Vec<&str> {
    let mut numbers: Vec<&str> = index.files.values().flatten().map(|e| e.number.as_str()).collect();
    numbers.sort();
    numbers
}

fn hits(index: &PartsIndex, prj: &Project, text: &str) -> Vec<String> {
    index.narrowing(&prj.parts).search(&PartQuery { q: Some(text.into()), ..Default::default() }, &prj.parts, &[], 0).parts.into_iter().map(|p| p.number).collect()
}

#[test]
fn deleting_the_index_and_reopening_rebuilds_it_and_a_search_returns_the_same_hits() {
    let (manifest, prj) = folder("rebuild");
    let file = index_file(&manifest);
    let (index, refresh) = index_of(&manifest);
    assert!(refresh.rebuilt && refresh.written && file.is_file());
    assert_eq!(index.files.len(), prj.parts.len());
    assert_eq!(index.narrowing(&prj.parts).len(), prj.parts.len(), "every part in memory is as its file");
    assert_same_hits(&index, &prj);
    let before: Vec<SearchResult> = queries().iter().map(|q| index.narrowing(&prj.parts).search(q, &prj.parts, &[], 0)).collect();

    std::fs::remove_file(&file).unwrap();
    let prj = ProjectFolderStore::open(&manifest).unwrap().load().unwrap().project;
    let (again, refresh) = index_of(&manifest);
    assert!(refresh.rebuilt && refresh.written && file.is_file());
    assert_eq!(refresh.read, prj.parts.len());
    assert_eq!(numbers(&again), numbers(&index));
    assert_eq!(queries().iter().map(|q| again.narrowing(&prj.parts).search(q, &prj.parts, &[], 0)).collect::<Vec<_>>(), before);
    assert_same_hits(&again, &prj);
    assert_eq!(hits(&again, &prj, "quokka"), ["ACME.CB-16"]);
}

/// A memory folder of the demo with parts, its clock a second on so that no stamp is racily clean.
fn memory_folder() -> (Arc<MemoryFs>, Fs, PathBuf) {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let dir = PathBuf::from("/plant");
    fs.create_dir_all(&dir).unwrap();
    ProjectFolderStore::create_in(&fs, &dir.join("Plant.oecproj"), &with_parts()).unwrap();
    memory.advance(Duration::from_secs(1));
    (memory, fs, dir)
}

#[test]
fn an_unchanged_folder_reads_no_part_file_again() {
    let (memory, fs, dir) = memory_folder();
    let (_, first) = open(&*fs, &dir).unwrap();
    assert!(first.rebuilt && first.read > 0);
    let reads = memory.reads();
    let (_, refresh) = open(&*fs, &dir).unwrap();
    assert_eq!((refresh.rebuilt, refresh.read, refresh.written), (false, 0, false));
    // The index itself, and no part file.
    assert_eq!(memory.reads() - reads, 1);
}

#[test]
fn a_new_or_changed_part_file_is_read_once() {
    let (memory, fs, dir) = memory_folder();
    open(&*fs, &dir).unwrap();
    let mut prj = ProjectFolderStore::open_in(&fs, &dir.join("Plant.oecproj")).unwrap().load().unwrap().project;
    prj.parts.push(part("ACME.PSU-5", "Numbat supply"));
    ProjectFolderStore::open_in(&fs, &dir.join("Plant.oecproj")).unwrap().save(&prj).unwrap();
    memory.advance(Duration::from_secs(1));
    let reads = memory.reads();
    let (index, refresh) = open(&*fs, &dir).unwrap();
    assert_eq!(refresh.read, 1);
    assert_eq!(memory.reads() - reads, 2, "the index and the new part file, once");
    assert_eq!(hits(&index, &prj, "numbat"), ["ACME.PSU-5"]);
}

#[test]
fn a_damaged_or_old_index_or_one_of_other_fields_or_another_build_is_rebuilt() {
    let (manifest, prj) = folder("damaged");
    let file = index_file(&manifest);
    let (good, _) = index_of(&manifest);
    let text = String::from_utf8(std::fs::read(&file).unwrap()).unwrap();
    let old = text.replace(&format!("\"version\":{VERSION}"), "\"version\":0");
    let other = text.replace(FORMAT, "something.else");
    let fields = text.replace("\"catalog\"]", "\"catalog\",\"supplier\"]");
    assert_ne!(fields, text);
    // Another build: other case tables of Unicode, or parts written otherwise.
    let build = text.replace(&super::build(), "unicode 1.0.0, part 0000");
    assert_ne!(build, text);
    for bad in [b"{\"format\":".to_vec(), b"\x00\x01binary".to_vec(), Vec::new(), old.into_bytes(), other.into_bytes(), fields.into_bytes(), build.into_bytes()] {
        std::fs::write(&file, &bad).unwrap();
        let (index, refresh) = index_of(&manifest);
        assert!(refresh.rebuilt && refresh.written);
        assert_eq!(numbers(&index), numbers(&good));
        assert_same_hits(&index, &prj);
        assert!(PartsIndex::decode(&std::fs::read(&file).unwrap()).is_some());
    }
}

#[test]
fn an_index_with_wrong_text_for_a_file_is_read_again_when_the_file_changes() {
    let (manifest, prj) = folder("changed");
    let file = index_file(&manifest);
    let (mut index, _) = index_of(&manifest);
    // A stamp that no longer holds: the file is hashed, and the hash differs.
    let rel = index.files.iter().find(|(_, e)| e[0].number == "ACME.CB-16").map(|(rel, _)| rel.clone()).unwrap();
    let entry = &mut index.files.get_mut(&rel).unwrap()[0];
    entry.stamp.len += 1;
    entry.stamp.hash = "other".into();
    entry.text = "nothing".into();
    std::fs::write(&file, index.encode().unwrap()).unwrap();
    let (index, refresh) = index_of(&manifest);
    assert!(refresh.read >= 1);
    assert!(index.files[&rel][0].text.contains("quokka breaker"));
    assert_same_hits(&index, &prj);
}

#[test]
fn an_edited_added_or_removed_part_updates_the_index() {
    let (manifest, mut prj) = folder("edits");
    index_of(&manifest);
    prj.parts.iter_mut().find(|p| p.number == "ACME.CB-16").unwrap().description = "Platypus protection switch".into();
    prj.parts.retain(|p| p.number != "ACME.Relay-24");
    prj.parts.push(part("ACME.PSU-5", "Numbat supply 5 A"));
    ProjectFolderStore::open(&manifest).unwrap().save(&prj).unwrap();
    let prj = ProjectFolderStore::open(&manifest).unwrap().load().unwrap().project;
    let (index, refresh) = index_of(&manifest);
    assert!(!refresh.rebuilt && refresh.written);
    let names = numbers(&index);
    assert!(names.contains(&"ACME.PSU-5") && !names.contains(&"ACME.Relay-24"));
    assert_eq!(hits(&index, &prj, "platypus protection"), ["ACME.CB-16"]);
    assert!(hits(&index, &prj, "quokka").is_empty() && hits(&index, &prj, "wombat").is_empty());
    assert_eq!(hits(&index, &prj, "numbat"), ["ACME.PSU-5"]);
    assert_same_hits(&index, &prj);
}

#[test]
fn a_part_the_index_does_not_know_is_searched_all_the_same() {
    let (manifest, mut prj) = folder("unsaved");
    let (index, _) = index_of(&manifest);
    prj.parts.push(part("ACME.Unsaved-1", "Fresh quokka"));
    assert_eq!(hits(&index, &prj, "quokka"), ["ACME.CB-16", "ACME.Unsaved-1"]);
    assert_same_hits(&index, &prj);
}

#[test]
fn a_part_whose_file_another_program_changed_is_searched_as_it_is_in_memory() {
    let (manifest, prj) = folder("foreign");
    index_of(&manifest);
    // Another program (a pull) changes the part file behind the open project.
    let mut theirs = prj.clone();
    theirs.parts.iter_mut().find(|p| p.number == "ACME.CB-16").unwrap().description = "Kiwi breaker".into();
    ProjectFolderStore::open(&manifest).unwrap().save(&theirs).unwrap();
    let (index, refresh) = index_of(&manifest);
    assert!(refresh.read >= 1);
    // The project in memory still holds the old text: its part is found by it, not by the new.
    assert_eq!(index.narrowing(&prj.parts).len(), prj.parts.len() - 1);
    assert_eq!(hits(&index, &prj, "quokka"), ["ACME.CB-16"]);
    assert!(hits(&index, &prj, "kiwi").is_empty());
    assert_same_hits(&index, &prj);
    // An edit in memory the files do not hold yet counts the same way.
    let mut edited = prj.clone();
    edited.parts.iter_mut().find(|p| p.number == "ACME.Relay-24").unwrap().description = "Dingo relay".into();
    assert_eq!(hits(&index, &edited, "dingo"), ["ACME.Relay-24"]);
    assert_same_hits(&index, &edited);
}

#[test]
fn the_filter_text_through_the_index_keeps_every_part_that_matches() {
    let (manifest, prj) = folder("filter");
    let (index, _) = index_of(&manifest);
    let narrowing = index.narrowing(&prj.parts);
    for text in ["", "acme", "Quokka 16", "CB-", "zz", "a\nb"] {
        let through: Vec<&str> = narrowing.filter_text(text, &prj.parts).into_iter().filter(|p| p.matches_text(text)).map(|p| p.number.as_str()).collect();
        let plain: Vec<&str> = prj.parts.iter().filter(|p| p.matches_text(text)).map(|p| p.number.as_str()).collect();
        assert_eq!(through, plain, "{text:?}");
    }
    assert_eq!(narrowing.filter_text("quokka breaker 16", &prj.parts).len(), 1);
}

#[test]
fn the_text_of_a_part_holds_a_word_exactly_when_the_part_matches_it() {
    let p = Part { number: "SIE.3RT".into(), type_number: "Ä-Typ".into(), description: "Schütz\nzweite Zeile".into(), ..Default::default() };
    let text = text(&p);
    for word in ["sie.3rt", "ä-typ", "schütz", "zeile", "3rt\nä"] {
        assert_eq!(!word.contains('\n') && text.contains(word), p.matches_text(word), "{word}");
    }
}

#[test]
fn a_linked_cache_or_index_is_not_written_through() {
    let (memory, fs, dir) = memory_folder();
    let outside = PathBuf::from("/outside.json");
    fs.write(&outside, b"mine").unwrap();
    fs.create_dir_all(&dir.join(CACHE)).unwrap();
    memory.link(&dir.join(CACHE).join(FILE), &outside).unwrap();
    assert!(open(&*fs, &dir).is_none());
    assert_eq!(fs.read(&outside).unwrap(), b"mine");
    let (memory, fs, dir) = memory_folder();
    fs.create_dir_all(Path::new("/elsewhere")).unwrap();
    memory.link(&dir.join(CACHE), Path::new("/elsewhere")).unwrap();
    assert!(open(&*fs, &dir).is_none());
    assert!(fs.list(Path::new("/elsewhere")).unwrap().is_empty());
}

/// A file system that refuses every write, as a share read only.
#[derive(Debug)]
struct ReadOnly(Arc<MemoryFs>);

impl FileSystem for ReadOnly {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.0.read(path)
    }
    fn write(&self, _: &Path, _: &[u8]) -> io::Result<()> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
    fn create_new(&self, _: &Path, _: &[u8]) -> io::Result<()> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
    fn rename(&self, _: &Path, _: &Path) -> io::Result<()> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
    fn remove_file(&self, _: &Path) -> io::Result<()> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
    fn remove_dir(&self, _: &Path) -> io::Result<()> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        if self.0.is_dir(path) {
            Ok(())
        } else {
            Err(io::ErrorKind::PermissionDenied.into())
        }
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<fsys::Entry>> {
        self.0.list(dir)
    }
    fn stat(&self, path: &Path) -> io::Result<Stat> {
        self.0.stat(path)
    }
    fn flush(&self, path: &Path) -> io::Result<()> {
        self.0.flush(path)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.0.canonicalize(path)
    }
}

#[test]
fn a_folder_read_only_gets_no_index_and_no_part_file_is_read_for_it() {
    for cache in [false, true] {
        let (memory, fs, dir) = memory_folder();
        if cache {
            fs.create_dir_all(&dir.join(CACHE)).unwrap();
        }
        let (reads, writes) = (memory.reads(), memory.writes());
        assert!(open(&ReadOnly(memory.clone()), &dir).is_none());
        assert_eq!((memory.reads(), memory.writes()), (reads, writes));
    }
}

#[test]
fn parts_that_share_a_number_are_each_judged_by_their_own_text() {
    let (manifest, prj) = folder("same-number");
    let (index, _) = index_of(&manifest);
    // A second part of the number of an indexed one, with another text (a merge, a paste).
    let mut own = prj.parts.clone();
    let mut twin = own.iter().find(|p| p.number == "ACME.CB-16").unwrap().clone();
    twin.description = "Dingo breaker".into();
    own.push(twin);
    let narrowing = index.narrowing(&own);
    assert_eq!(narrowing.len(), prj.parts.len(), "the twin is no indexed part");
    for text in ["dingo", "quokka", "breaker"] {
        let through: Vec<&Part> = narrowing.filter_text(text, &own).into_iter().filter(|p| p.matches_text(text)).collect();
        let plain: Vec<&Part> = own.iter().filter(|p| p.matches_text(text)).collect();
        assert_eq!(through, plain, "{text}");
    }
    assert_eq!(narrowing.filter_text("dingo", &own).iter().filter(|p| p.number == "ACME.CB-16").count(), 1);
    // Built for another list, it narrows nothing.
    assert_eq!(narrowing.filter_text("dingo", &prj.parts).len(), prj.parts.len());
}

#[test]
fn a_link_at_the_temporary_file_is_not_written_through() {
    let (memory, fs, dir) = memory_folder();
    let outside = PathBuf::from("/outside.json");
    fs.write(&outside, b"mine").unwrap();
    fs.create_dir_all(&dir.join(CACHE)).unwrap();
    memory.link(&dir.join(CACHE).join(format!("{FILE}.tmp")), &outside).unwrap();
    let (_, refresh) = open(&*fs, &dir).unwrap();
    assert!(refresh.written);
    assert_eq!(fs.read(&outside).unwrap(), b"mine");
    assert!(PartsIndex::decode(&fs.read(&dir.join(CACHE).join(FILE)).unwrap()).is_some());
    assert!(fs.list(&dir.join(CACHE)).unwrap().iter().all(|e| !e.name.ends_with(".tmp") || e.stat.is_link), "no temporary file is left");
}

#[test]
fn the_cache_folder_ignores_itself_in_git() {
    let (_, fs, dir) = memory_folder();
    // A folder of an older version: its `.gitignore` does not list `/.cache/`.
    fs.write(&dir.join(".gitignore"), b"/journal/\n").unwrap();
    open(&*fs, &dir).unwrap();
    assert_eq!(fs.read(&dir.join(CACHE).join(".gitignore")).unwrap(), IGNORE);
    assert_eq!(fs.read(&dir.join(".gitignore")).unwrap(), b"/journal/\n", "the project's own is not changed for it");
    // One there is stays as it is.
    fs.write(&dir.join(CACHE).join(".gitignore"), b"mine\n").unwrap();
    open(&*fs, &dir).unwrap();
    assert_eq!(fs.read(&dir.join(CACHE).join(".gitignore")).unwrap(), b"mine\n");
}

#[test]
fn a_part_that_differs_from_its_file_outside_the_searched_fields_stays_known() {
    let (manifest, mut prj) = folder("outside-fields");
    let (index, _) = index_of(&manifest);
    let known = index.narrowing(&prj.parts).len();
    // A picture (or a model) is no searched field: the narrowing never looks at it.
    for p in &mut prj.parts {
        p.picture = "data:image/png;base64,AAAA".into();
    }
    let narrowing = index.narrowing(&prj.parts);
    assert_eq!(narrowing.len(), known);
    assert!(narrowing.fits(&prj.parts));
    assert_same_hits(&index, &prj);
}

#[test]
fn a_narrowing_no_longer_fits_parts_whose_searched_text_was_edited() {
    let (manifest, mut prj) = folder("fits");
    let (index, _) = index_of(&manifest);
    let narrowing = index.narrowing(&prj.parts);
    assert!(narrowing.fits(&prj.parts));
    prj.parts.iter_mut().find(|p| p.number == "ACME.CB-16").unwrap().picture = "other".into();
    assert!(narrowing.fits(&prj.parts), "outside the searched fields");
    prj.parts.iter_mut().find(|p| p.number == "ACME.CB-16").unwrap().description = "Dingo breaker".into();
    assert!(!narrowing.fits(&prj.parts));
    // Used anyway, it narrows nothing: the edited part is found.
    assert!(narrowing.filter_text("dingo", &prj.parts).iter().any(|p| p.number == "ACME.CB-16"));
    let mut fewer = prj.parts.clone();
    fewer.pop();
    assert!(!index.narrowing(&prj.parts).fits(&fewer));
}

#[test]
fn a_link_at_the_clock_file_is_not_written_through() {
    let (memory, fs, dir) = memory_folder();
    let outside = PathBuf::from("/outside.txt");
    fs.write(&outside, b"mine").unwrap();
    fs.create_dir_all(&dir.join(CACHE)).unwrap();
    let clock = dir.join(CACHE).join(stamps::CLOCK);
    memory.link(&clock, &outside).unwrap();
    // The link goes (`stamps::now` takes the time with a file made anew), its target stays as it was.
    assert!(open(&*fs, &dir).is_some());
    assert_eq!(fs.read(&outside).unwrap(), b"mine");
    assert!(!fs.exists(&clock) && fs.link_target(&clock).is_none());
    // A plain file a failed removal left is replaced.
    let (_, fs, dir) = memory_folder();
    fs.create_dir_all(&dir.join(CACHE)).unwrap();
    fs.write(&dir.join(CACHE).join(stamps::CLOCK), b"left").unwrap();
    assert!(open(&*fs, &dir).is_some());
    assert!(!fs.exists(&dir.join(CACHE).join(stamps::CLOCK)));
}

#[test]
fn a_part_file_changed_before_1970_keeps_the_index() {
    let (manifest, prj) = folder("before-1970");
    let dir = manifest.parent().unwrap();
    let file = walk_listed(&*fsys::native(), &dir.join(library::part_dir())).into_iter().map(|(path, _)| path).find(|path| path.extension().is_some_and(|e| e == "json")).unwrap();
    let old = std::time::UNIX_EPOCH - Duration::from_secs(10 * 365 * 24 * 3600);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(old).unwrap();
    let (index, refresh) = index_of(&manifest);
    assert!(refresh.written);
    assert!(PartsIndex::decode(&std::fs::read(index_file(&manifest)).unwrap()).is_some(), "written, not empty");
    assert_eq!(index.files.len(), numbers(&index).len());
    assert_same_hits(&index, &prj);
    // Its entry has no time, so that file is read again at every refresh; the index stays.
    assert!(index.files.values().flatten().any(|e| e.stamp.modified.is_none()));
    let (_, refresh) = index_of(&manifest);
    assert!(!refresh.rebuilt);
}

#[test]
fn the_variants_in_a_part_file_are_entries_of_their_own() {
    use crate::store::parts_folder;
    let memory = MemoryFs::shared();
    let dir = PathBuf::from("/catalog");
    memory.create_dir_all(&dir.join("parts")).unwrap();
    let base = part("ACME.K1", "Quokka contactor");
    let v2 = Part { number: "ACME.K1-V2".into(), variant_of: "ACME.K1".into(), variant: "2".into(), voltage: "230 V".into(), ..base.clone() };
    let v3 = Part { number: "OTHER.9".into(), variant: "3".into(), description: "Numbat".into(), ..v2.clone() };
    parts_folder::write(&*memory, &dir, &[base.clone(), v2, v3.clone()]).unwrap();
    memory.advance(Duration::from_secs(1));
    let (index, refresh) = open_in(&*memory, &dir, "parts/").unwrap();
    assert_eq!((refresh.read, index.files.len()), (1, 1));
    let entries = &index.files["parts/ACME/K1.json"];
    assert_eq!(entries.iter().map(|e| e.number.as_str()).collect::<Vec<_>>(), ["ACME.K1", "ACME.K1-V2", "OTHER.9"]);
    assert!(entries[1].text.contains("quokka") && entries[2].text.contains("numbat"));
    let summary = entries[2].summary.clone().part("OTHER.9");
    assert_eq!((summary.variant_of.as_str(), summary.variant.as_str()), ("ACME.K1", "3"));
    let (again, refresh) = open_in(&*memory, &dir, "parts/").unwrap();
    assert_eq!((refresh.read, again), (0, index));
    // One taken out of the file is an entry gone, though the file is still there.
    parts_folder::update(&*memory, &dir, &[], &[], &["ACME.K1-V2".into()], &|_| "ACME.K1".into()).unwrap();
    memory.advance(Duration::from_secs(1));
    let (index, _, gone) = open_index_gone::<Entry>(&*memory, &dir, "parts/").unwrap();
    assert_eq!(index.values().flatten().count(), 2);
    assert_eq!(gone.iter().map(|e| e.number.as_str()).collect::<Vec<_>>(), ["ACME.K1-V2"]);
}
