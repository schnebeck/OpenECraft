#![allow(unused_imports)]
use std::collections::HashMap;
use std::rc::Rc;
use openecraft_core::block_format::*;
// uses of the module
use openecraft_core::format_lang::{self, Dialect, Elem, Expr, FormatError, Options, Program, Resolve, ResolveError, Seg, Step, Value};
use openecraft_core::model::properties::{Binding, FormatDef, ObjectClass, PropDef, PropId};
use openecraft_core::model::Project;
use openecraft_core::properties::{self, Object, PropValue};
use openecraft_core::schema::path::{self, Located, Node};
use openecraft_core::schema::{self, Schema};
use openecraft_i18n::tr_fmt;
use openecraft_query::Fnv;
use std::cell::{Cell, RefCell};
use openecraft_core::model::properties::{DataType, Group, Library};
use openecraft_core::model::DeviceData;
use openecraft_core::properties::{define, get, origin, set, Origin};

fn project() -> Project {
    let mut prj = Project::default();
    prj.devices.insert("-M1".into(), DeviceData::default());
    prj
}

fn dev() -> Object {
    Object::Device("-M1".into())
}

fn user(key: &str) -> PropDef {
    PropDef { key: key.into(), name: key.into(), class: ObjectClass::Device, group: Group::User, ..Default::default() }
}

/// A block property: its value is its format's unless an override level allows one.
fn block(key: &str, text: &str, overrides: &[&str]) -> PropDef {
    PropDef { override_levels: overrides.iter().map(|s| s.to_string()).collect(), format: FormatDef { text: text.into(), ..Default::default() }, ..user(key) }
}

fn id_of(prj: &Project, key: &str) -> PropId {
    properties::def(prj, key).unwrap().id
}

fn text_of(prj: &Project, key: &str) -> String {
    properties::def(prj, key).unwrap().format.text.clone()
}

#[test]
fn a_definition_without_a_format_stays_as_it_was_and_old_files_load() {
    let old = r#"{"properties":[{"id":65536,"key":"user.note","name":"Note","class":"Device","group":"User","type":"Text"}]}"#;
    let lib = Library::from_json(old).unwrap();
    assert!(lib.properties[0].format.is_empty());
    let saved = lib.to_json();
    assert!(!saved.contains("format"), "{saved}");
    assert_eq!(Library::from_json(&saved).unwrap(), lib);
    // The format is saved with its bindings and read back the same.
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, block("user.label", "\"X\" & user.code", &["library"])).unwrap();
    let json = prj.property_db.to_json();
    assert!(json.contains("\"format\"") && json.contains("\"bindings\""), "{json}");
    assert_eq!(Library::from_json(&json).unwrap(), prj.property_db);
}

#[test]
fn the_format_gives_the_value_and_a_rename_keeps_value_text_and_comments_after_save_and_reload() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    let text = "-- the label of a device\n\"X\" & user.code & \"/\" & code -- both forms\n";
    define(&mut prj, block("user.label", text, &["library"])).unwrap();
    set(&mut prj, &dev(), "user.code", "A7").unwrap();
    assert_eq!(get(&prj, &dev(), "user.label"), "XA7/A7");
    assert_eq!(origin(&prj, &dev(), "user.label"), Origin::Model);
    let code = id_of(&prj, "user.code");
    assert_eq!(properties::def(&prj, "user.label").unwrap().format.bindings.iter().filter(|b| b.id == code).count(), 2);

    schema::rename(&mut prj, code, "user.ident").unwrap();
    let renamed = "-- the label of a device\n\"X\" & user.ident & \"/\" & ident -- both forms\n";
    assert_eq!(text_of(&prj, "user.label"), renamed);
    assert_eq!(get(&prj, &dev(), "user.label"), "XA7/A7");

    let reloaded = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(text_of(&reloaded, "user.label"), renamed);
    assert_eq!(get(&reloaded, &dev(), "user.label"), "XA7/A7");
    assert_eq!(id_of(&reloaded, "user.ident"), code);
}

#[test]
fn a_rename_that_makes_the_short_name_ambiguous_writes_the_full_key() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, user("other.ident")).unwrap();
    define(&mut prj, block("user.label", "code", &["library"])).unwrap();
    set(&mut prj, &dev(), "user.code", "A7").unwrap();
    let code = id_of(&prj, "user.code");
    schema::rename(&mut prj, code, "user.ident").unwrap();
    assert_eq!(text_of(&prj, "user.label"), "user.ident");
    assert_eq!(get(&prj, &dev(), "user.label"), "A7");
}

#[test]
fn a_stale_text_still_reads_the_bound_property() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, block("user.label", "user.code", &["library"])).unwrap();
    set(&mut prj, &dev(), "user.code", "A7").unwrap();
    // The key changed without the text (another tool, a merge): the binding still finds it.
    prj.property_db.properties.iter_mut().find(|d| d.key == "user.code").unwrap().key = "user.ident".into();
    assert_eq!(get(&prj, &dev(), "user.label"), "A7");
}

#[test]
fn a_cycle_gives_every_property_in_it_an_error_not_a_hang() {
    let mut prj = project();
    define(&mut prj, block("user.a", "\"a\" & user.b", &["library"])).unwrap();
    define(&mut prj, block("user.b", "\"b\" & user.a", &["library"])).unwrap();
    for key in ["user.a", "user.b"] {
        assert_eq!(get(&prj, &dev(), key), ERROR_TEXT, "{key}");
        let message = error(&prj, &dev(), key).unwrap();
        assert!(message.contains("cycle") && message.contains("user.a") && message.contains("user.b"), "{message}");
    }
    // Bound to each other after both exist, and a property that reads itself.
    define(&mut prj, block("user.a", "\"a\" & user.b", &["library"])).unwrap();
    define(&mut prj, block("user.c", "user.c", &["library"])).unwrap();
    assert_eq!(get(&prj, &dev(), "user.a"), ERROR_TEXT);
    assert_eq!(get(&prj, &dev(), "user.c"), ERROR_TEXT);
    // Another property that reads one of them fails too; the others are still computed.
    define(&mut prj, block("user.d", "user.a", &["library"])).unwrap();
    define(&mut prj, block("user.ok", "\"fine\"", &["library"])).unwrap();
    assert_eq!(get(&prj, &dev(), "user.d"), ERROR_TEXT);
    assert_eq!(get(&prj, &dev(), "user.ok"), "fine");
    // The same property on two objects is no cycle.
    prj.devices.insert("-M2".into(), DeviceData::default());
    define(&mut prj, block("user.x", "\"x\"", &["library"])).unwrap();
    assert_eq!(get(&prj, &Object::Device("-M2".into()), "user.x"), "x");
}

#[test]
fn chains_share_one_budget_and_nest_only_so_deep() {
    let mut prj = project();
    define(&mut prj, block("user.p0", "\"x\"", &["library"])).unwrap();
    let depth = MAX_NESTING + 24;
    for i in 1..depth {
        define(&mut prj, block(&format!("user.p{i}"), &format!("user.p{}", i - 1), &["library"])).unwrap();
    }
    assert_eq!(get(&prj, &dev(), &format!("user.p{}", MAX_NESTING - 1)), "x");
    let last = format!("user.p{}", depth - 1);
    assert_eq!(get(&prj, &dev(), &last), ERROR_TEXT);
    assert!(error(&prj, &dev(), &last).unwrap().contains("nested"), "{:?}", error(&prj, &dev(), &last));
    // A property that reads the one below twice doubles the work at every level: the total
    // stays within one budget instead of multiplying.
    define(&mut prj, block("user.w0", "\"x\"", &["library"])).unwrap();
    for i in 1..14 {
        define(&mut prj, block(&format!("user.w{i}"), &format!("user.w{} & user.w{}", i - 1, i - 1), &["library"])).unwrap();
    }
    assert_eq!(get(&prj, &dev(), "user.w3").len(), 8);
    assert_eq!(get(&prj, &dev(), "user.w13"), ERROR_TEXT);
    let m = error(&prj, &dev(), "user.w13").unwrap();
    assert!(m.contains(&format_lang::DEFAULT_BUDGET.to_string()), "{m}");
    // The pool is the evaluation's, not the thread's: the next read starts again.
    assert_eq!(get(&prj, &dev(), "user.w3").len(), 8);
}

