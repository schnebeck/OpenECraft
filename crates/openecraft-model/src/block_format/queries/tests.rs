use super::*;
use crate::model::properties::{FormatDef, Group, ObjectClass, PropDef};
use crate::model::{DeviceData, SymbolInst};
use crate::properties::{define, set};

const DEVICES: usize = 6;

fn tag(i: usize) -> String {
    format!("-M{i}")
}

fn dev(i: usize) -> Object {
    Object::Device(tag(i))
}

fn user(key: &str, class: ObjectClass) -> PropDef {
    PropDef { key: key.into(), name: key.into(), class, group: Group::User, ..Default::default() }
}

fn block(key: &str, class: ObjectClass, text: &str, overrides: &[&str]) -> PropDef {
    PropDef { override_levels: overrides.iter().map(|s| s.to_string()).collect(), format: FormatDef { text: text.into(), ..Default::default() }, ..user(key, class) }
}

/// Devices `-M0` .. with a code, a label of their code, a label reading the label (a block
/// property inside a block property), a constant and functions 100 .. reading their device's code.
fn project() -> Project {
    let mut prj = Project::default();
    define(&mut prj, user("user.code", ObjectClass::Device)).unwrap();
    define(&mut prj, block("user.label", ObjectClass::Device, "\"X\" & user.code", &["object"])).unwrap();
    define(&mut prj, block("user.outer", ObjectClass::Device, "\"<\" & user.label & \">\"", &["library"])).unwrap();
    define(&mut prj, block("user.fixed", ObjectClass::Device, "\"F\"", &["library"])).unwrap();
    define(&mut prj, block("user.f_label", ObjectClass::Function, "\"F:\" & device.user.code", &["library"])).unwrap();
    for i in 0..DEVICES {
        prj.devices.insert(tag(i), DeviceData::default());
        set(&mut prj, &dev(i), "user.code", &format!("c{i}")).unwrap();
        prj.pages[0].symbols.push(SymbolInst { id: 100 + i as u64, sym: "motor3".into(), tag: tag(i), ..Default::default() });
    }
    prj
}

/// The block properties of devices that sets, connection points and relations give.
const SETS: [&str; 5] = ["user.out", "user.names", "user.funcs", "user.page", "user.terms"];

/// The formats of [`SETS`]: the last reads a property only terminals have (not bound: a built-in one).
const FORMATS: [&str; 5] = ["count(connection_points[direction = \"out\"])", "join(\",\", connection_points.name)", "join(\",\", device_functions)", "page.name", "join(\",\", device_functions.terminal.description)"];

/// Every block property of the project with its value as `properties::get` gives it now.
fn all(prj: &Project) -> Vec<(Object, &'static str)> {
    let mut out = Vec::new();
    for i in 0..DEVICES {
        for key in ["user.label", "user.outer", "user.fixed"] {
            out.push((dev(i), key));
        }
        for key in SETS.into_iter().filter(|k| properties::def(prj, k).is_some()) {
            out.push((dev(i), key));
        }
        out.push((Object::Function(100 + i as u64), "user.f_label"));
    }
    out.retain(|(o, _)| o.exists(prj));
    out
}

/// Asks for every value and compares it with a full computation.
fn same_as_full(values: &mut BlockValues, prj: &Project) {
    for (obj, key) in all(prj) {
        assert_eq!(values.get(prj, &obj, key), properties::get(prj, &obj, key), "{obj:?} {key}");
    }
}

#[test]
fn after_an_edit_only_the_block_properties_that_read_it_are_computed_again() {
    let mut prj = project();
    let mut values = BlockValues::new();
    values.sync(&prj);
    same_as_full(&mut values, &prj);
    assert_eq!(values.computed(), 4 * DEVICES);
    assert_eq!(values.get(&prj, &dev(3), "user.outer"), "<Xc3>");

    // Asked again without an edit: nothing is computed or looked at.
    let looked = values.looked_at();
    same_as_full(&mut values, &prj);
    assert_eq!((values.computed(), values.looked_at()), (4 * DEVICES, looked));

    // The code of -M3: its label, the label around it and the label of its function.
    set(&mut prj, &dev(3), "user.code", "new").unwrap();
    values.sync(&prj);
    same_as_full(&mut values, &prj);
    assert_eq!(values.computed(), 4 * DEVICES + 3);
    assert_eq!(values.get(&prj, &dev(3), "user.outer"), "<Xnew>");
    assert_eq!(values.get(&prj, &Object::Function(103), "user.f_label"), "F:new");

    // A property no format reads: nothing.
    define(&mut prj, user("user.note", ObjectClass::Device)).unwrap();
    values.sync(&prj);
    same_as_full(&mut values, &prj);
    let before = values.computed();
    set(&mut prj, &dev(1), "user.note", "n").unwrap();
    values.sync(&prj);
    same_as_full(&mut values, &prj);
    assert_eq!(values.computed(), before);
}

