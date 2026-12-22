use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

fn part(number: &str, description: &str) -> Part {
    Part { number: number.into(), description: description.into(), ..Default::default() }
}

/// A database of the summaries `numbers` whose loader counts the parts it reads and gives each
/// with the note `stored`.
fn lazy(numbers: &[&str]) -> (PartsDb, Arc<AtomicUsize>) {
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = reads.clone();
    let loader: Loader = Arc::new(move |number| {
        counted.fetch_add(1, Ordering::SeqCst);
        Some(Part { note: "stored".into(), ..part(number, "whole") })
    });
    (PartsDb::on_demand(numbers.iter().map(|n| part(n, "summary")).collect(), loader), reads)
}

#[test]
fn a_part_is_read_when_it_is_used_and_once() {
    let (db, reads) = lazy(&["A", "B", "C"]);
    assert_eq!(db.len(), 3);
    assert_eq!(db.summaries().iter().map(|p| p.description.as_str()).collect::<Vec<_>>(), ["summary"; 3]);
    assert_eq!(reads.load(Ordering::SeqCst), 0, "nothing is read before a part is used");
    assert!(!db.is_read("B"));
    assert_eq!(db.get("B").unwrap().note, "stored");
    assert_eq!(db.get("B").unwrap().note, "stored");
    assert_eq!(reads.load(Ordering::SeqCst), 1);
    assert!(db.is_read("B") && !db.is_read("A"));
    let clone = db.clone();
    assert_eq!(clone.get("B").unwrap().note, "stored");
    assert_eq!(reads.load(Ordering::SeqCst), 1, "a clone shares what was read");
    assert_eq!(db.iter().filter(|p| p.note == "stored").count(), 3);
    assert_eq!(reads.load(Ordering::SeqCst), 3);
}

#[test]
fn a_part_is_read_as_its_file_is_when_it_is_first_used() {
    let file = Arc::new(Mutex::new("before".to_string()));
    let on_disk = file.clone();
    let loader: Loader = Arc::new(move |number| Some(part(number, &on_disk.lock().unwrap())));
    let db = PartsDb::on_demand(vec![part("A", "summary")], loader);
    *file.lock().unwrap() = "edited elsewhere".into();
    assert_eq!(db.get("A").unwrap().description, "edited elsewhere");
}

#[test]
fn the_changes_since_a_clone_read_no_part_that_was_not_used() {
    let (mut db, reads) = lazy(&["A", "B", "C", "D"]);
    let base = db.clone();
    assert_eq!(db, base);
    assert_eq!(db.changes_since(&base), (Vec::new(), Vec::new()));
    db.get("A");
    db.get_mut("B").unwrap().description = "changed".into();
    db.retain(|p| p.number != "C");
    db.push(part("E", "new"));
    assert_eq!(reads.load(Ordering::SeqCst), 2, "A and B");
    let (changed, removed) = db.changes_since(&base);
    assert_eq!(changed.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["B", "E"]);
    assert_eq!(removed, ["C"]);
    assert_ne!(db, base);
    assert_eq!(reads.load(Ordering::SeqCst), 2, "D was never read");
}

#[test]
fn the_stored_form_holds_every_part_whole() {
    let (db, _) = lazy(&["A", "B"]);
    let back = PartsDb::from_json(&db.to_json()).unwrap();
    assert_eq!(back.to_vec(), db.to_vec());
    assert!(back.iter().all(|p| p.note == "stored"));
    assert_eq!(PartsDb::from_json("{}").unwrap(), PartsDb::default(), "a stored value without parts is the example catalog");
}

#[test]
fn merge_replaces_an_unread_part_only_when_it_differs() {
    let (mut db, _) = lazy(&["A", "B"]);
    let same = db.get("A").unwrap().clone();
    assert_eq!(db.merge(vec![same, part("B", "other"), part("C", "new")]), (1, 1));
    assert_eq!(db.get("B").unwrap().description, "other");
    assert_eq!(db.numbers().collect::<Vec<_>>(), ["A", "B", "C"]);
}

#[test]
fn the_variants_of_a_replaced_part_follow_it_unless_they_came_with_it() {
    let variant = |n: &str| Part { variant_of: "A".into(), variant: n.into(), voltage: "24 V".into(), ..part(n, "old") };
    let mut db = PartsDb::new(vec![part("A", "old"), variant("V1"), variant("V2")]);
    db.merge(vec![part("A", "new"), Part { note: "sent".into(), ..variant("V2") }]);
    assert_eq!(db.iter().map(|p| p.description.as_str()).collect::<Vec<_>>(), ["new", "new", "old"]);
    db.upsert(part("A", "newer"));
    assert_eq!(db.get("V1").unwrap().description, "newer");
    // Two parts of one number while a number is typed: whose variants they are is not known.
    db.push(part("B", "other"));
    db.change("B", |p| p.number = "A".into());
    assert!(db.iter().filter(|p| p.is_variant()).all(|p| p.variant_of == "A"));
}