fn long_format() -> String {
    format!("join(\",\", {})", vec!["1"; 6000].join(", "))
}

#[test]
fn a_format_over_budget_gives_an_error_and_the_others_are_computed() {
    let mut prj = project();
    define(&mut prj, block("user.big", &long_format(), &["library"])).unwrap();
    define(&mut prj, block("user.small", "\"ok\"", &["library"])).unwrap();
    assert_eq!(get(&prj, &dev(), "user.big"), ERROR_TEXT);
    let m = error(&prj, &dev(), "user.big").unwrap();
    assert!(m.contains("10000"), "{m}");
    assert_eq!(get(&prj, &dev(), "user.small"), "ok");
    assert_eq!(error(&prj, &dev(), "user.small"), None);
}

#[test]
fn a_removed_property_gives_a_clear_error() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, block("user.label", "if(false, user.code, \"x\")", &["library"])).unwrap();
    define(&mut prj, block("user.reads", "\"a\" & user.code", &["library"])).unwrap();
    set(&mut prj, &dev(), "user.code", "A7").unwrap();
    assert_eq!(get(&prj, &dev(), "user.reads"), "aA7");
    let code = id_of(&prj, "user.code");
    schema::remove(&mut prj, code).unwrap();
    // The branch that is not taken reads nothing.
    assert_eq!(get(&prj, &dev(), "user.label"), "x");
    assert_eq!(get(&prj, &dev(), "user.reads"), ERROR_TEXT);
    let m = error(&prj, &dev(), "user.reads").unwrap();
    assert!(m.contains("user.code") && m.contains("removed"), "{m}");
}

#[test]
fn an_own_value_wins_only_where_an_override_level_allows_it() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    set(&mut prj, &dev(), "user.code", "A7").unwrap();
    define(&mut prj, block("user.fixed", "\"f\" & user.code", &["library"])).unwrap();
    assert!(set(&mut prj, &dev(), "user.fixed", "mine").unwrap_err().contains("format"));
    assert_eq!(get(&prj, &dev(), "user.fixed"), "fA7");

    define(&mut prj, block("user.open", "\"f\" & user.code", &["object"])).unwrap();
    assert_eq!(get(&prj, &dev(), "user.open"), "fA7");
    set(&mut prj, &dev(), "user.open", "mine").unwrap();
    assert_eq!(get(&prj, &dev(), "user.open"), "mine");
    assert_eq!(origin(&prj, &dev(), "user.open"), Origin::Stored);
    assert!(properties::overridden(&prj, &dev(), "user.open"));
    assert_eq!(properties::inherited(&prj, &dev(), "user.open").unwrap(), "fA7");
    // An override level taken away: the stale value is not shown and cannot be set again.
    define(&mut prj, block("user.open", "\"f\" & user.code", &["library"])).unwrap();
    assert_eq!(get(&prj, &dev(), "user.open"), "fA7");
    assert!(set(&mut prj, &dev(), "user.open", "again").is_err());
    set(&mut prj, &dev(), "user.open", "").unwrap();
    // The project level, where it is allowed.
    define(&mut prj, block("user.open", "\"f\" & user.code", &["project"])).unwrap();
    properties::set_project_default(&mut prj, "user.open", "everywhere").unwrap();
    assert_eq!(get(&prj, &dev(), "user.open"), "everywhere");
}

#[test]
fn quantities_are_read_with_their_units_and_stored_in_si() {
    let mut prj = project();
    let current = PropDef { ty: DataType::Quantity, unit_group: "current".into(), unit: "A".into(), ..user("user.i") };
    define(&mut prj, current).unwrap();
    set(&mut prj, &dev(), "user.i", "12 A").unwrap();
    define(&mut prj, block("user.level", "if(user.i > 10 A, \"high\", \"low\")", &["library"])).unwrap();
    assert_eq!(get(&prj, &dev(), "user.level"), "high");
    let double = PropDef { ty: DataType::Quantity, unit_group: "current".into(), unit: "A".into(), ..block("user.twice", "user.i * 2", &["library"]) };
    define(&mut prj, double).unwrap();
    assert_eq!(get(&prj, &dev(), "user.twice"), "24");
    assert_eq!(properties::display(&prj, &dev(), "user.twice"), "24 A");
}

#[test]
fn what_a_format_reads_is_recorded() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, block("user.inner", "user.code", &["library"])).unwrap();
    set(&mut prj, &dev(), "user.code", "A7").unwrap();
    let c = evaluate_text(&prj, &dev(), "\"X\" & user.inner").unwrap();
    assert_eq!(c.value, Value::Text("XA7".into()));
    assert!(c.steps > 0);
    let keys: Vec<&str> = c.reads.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, ["user.inner", "user.code"]);
    assert_eq!(c.reads[0].object, "device:-M1");
    let bad = evaluate_text(&prj, &dev(), "\"X\" &").unwrap_err();
    assert!(describe("\"X\" &", &bad).contains("at character"));
    let unknown = evaluate_text(&prj, &dev(), "nothing_like_it").unwrap();
    assert!(matches!(unknown.value, Value::Error(_)));
}

#[test]
fn a_format_with_a_syntax_error_or_several_values_is_refused() {
    let mut prj = project();
    assert!(define(&mut prj, block("user.bad", "\"open", &["library"])).is_err());
    assert!(prj.property_db.properties.is_empty());
    let indexed = PropDef { indices: 3, ..block("user.tap", "\"x\"", &["library"]) };
    assert!(define(&mut prj, indexed).is_err());
    // A name no property has is left unbound and reported where the format is read.
    define(&mut prj, block("user.later", "nothing_yet", &["library"])).unwrap();
    assert!(properties::def(&prj, "user.later").unwrap().format.bindings.is_empty());
    assert_eq!(get(&prj, &dev(), "user.later"), ERROR_TEXT);
    define(&mut prj, user("nothing_yet")).unwrap();
    set(&mut prj, &dev(), "nothing_yet", "now").unwrap();
    assert_eq!(get(&prj, &dev(), "user.later"), "now");
}

#[test]
fn a_merge_that_gives_a_property_a_new_id_keeps_the_formats_bound() {
    // Their `user.base` has an id that a property of mine has: mine keeps its own id.
    let mut theirs = project();
    theirs.client = 1;
    define(&mut theirs, user("user.base")).unwrap();
    define(&mut theirs, block("user.shown", "\"<\" & user.base & \">\"", &["library"])).unwrap();
    let their_base = id_of(&theirs, "user.base");
    let make = || {
        let mut mine = project();
        define(&mut mine, user("user.base")).unwrap();
        mine.property_db.properties.push(PropDef { id: their_base, ..user("user.blocker") });
        mine
    };

    let mut mine = make();
    assert!(properties::merge_library(&mut mine, theirs.property_db.clone()) >= 2);
    let base = id_of(&mine, "user.base");
    assert_ne!(base, their_base);
    let shown = properties::def(&mine, "user.shown").unwrap();
    assert_eq!(shown.format.bindings.len(), 1);
    assert!(shown.format.bindings.iter().all(|b| b.id == base), "{:?}", shown.format.bindings);
    set(&mut mine, &dev(), "user.base", "v").unwrap();
    assert_eq!(get(&mine, &dev(), "user.shown"), "<v>");
    schema::rename(&mut mine, base, "user.root").unwrap();
    assert_eq!(text_of(&mine, "user.shown"), "\"<\" & user.root & \">\"");
    assert_eq!(get(&mine, &dev(), "user.shown"), "<v>");

    // The merge of the libraries alone does the same.
    let mut lib = mine_library(&make());
    assert_eq!(lib.merge(theirs.property_db.clone(), 0), 2);
    let base = lib.properties.iter().find(|d| d.key == "user.base").unwrap().id;
    assert_ne!(base, their_base);
    let shown = lib.properties.iter().find(|d| d.key == "user.shown").unwrap();
    assert!(shown.format.bindings.iter().all(|b| b.id == base), "{:?}", shown.format.bindings);
}

