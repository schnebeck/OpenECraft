use super::*;
use openecraft_core::engine::journal::Line;
use openecraft_core::engine::{ClientId, Op, Origin, PropRef, Txn, TypedOp, Value as OpValue, PROJECT};
use openecraft_core::fsys::MemoryFs;
use serde_json::json;

fn line(seq: u64, origin: Origin, name: &str) -> Line {
    let op = TypedOp::SetProp { object: 7, page: PROJECT, prop: PropRef::PageName, before: OpValue::Text(String::new()), after: OpValue::Text(name.into()) };
    Line::at(seq, 12, "a1b2", &Txn::new(ClientId(12), origin, "rename_page", 0, vec![Op::Typed(op)]), 1_796_256_000_000 + seq)
}

fn ask(fs: &MemoryFs, args: Value) -> Result<Value, String> {
    let map = args.as_object().unwrap().clone();
    crate::params::check(QUERY.params, &map)?;
    query(fs, Path::new("/plant"), &Args(&map))
}

#[test]
fn project_history_takes_its_filters_from_the_parameters() {
    let fs = MemoryFs::default();
    journal_history::keep(&fs, Path::new("/plant"), &[line(1, Origin::Editor, "A"), line(2, Origin::Mcp, "B").by("Ann"), line(3, Origin::Editor, "C")]).unwrap();
    let seqs = |v: Value| v["lines"].as_array().unwrap().iter().map(|l| l["seq"].as_u64().unwrap()).collect::<Vec<_>>();
    assert_eq!(seqs(ask(&fs, json!({})).unwrap()), [1, 2, 3]);
    assert_eq!(seqs(ask(&fs, json!({ "front_end": "mcp" })).unwrap()), [2]);
    assert_eq!(seqs(ask(&fs, json!({ "author": "Ann" })).unwrap()), [2]);
    assert_eq!(seqs(ask(&fs, json!({ "object": 7, "limit": 1 })).unwrap()), [3]);
    assert_eq!(seqs(ask(&fs, json!({ "object": 8 })).unwrap()), Vec::<u64>::new());
    assert_eq!(ask(&fs, json!({ "limit": 0 })).unwrap()["matched"], 3);
    assert!(ask(&fs, json!({ "front_end": "fax" })).is_err());
}