#[test]
fn an_own_value_a_moved_function_and_a_changed_definition_are_seen() {
    let mut prj = project();
    let mut values = BlockValues::new();
    same_as_full(&mut values, &prj);
    let start = values.computed();

    // An own value wins over the format: the label and the one reading it.
    set(&mut prj, &dev(2), "user.label", "mine").unwrap();
    values.sync(&prj);
    same_as_full(&mut values, &prj);
    assert_eq!(values.get(&prj, &dev(2), "user.outer"), "<mine>");
    assert_eq!(values.computed(), start + 2);

    // A function moved to another device reads that device's code.
    prj.pages[0].symbols[0].tag = tag(5);
    values.sync(&prj);
    same_as_full(&mut values, &prj);
    assert_eq!(values.get(&prj, &Object::Function(100), "user.f_label"), "F:c5");
    assert_eq!(values.computed(), start + 3);

    // A definition changed: everything again.
    define(&mut prj, block("user.fixed", ObjectClass::Device, "\"G\"", &["library"])).unwrap();
    values.sync(&prj);
    let before = values.computed();
    same_as_full(&mut values, &prj);
    assert_eq!(values.computed(), before + all(&prj).len());
    assert_eq!(values.get(&prj, &dev(0), "user.fixed"), "G");
}

#[test]
fn a_language_chosen_without_an_edit_computes_the_values_again() {
    let prj = project();
    let mut values = BlockValues::new();
    values.sync(&prj);
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || same_as_full(&mut values, &prj));
    let before = values.computed();
    // No edit and no sync: the texts a format gives may be in the language (messages, numbers).
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || same_as_full(&mut values, &prj));
    assert_eq!(values.computed(), 2 * before);
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || same_as_full(&mut values, &prj));
    assert_eq!(values.computed(), 2 * before);
}

#[test]
fn a_symbol_swap_that_changes_the_classes_of_a_read_function_is_seen() {
    let mut prj = project();
    define(&mut prj, block("user.terms", ObjectClass::Device, "join(\",\", device_functions.terminal.description)", &["library"])).unwrap();
    // Two terminals of -M2: while one of them is none, the value is that of the other.
    prj.pages[0].symbols[2].sym = "term".into();
    prj.pages[0].symbols.push(SymbolInst { id: 200, sym: "term".into(), tag: tag(2), ..Default::default() });
    set(&mut prj, &Object::Function(102), "terminal.description", "t2").unwrap();
    set(&mut prj, &Object::Function(200), "terminal.description", "x").unwrap();
    let mut values = BlockValues::new();
    values.sync(&prj);
    let both = properties::get(&prj, &dev(2), "user.terms");
    assert_eq!(values.get(&prj, &dev(2), "user.terms"), both);
    assert!(both.contains("t2") && both.contains('x'), "{both}");

    // No longer a terminal: the property is gone from the function, and back with the symbol.
    for sym in ["motor3", "term"] {
        prj.pages[0].symbols[2].sym = sym.into();
        values.sync(&prj);
        assert_eq!(values.get(&prj, &dev(2), "user.terms"), properties::get(&prj, &dev(2), "user.terms"), "{sym}");
    }
    assert_eq!(values.get(&prj, &dev(2), "user.terms"), both);
}