fn mine_library(prj: &Project) -> Library {
    prj.property_db.clone()
}

fn function_in(prj: &mut Project, id: u64, sym: &str) -> Object {
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id, sym: sym.into(), tag: "-M1".into(), ..Default::default() });
    Object::Function(id)
}

/// A chain of block properties `user.p0` .. `user.p{n-1}`, each reading the one before inside
/// `shape` (the text of a deep format with `{}` where the property is read).
fn chain(prj: &mut Project, n: usize, shape: &dyn Fn(&str) -> String) {
    define(prj, block("user.p0", "\"x\"", &["library"])).unwrap();
    for i in 1..n {
        define(prj, block(&format!("user.p{i}"), &shape(&format!("user.p{}", i - 1)), &["library"])).unwrap();
    }
}

#[test]
fn deep_formats_in_a_long_chain_never_overflow_a_small_stack() {
    // One evaluation of a tree 50 levels deep with the chain of 15 reading each other would
    // nest 750 levels: the sum is bounded, so a chain of such links is refused, not run.
    type Shape = Box<dyn Fn(&str) -> String + Send>;
    let shapes: Vec<Shape> = vec![
        Box::new(|p| format!("{}{p}{}", "(".repeat(60), ")".repeat(60))),
        Box::new(|p| format!("{p}{}", " & \"1\"".repeat(60))),
        Box::new(|p| format!("{}{p}{}", "if(true, ".repeat(30), ", \"no\")".repeat(30))),
        Box::new(|p| format!("{}{p}{}", "join(\"\", ".repeat(30), ")".repeat(30))),
        Box::new(|p| format!("{p}{}", " & \"1\"".repeat(10))),
    ];
    for (n, shape) in shapes.into_iter().enumerate() {
        let done = std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(move || {
                let mut prj = project();
                chain(&mut prj, 15, &*shape);
                let last = get(&prj, &dev(), "user.p14");
                let first = get(&prj, &dev(), "user.p1");
                (last, error(&prj, &dev(), "user.p14"), first)
            })
            .unwrap()
            .join();
        let (last, message, first) = done.unwrap_or_else(|_| panic!("shape {n} panicked or overflowed"));
        assert!(!first.is_empty() && first != ERROR_TEXT, "shape {n}: {first}");
        if last == ERROR_TEXT {
            let message = message.unwrap();
            assert!(message.contains("nested"), "shape {n}: {message}");
        }
    }
    // Links of a short format chain as far as MAX_NESTING allows.
    let mut prj = project();
    chain(&mut prj, MAX_NESTING, &|p| p.to_string());
    assert_eq!(get(&prj, &dev(), &format!("user.p{}", MAX_NESTING - 1)), "x");
}

#[test]
fn nested_work_counts_against_the_one_budget_and_is_reported() {
    let mut prj = project();
    define(&mut prj, block("user.many", &format!("join(\",\", {})", vec!["1"; 1000].join(", ")), &["library"])).unwrap();
    let c = evaluate_text(&prj, &dev(), "user.many").unwrap();
    assert!(matches!(c.value, Value::Text(_)));
    assert!(c.steps > 1000, "the steps of the nested property are included: {}", c.steps);
    // Nine of them in a row do not fit the budget of the whole, however small each one is.
    let nine = ["user.many"; 9].join(" & ");
    let c = evaluate_text(&prj, &dev(), &nine).unwrap();
    assert!(matches!(&c.value, Value::Error(m) if m.contains("10000")), "{:?}", c.value);
    assert!(c.steps <= format_lang::DEFAULT_BUDGET);
}

#[test]
fn a_property_defined_after_the_format_that_reads_it_is_bound_when_it_is_renamed() {
    let mut prj = project();
    define(&mut prj, block("user.l1", "user.late", &["library"])).unwrap();
    define(&mut prj, user("user.late")).unwrap();
    set(&mut prj, &dev(), "user.late", "L").unwrap();
    assert_eq!(get(&prj, &dev(), "user.l1"), "L");
    let late = id_of(&prj, "user.late");
    schema::rename(&mut prj, late, "user.later").unwrap();
    assert_eq!(text_of(&prj, "user.l1"), "user.later");
    assert_eq!(get(&prj, &dev(), "user.l1"), "L");
    // Two block properties, the first defined before the second it reads.
    define(&mut prj, block("user.a", "\"a\" & user.b", &["library"])).unwrap();
    define(&mut prj, block("user.b", "\"b\"", &["library"])).unwrap();
    let b = id_of(&prj, "user.b");
    schema::rename(&mut prj, b, "user.bb").unwrap();
    assert_eq!(text_of(&prj, "user.a"), "\"a\" & user.bb");
    assert_eq!(get(&prj, &dev(), "user.a"), "ab");
}

#[test]
fn a_format_of_a_terminal_reads_function_properties_through_a_rename() {
    let mut prj = project();
    let function = PropDef { class: ObjectClass::Function, ..user("user.fn") };
    define(&mut prj, function).unwrap();
    let terminal = PropDef { class: ObjectClass::Terminal, ..block("user.t_label", "\"T:\" & user.fn", &["library"]) };
    define(&mut prj, terminal).unwrap();
    let t = function_in(&mut prj, 20, "term");
    set(&mut prj, &t, "user.fn", "F").unwrap();
    assert_eq!(get(&prj, &t, "user.t_label"), "T:F");
    let id = id_of(&prj, "user.fn");
    schema::rename(&mut prj, id, "user.func").unwrap();
    assert_eq!(text_of(&prj, "user.t_label"), "\"T:\" & user.func");
    assert_eq!(get(&prj, &t, "user.t_label"), "T:F");
    // A function definition that reads a terminal property.
    let tp = PropDef { class: ObjectClass::Terminal, ..user("user.tp") };
    define(&mut prj, tp).unwrap();
    let reader = PropDef { class: ObjectClass::Function, ..block("user.f_reads", "user.tp", &["library"]) };
    define(&mut prj, reader).unwrap();
    set(&mut prj, &t, "user.tp", "P").unwrap();
    assert_eq!(get(&prj, &t, "user.f_reads"), "P");
    let id = id_of(&prj, "user.tp");
    schema::rename(&mut prj, id, "user.tpp").unwrap();
    assert_eq!(text_of(&prj, "user.f_reads"), "user.tpp");
    assert_eq!(get(&prj, &t, "user.f_reads"), "P");
}

#[test]
fn a_rename_the_text_cannot_say_is_refused_and_one_it_can_write_in_full_is() {
    let mut prj = project();
    for (key, text) in [("user.c2", "user.c2"), ("user.c4", "c4 & \"x\""), ("user.c3", "c3"), ("user.c11", "user . c11")] {
        define(&mut prj, user(key)).unwrap();
        define(&mut prj, block(&format!("{key}_f"), text, &["library"])).unwrap();
        set(&mut prj, &dev(), key, "v").unwrap();
    }
    // A `-` reads as a minus and a word of the language cannot be a name: refused, nothing changed.
    for (key, new) in [("user.c2", "user.my-c2"), ("user.c4", "user.mod")] {
        let id = id_of(&prj, key);
        assert!(schema::rename(&mut prj, id, new).is_err(), "{new}");
        assert_eq!(properties::def(&prj, key).unwrap().key, key);
    }
    assert_eq!(get(&prj, &dev(), "user.c2_f"), "v");
    assert_eq!(get(&prj, &dev(), "user.c4_f"), "vx");
    // A short name with a dot is not one: the full key is written.
    let id = id_of(&prj, "user.c3");
    schema::rename(&mut prj, id, "user.x.c3n").unwrap();
    assert_eq!(text_of(&prj, "user.c3_f"), "user.x.c3n");
    assert_eq!(get(&prj, &dev(), "user.c3_f"), "v");
    // Spaces around the dot are part of the place that is replaced.
    let id = id_of(&prj, "user.c11");
    schema::rename(&mut prj, id, "user.c11n").unwrap();
    assert_eq!(text_of(&prj, "user.c11_f"), "user.c11n");
    assert_eq!(get(&prj, &dev(), "user.c11_f"), "v");
}

#[test]
fn a_new_name_that_a_let_variable_has_is_written_in_full() {
    let mut prj = project();
    define(&mut prj, user("user.c10")).unwrap();
    define(&mut prj, block("user.w_f", "let w = \"W\"\nc10 & w", &["library"])).unwrap();
    set(&mut prj, &dev(), "user.c10", "v").unwrap();
    assert_eq!(get(&prj, &dev(), "user.w_f"), "vW");
    let id = id_of(&prj, "user.c10");
    schema::rename(&mut prj, id, "user.w").unwrap();
    assert_eq!(text_of(&prj, "user.w_f"), "let w = \"W\"\nuser.w & w");
    assert_eq!(get(&prj, &dev(), "user.w_f"), "vW");
    define(&mut prj, user("user.c12")).unwrap();
    define(&mut prj, block("user.w3_f", "let z = \"Z\"\nc12 & z", &["library"])).unwrap();
    set(&mut prj, &dev(), "user.c12", "v").unwrap();
    let id = id_of(&prj, "user.c12");
    schema::rename(&mut prj, id, "user.z").unwrap();
    assert_eq!(text_of(&prj, "user.w3_f"), "let z = \"Z\"\nuser.z & z");
    assert_eq!(get(&prj, &dev(), "user.w3_f"), "vZ");
}

#[test]
fn a_hop_keeps_its_target_when_the_short_name_would_be_ambiguous_there() {
    let mut prj = project();
    define(&mut prj, user("user.c12")).unwrap();
    define(&mut prj, PropDef { class: ObjectClass::Device, ..user("other.c12n") }).unwrap();
    let function = PropDef { class: ObjectClass::Function, ..block("user.f_hop", "device.c12", &["library"]) };
    define(&mut prj, function).unwrap();
    let f = function_in(&mut prj, 10, "motor3");
    set(&mut prj, &dev(), "user.c12", "v").unwrap();
    assert_eq!(get(&prj, &f, "user.f_hop"), "v");
    let id = id_of(&prj, "user.c12");
    schema::rename(&mut prj, id, "user.c12n").unwrap();
    assert_eq!(text_of(&prj, "user.f_hop"), "device.user.c12n");
    assert_eq!(get(&prj, &f, "user.f_hop"), "v");
}

#[test]
fn a_bound_name_is_read_by_its_id_not_by_what_the_text_says_now() {
    let mut prj = project();
    define(&mut prj, user("user.c5")).unwrap();
    define(&mut prj, block("user.c5_f", "c5", &["library"])).unwrap();
    set(&mut prj, &dev(), "user.c5", "v").unwrap();
    // Another property with the same short name makes the name ambiguous, not the bound place.
    define(&mut prj, user("other.c5")).unwrap();
    assert_eq!(get(&prj, &dev(), "user.c5_f"), "v");
    assert!(evaluate_text(&prj, &dev(), "c5").unwrap().value != Value::Text("v".into()));
}

#[test]
fn removing_one_of_two_places_with_the_same_name_fails_only_that_place() {
    let mut prj = project();
    define(&mut prj, PropDef { class: ObjectClass::Function, ..user("f.code") }).unwrap();
    define(&mut prj, user("d.code")).unwrap();
    let function = PropDef { class: ObjectClass::Function, ..block("user.f_both", "if(true, code, device.code)", &["library"]) };
    define(&mut prj, function).unwrap();
    let f = function_in(&mut prj, 10, "motor3");
    set(&mut prj, &f, "f.code", "F").unwrap();
    set(&mut prj, &dev(), "d.code", "D").unwrap();
    assert_eq!(get(&prj, &f, "user.f_both"), "F");
    let d = id_of(&prj, "d.code");
    schema::remove(&mut prj, d).unwrap();
    assert_eq!(get(&prj, &f, "user.f_both"), "F");
}

#[test]
fn a_computed_value_has_the_type_of_the_definition_at_full_precision() {
    let mut prj = project();
    let quantity = |key: &str, text: &str| PropDef { ty: DataType::Quantity, unit_group: "current".into(), unit: "A".into(), ..block(key, text, &["library"]) };
    define(&mut prj, quantity("user.q", "0.0000001 A")).unwrap();
    assert_eq!(get(&prj, &dev(), "user.q").parse::<f64>().unwrap(), 0.0000001);
    // A number is read in the unit of the definition, and the typed value is read on.
    define(&mut prj, quantity("user.l8", "24")).unwrap();
    define(&mut prj, block("user.l9", "user.l8 > 10 A", &["library"])).unwrap();
    assert_eq!(properties::display(&prj, &dev(), "user.l8"), "24 A");
    assert_eq!(get(&prj, &dev(), "user.l9"), "true");
    // A value of another type is an error with its reason, not shown as it is.
    define(&mut prj, quantity("user.wrong", "5 V")).unwrap();
    assert_eq!(get(&prj, &dev(), "user.wrong"), ERROR_TEXT);
    assert!(error(&prj, &dev(), "user.wrong").unwrap().contains("invalid value"));
    let integer = PropDef { ty: DataType::Integer, ..block("user.int", "\"abc\"", &["library"]) };
    define(&mut prj, integer).unwrap();
    assert_eq!(get(&prj, &dev(), "user.int"), ERROR_TEXT);
    assert!(error(&prj, &dev(), "user.int").is_some());
    // A block property of a wrong type fails where another reads it.
    define(&mut prj, block("user.reads_int", "user.int", &["library"])).unwrap();
    assert_eq!(get(&prj, &dev(), "user.reads_int"), ERROR_TEXT);
    let ok = PropDef { ty: DataType::Integer, ..block("user.ok_int", "2 + 3", &["library"]) };
    define(&mut prj, ok).unwrap();
    assert_eq!(get(&prj, &dev(), "user.ok_int"), "5");
}