/// An own value that turns up for a part's property with a format (a definition `define` refuses,
/// read from a library file; an import writes the map) is read instead of the format, though
/// `properties::get` gives the part value either way (review of #1358).
#[test]
fn an_own_value_of_a_part_property_with_a_format_is_seen() {
    let mut prj = project();
    define(&mut prj, block("user.pp", ObjectClass::Device, "\"F\"", &["object"])).unwrap();
    define(&mut prj, block("user.reads", ObjectClass::Device, "user.pp", &["library"])).unwrap();
    prj.property_db.properties.iter_mut().find(|d| d.key == "user.pp").unwrap().class = ObjectClass::Part;
    let mut values = BlockValues::new();
    values.sync(&prj);
    assert_eq!(values.get(&prj, &dev(2), "user.reads"), properties::get(&prj, &dev(2), "user.reads"));
    assert_eq!(values.get(&prj, &dev(2), "user.reads"), "F");

    prj.devices.get_mut("-M2").unwrap().values.insert("user.pp".into(), "own".into());
    values.sync(&prj);
    assert_eq!(values.get(&prj, &dev(2), "user.reads"), properties::get(&prj, &dev(2), "user.reads"));
}

#[test]
fn a_property_without_a_format_is_read_as_it_is() {
    let prj = project();
    let mut values = BlockValues::new();
    assert_eq!(values.get(&prj, &dev(1), "user.code"), "c1");
    assert_eq!(values.computed(), 0);
}

/// The done-when of PR 7: on random edits the kept values equal a full computation.
#[test]
fn on_random_edits_the_kept_values_equal_a_full_computation() {
    let mut prj = project();
    for (key, text) in SETS.into_iter().zip(FORMATS) {
        define(&mut prj, block(key, ObjectClass::Device, text, &["library"])).unwrap();
    }
    for i in 0..DEVICES {
        prj.pages[0].symbols[i].sym = "term".into();
        set(&mut prj, &Object::Function(100 + i as u64), "terminal.description", &format!("t{i}")).unwrap();
    }
    let mut lang = openecraft_i18n::Lang::En;
    let mut values = BlockValues::new();
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    for step in 0..300 {
        let i = next(DEVICES);
        match next(10) {
            // Refused for a device that is gone: then nothing changed.
            0 | 1 => drop(set(&mut prj, &dev(i), "user.code", &format!("v{step}"))),
            2 => drop(set(&mut prj, &dev(i), "user.label", if next(2) == 0 { "" } else { "own" })),
            3 => prj.pages[0].symbols[i].tag = tag(next(DEVICES)),
            4 => {
                let code = prj.devices.remove(&tag(i));
                if code.is_none() {
                    prj.devices.insert(tag(i), DeviceData::default());
                }
            }
            5 => define(&mut prj, block("user.outer", ObjectClass::Device, &format!("\"{}\" & user.label", next(3)), &["library"])).unwrap(),
            6 => drop(prj.pages[0].symbols[i].set_point_value(next(3), "direction", if next(2) == 0 { "" } else { "out" })),
            7 => prj.pages[0].symbols[i].pins = vec![format!("U{step}")],
            8 => prj.pages[0].name = format!("P{step}"),
            // A symbol swap changes the classes of the function; a language is no edit at all.
            9 => match next(3) {
                0 => prj.pages[0].symbols[i].sym = if next(2) == 0 { "term" } else { "motor3" }.into(),
                1 => drop(set(&mut prj, &Object::Function(100 + i as u64), "terminal.description", &format!("t{step}"))),
                _ => {
                    lang = [openecraft_i18n::Lang::En, openecraft_i18n::Lang::De, openecraft_i18n::Lang::Fr][next(3)];
                    openecraft_i18n::with_lang(lang, || same_as_full(&mut values, &prj));
                    continue;
                }
            },
            _ => {}
        }
        openecraft_i18n::with_lang(lang, || {
            values.sync(&prj);
            same_as_full(&mut values, &prj);
        });
    }
}

/// Roadmap 2.7 PR 7b: a reader gives what `properties::get` and `properties::display` give, with kept values computed
/// once.
#[test]
fn a_reader_gives_the_values_of_properties_get_and_keeps_block_properties() {
    let prj = project();
    let values = RefCell::new(BlockValues::new());
    values.borrow_mut().sync(&prj);
    for _ in 0..2 {
        for reader in [Reader::plain(&prj), Reader::kept(&prj, &values)] {
            for (obj, key) in all(&prj).into_iter().chain([(Object::Project, "project.name"), (dev(1), "user.code")]) {
                assert_eq!(reader.get(&obj, key), properties::get(&prj, &obj, key), "{obj:?} {key}");
                assert_eq!(reader.display(&obj, key), properties::display(&prj, &obj, key), "{obj:?} {key}");
            }
        }
    }
    assert_eq!(values.borrow().computed(), 4 * DEVICES);
}