#[test]
fn saving_a_definition_again_keeps_the_bindings_its_text_has() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, block("user.label", "user.code", &["library"])).unwrap();
    set(&mut prj, &dev(), "user.code", "A7").unwrap();
    // The key changed without the text: the text is stale, the binding is right.
    prj.property_db.properties.iter_mut().find(|d| d.key == "user.code").unwrap().key = "user.ident".into();
    let mut again = properties::def(&prj, "user.label").unwrap().clone();
    again.name = "Another name".into();
    define(&mut prj, again).unwrap();
    assert_eq!(get(&prj, &dev(), "user.label"), "A7");
    // And saving after the merge of a library that renamed the property by id gives it the new name.
    let mut lib = prj.property_db.clone();
    lib.properties.iter_mut().find(|d| d.key == "user.ident").unwrap().key = "user.renamed".into();
    properties::merge_library(&mut prj, lib);
    assert_eq!(text_of(&prj, "user.label"), "user.renamed");
    assert_eq!(get(&prj, &dev(), "user.label"), "A7");
}

#[test]
fn a_merge_keeps_the_formats_of_the_project_bound_when_a_property_gets_another_id() {
    let mut mine = project();
    define(&mut mine, user("user.base")).unwrap();
    define(&mut mine, block("user.lab", "user.base", &["library"])).unwrap();
    set(&mut mine, &dev(), "user.base", "v").unwrap();
    // The library has `user.base` under an id that is free here: it replaces mine and adopts it.
    let mut theirs = project();
    theirs.client = 1;
    define(&mut theirs, user("user.base")).unwrap();
    let their_base = id_of(&theirs, "user.base");
    assert_ne!(their_base, id_of(&mine, "user.base"));
    assert!(properties::merge_library(&mut mine, theirs.property_db.clone()) >= 1);
    let base = id_of(&mine, "user.base");
    let lab = properties::def(&mine, "user.lab").unwrap();
    assert!(!lab.format.bindings.is_empty() && lab.format.bindings.iter().all(|b| b.id == base), "{:?} {base:?}", lab.format.bindings);
    let shown = get(&mine, &dev(), "user.lab");
    assert_ne!(shown, ERROR_TEXT, "{:?}", error(&mine, &dev(), "user.lab"));
}

#[test]
fn a_bound_read_equals_the_read_by_name_for_every_form_of_a_path() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, PropDef { class: ObjectClass::Project, ..user("user.proj") }).unwrap();
    define(&mut prj, PropDef { class: ObjectClass::Function, ..user("user.fn") }).unwrap();
    define(&mut prj, PropDef { class: ObjectClass::Terminal, ..user("user.tp") }).unwrap();
    set(&mut prj, &dev(), "user.code", "D").unwrap();
    set(&mut prj, &Object::Project, "user.proj", "P").unwrap();
    let t = function_in(&mut prj, 20, "term");
    set(&mut prj, &t, "user.fn", "F").unwrap();
    set(&mut prj, &t, "user.tp", "T").unwrap();
    let cases: [(Object, ObjectClass, &str); 6] = [
        (t.clone(), ObjectClass::Function, "device.code"),
        (t.clone(), ObjectClass::Function, "device.user.code"),
        (dev(), ObjectClass::Device, "code & user.code"),
        (t.clone(), ObjectClass::Terminal, "fn"),
        (t.clone(), ObjectClass::Function, "tp"),
        (t.clone(), ObjectClass::Function, "if(true, device.code, \"x\")"),
    ];
    for (i, (obj, class, text)) in cases.into_iter().enumerate() {
        let key = format!("user.eq{i}");
        define(&mut prj, PropDef { class, ..block(&key, text, &["library"]) }).unwrap();
        let by_name = evaluate_text(&prj, &obj, text).unwrap().value;
        assert!(!matches!(by_name, Value::Error(_)), "{text}: {by_name:?}");
        assert_eq!(get(&prj, &obj, &key), by_name.text(), "{text}");
    }
}

#[test]
fn saving_a_draft_opened_before_a_rename_keeps_the_value() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, block("user.label", "user.code", &["library"])).unwrap();
    set(&mut prj, &dev(), "user.code", "A7").unwrap();
    let draft = properties::def(&prj, "user.label").unwrap().clone();
    let id = id_of(&prj, "user.code");
    schema::rename(&mut prj, id, "user.ident").unwrap();
    define(&mut prj, draft).unwrap();
    assert_eq!(get(&prj, &dev(), "user.label"), "A7");
    assert_eq!(text_of(&prj, "user.label"), "user.ident");
}

#[test]
fn block_properties_read_through_a_hop() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    let function = PropDef { class: ObjectClass::Function, ..block("user.f_label", "\"F:\" & device.user.code", &["library"]) };
    define(&mut prj, function).unwrap();
    let spans = &properties::def(&prj, "user.f_label").unwrap().format.bindings;
    assert_eq!(spans.len(), 1);
    assert_eq!(&text_of(&prj, "user.f_label")[spans[0].start..spans[0].end], "user.code");
    set(&mut prj, &dev(), "user.code", "A7").unwrap();
    prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { id: 10, sym: "motor3".into(), tag: "-M1".into(), ..Default::default() });
    assert_eq!(get(&prj, &Object::Function(10), "user.f_label"), "F:A7");
    let id = id_of(&prj, "user.code");
    schema::rename(&mut prj, id, "user.ident").unwrap();
    assert_eq!(text_of(&prj, "user.f_label"), "\"F:\" & device.user.ident");
    assert_eq!(get(&prj, &Object::Function(10), "user.f_label"), "F:A7");
}

// ------------------------------------------------------------------- programs and cost

#[test]
fn the_cache_gives_the_same_program_for_the_same_bound_text_and_a_new_one_after_a_change() {
    let a = program("1 + x", &[]).unwrap();
    let compiled_once = compiled();
    assert!(Rc::ptr_eq(&a, &program("1 + x", &[]).unwrap()));
    assert_eq!(compiled(), compiled_once, "no second compile");
    // Another text, or the same text bound to other properties, is another program.
    assert!(!Rc::ptr_eq(&a, &program("1 + y", &[]).unwrap()));
    let bound = [Binding { start: 4, end: 5, id: PropId(70_000) }];
    let b = program("1 + x", &bound).unwrap();
    assert!(!Rc::ptr_eq(&a, &b));
    assert!(Rc::ptr_eq(&b, &program("1 + x", &bound).unwrap()));
    let rebound = [Binding { id: PropId(70_001), ..bound[0] }];
    assert!(!Rc::ptr_eq(&b, &program("1 + x", &rebound).unwrap()));
    assert_eq!(cache_key("1 + x", &bound), cache_key("1 + x", &bound));
    assert_ne!(cache_key("1 + x", &bound), cache_key("1 + x", &rebound));
    assert_ne!(cache_key("1 + x", &[]), cache_key("1 + y", &[]));
    // What does not parse is no program, and none is kept for it.
    assert!(program("1 +", &[]).is_err());
}

#[test]
fn a_block_property_runs_compiled_once_and_again_after_its_format_changes() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, block("user.label", "\"X\" & user.code", &["library"])).unwrap();
    set(&mut prj, &dev(), "user.code", "A7").unwrap();
    assert_eq!(get(&prj, &dev(), "user.label"), "XA7");
    let first = compiled();
    for _ in 0..20 {
        assert_eq!(get(&prj, &dev(), "user.label"), "XA7");
    }
    assert_eq!(compiled(), first, "the program is compiled once");
    define(&mut prj, PropDef { format: FormatDef { text: "\"Y\" & user.code".into(), ..Default::default() }, ..block("user.label", "", &["library"]) }).unwrap();
    assert_eq!(get(&prj, &dev(), "user.label"), "YA7");
    assert_eq!(compiled(), first + 1, "a changed format is compiled again");
    // A text with a syntax error gives its error each time and is never a program.
    let c = evaluate_text(&prj, &dev(), "1 +");
    assert!(c.is_err());
}

#[test]
fn the_cost_estimate_is_the_steps_of_the_program_and_grows_with_what_it_does() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    define(&mut prj, block("user.small", "user.code & \"!\"", &["library"])).unwrap();
    let items = |n: usize| format!("join(\",\", {})", vec!["1"; n].join(", "));
    define(&mut prj, block("user.big", &items(1000), &["library"])).unwrap();
    let cost_of = |key: &str| cost(&prj, properties::def(&prj, key).unwrap()).unwrap();
    let (small, big) = (cost_of("user.small"), cost_of("user.big"));
    assert!(small < 10 && big > 2000, "{small} {big}");
    // For a format that reads no set, the estimate is what a run takes (and the run stays within it).
    set(&mut prj, &dev(), "user.code", "A7").unwrap();
    let run = compute(&prj, &dev(), properties::def(&prj, "user.small").unwrap(), "user.small");
    assert_eq!(run.steps, small);
    assert_eq!(cost(&prj, properties::def(&prj, "user.code").unwrap()), None, "no format, no estimate");
    // Only the one above the limit is expensive.
    assert_eq!(expensive(&prj).iter().map(|e| e.0.as_str()).collect::<Vec<_>>(), ["user.big"]);
}

#[test]
fn a_format_text_is_checked_for_syntax_names_and_cost() {
    let mut prj = project();
    define(&mut prj, user("user.code")).unwrap();
    let good = check(&prj, ObjectClass::Device, "-- label\n\"X\" & user.code & code & pi");
    assert_eq!((good.errors.len(), good.reads.clone()), (0, vec!["user.code".to_string()]));
    assert!(good.cost > 0);
    let unknown = check(&prj, ObjectClass::Device, "user.code & user.nothing & other.thing");
    assert_eq!(unknown.errors.len(), 2, "{:?}", unknown.errors);
    assert!(unknown.errors[0].contains("user.nothing"), "{:?}", unknown.errors);
    let repeated = check(&prj, ObjectClass::Device, "user.nothing & user.code & user.nothing");
    assert_eq!(repeated.errors.len(), 1, "{:?}", repeated.errors);
    let syntax = check(&prj, ObjectClass::Device, "(1 +");
    assert_eq!((syntax.errors.len(), syntax.cost), (1, 0));
    assert!(syntax.errors[0].contains("at character"), "{:?}", syntax.errors);
}

// ---------------------------------------------------------------------------- sets

fn star_delta() -> Project {
    openecraft_core::sample::example("star_delta_starter").unwrap()
}

fn motor() -> Object {
    Object::Device("-M1".into())
}

/// The value of a format text at an object, with its steps and reads.
fn eval(prj: &Project, obj: &Object, text: &str) -> Computed {
    evaluate_text(prj, obj, text).unwrap_or_else(|e| panic!("{text}: {}", describe(text, &e)))
}

fn text(prj: &Project, obj: &Object, source: &str) -> String {
    let c = eval(prj, obj, source);
    assert!(!matches!(c.value, Value::Error(_)), "{source}: {:?}", c.value);
    c.value.text()
}

/// The terminals of the project (functions of terminal symbols).
fn terminals(prj: &Project) -> Vec<u64> {
    prj.pages
        .iter()
        .flat_map(|p| p.symbols.iter())
        .filter(|s| prj.symbol(&s.sym).is_some_and(|d| d.func == openecraft_core::symbols::Func::Terminal))
        .map(|s| s.id)
        .collect()
}

#[test]
fn the_functions_and_connection_points_of_a_device() {
    let prj = star_delta();
    let tagged: Vec<&openecraft_core::model::SymbolInst> = prj.pages.iter().flat_map(|p| p.symbols.iter()).filter(|s| s.tag == "-M1").collect();
    assert_eq!(text(&prj, &motor(), "count(device_functions)"), tagged.len().to_string());
    let pins: usize = tagged.iter().map(|s| prj.symbol(&s.sym).unwrap().pins.iter().filter(|p| !p.internal).count()).sum();
    assert!(pins >= 6, "the motor has its six connection points");
    assert_eq!(text(&prj, &motor(), "count(connection_points)"), pins.to_string());
    // A function reads the connection points of its own, and the functions of its device.
    let function = Object::Function(tagged[0].id);
    assert_eq!(text(&prj, &function, "count(connection_points)"), pins.to_string());
    assert_eq!(text(&prj, &function, "count(device_functions)"), tagged.len().to_string());
    // The names of the connection points are their designations.
    let names = text(&prj, &motor(), "join(\",\", connection_points.name)");
    assert_eq!(names.split(',').count(), pins, "{names}");
    assert_eq!(text(&prj, &motor(), "connection_points[1].number"), "1");
}

/// Roadmap 2.43: the stable id and the logic attributes of a connection point are read like its name.
#[test]
fn the_logic_attributes_of_connection_points() {
    let mut prj = star_delta();
    let (page, at) = prj.pages.iter().enumerate().find_map(|(page, p)| p.symbols.iter().position(|s| s.tag == "-M1").map(|at| (page, at))).unwrap();
    assert_eq!(text(&prj, &motor(), "count(connection_points[direction = \"out\"])"), "0");
    prj.pages[page].symbols[at].set_point_value(0, "direction", "out").unwrap();
    assert_eq!(text(&prj, &motor(), "count(connection_points[direction = \"out\"])"), "1");
    assert_eq!(text(&prj, &motor(), "connection_points[1].id"), "1");
    assert_eq!(text(&prj, &motor(), "connection_points[1].type"), "electrical");
}

#[test]
fn a_connection_point_reaches_its_targets_through_the_wires() {
    let prj = star_delta();
    let devices = text(&prj, &motor(), "join(\",\", distinct(connection_points.target.device.tag))");
    assert!(devices.contains("-X1"), "the windings are wired to the terminals: {devices}");
    let targets = eval(&prj, &motor(), "count(connection_points.target)");
    assert!(matches!(targets.value, Value::Num(n) if n >= 6.0), "{:?}", targets.value);
    // A target is a function: it has its page and the project.
    assert_eq!(text(&prj, &motor(), "first(connection_points.target.page.name)"), "2");
    assert_eq!(text(&prj, &motor(), "first(connection_points.project.name)"), text(&prj, &motor(), "project.name"));
}

#[test]
fn the_sum_of_the_cross_sections_behind_the_connection_points_of_a_device() {
    let mut prj = star_delta();
    let terms = terminals(&prj);
    assert!(terms.len() >= 6, "the terminals of -X1");
    for id in &terms {
        set(&mut prj, &Object::Function(*id), "terminal.cross_section", "1.5 mm2").unwrap();
    }
    let wired = eval(&prj, &motor(), "count(connection_points.target)").value.num().unwrap();
    let sum = eval(&prj, &motor(), "sum(connection_points.target.cross_section)");
    assert_eq!(sum.value.text(), format!("{} mm2", wired * 1.5), "{:?}", sum.value);
    // As the format of a block property of the device.
    let mut def = block("user.wired", "sum(connection_points.target.cross_section)", &[]);
    def.ty = DataType::Quantity;
    def.unit_group = "area".into();
    def.unit = "mm²".into();
    define(&mut prj, def).unwrap();
    assert_eq!(properties::display(&prj, &motor(), "user.wired"), format!("{} mm²", wired * 1.5));
    assert_eq!(error(&prj, &motor(), "user.wired"), None);
}

#[test]
fn a_filter_and_the_match_example_of_the_property_documentation() {
    let mut prj = star_delta();
    let earthed = text(&prj, &motor(), "count(connection_points[kind = \"PE\"])") != "0";
    assert_eq!(
        text(&prj, &motor(), "match count(connection_points[kind = \"PE\"]) { 0 => \"no earth\", 1 => \"earthed\", _ => \"several\" }"),
        if earthed { "earthed" } else { "no earth" }
    );
    // The match of the documentation, with the voltage of the motor.
    set(&mut prj, &motor(), "device.rated_voltage", "400").unwrap();
    let doc = "let voltage = coalesce(rated_voltage, device.part.rated_voltage)\nlet kind = match voltage {\n  < 50 V  => \"SELV\",\n  < 400 V => \"LV\",\n  _       => \"MV\",\n}\nif kind = \"SELV\" {\n  join(\" \", tag, voltage)\n} else {\n  join(\" \", tag, voltage, kind)\n}";
    assert_eq!(text(&prj, &motor(), doc), "-M1 400 V MV");
    set(&mut prj, &motor(), "device.rated_voltage", "24").unwrap();
    assert_eq!(text(&prj, &motor(), doc), "-M1 24 V");
}

#[test]
fn a_set_is_one_read_and_each_element_one_step() {
    let prj = star_delta();
    let pins = text(&prj, &motor(), "count(connection_points)").parse::<u64>().unwrap();
    let c = eval(&prj, &motor(), "count(connection_points)");
    // The call, the path, and one step for each connection point.
    assert_eq!(c.steps, 2 + pins);
    let sets: Vec<_> = c.reads.iter().filter(|r| r.key == "connection_points").collect();
    assert_eq!(sets.len(), 1, "{:?}", c.reads);
    assert_eq!(sets[0].object, "device:-M1");
    // Through a hop the elements of both sets are visited.
    let wired = eval(&prj, &motor(), "count(connection_points.target)");
    let targets = wired.value.num().unwrap() as u64;
    assert!(wired.steps >= 2 + pins + targets, "{} steps for {pins} points and {targets} targets", wired.steps);
}

#[test]
fn an_empty_set_gives_empty_aggregates_and_no_error() {
    let prj = star_delta();
    let nobody = Object::Device("-NOBODY".into());
    for (source, want) in [
        ("count(connection_points)", "0"),
        ("sum(connection_points.target.cross_section)", "0"),
        ("avg(connection_points.target.cross_section)", ""),
        ("min(connection_points.target.cross_section)", ""),
        ("max(connection_points.target.cross_section)", ""),
        ("median(connection_points.target.cross_section)", ""),
        ("mode(connection_points.target.cross_section)", ""),
        ("stddev(connection_points.target.cross_section)", ""),
        ("distinct_count(connection_points.name)", "0"),
        ("count(device_functions)", "0"),
    ] {
        assert_eq!(text(&prj, &nobody, source), want, "{source}");
    }
    // A set whose elements have no value for the name gives empty values, a name nobody has an error.
    let c = eval(&prj, &motor(), "sum(connection_points.target.nothing_like_it)");
    assert!(matches!(c.value, Value::Error(_)), "{:?}", c.value);
}

#[test]
fn the_tree_and_the_compiled_program_read_sets_the_same() {
    let prj = star_delta();
    for source in [
        "count(connection_points)",
        "join(\",\", connection_points.name)",
        "join(\",\", connection_points[kind = \"PE\"].name)",
        "count(connection_points.target)",
        "join(\",\", map(connection_points, join(\"|\", target.device.tag)))",
        "join(\",\", map(sort(connection_points, name, \"desc\"), name))",
        "any(connection_points, name = \"U1\") & all(connection_points, number > 0) & none(connection_points, name = \"Q\")",
        "count(distinct(connection_points.target))",
        "first(device_functions) & last(device_functions)",
        "sum(connection_points.target.cross_section)",
    ] {
        let expr = parse(source).unwrap();
        let obj = motor();
        let (mut a, mut b) = (reader(&prj, &obj), reader(&prj, &obj));
        let tree = format_lang::evaluate(&expr, &mut a, &Options::default());
        let compiled = format_lang::compile(&expr, &Options::default()).run(&mut b, format_lang::DEFAULT_BUDGET);
        assert_eq!(tree, compiled, "{source}");
        assert!(!matches!(tree.value, Value::Error(_)), "{source}: {:?}", tree.value);
        assert_eq!(a.reads, b.reads, "{source}");
    }
}

#[test]
fn a_custom_property_read_through_a_set_is_bound_and_follows_a_rename() {
    let mut prj = star_delta();
    let mut gauge = user("user.gauge");
    gauge.class = ObjectClass::Terminal;
    gauge.ty = DataType::Integer;
    define(&mut prj, gauge).unwrap();
    for (i, id) in terminals(&prj).into_iter().enumerate() {
        set(&mut prj, &Object::Function(id), "user.gauge", &(i + 1).to_string()).unwrap();
    }
    let mut def = block("user.gauge_sum", "sum(connection_points.target.gauge)", &[]);
    def.ty = DataType::Integer;
    define(&mut prj, def).unwrap();
    let before = get(&prj, &motor(), "user.gauge_sum");
    assert_ne!(before, "0", "the motor is wired to terminals that have a gauge");
    assert_eq!(properties::def(&prj, "user.gauge_sum").unwrap().format.bindings.len(), 1, "the name is bound");
    let id = id_of(&prj, "user.gauge");
    schema::rename(&mut prj, id, "user.wire_gauge").unwrap();
    assert_eq!(text_of(&prj, "user.gauge_sum"), "sum(connection_points.target.wire_gauge)");
    assert_eq!(get(&prj, &motor(), "user.gauge_sum"), before);
}

#[test]
fn a_format_with_sets_is_checked_and_its_cost_grows_with_the_project() {
    let prj = star_delta();
    let good = check(&prj, ObjectClass::Device, "sum(connection_points[kind = \"PE\"].target.cross_section) + count(device_functions)");
    assert!(good.errors.is_empty(), "{:?}", good.errors);
    assert!(good.cost > 1, "{}", good.cost);
    // The names inside a filter are the element's first: those of a connection point are
    // known, a name no property has is reported there too.
    assert!(check(&prj, ObjectClass::Device, "count(connection_points[kind = \"PE\" and name = \"x\"])").errors.is_empty());
    assert_eq!(check(&prj, ObjectClass::Device, "count(connection_points[nothing = 1])").errors.len(), 1);
    assert_eq!(check(&prj, ObjectClass::Device, "map(connection_points, nothing)").errors.len(), 1);
    assert!(check(&prj, ObjectClass::Device, "count(device_functions[cross_section > 1])").errors.is_empty());
    let unknown = check(&prj, ObjectClass::Device, "count(connection_pointz)");
    assert_eq!(unknown.errors.len(), 1, "{:?}", unknown.errors);
    // A set weighs by the largest one of the project.
    let (small, big) = (SetSizes { functions: 1, connection_points: 1, target: 1, device_parts: 1 }, SetSizes::of(&prj));
    assert!(big.connection_points >= 6 && big.functions >= 1, "{big:?}");
    let program = program("sum(connection_points.target.cross_section)", &[]).unwrap();
    assert!(estimate_sets(&program, &big) > estimate_sets(&program, &small));
    assert_eq!(estimate(&prj, &program), estimate_sets(&program, &big));
}

#[test]
fn the_names_a_connection_point_and_its_relations_have() {
    let prj = star_delta();
    let pin = path::Node::Pin { symbol: prj.pages.iter().flat_map(|p| p.symbols.iter()).find(|s| s.tag == "-M1").unwrap().id, pin: 0 };
    assert_eq!(path::pin_value(&prj, pin_symbol(&pin), 0, "number"), Some(PropValue::Int(1)));
    assert_eq!(path::pin_value(&prj, pin_symbol(&pin), 0, "nothing"), None);
    let names = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(path::navigates(&names(&["connection_points"])));
    assert!(path::navigates(&names(&["device_functions", "connection_points", "target"])));
    assert!(path::navigates(&names(&["connection_points", "name"])));
    assert!(!path::navigates(&names(&["name"])));
    assert!(!path::navigates(&names(&["part", "name"])));
}

#[test]
fn names_inside_filters_and_element_arguments_are_bound_and_follow_a_rename() {
    let mut prj = star_delta();
    let mut gauge = user("user.gauge");
    gauge.class = ObjectClass::Terminal;
    gauge.ty = DataType::Integer;
    define(&mut prj, gauge).unwrap();
    for (i, id) in terminals(&prj).into_iter().enumerate() {
        set(&mut prj, &Object::Function(id), "user.gauge", &(i + 1).to_string()).unwrap();
    }
    let source = "count(connection_points.target[gauge > 2]) * 1000 + sum(map(connection_points.target, gauge))";
    let mut def = block("user.gauge_use", source, &[]);
    def.ty = DataType::Integer;
    define(&mut prj, def).unwrap();
    let before = get(&prj, &motor(), "user.gauge_use");
    assert_ne!(before, "0");
    assert_eq!(properties::def(&prj, "user.gauge_use").unwrap().format.bindings.len(), 2, "both names are bound");
    let id = id_of(&prj, "user.gauge");
    schema::rename(&mut prj, id, "user.wire_gauge").unwrap();
    assert_eq!(text_of(&prj, "user.gauge_use"), source.replace("gauge", "wire_gauge"));
    assert_eq!(get(&prj, &motor(), "user.gauge_use"), before);
    // The name is reported when no property of the element has it, and read as one.
    let checked = check(&prj, ObjectClass::Device, &text_of(&prj, "user.gauge_use"));
    assert!(checked.errors.is_empty(), "{:?}", checked.errors);
    assert!(checked.reads.contains(&"user.wire_gauge".to_string()), "{:?}", checked.reads);
    assert_eq!(check(&prj, ObjectClass::Device, source).errors.len(), 1, "the old name is unknown now, in the filter and in the map");
}

#[test]
fn device_functions_is_the_number_of_functions_and_the_set_has_its_own_name() {
    let prj = star_delta();
    let first = Object::Function(terminals(&prj)[0]);
    let function = Object::Function(prj.pages.iter().flat_map(|p| p.symbols.iter()).find(|s| s.tag == "-M1").unwrap().id);
    for at in [motor(), function.clone(), first] {
        let number = text(&prj, &at, "device.functions");
        if at == motor() {
            assert_eq!(text(&prj, &at, "functions"), number);
        }
        assert!(number.parse::<u32>().is_ok(), "{number}");
        assert_ne!(text(&prj, &at, "count(device_functions)"), "", "the set is its own name");
    }
    let named = check(&prj, ObjectClass::Device, "functions");
    assert!(named.errors.is_empty() && named.reads == vec!["device.functions".to_string()], "{named:?}");
    assert!(check(&prj, ObjectClass::Device, "count(device_functions)").reads.is_empty());
}

#[test]
fn the_size_of_the_target_set_is_an_upper_bound_through_junctions() {
    for key in ["star_delta_starter", "lamp_circuit"] {
        let prj = openecraft_core::sample::example(key).unwrap();
        let sizes = SetSizes::of(&prj);
        for s in prj.pages.iter().flat_map(|p| p.symbols.iter()).filter(|s| !s.tag.is_empty()) {
            let pins = path::hop(&prj, &path::Node::Object(Object::Function(s.id)), "connection_points").unwrap().nodes;
            for pin in pins {
                let targets = path::hop(&prj, &pin, "target").unwrap().nodes.len() as u64;
                assert!(targets <= sizes.target, "{key}: {targets} against {}", sizes.target);
            }
        }
    }
}

#[test]
fn counting_a_set_counts_connection_points_without_a_designation() {
    let mut prj = star_delta();
    let id = prj.pages.iter().flat_map(|p| p.symbols.iter()).find(|s| s.tag == "-M1").unwrap().id;
    let n = path::hop(&prj, &path::Node::Object(Object::Function(id)), "connection_points").unwrap().nodes.len();
    for p in prj.pages.iter_mut() {
        for s in p.symbols.iter_mut().filter(|s| s.id == id) {
            s.tag.clear();
            s.pins.iter_mut().for_each(String::clear);
        }
    }
    assert_eq!(text(&prj, &Object::Function(id), "count(connection_points)"), n.to_string());
}

fn pin_symbol(node: &path::Node) -> u64 {
    match node {
        path::Node::Pin { symbol, .. } => *symbol,
        other => panic!("{other:?}"),
    }
}

fn reader<'a>(prj: &'a Project, obj: &'a Object) -> Reader<'a> {
    Reader { prj, obj, at: None, derived: None, bindings: &[], reads: Vec::new(), deps: Vec::new(), pending: 0, nodes: Vec::new(), handles: HashMap::new() }
}

#[test]
fn the_parts_of_a_device_are_a_set_of_one_part_per_reference() {
    let mut prj = star_delta();
    let tag = prj.devices.iter().find(|(_, d)| !d.parts.is_empty()).map(|(t, _)| t.clone()).expect("a device with a part");
    let first = prj.devices[&tag].parts[0].clone();
    prj.devices.get_mut(&tag).unwrap().parts.push(first.clone());
    let refs = prj.devices[&tag].parts.clone();
    let device = Object::Device(tag.clone());
    assert_eq!(text(&prj, &device, "count(device_parts)"), refs.len().to_string(), "a part referenced twice counts twice");
    let numbers: Vec<String> = refs.iter().map(|r| r.number.clone()).collect();
    assert_eq!(text(&prj, &device, "join(\",\", map(device_parts, part.number))"), numbers.join(","));
    let total: u32 = refs.iter().map(|r| r.quantity()).sum();
    assert_eq!(text(&prj, &device, "sum(device_parts.quantity)"), total.to_string());
    assert_eq!(check(&prj, ObjectClass::Device, "sum(device_parts.quantity) & join(\",\", map(device_parts, quantity))").errors, Vec::<String>::new());
    assert_eq!(check(&prj, ObjectClass::Device, "quantity").errors.len(), 1, "only at a part reference");
    // A function reads the parts of its device; a device without parts has none.
    let function = prj.pages.iter().flat_map(|p| p.symbols.iter()).find(|s| s.tag == tag).unwrap().id;
    assert_eq!(text(&prj, &Object::Function(function), "count(device_parts)"), refs.len().to_string());
    prj.devices.get_mut(&tag).unwrap().parts.clear();
    assert_eq!(text(&prj, &device, "count(device_parts)"), "0");
}

/// Serves `voltage` at the first net.
struct OneNet;

impl Derived for OneNet {
    fn value(&self, kind: properties::DerivedKind, row: u32, name: &str) -> Option<Value> {
        (kind == properties::DerivedKind::Net && row == 0 && name == "voltage").then(|| Value::Text("24 V".into()))
    }
}

#[test]
fn a_derived_object_is_read_through_the_properties_a_run_passes_in() {
    let prj = project();
    let net = Object::Derived(properties::DerivedKind::Net, 0);
    let c = evaluate_text_in(&prj, Some(&OneNet), &net, "voltage").unwrap();
    assert_eq!(c.value, Value::Text("24 V".into()));
    assert_eq!(c.reads, vec![Read { object: "net:0".into(), key: "voltage".into() }]);
    assert!(matches!(evaluate_text_in(&prj, Some(&OneNet), &net, "current").unwrap().value, Value::Error(_)), "an unknown name");
    assert!(matches!(evaluate_text(&prj, &net, "voltage").unwrap().value, Value::Error(_)), "no properties without a run");
}
