#![allow(unused_imports)]
use openecraft_core::properties::*;
// uses of the module
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_core::functions::{self, FunctionDef};
use openecraft_core::model::*;
use openecraft_core::symbols::Func;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;
use openecraft_core::model::properties::{AcceptProperties, Binding, Bounds, DataType, FormatDef, Group, Library, ObjectClass, PropDef, PropId, Protection, Replacement, ReplacementTable, Values};
use openecraft_core::model::prop_rows as rows;
use openecraft_core::model::prop_value as value;
use openecraft_core::model::prop_value::PropValue;

#[test]
fn sheet_frames_follow_numbered_sections_after_inserting_renaming_and_deleting_pages() {
    let mut prj=Project::default();prj.pages.clear();
    prj.sections.push(Section {id:100,number:"1".into(),..Default::default()});
    for number in 11..=23 {
        let mut page=Page::new(number,&format!("1.{number}"),"CC1",PageKind::Schematic);
        page.section=100;page.function="Site".into();page.location="CC1".into();prj.pages.push(page);
    }
    let page=Object::Page(16);
    for (key,value) in [("page.local_name","16"),("page.section_pages","13"),("page.section_last_number","23"),
        ("page.previous_local_name","15"),("page.next_local_name","17"),("page.function_designation","=Site"),("page.location_designation","+CC1")] {
        assert_eq!(get(&prj,&page,key),value,"{key}");
        assert!(valid_key(&prj,key).unwrap().read_only);
    }
    let at=openecraft_core::ops::add_page(&mut prj,PageKind::Schematic,13);
    assert_eq!(get(&prj,&page,"page.section_last_number"),"24");
    assert_eq!(get(&prj,&page,"page.section_pages"),"14");
    let added=Object::Page(prj.pages[at].id);
    set(&mut prj,&added,"page.name","1.25").unwrap();
    assert_eq!(get(&prj,&page,"page.section_last_number"),"25");
    prj.pages.retain(|p|p.id!=17);
    assert_eq!(get(&prj,&page,"page.next_local_name"),"18");
    assert_eq!(get(&prj,&Object::Page(11),"page.previous_local_name"),"");
    assert_eq!(get(&prj,&added,"page.next_local_name"),"");
}

fn project() -> Project {
    let mut prj = Project::default();
    prj.parts.push(Part { number: "GEN.MOTOR".into(), voltage: "400".into(), weight: 12.5, datasheet: "motor.pdf".into(), ..Default::default() });
    prj.devices.insert("-M1".into(), DeviceData { parts: vec![PartRef { number: "GEN.MOTOR".into(), count: 2, total:false, ..Default::default() }], ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 10, sym: "motor3".into(), tag: "-M1".into(), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 11, sym: "term".into(), tag: "-X1".into(), label: "3".into(), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 12, sym: "plc_in".into(), tag: "-A1".into(), label: "I0.0".into(), ..Default::default() });
    prj.cables.push(Cable { tag: "-W1".into(), cores: "1 2 3 GNYE".into(), ..Default::default() });
    prj
}

#[test]
fn function_part_selection_is_local_live_and_does_not_change_device_aggregates() {
    let mut prj = project();
    prj.parts.push(Part { number: "SECOND".into(), manufacturer: "Maker two".into(), ..Default::default() });
    prj.devices.get_mut("-M1").unwrap().parts.push(PartRef { number: "SECOND".into(), count: 1, total:false, ..Default::default() });
    let function = Object::Function(10);
    assert_eq!(get(&prj, &function, "part.number"), "GEN.MOTOR");
    assert_eq!(get(&prj, &function, "function.part_index"), "1");
    set(&mut prj, &function, "function.part_index", "2").unwrap();
    assert_eq!(get(&prj, &function, "part.number"), "SECOND");
    assert_eq!(get(&prj, &function, "function.manufacturer"), "Maker two");
    assert_eq!(get(&prj, &Object::Device("-M1".into()), "device.parts"), "GEN.MOTOR, SECOND");
    assert_eq!(Object::Function(10).classes(&prj).last(), Some(&ObjectClass::Part));
    prj.parts.iter_mut().find(|p| p.number == "SECOND").unwrap().manufacturer = "Updated maker".into();
    assert_eq!(get(&prj, &function, "function.manufacturer"), "Updated maker");
    set(&mut prj, &function, "function.manufacturer", "Function override").unwrap();
    assert_eq!(get(&prj, &function, "function.manufacturer"), "Function override");
    set(&mut prj, &function, "function.manufacturer", "").unwrap();
    assert_eq!(get(&prj, &function, "function.manufacturer"), "Updated maker");
    for index in ["0", "-1", "3"] {
        let before = prj.to_json();
        assert!(set(&mut prj, &function, "function.part_index", index).is_err());
        assert_eq!(prj.to_json(), before);
    }
    prj.devices.get_mut("-M1").unwrap().parts[1].number = "MISSING.CATALOG".into();
    set(&mut prj, &function, "function.part_index", "2").unwrap();
    assert_eq!(get(&prj, &function, "part.number"), "MISSING.CATALOG");
    assert_eq!(get(&prj, &function, "function.manufacturer"), "");
    let prj = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(get(&prj, &function, "part.number"), "MISSING.CATALOG");
}

#[test]
fn removing_a_selected_part_cannot_silently_bind_to_another_part() {
    let mut prj = project();
    let function = Object::Function(10);
    prj.devices.get_mut("-M1").unwrap().parts.extend([PartRef { number: "SECOND".into(), count: 1, total:false, ..Default::default() }, PartRef { number: "THIRD".into(), count: 1, total:false, ..Default::default() }]);
    set(&mut prj, &function, "function.part_index", "2").unwrap();
    prj.devices.get_mut("-M1").unwrap().parts.remove(0);
    assert_eq!(get(&prj, &function, "part.number"), "SECOND");
    assert_eq!(get(&prj, &function, "function.part_index"), "1");
    prj.devices.get_mut("-M1").unwrap().parts.remove(0);
    assert_eq!(get(&prj, &function, "part.number"), "");
    assert_eq!(get(&prj, &function, "function.part_index"), "0");
    set(&mut prj, &function, "function.part_index", "").unwrap();
    assert_eq!(get(&prj, &function, "part.number"), "THIRD");
}

#[test]
fn builtin_definitions_are_consistent() {
    let mut keys = std::collections::HashSet::new();
    let mut addressable = 0;
    for d in builtin() {
        assert!(keys.insert(d.key.as_str()), "duplicate key {}", d.key);
        assert!(d.key.starts_with(ObjectClass::ALL.iter().find(|c| c.key() == d.key.split('.').next().unwrap()).map(|c| c.key()).unwrap_or("?")), "{}", d.key);
        assert_eq!(d.class.key(), d.key.split('.').next().unwrap(), "class of {}", d.key);
        assert!(!d.title().is_empty());
        assert_eq!(d.choices.is_empty(), d.ty != DataType::Choice, "choices of {}", d.key);
        if !d.fallback.is_empty() {
            assert!(builtin_def(&d.fallback).is_some(), "fallback of {}", d.key);
        }
        addressable += d.value_keys().len();
    }
    // Hundreds of definitions, several hundred more indexed supplementary fields.
    assert!(builtin().len() > 300, "{}", builtin().len());
    assert!(addressable > 750, "{addressable}");
    for c in ObjectClass::ALL {
        assert!(builtin().iter().any(|d| d.class == c), "{c:?}");
        assert_eq!(ObjectClass::from_key(c.key()), Some(c));
    }
    for t in DataType::ALL {
        assert_eq!(DataType::from_key(t.key()), Some(t));
    }
}

#[test]
fn keys_with_indices() {
    let prj = Project::default();
    assert_eq!(split_key("device.supplementary[12]"), ("device.supplementary", Some(12)));
    assert_eq!(split_key("device.note"), ("device.note", None));
    assert!(valid_key(&prj, "device.supplementary[100]").is_some());
    assert!(valid_key(&prj, "device.supplementary[101]").is_none());
    assert!(valid_key(&prj, "device.supplementary").is_none());
    assert!(valid_key(&prj, "device.note[1]").is_none());
    assert_eq!(def(&prj, "device.supplementary[3]").unwrap().title_of("device.supplementary[3]"), "Supplementary field [3]");
}

#[test]
fn values_are_checked_and_normalised() {
    let d = |key: &str| builtin_def(key).unwrap();
    assert_eq!(d("device.poles").check(" 3 ").unwrap(), "3");
    assert!(d("device.poles").check("three").is_err());
    assert!(d("device.rated_current").check("nan").is_err());
    assert!(d("device.rated_current").check("inf").is_err());
    assert_eq!(d("device.rated_current").check("2,5").unwrap(), "2.5");
    assert_eq!(d("device.safety_relevant").check("yes").unwrap(), "true");
    assert!(d("device.safety_relevant").check("maybe").is_err());
    assert_eq!(d("device.ip").check("ip54").unwrap(), "IP54");
    assert!(d("device.ip").check("IP99").is_err());
    assert_eq!(d("device.installed").check("2026-10-24").unwrap(), "2026-10-24");
    assert!(d("device.installed").check("24.10.2026").is_err());
    assert_eq!(d("device.rated_voltage").format("24"), "24 V");
    assert_eq!(d("device.rated_voltage").format("24 V DC"), "24 V DC");
    assert_eq!(d("device.safety_relevant").format("false"), "No");
}

#[test]
fn values_are_stored_per_object() {
    let mut prj = project();
    let dev = Object::Device("-M1".into());
    set(&mut prj, &dev, "device.speed", "1450").unwrap();
    set(&mut prj, &dev, "device.supplementary[7]", "spare").unwrap();
    assert_eq!(get(&prj, &dev, "device.speed"), "1450");
    assert_eq!(display(&prj, &dev, "device.speed"), "1450 rpm");
    assert_eq!(prj.device_own("-M1", "device.supplementary[7]").unwrap_or_default(), "spare");
    assert_eq!(origin(&prj, &dev, "device.speed"), Origin::Stored);
    set(&mut prj, &dev, "device.speed", "").unwrap();
    assert_eq!(origin(&prj, &dev, "device.speed"), Origin::None);

    // Properties of other classes are refused, read-only ones too.
    assert!(set(&mut prj, &dev, "cable.route", "x").is_err());
    assert!(set(&mut prj, &dev, "device.tag", "-M2").is_err());
    assert!(set(&mut prj, &dev, "nope", "x").is_err());

    // A device that only exists through its values is created and removed again.
    let k5 = Object::Device("-K5".into());
    set(&mut prj, &k5, "device.note", "later").unwrap();
    assert!(prj.devices.contains_key("-K5"));
    set(&mut prj, &k5, "device.note", "").unwrap();
    assert!(!prj.devices.contains_key("-K5"));

    let page = Object::Page(prj.pages[0].id);
    set(&mut prj, &page, "page.drawing_number", "D-100").unwrap();
    assert_eq!(get(&prj, &page, "page.drawing_number"), "D-100");
    let cable = Object::Cable("-W1".into());
    set(&mut prj, &cable, "cable.drag_chain", "1").unwrap();
    assert_eq!(display(&prj, &cable, "cable.drag_chain"), "Yes");
    assert_eq!(get(&prj, &cable, "cable.core_count"), "4");
    set(&mut prj, &Object::Project, "project.customer", "ACME").unwrap();
    assert_eq!(get(&prj, &Object::Project, "project.customer"), "ACME");
}

#[test]
fn model_fields_are_read_and_written() {
    let mut prj = project();
    let dev = Object::Device("-M1".into());
    set(&mut prj, &dev, "device.description", "Pump motor").unwrap();
    assert_eq!(prj.devices["-M1"].description, "Pump motor");
    set(&mut prj, &dev, "device.function_text", "Pump").unwrap();
    assert_eq!(prj.pages[0].symbols[0].function_text, "Pump");
    assert_eq!(get(&prj, &dev, "device.letter"), "M");
    assert_eq!(get(&prj, &dev, "device.functions"), "1");
    assert_eq!(get(&prj, &dev, "device.definition"), "Motor 3-phase");

    let term = Object::Function(11);
    assert_eq!(get(&prj, &term, "terminal.strip"), "-X1");
    set(&mut prj, &term, "terminal.number", "4").unwrap();
    assert_eq!(prj.pages[0].symbols[1].label, "4");
    set(&mut prj, &term, "terminal.level", "2").unwrap();
    assert!(set(&mut prj, &term, "plc.symbolic", "x").is_err());
    let plc = Object::Function(12);
    set(&mut prj, &plc, "plc.symbolic", "Start_Pump").unwrap();
    assert_eq!(get(&prj, &plc, "plc.address"), "I0.0");

    let cable = Object::Cable("-W1".into());
    set(&mut prj, &cable, "cable.length", "12.5").unwrap();
    assert_eq!(prj.cables[0].length, 12.5);
    for odd in ["nan", "NaN", "inf", "-inf"] {
        assert!(set(&mut prj, &cable, "cable.length", odd).is_err(), "{odd}");
    }
    assert_eq!(prj.cables[0].length, 12.5);
    set(&mut prj, &Object::Project, "project.name", "Plant 7").unwrap();
    assert_eq!(prj.info.name, "Plant 7");
    let page = Object::Page(prj.pages[0].id);
    assert!(set(&mut prj, &page, "page.name", "").is_err());
    prj.pages[0].locked = true;
    assert!(set(&mut prj, &page, "page.description", "x").is_err());
}

#[test]
fn values_fall_back_to_function_definition_and_part_data() {
    let mut prj = project();
    let dev = Object::Device("-M1".into());
    assert_eq!(get(&prj, &dev, "device.rated_voltage"), "400");
    assert_eq!(origin(&prj, &dev, "device.rated_voltage"), Origin::Part);
    assert_eq!(get(&prj, &dev, "device.weight"), "12.5");
    assert_eq!(get(&prj, &dev, "device.total_weight"), "25");
    assert_eq!(get(&prj, &dev, "device.datasheet"), "motor.pdf");
    assert_eq!(get(&prj, &dev, "part.weight"), "12.5");
    assert_eq!(get(&Project::default(), &Object::Part("GEN.MOTOR".into()), "part.weight"), "");

    let mut f = functions::derive(&prj, functions::builtin_def("fn.motor3").unwrap());
    f.defaults.insert("device.rated_voltage".into(), "230".into());
    f.defaults.insert("device.efficiency_class".into(), "IE3".into());
    let key = f.key.clone();
    functions::define(&mut prj, f).unwrap();
    functions::assign(&mut prj, 10, &key).unwrap();
    assert_eq!(get(&prj, &dev, "device.rated_voltage"), "230");
    assert_eq!(origin(&prj, &dev, "device.efficiency_class"), Origin::FunctionDefinition);
    set(&mut prj, &dev, "device.rated_voltage", "690").unwrap();
    assert_eq!(get(&prj, &dev, "device.rated_voltage"), "690");
}

#[test]
fn keys_follow_classes_and_function_definitions() {
    let prj = project();
    let motor = keys_of(&prj, &Object::Device("-M1".into()), true, false);
    assert!(motor.iter().any(|(k, _)| k == "device.speed"));
    assert!(!motor.iter().any(|(k, _)| k == "device.coil_voltage"));
    assert!(motor.iter().any(|(k, _)| k == "part.weight"));
    assert!(keys_of(&prj, &Object::Device("-M1".into()), false, false).iter().any(|(k, _)| k == "device.coil_voltage"));
    let filled: Vec<String> = keys_of(&prj, &Object::Device("-M1".into()), true, true).into_iter().map(|(k, _)| k).collect();
    assert!(filled.contains(&"device.rated_voltage".to_string()));
    assert!(!filled.contains(&"device.speed".to_string()));
    let term = keys_of(&prj, &Object::Function(11), true, false);
    assert!(term.iter().any(|(k, _)| k == "terminal.level"));
    assert!(!term.iter().any(|(k, _)| k.starts_with("plc.")));
    assert_eq!(keys_of(&prj, &Object::Project, false, false).iter().filter(|(k, _)| k.starts_with("project.supplementary")).count(), 100);
}

#[test]
fn user_properties_are_defined_and_removed() {
    let mut prj = project();
    let d = PropDef { key: "user.colour_code".into(), name: "Colour code".into(), class: ObjectClass::Device, group: Group::User, ty: DataType::Choice, choices: vec!["A".into(), "B".into()], ..Default::default() };
    define(&mut prj, d.clone()).unwrap();
    assert!(define(&mut prj, PropDef { key: "device.note".into(), ..d.clone() }).is_err());
    assert!(define(&mut prj, PropDef { key: "bad key".into(), ..d.clone() }).is_err());
    assert!(define(&mut prj, PropDef { name: " ".into(), ..d.clone() }).is_err());
    assert!(define(&mut prj, PropDef { class: ObjectClass::Part, ..d.clone() }).is_err());
    let dev = Object::Device("-M1".into());
    set(&mut prj, &dev, "user.colour_code", "b").unwrap();
    assert_eq!(get(&prj, &dev, "user.colour_code"), "B");
    assert!(set(&mut prj, &dev, "user.colour_code", "C").is_err());
    prj.pages[0].symbols[0].props.push(PlacedProp { key: "user.colour_code".into(), ..Default::default() });
    assert_eq!(statistics(&prj)[&ObjectClass::Device], 1);
    assert_eq!(undefine(&mut prj, "user.colour_code").unwrap(), 1);
    assert!(prj.pages[0].symbols[0].props.is_empty());
    assert!(undefine(&mut prj, "user.colour_code").is_err());
}

#[test]
fn libraries_round_trip_and_merge() {
    let mut prj = project();
    define(&mut prj, PropDef { key: "user.x".into(), name: "X".into(), ..Default::default() }).unwrap();
    functions::define(&mut prj, FunctionDef { key: "user.f".into(), name: "F".into(), symbol: "coil".into(), ..Default::default() }).unwrap();
    let json = prj.property_db.to_json();
    let lib = Library::from_json(&json).unwrap();
    assert_eq!(lib, prj.property_db);
    assert!(Library::from_json("[1]").is_err());

    let mut other = Library::default();
    let mut foreign = lib.clone();
    foreign.properties.push(PropDef { key: "device.note".into(), name: "Shadow".into(), ..Default::default() });
    assert_eq!(other.merge(foreign, 0), 2);
    assert_eq!(other.properties.len(), 1);
    assert_eq!(other.merge(lib, 0), 2);
    assert_eq!(other.functions.len(), 1);
}

#[test]
fn a_page_name_several_pages_share_is_refused_as_an_object() {
    let mut prj = project();
    let name = prj.pages[0].name.clone();
    prj.pages[0].function = "A1".into();
    let mut other = Page::new(prj.new_id(), &name, "", PageKind::Schematic);
    other.function = "A2".into();
    let id = other.id;
    prj.pages.push(other);
    assert!(Object::parse(&prj, &format!("page:{name}")).unwrap_err().contains("=A2/"));
    assert_eq!(Object::parse(&prj, &format!("page:=A2/{name}")).unwrap(), Object::Page(id));
}

#[test]
fn objects_are_parsed_and_copied() {
    let mut prj = project();
    assert_eq!(Object::parse(&prj, "device:-M1").unwrap(), Object::Device("-M1".into()));
    assert_eq!(Object::parse(&prj, "page:1").unwrap(), Object::Page(prj.pages[0].id));
    assert_eq!(Object::parse(&prj, "function:11").unwrap(), Object::Function(11));
    assert_eq!(Object::parse(&prj, "project").unwrap(), Object::Project);
    assert!(Object::parse(&prj, "device:-Q9").is_err());
    assert!(Object::parse(&prj, "thing:1").is_err());
    let m1 = Object::Device("-M1".into());
    set(&mut prj, &m1, "device.speed", "1450").unwrap();
    prj.pages[0].symbols.push(SymbolInst { id: 13, sym: "motor3".into(), tag: "-M2".into(), ..Default::default() });
    assert_eq!(copy_values(&mut prj, &m1, &[Object::Device("-M2".into()), m1.clone()]), 1);
    assert_eq!(get(&prj, &Object::Device("-M2".into()), "device.speed"), "1450");
    prj.devices.get_mut("-M2").unwrap().values.insert("gone.key".into(), "1".into());
    assert_eq!(undefined_values(&prj, &Object::Device("-M2".into())), vec![("gone.key".to_string(), "1".to_string())]);
}

#[test]
fn the_rating_of_a_part_is_a_property_that_can_be_set() {
    let mut prj = project();
    let part = Object::Part("GEN.MOTOR".into());
    set(&mut prj, &part, "part.current", "16 A").unwrap();
    set(&mut prj, &part, "part.voltage", "400 V AC").unwrap();
    assert_eq!((get(&prj, &part, "part.current"), get(&prj, &part, "part.voltage")), ("16 A".to_string(), "400 V AC".to_string()));
    assert!(set(&mut prj, &part, "part.current", "16").is_err(), "a value the sizing cannot read");
    assert!(set(&mut prj, &part, "part.weight", "3").is_err(), "the catalog data stays read only");
    set(&mut prj, &part, "part.current", "").unwrap();
    assert_eq!(get(&prj, &part, "part.current"), "");
}

#[test]
fn builtin_property_ids_never_change() {
    // The table is append only: a line per built-in property, in the order of `ROWS`.
    let pinned = include_str!("../../../../openecraft-model/src/properties/builtin_ids.tsv");
    let defs = builtin();
    assert_eq!(defs.len(), pinned.lines().count(), "pin the new built-in in builtin_ids.tsv");
    for line in pinned.lines() {
        let (id, key) = line.split_once('\t').unwrap();
        let d = &defs[id.parse::<usize>().unwrap() - 1];
        assert_eq!((d.id, d.key.as_str()), (PropId(id.parse().unwrap()), key), "id {id} moved");
        assert!(d.id.is_builtin());
    }
    assert!(defs.len() < PropId::FIRST_CUSTOM as usize);
}

#[test]
fn property_ids_are_written_client_dot_counter_and_old_numbers_keep_their_meaning() {
    let last = (1u64 << 47) - 1;
    for (id, text) in [(PropId(0), "0.0".to_string()), (PropId(12), "0.12".into()), (PropId::make(u16::MAX, last), format!("{}.{last}", u16::MAX))] {
        assert_eq!((id.to_string(), serde_json::to_string(&id).unwrap()), (text.clone(), format!("\"{text}\"")));
    }
    let (builtin, own, other) = (PropId(12), PropId::make(0, PropId::FIRST_CUSTOM + 3), PropId::make(5, PropId::FIRST_CUSTOM));
    assert_eq!(serde_json::to_value([builtin, own, other]).unwrap(), serde_json::json!(["0.12", "0.65539", "5.65536"]));
    assert_eq!(serde_json::from_value::<Vec<PropId>>(serde_json::json!(["0.12", "0.65539", "5.65536"])).unwrap(), vec![builtin, own, other]);
    // Files before 2026.12.21: a built-in keeps its number, a custom one of client c was (c + 1) << 16 plus its place.
    assert_eq!(serde_json::from_value::<Vec<PropId>>(serde_json::json!([12, 65539, 6 << 16])).unwrap(), vec![builtin, own, other]);
    assert_eq!(own.0, 65539, "client 0 keeps its numbers");
    assert!(serde_json::from_value::<PropId>(serde_json::json!("12")).is_err() && serde_json::from_value::<PropId>(serde_json::json!(1u64 << 40)).is_err());
    assert_eq!((PropId::parse("5.65536"), PropId::parse(&other.0.to_string()), PropId::parse("user.x")), (Some(other), Some(other), None));
}

#[test]
fn custom_properties_get_ids_of_the_client_range() {
    let mut prj = project();
    prj.client = 2;
    for key in ["user.a", "user.b"] {
        define(&mut prj, PropDef { key: key.into(), name: key.into(), ..Default::default() }).unwrap();
    }
    let ids: Vec<String> = prj.property_db.properties.iter().map(|d| d.id.to_string()).collect();
    assert_eq!(ids, ["2.65536", "2.65537"]);
    define(&mut prj, PropDef { key: "user.a".into(), name: "A2".into(), ..Default::default() }).unwrap();
    assert_eq!(prj.property_db.properties[0].id.to_string(), "2.65536", "a redefinition keeps the id");
    undefine(&mut prj, "user.b").unwrap();
    define(&mut prj, PropDef { key: "user.c".into(), name: "C".into(), ..Default::default() }).unwrap();
    // shortcut: the highest id in use plus one, so the id of the last one removed is reused.
    assert_eq!(prj.property_db.properties[1].id.to_string(), "2.65537");
}

#[test]
fn old_library_json_loads_and_new_fields_are_kept() {
    let old = r#"{ "properties": [ { "key": "user.x", "name": "X", "type": "Real", "unit": "kW" },
        { "key": "user.y", "name": "Y", "type": "Hologram" } ] }"#;
    let mut lib = Library::from_json(old).unwrap();
    assert_eq!(lib.properties[0].id, PropId(0));
    assert_eq!(lib.properties[1].ty, DataType::Text, "an unknown type is read as text");
    assert_eq!(lib.assign_ids(0), 2);
    assert_eq!((lib.properties[0].id.0, lib.properties[1].id.0), (1 << 16, (1 << 16) + 1));
    assert_eq!(lib.assign_ids(0), 0);

    let d = PropDef {
        key: "user.p".into(),
        ty: DataType::Quantity,
        kinds: vec![ObjectClass::Device, ObjectClass::Cable],
        unit_group: "power".into(),
        bounds: Some(Bounds { min: Some(0.0), max: None }),
        protection: Protection::Locked,
        deprecated: true,
        ..Default::default()
    };
    let json = serde_json::to_string(&d).unwrap();
    assert_eq!(serde_json::from_str::<PropDef>(&json).unwrap(), d);
    assert!(!serde_json::to_string(&PropDef::default()).unwrap().contains("bounds"));
    assert_eq!(DataType::from_key("datetime"), Some(DataType::DateTime));
}

#[test]
fn merging_libraries_matches_by_id_first_then_key() {
    let def = |id: u64, key: &str, name: &str| PropDef { id: PropId(id), key: key.into(), name: name.into(), ..Default::default() };
    let mut mine = Library { properties: vec![def(70000, "user.a", "A"), def(70001, "user.b", "B")], ..Default::default() };
    // Same id, renamed key: replaces the entry of that id.
    assert_eq!(mine.merge(Library { properties: vec![def(70000, "user.a2", "A renamed")], ..Default::default() }, 0), 1);
    assert_eq!(mine.properties.len(), 2);
    assert_eq!((mine.properties[0].key.as_str(), mine.properties[0].id), ("user.a2", PropId(70000)));
    // No id: matched by key, the id is kept.
    assert_eq!(mine.merge(Library { properties: vec![def(0, "user.b", "B new")], ..Default::default() }, 0), 1);
    assert_eq!((mine.properties[1].name.as_str(), mine.properties[1].id), ("B new", PropId(70001)));
    // A new id with a new key is added.
    assert_eq!(mine.merge(Library { properties: vec![def(70002, "user.c", "C")], ..Default::default() }, 0), 1);
    assert_eq!(mine.properties.len(), 3);
    // The id of one entry on the key of another: the key match is replaced and loses the clashing id.
    assert_eq!(mine.merge(Library { properties: vec![def(70002, "user.b", "B again")], ..Default::default() }, 0), 1);
    assert_eq!(mine.properties.len(), 3);
    assert_eq!(mine.properties.iter().filter(|d| d.key == "user.b").count(), 1);
    assert_eq!(mine.properties[1].id, PropId(70001), "the entry keeps its own id");
    // An entry without an id gets one of the client's range at once.
    mine.merge(Library { properties: vec![def(0, "user.d", "D")], ..Default::default() }, 0);
    assert!(!mine.properties[3].id.is_none());
    // The last client number counts its own ids too (they no longer wrap into the built-in ones).
    let mut last = Library { properties: vec![def(0, "user.e", "E")], ..Default::default() };
    assert_eq!(last.assign_ids(u16::MAX), 1);
    assert_eq!((last.properties[0].id.client(), last.properties[0].id.is_builtin()), (u16::MAX, false));
}

#[test]
fn decimal_is_a_real_number() {
    let d: PropDef = serde_json::from_str(r#"{ "key": "user.x", "type": "Decimal" }"#).unwrap();
    assert_eq!(d.ty, DataType::Real);
    assert_eq!(DataType::from_key("Decimal"), Some(DataType::Real));
}

fn typed(key: &str, ty: DataType, group: &str, unit: &str) -> (Project, Object) {
    let mut prj = project();
    let d = PropDef { key: key.into(), name: "Typed".into(), class: ObjectClass::Device, ty, unit_group: group.into(), unit: unit.into(), ..Default::default() };
    define(&mut prj, d).unwrap();
    (prj, Object::Device("-M1".into()))
}

#[test]
fn quantity_is_parsed_with_its_unit_stored_in_si_and_shown_in_the_unit_asked() {
    let (mut prj, dev) = typed("user.power", DataType::Quantity, "power", "kW");
    set(&mut prj, &dev, "user.power", "5,5 kW").unwrap();
    assert_eq!(get(&prj, &dev, "user.power"), "5500");
    let v = get_value(&prj, &dev, "user.power");
    assert_eq!(v, PropValue::Quantity { si: 5500.0, group: openecraft_core::units::UnitGroup::Power });
    assert_eq!(display(&prj, &dev, "user.power"), "5.5 kW");
    assert_eq!(v.display_in("W").as_deref(), Some("5500 W"));
    assert_eq!(v.display_in("hp").as_deref(), Some("7.375621 hp"));
    assert_eq!(v.display_in("m"), None);
    set(&mut prj, &dev, "user.power", "2 hp").unwrap();
    assert_eq!(get(&prj, &dev, "user.power"), "1491.399744");
    set(&mut prj, &dev, "user.power", "300").unwrap();
    assert_eq!(get(&prj, &dev, "user.power"), "300", "no unit means SI (#1211)");
    set(&mut prj, &dev, "user.power", "5500").unwrap();
    assert_eq!(display(&prj, &dev, "user.power"), "5.5 kW");
    set_value(&mut prj, &dev, "user.power", &PropValue::Quantity { si: 750.0, group: openecraft_core::units::UnitGroup::Power }).unwrap();
    assert_eq!(display(&prj, &dev, "user.power"), "0.75 kW");
    set(&mut prj, &dev, "user.power", "").unwrap();
    assert_eq!(get_value(&prj, &dev, "user.power"), PropValue::None);
}

#[test]
fn quantity_of_another_group_or_unknown_unit_is_refused_and_leaves_the_value() {
    let (mut prj, dev) = typed("user.power", DataType::Quantity, "power", "");
    set(&mut prj, &dev, "user.power", "1 kW").unwrap();
    assert!(set(&mut prj, &dev, "user.power", "5 m").is_err());
    assert!(set(&mut prj, &dev, "user.power", "five kW").is_err());
    assert_eq!(get(&prj, &dev, "user.power"), "1000");
    assert_eq!(display(&prj, &dev, "user.power"), "1000 W", "base unit while none is chosen");
}

#[test]
fn quantity_without_a_known_unit_group_stays_text() {
    let (mut prj, dev) = typed("user.q", DataType::Quantity, "", "");
    set(&mut prj, &dev, "user.q", "5 m").unwrap();
    assert_eq!(get_value(&prj, &dev, "user.q"), PropValue::Text("5 m".into()));
}

#[test]
fn temperature_quantity_converts_with_its_offset() {
    let (mut prj, dev) = typed("user.t", DataType::Quantity, "temperature", "degC");
    set(&mut prj, &dev, "user.t", "25 °C").unwrap();
    assert_eq!(get(&prj, &dev, "user.t"), "298.15");
    assert_eq!(display(&prj, &dev, "user.t"), "25 °C");
    assert_eq!(get_value(&prj, &dev, "user.t").display_in("degF").as_deref(), Some("77 °F"));
}

#[test]
fn plain_types_have_typed_values() {
    let (mut prj, dev) = typed("user.i", DataType::Integer, "", "");
    set(&mut prj, &dev, "user.i", "42").unwrap();
    assert_eq!(get_value(&prj, &dev, "user.i"), PropValue::Int(42));
    assert!(set(&mut prj, &dev, "user.i", "4.2").is_err());
    let (mut prj, dev) = typed("user.r", DataType::Real, "", "A");
    set(&mut prj, &dev, "user.r", "1,5").unwrap();
    assert_eq!(get(&prj, &dev, "user.r"), "1.5", "legacy real text is kept");
    assert_eq!(get_value(&prj, &dev, "user.r"), PropValue::Real(1.5));
    assert_eq!(display(&prj, &dev, "user.r"), "1.5 A");
    let (mut prj, dev) = typed("user.b", DataType::Bool, "", "");
    set(&mut prj, &dev, "user.b", "yes").unwrap();
    assert_eq!(get_value(&prj, &dev, "user.b"), PropValue::Bool(true));
    set_value(&mut prj, &dev, "user.b", &PropValue::Bool(false)).unwrap();
    assert_eq!(get(&prj, &dev, "user.b"), "false");
    let (mut prj, dev) = typed("user.d", DataType::Date, "", "");
    set(&mut prj, &dev, "user.d", "2026-12-01").unwrap();
    assert_eq!(get_value(&prj, &dev, "user.d"), PropValue::Date("2026-12-01".into()));
    assert!(set(&mut prj, &dev, "user.d", "01.12.2026").is_err());
    let (mut prj, dev) = typed("user.dt", DataType::DateTime, "", "");
    set(&mut prj, &dev, "user.dt", "2026-12-01 14:30").unwrap();
    assert_eq!(get_value(&prj, &dev, "user.dt"), PropValue::DateTime("2026-12-01T14:30".into()));
    assert!(set(&mut prj, &dev, "user.dt", "2026-12-01").is_err());
    let (mut prj, dev) = typed("user.m", DataType::MultiText, "", "");
    set(&mut prj, &dev, "user.m", "en: Pump\nde: Pumpe  ").unwrap();
    assert_eq!(get_value(&prj, &dev, "user.m"), PropValue::Text("en: Pump\nde: Pumpe".into()));
    let (mut prj, dev) = typed("user.c", DataType::Choice, "", "");
    prj.property_db.properties[0].choices = vec!["A".into(), "B".into()];
    set(&mut prj, &dev, "user.c", "b").unwrap();
    assert_eq!(get_value(&prj, &dev, "user.c"), PropValue::Text("B".into()));
    assert!(set(&mut prj, &dev, "user.c", "C").is_err());
}

#[test]
fn unit_group_keys_round_trip() {
    for g in openecraft_core::units::UnitGroup::ALL {
        assert_eq!(openecraft_core::units::UnitGroup::from_key(g.key()), Some(*g));
    }
    assert_eq!(openecraft_core::units::UnitGroup::from_key("nonsense"), None);
}

#[test]
fn small_and_large_numbers_keep_their_digits_without_float_noise() {
    let (mut prj, dev) = typed("user.r", DataType::Real, "", "");
    set_value(&mut prj, &dev, "user.r", &PropValue::Real(1e-12)).unwrap();
    assert_eq!(get_value(&prj, &dev, "user.r"), PropValue::Real(1e-12));
    let (mut prj, dev) = typed("user.a", DataType::Quantity, "area", "mm2");
    set(&mut prj, &dev, "user.a", "0.0001 mm2").unwrap();
    assert_ne!(get(&prj, &dev, "user.a"), "0");
    assert_eq!(value::number_text(1.1 * 3.6e9), "3960000000");
}

#[test]
fn unknown_unit_group_is_refused_when_defined() {
    let mut prj = Project::default();
    let d = |g: &str| PropDef { key: "user.p".into(), name: "P".into(), class: ObjectClass::Device, ty: DataType::Quantity, unit_group: g.into(), ..Default::default() };
    assert!(define(&mut prj, d("Power")).is_err());
    assert!(define(&mut prj, d("pwr")).is_err());
    assert!(define(&mut prj, d("power")).is_ok());
}

#[test]
fn stored_text_that_does_not_fit_a_date_type_stays_text() {
    let dt = PropDef { ty: DataType::DateTime, ..Default::default() };
    let d = PropDef { ty: DataType::Date, ..Default::default() };
    assert_eq!(dt.parse_value("next week"), PropValue::Text("next week".into()));
    assert_eq!(d.parse_value("soon"), PropValue::Text("soon".into()));
    assert_eq!(dt.parse_value("2026-12-01 10:30"), PropValue::DateTime("2026-12-01T10:30".into()));
}

/// The order of `get` before the resolution chain (kept as the reference of the golden test).
mod frozen {
    use super::*;

    pub fn get(prj: &Project, obj: &Object, key: &str) -> String {
        let Some(d) = def(prj, key) else { return String::new() };
        if let Object::Function(id) = obj {
            if let Some((field, index)) = openecraft_core::model::plc_hw::bindings::property(key) {
                if let Some(value) = openecraft_core::model::plc_hw::bindings::value(prj, *id, index, field) {
                    return value;
                }
            }
        }
        if d.class == ObjectClass::Part {
            return part_value(prj, obj, key);
        }
        if d.read_only || d.field {
            return computed(prj, obj, key).unwrap_or_default();
        }
        if let Some(v) = stored(prj, obj, key) {
            return v.to_string();
        }
        if let Some(v) = function_def(prj, obj).and_then(|f| f.defaults.get(key)).filter(|v| !v.is_empty()) {
            return v.clone();
        }
        if !d.fallback.is_empty() {
            let v = get(prj, obj, &d.fallback);
            if !v.is_empty() {
                return v;
            }
        }
        d.default.clone()
    }

    pub fn origin(prj: &Project, obj: &Object, key: &str) -> Origin {
        let Some(d) = def(prj, key) else { return Origin::None };
        if d.read_only || d.field || d.class == ObjectClass::Part {
            return if get(prj, obj, key).is_empty() { Origin::None } else { Origin::Model };
        }
        if stored(prj, obj, key).is_some() {
            Origin::Stored
        } else if function_def(prj, obj).and_then(|f| f.defaults.get(key)).is_some_and(|v| !v.is_empty()) {
            Origin::FunctionDefinition
        } else if !get(prj, obj, key).is_empty() {
            Origin::Default
        } else {
            Origin::None
        }
    }
}

fn objects_of(prj: &Project) -> Vec<Object> {
    let mut v = vec![Object::Project];
    v.extend(prj.pages.iter().map(|p| Object::Page(p.id)));
    v.extend(prj.devices.keys().map(|t| Object::Device(t.clone())));
    for s in prj.pages.iter().flat_map(|p| &p.symbols) {
        v.push(Object::Function(s.id));
        if !s.tag.is_empty() {
            v.push(Object::Device(s.tag.clone()));
        }
    }
    v.extend(prj.cables.iter().map(|c| Object::Cable(c.tag.clone())));
    v.extend(prj.parts.iter().map(|p| Object::Part(p.number.clone())));
    v
}

fn assert_chain_equals_frozen(name: &str, prj: &Project) {
    let defs: Vec<PropDef> = all_defs(prj).cloned().collect();
    for obj in objects_of(prj) {
        let classes = obj.classes(prj);
        // A block property has no frozen value: its format computes it.
        for d in defs.iter().filter(|d| d.format.is_empty() && classes.contains(&d.class)) {
            let key = d.key.as_str();
            // The old order gave a built-in quantity in its unit; it is stored in SI now (#1211).
            let (old, new) = (openecraft_core::properties::from_map(d, &frozen::get(prj, &obj, key)).into_owned(), get(prj, &obj, key));
            assert_eq!(new, old, "{name}: {key} of {obj:?}");
            assert_eq!(get_value(prj, &obj, key), d.parse_value(&old), "{name}: typed {key}");
            let (old_o, new_o) = (frozen::origin(prj, &obj, key), origin(prj, &obj, key));
            let same = match (old_o, new_o) {
                (a, b) if a == b => true,
                (Origin::Default, Origin::Part) => !d.fallback.is_empty(),
                (Origin::Default, Origin::Model) => openecraft_core::model::plc_hw::bindings::property(key).is_some(),
                _ => false,
            };
            assert!(same, "{name}: origin of {key} of {obj:?}: {old_o:?} -> {new_o:?}");
        }
    }
}

#[test]
fn chain_equals_the_old_order_on_the_demo_and_every_example() {
    assert_chain_equals_frozen("demo", &openecraft_core::sample::demo_project());
    for e in openecraft_core::sample::EXAMPLES.iter() {
        assert_chain_equals_frozen(e.key, &(e.build)());
    }
}

#[test]
fn every_level_of_the_chain_present_or_absent() {
    let mut prj = project();
    let dev = Object::Device("-M1".into());
    let key = "device.rated_voltage";
    let set_default = |prj: &mut Project, v: &str| {
        let mut f = functions::derive(prj, functions::builtin_def("fn.motor3").unwrap());
        if !v.is_empty() {
            f.defaults.insert(key.into(), v.into());
        }
        let k = f.key.clone();
        functions::define(prj, f).unwrap();
        functions::assign(prj, 10, &k).unwrap();
    };
    let seen = |prj: &Project, k: &str| (get(prj, &dev, k), origin(prj, &dev, k));
    assert_eq!(seen(&prj, key), ("400".to_string(), Origin::Part));
    set_default(&mut prj, "230");
    assert_eq!(seen(&prj, key), ("230".to_string(), Origin::FunctionDefinition));
    set(&mut prj, &dev, key, "690").unwrap();
    assert_eq!(seen(&prj, key), ("690".to_string(), Origin::Stored));
    set(&mut prj, &dev, key, "").unwrap();
    assert_eq!(get(&prj, &dev, key), "230");
    prj.devices.get_mut("-M1").unwrap().parts.clear();
    assert_eq!(seen(&prj, key), ("230".to_string(), Origin::FunctionDefinition));
    set_default(&mut prj, "");
    assert_eq!(seen(&prj, key), (String::new(), Origin::None));
    let d = PropDef { key: "custom.level".into(), name: "Level".into(), class: ObjectClass::Device, default: "7".into(), ..Default::default() };
    define(&mut prj, d).unwrap();
    assert_eq!(seen(&prj, "custom.level"), ("7".to_string(), Origin::Default));
    set(&mut prj, &dev, "custom.level", "8").unwrap();
    assert_eq!(seen(&prj, "custom.level"), ("8".to_string(), Origin::Stored));
    assert!(stored(&prj, &dev, key).is_none(), "the resolved value is never stored");
}

#[test]
fn an_own_plc_channel_value_reports_stored() {
    let mut prj = project();
    let ch = openecraft_core::symbols::PlcChannelDef { key: "ch0".into(), index: 0, input: Some(true), data_type: "Bool".into(), ..Default::default() };
    prj.symbols.push(openecraft_core::symlib::UserSymbol { key: "user:module1".into(), func: openecraft_core::symbols::Func::Plc, plc_channels: vec![ch], ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 100, sym: "user:module1".into(), tag: "-A1".into(), ..Default::default() });
    let f = Object::Function(100);
    set(&mut prj, &f, "function.plc_address[1]", "I0.0").unwrap();
    assert!(stored(&prj, &f, "function.plc_address[1]").is_some());
    assert_eq!(get(&prj, &f, "function.plc_address[1]"), "I0.0");
    assert_eq!(origin(&prj, &f, "function.plc_address[1]"), Origin::Stored);
}

#[test]
fn the_order_of_the_chain_is_fixed_in_code() {
    let pos = |l: Level| CHAIN.iter().position(|c| *c == l).unwrap();
    assert_eq!(pos(Level::Own), 0);
    assert_eq!(pos(Level::Default), CHAIN.len() - 1);
    assert!(pos(Level::Device) < pos(Level::Symbol) && pos(Level::Symbol) < pos(Level::Part) && pos(Level::Part) < pos(Level::Page));
    assert!(pos(Level::Device) < pos(Level::Region) && pos(Level::Region) < pos(Level::Symbol), "a region is placed by the user on the page: before the symbol and the part");
    assert!(pos(Level::Page) < pos(Level::Project) && pos(Level::Project) + 1 == pos(Level::Outer), "the project default sits just above the levels of this computer");
    assert_eq!(pos(Level::Outer) + 1, pos(Level::Default), "the levels of this computer sit just above the definition default");
}

#[test]
fn value_editor_reads_5_5_kw_and_a_bare_number_in_the_unit_chosen() {
    let (mut prj, dev) = typed("user.power", DataType::Quantity, "power", "kW");
    let d = def(&prj, "user.power").unwrap().clone();
    // A unit typed with the number wins over the chooser; a bare number takes the chosen unit.
    assert_eq!(d.entry_text("5.5 kW", "W"), "5.5 kW");
    assert_eq!(d.entry_text("5,5", "kW"), "5,5 kW");
    assert_eq!(d.entry_text("300", "W"), "300 W");
    assert_eq!(d.entry_text("", "W"), "");
    set(&mut prj, &dev, "user.power", &d.entry_text("5.5 kW", "W")).unwrap();
    assert_eq!(get(&prj, &dev, "user.power"), "5500");
    set(&mut prj, &dev, "user.power", &d.entry_text("300", "W")).unwrap();
    assert_eq!(get(&prj, &dev, "user.power"), "300");
    // The field shows the number in the unit of the chooser; an unknown unit falls back to the display unit.
    assert_eq!(d.edit_text("5500", "kW"), "5.5");
    assert_eq!(d.edit_text("5500", "W"), "5500");
    assert_eq!(d.edit_text("5500", "m"), "5.5");
    assert_eq!(d.format_in("5500", "W"), "5500 W");
    assert_eq!(d.format_in("5500", ""), "5.5 kW");
    assert_eq!(d.format_in("", "W"), "");
    let text = PropDef { ty: DataType::Text, ..d };
    assert_eq!(text.entry_text("12", "kW"), "12");
}

#[test]
fn the_project_level_sits_between_the_function_definition_and_the_definition_default() {
    let mut prj = project();
    let dev = Object::Device("-M1".into());
    let key = "device.efficiency_class";
    assert_eq!(origin(&prj, &dev, key), Origin::None);
    set_project_default(&mut prj, key, "IE2").unwrap();
    assert_eq!((get(&prj, &dev, key), origin(&prj, &dev, key)), ("IE2".to_string(), Origin::Project));
    let mut f = functions::derive(&prj, functions::builtin_def("fn.motor3").unwrap());
    f.defaults.insert(key.into(), "IE4".into());
    let k = f.key.clone();
    functions::define(&mut prj, f).unwrap();
    functions::assign(&mut prj, 10, &k).unwrap();
    assert_eq!((get(&prj, &dev, key), origin(&prj, &dev, key)), ("IE4".to_string(), Origin::FunctionDefinition));
    assert_eq!(inherited(&prj, &dev, key).as_deref(), Some("IE4"));
    set(&mut prj, &dev, key, "IE3").unwrap();
    assert!(overridden(&prj, &dev, key));
    set(&mut prj, &dev, key, "").unwrap();
    assert!(!overridden(&prj, &dev, key));
}

#[test]
fn an_override_survives_a_change_of_the_project_default_and_the_levels_are_enforced() {
    let mut prj = project();
    prj.devices.insert("-M2".into(), DeviceData::default());
    prj.pages[0].symbols.push(SymbolInst { id: 13, sym: "motor3".into(), tag: "-M2".into(), ..Default::default() });
    let d = PropDef { key: "custom.zone".into(), name: "Zone".into(), class: ObjectClass::Device, default: "A".into(), ..Default::default() };
    define(&mut prj, d.clone()).unwrap();
    let (m1, m2) = (Object::Device("-M1".into()), Object::Device("-M2".into()));
    set_project_default(&mut prj, "custom.zone", "B").unwrap();
    set(&mut prj, &m1, "custom.zone", "Z").unwrap();
    set_project_default(&mut prj, "custom.zone", "C").unwrap();
    assert_eq!((get(&prj, &m1, "custom.zone"), origin(&prj, &m1, "custom.zone")), ("Z".to_string(), Origin::Stored));
    assert_eq!((get(&prj, &m2, "custom.zone"), origin(&prj, &m2, "custom.zone")), ("C".to_string(), Origin::Project));
    // The own value names the level it overrides; without the project value, the definition's default.
    assert_eq!(inherited_origin(&prj, &m1, "custom.zone"), Some(("C".to_string(), Origin::Project)));
    set_project_default(&mut prj, "custom.zone", "").unwrap();
    assert_eq!(inherited_origin(&prj, &m1, "custom.zone"), Some(("A".to_string(), Origin::Default)));
    set_project_default(&mut prj, "custom.zone", "C").unwrap();
    // Renaming and removing the property take the project default with them.
    let id = def(&prj, "custom.zone").unwrap().id;
    openecraft_core::schema::rename(&mut prj, id, "custom.area").unwrap();
    assert_eq!(project_default(&prj, "custom.area"), "C");
    assert_eq!(project_default(&prj, "custom.zone"), "");
    undefine(&mut prj, "custom.area").unwrap();
    assert!(prj.property_db.project_defaults.is_empty());
    // An old file has no levels and no project defaults: every level is allowed.
    let old: PropDef = serde_json::from_str(r#"{"key":"custom.x","name":"X"}"#).unwrap();
    assert!(OverrideLevel::ALL.into_iter().all(|l| old.allows(l)));
    let narrow = PropDef { override_levels: vec!["object".into()], ..d };
    assert!(narrow.allows(OverrideLevel::Object) && !narrow.allows(OverrideLevel::Project) && !narrow.allows(OverrideLevel::Function));
    assert_eq!(OverrideLevel::parse_list("project, function,object").unwrap(), Vec::<String>::new());
    assert_eq!(OverrideLevel::parse_list("library").unwrap(), ["library"]);
    assert!(OverrideLevel::parse_list("sometimes").is_err());
    // Built-in properties keep their levels, so none loses an editable value.
    assert!(builtin().iter().all(|d| d.override_levels.is_empty()));
}

#[test]
fn the_walk_skips_a_function_default_once_the_definition_no_longer_allows_the_function_level() {
    let mut prj = project();
    let dev = Object::Device("-M1".into());
    let d = PropDef { key: "custom.zone".into(), name: "Zone".into(), class: ObjectClass::Device, default: "A".into(), ..Default::default() };
    define(&mut prj, d.clone()).unwrap();
    let mut f = functions::derive(&prj, functions::builtin_def("fn.motor3").unwrap());
    f.defaults.insert("custom.zone".into(), "F".into());
    let k = f.key.clone();
    functions::define(&mut prj, f).unwrap();
    functions::assign(&mut prj, 10, &k).unwrap();
    assert_eq!(get_origin(&prj, &dev, "custom.zone"), ("F".to_string(), Origin::FunctionDefinition));
    define(&mut prj, PropDef { override_levels: vec!["object".into()], ..d.clone() }).unwrap();
    assert_eq!(get_origin(&prj, &dev, "custom.zone"), ("A".to_string(), Origin::Default));
    assert_eq!(inherited(&prj, &dev, "custom.zone").as_deref(), Some("A"));
    define(&mut prj, PropDef { override_levels: Vec::new(), ..d }).unwrap();
    assert_eq!(get(&prj, &dev, "custom.zone"), "F", "the default of the function definition was kept");
}

#[test]
fn a_value_kept_at_a_level_no_longer_allowed_is_reported_and_keeps_no_other_edit_from_being_saved() {
    let mut prj = project();
    let dev = Object::Device("-M1".into());
    let d = PropDef { key: "custom.zone".into(), name: "Zone".into(), class: ObjectClass::Device, default: "A".into(), ..Default::default() };
    define(&mut prj, d.clone()).unwrap();
    set(&mut prj, &dev, "custom.zone", "Z").unwrap();
    assert_eq!(unapplied(&prj, &dev, "custom.zone"), None, "an own value that applies is not reported");
    let mut f = functions::derive(&prj, functions::builtin_def("fn.motor3").unwrap());
    f.defaults.insert("custom.zone".into(), "F".into());
    let k = f.key.clone();
    functions::define(&mut prj, f).unwrap();
    define(&mut prj, PropDef { override_levels: vec!["project".into()], ..d }).unwrap();
    assert_eq!(unapplied(&prj, &dev, "custom.zone").as_deref(), Some("Z"));
    assert_eq!(get(&prj, &dev, "custom.zone"), "A");
    // The function definition keeps its default at the level and can still be changed otherwise.
    let mut f = prj.property_db.functions.iter().find(|x| x.key == k).unwrap().clone();
    f.description = "Fan".into();
    functions::define(&mut prj, f.clone()).unwrap();
    let saved = prj.property_db.functions.iter().find(|x| x.key == k).unwrap();
    assert_eq!((saved.description.as_str(), saved.defaults.get("custom.zone").map(String::as_str)), ("Fan", Some("F")));
    f.defaults.insert("custom.zone".into(), "G".into());
    assert!(functions::define(&mut prj, f).is_err(), "a changed default at the level is still refused");
    // The kept own value can be removed.
    set(&mut prj, &dev, "custom.zone", "").unwrap();
    assert_eq!(unapplied(&prj, &dev, "custom.zone"), None);
}

#[test]
fn a_project_default_keeps_the_unit_group_of_a_quantity() {
    let mut prj = project();
    let d = PropDef { key: "user.power".into(), name: "Power".into(), class: ObjectClass::Device, ty: DataType::Quantity, unit_group: "power".into(), ..Default::default() };
    define(&mut prj, d.clone()).unwrap();
    set_project_default(&mut prj, "user.power", "5 kW").unwrap();
    assert!(define(&mut prj, PropDef { unit_group: "length".into(), ..d.clone() }).is_err());
    assert!(define(&mut prj, PropDef { ty: DataType::Text, unit_group: String::new(), ..d }).is_err());
}

#[test]
fn values_at_levels_no_longer_allowed_are_listed_per_level_and_removed() {
    let mut prj = project();
    let dev = Object::Device("-M1".into());
    let d = PropDef { key: "custom.zone".into(), name: "Zone".into(), class: ObjectClass::Device, default: "A".into(), ..Default::default() };
    define(&mut prj, d.clone()).unwrap();
    set(&mut prj, &dev, "custom.zone", "Z").unwrap();
    set_project_default(&mut prj, "custom.zone", "P").unwrap();
    let mut f = functions::derive(&prj, functions::builtin_def("fn.motor3").unwrap());
    f.defaults.insert("custom.zone".into(), "F".into());
    functions::define(&mut prj, f).unwrap();
    assert!(disallowed_values(&prj).is_empty(), "every level is allowed");
    define(&mut prj, PropDef { override_levels: vec!["library".into()], ..d.clone() }).unwrap();
    let zone = |level| ("custom.zone".to_string(), level, 1);
    assert_eq!(disallowed_values(&prj), [zone(OverrideLevel::Project), zone(OverrideLevel::Function), zone(OverrideLevel::Object)]);
    let mut none = prj.clone();
    assert_eq!(remove_disallowed_values(&mut none), 3);
    assert!(disallowed_values(&none).is_empty());
    define(&mut none, PropDef { override_levels: Vec::new(), ..d.clone() }).unwrap();
    assert_eq!(get(&none, &dev, "custom.zone"), "A", "allowing the levels again brings nothing back");
    // Only the levels the definition no longer allows lose their values.
    define(&mut prj, PropDef { override_levels: vec!["object".into()], ..d }).unwrap();
    assert_eq!(disallowed_values(&prj), [zone(OverrideLevel::Project), zone(OverrideLevel::Function)]);
    assert_eq!(remove_disallowed_values(&mut prj), 2);
    assert_eq!(get(&prj, &dev, "custom.zone"), "Z");
    assert!(prj.property_db.project_defaults.is_empty() && prj.property_db.functions.iter().all(|f| f.defaults.is_empty()));
}

#[test]
fn values_at_levels_no_longer_allowed_are_counted_per_property_with_their_indices() {
    let mut prj = project();
    let dev = Object::Device("-M1".into());
    let zone = PropDef { key: "custom.zone".into(), name: "Zone".into(), class: ObjectClass::Device, ..Default::default() };
    let note = PropDef { key: "custom.note".into(), name: "Note".into(), class: ObjectClass::Device, indices: 2, ..Default::default() };
    define(&mut prj, zone.clone()).unwrap();
    define(&mut prj, note.clone()).unwrap();
    set(&mut prj, &dev, "custom.zone", "Z").unwrap();
    set(&mut prj, &dev, "custom.note[1]", "N1").unwrap();
    set(&mut prj, &dev, "custom.note[2]", "N2").unwrap();
    set_project_default(&mut prj, "custom.note[1]", "P").unwrap();
    define(&mut prj, PropDef { override_levels: vec!["project".into()], ..zone }).unwrap();
    define(&mut prj, PropDef { override_levels: vec!["function".into()], ..note }).unwrap();
    assert_eq!(disallowed_values(&prj), [("custom.zone".to_string(), OverrideLevel::Object, 1), ("custom.note".to_string(), OverrideLevel::Project, 1), ("custom.note".to_string(), OverrideLevel::Object, 2)]);
    assert_eq!(remove_disallowed_values(&mut prj), 4);
    assert!(disallowed_values(&prj).is_empty());
}

#[test]
fn project_defaults_come_along_with_a_merge_without_replacing_the_projects_own() {
    let mut prj = project();
    let d = PropDef { key: "custom.zone".into(), name: "Zone".into(), class: ObjectClass::Device, ..Default::default() };
    define(&mut prj, d.clone()).unwrap();
    set_project_default(&mut prj, "custom.zone", "B").unwrap();
    let mut other = project();
    define(&mut other, d).unwrap();
    set_project_default(&mut other, "custom.zone", "X").unwrap();
    let lib = prj.property_db.clone();
    merge_library(&mut other, lib.clone());
    assert_eq!(project_default(&other, "custom.zone"), "X", "the project's own value wins");
    let mut third = project();
    merge_library(&mut third, lib);
    assert_eq!(project_default(&third, "custom.zone"), "B");
}

fn freezing_project() -> Project {
    let mut prj = Project::default();
    prj.devices.insert("-M1".into(), DeviceData::default());
    prj
}

fn freezing_dev() -> Object {
    Object::Device("-M1".into())
}

fn freezing_user(key: &str) -> PropDef {
    use {ObjectClass, PropDef};
    PropDef { key: key.into(), name: key.into(), class: ObjectClass::Device, group: Group::User, ..Default::default() }
}

fn freezing_block(key: &str, text: &str, overrides: &[&str]) -> PropDef {
    let format = FormatDef { text: text.into(), ..Default::default() };
    PropDef { override_levels: overrides.iter().map(|s| s.to_string()).collect(), format, ..freezing_user(key) }
}

#[test]
fn freezing_writes_the_value_of_the_format_as_the_own_value_and_reset_brings_the_format_back() {
    use {define, get, origin, set, stored, Origin};
    let (mut prj, dev) = (freezing_project(), freezing_dev());
    define(&mut prj, freezing_user("user.code")).unwrap();
    set(&mut prj, &dev, "user.code", "A7").unwrap();
    define(&mut prj, freezing_block("user.label", "\"L-\" & user.code", &["object"])).unwrap();
    let shown = get(&prj, &dev, "user.label");
    assert_eq!(shown, "L-A7");
    assert_eq!(origin(&prj, &dev, "user.label"), Origin::Model);

    assert_eq!(freeze(&mut prj, &dev, "user.label").unwrap(), shown);
    assert_eq!(origin(&prj, &dev, "user.label"), Origin::Stored);
    assert_eq!(stored(&prj, &dev, "user.label").unwrap(), shown.as_str());
    // The literal no longer follows what the format reads; the format stays on the definition.
    set(&mut prj, &dev, "user.code", "B1").unwrap();
    assert_eq!(get(&prj, &dev, "user.label"), "L-A7");
    assert_eq!(def(&prj, "user.label").unwrap().format.text, "\"L-\" & user.code");
    // An own value is never overwritten by freezing again; reset brings the format back.
    assert!(freeze(&mut prj, &dev, "user.label").is_err());
    assert_eq!(stored(&prj, &dev, "user.label").unwrap(), "L-A7");
    set(&mut prj, &dev, "user.label", "").unwrap();
    assert_eq!(get(&prj, &dev, "user.label"), "L-B1");
    assert_eq!(origin(&prj, &dev, "user.label"), Origin::Model);
    assert_eq!(freeze(&mut prj, &dev, "user.label").unwrap(), "L-B1");
}

#[test]
fn freezing_keeps_a_project_value_that_wins_over_the_format() {
    use {define, get, set_project_default, stored};
    let (mut prj, dev) = (freezing_project(), freezing_dev());
    define(&mut prj, freezing_block("user.label", "\"from format\"", &["project", "object"])).unwrap();
    set_project_default(&mut prj, "user.label", "from project").unwrap();
    assert_eq!(get(&prj, &dev, "user.label"), "from project");
    assert!(freeze(&mut prj, &dev, "user.label").is_err());
    assert!(stored(&prj, &dev, "user.label").is_none());
}

#[test]
fn a_quantity_is_frozen_in_si_like_the_format_value() {
    use DataType;
    use {define, display, get, set, PropDef};
    let (mut prj, dev) = (freezing_project(), freezing_dev());
    let current = PropDef { ty: DataType::Quantity, unit_group: "current".into(), unit: "A".into(), ..freezing_user("user.i") };
    define(&mut prj, current).unwrap();
    set(&mut prj, &dev, "user.i", "12 A").unwrap();
    let double = PropDef { ty: DataType::Quantity, unit_group: "current".into(), unit: "A".into(), ..freezing_block("user.twice", "user.i * 2", &["object"]) };
    define(&mut prj, double).unwrap();
    let (shown, text) = (get(&prj, &dev, "user.twice"), display(&prj, &dev, "user.twice"));
    assert_eq!(freeze(&mut prj, &dev, "user.twice").unwrap(), shown);
    assert_eq!((get(&prj, &dev, "user.twice"), display(&prj, &dev, "user.twice")), (shown, text));
}

#[test]
fn freezing_is_refused_where_no_value_of_its_own_is_allowed_or_there_is_nothing_to_freeze() {
    use {define, stored};
    let (mut prj, dev) = (freezing_project(), freezing_dev());
    define(&mut prj, freezing_user("user.plain")).unwrap();
    define(&mut prj, freezing_block("user.locked", "\"x\"", &["library"])).unwrap();
    define(&mut prj, freezing_block("user.project_only", "\"x\"", &["project"])).unwrap();
    define(&mut prj, freezing_block("user.fails", "1 / 0", &["object"])).unwrap();
    define(&mut prj, freezing_block("user.blank", "\"\"", &["object"])).unwrap();
    for key in ["user.plain", "user.locked", "user.project_only", "user.fails", "user.blank", "user.unknown"] {
        assert!(freeze(&mut prj, &dev, key).is_err(), "{key}");
        assert!(stored(&prj, &dev, key).is_none(), "{key}");
    }
    assert!(freeze(&mut prj, &dev, "user.fails").unwrap_err().contains("Division by zero"));
    // The refusal of a value at an object is the one `set` gives.
    assert!(freeze(&mut prj, &dev, "user.locked").unwrap_err().contains("is computed by its format and cannot be changed for a single object"));
}

fn frozen_twice(unit: &str, value: &str) -> (Project, Object) {
    use DataType;
    use {define, set, PropDef};
    let (mut prj, dev) = (freezing_project(), freezing_dev());
    let current = PropDef { ty: DataType::Quantity, unit_group: "current".into(), unit: unit.into(), ..freezing_user("user.i") };
    define(&mut prj, current).unwrap();
    set(&mut prj, &dev, "user.i", value).unwrap();
    let double = PropDef { ty: DataType::Quantity, unit_group: "current".into(), unit: unit.into(), ..freezing_block("user.twice", "user.i * 2", &["object"]) };
    define(&mut prj, double).unwrap();
    (prj, dev)
}

#[test]
fn a_quantity_in_another_unit_than_si_is_frozen_unchanged() {
    use {display, get};
    let (mut prj, dev) = frozen_twice("mA", "12 mA");
    let before = (get(&prj, &dev, "user.twice"), display(&prj, &dev, "user.twice"));
    assert_eq!(before.0, "0.024");
    freeze(&mut prj, &dev, "user.twice").unwrap();
    assert_eq!((get(&prj, &dev, "user.twice"), display(&prj, &dev, "user.twice")), before);
}

#[test]
fn a_quantity_is_frozen_unchanged_in_a_language_with_a_decimal_comma() {
    use {display, get};
    let (mut prj, dev) = frozen_twice("A", "0.617 A");
    openecraft_i18n::with_lang(openecraft_i18n::Lang::De, || {
        let before = (get(&prj, &dev, "user.twice"), display(&prj, &dev, "user.twice"));
        assert_eq!(before.0, "1.234");
        freeze(&mut prj, &dev, "user.twice").unwrap();
        assert_eq!((get(&prj, &dev, "user.twice"), display(&prj, &dev, "user.twice")), before);
    });
}

#[test]
fn values_and_bounds_that_are_no_finite_number_are_refused() {
    let (mut prj, dev) = typed("user.r", DataType::Real, "", "");
    set(&mut prj, &dev, "user.r", "1,5").unwrap();
    for bad in ["NaN", "inf", "-infinity", "1e999"] {
        assert!(set(&mut prj, &dev, "user.r", bad).is_err(), "{bad}");
    }
    assert_eq!(get(&prj, &dev, "user.r"), "1.5");
    let (mut prj, dev) = typed("user.power", DataType::Quantity, "power", "kW");
    let huge = "9".repeat(400);
    assert!(set(&mut prj, &dev, "user.power", &huge).is_err());
    assert!(set_project_default(&mut prj, "user.power", &format!("{huge} W")).is_err());
    for bad in ["nan..5", "0..inf", "-inf..", "..NaN"] {
        assert!(parse_bounds(bad).is_err(), "{bad}");
    }
    assert_eq!(parse_bounds("-1,5..").unwrap().map(|b| (b.min, b.max)), Some((Some(-1.5), None)));
}

#[test]
fn a_connection_is_an_object_named_by_its_key() {
    let mut prj = project();
    let key = openecraft_core::model::connection::ConnectionKey::new((11, 1), (10, 0));
    let obj = Object::Connection(key);
    let text = openecraft_core::schema::path::reference(&prj, &obj);
    assert_eq!(text, "connection:10:0-11:1");
    assert_eq!(Object::parse(&prj, &text).unwrap(), obj);
    assert_eq!(Object::parse(&prj, "connection:11:1-10:0").unwrap(), obj, "either order");
    assert_eq!(obj.title(&prj), "Connection 10:0-11:1");
    assert!(obj.classes(&prj).is_empty());
    assert_eq!(get(&prj, &obj, "function.label"), "");
    assert!(set(&mut prj, &obj, "function.label", "x").is_err());
    for missing in ["connection:10:0-99:0", "connection:10:0-11:99", "connection:10-11", "connection:10:0-10:0"] {
        assert!(Object::parse(&prj, missing).is_err(), "{missing}");
    }
}

#[test]
fn the_properties_of_devices_are_the_same_while_their_symbols_are_kept() {
    let prj = (openecraft_core::sample::EXAMPLES[0].build)();
    let other = project();
    let devices: Vec<Object> = prj.all_tags().into_iter().chain(["-none".to_string()]).map(Object::Device).collect();
    let values = || -> Vec<String> {
        let keys = ["device.functions", "device.main_position", "device.main_function", "device.main_reference", "device.aux_functions", "device.definition"];
        let functions = prj.pages.iter().flat_map(|pg| pg.symbols.iter()).map(|s| Object::Function(s.id));
        let symbols = functions.flat_map(|f| ["function.symbol", "function.position", "function.label"].map(|k| get(&prj, &f, k)));
        devices.iter().flat_map(|d| keys.map(|k| get(&prj, d, k))).chain(symbols).collect()
    };
    let plain = values();
    let kept = keep_device_symbols(&prj);
    assert_eq!(values(), plain);
    assert!(find_symbol(&prj, u64::MAX).is_none());
    assert_eq!(get(&other, &Object::Device("-M1".into()), "device.functions"), "1", "another project is read as it is");
    let inner = keep_device_symbols(&other);
    assert_eq!(get(&other, &Object::Device("-M1".into()), "device.functions"), "1");
    assert_eq!(values(), plain);
    drop(inner);
    assert_eq!(values(), plain);
    drop(kept);
    assert_eq!(values(), plain);
}

/// Regression: core designations renamed through the property keep their rows at their places.
#[test]
fn renamed_cable_cores_keep_their_rows() {
    let mut prj = Project::default();
    let (id, row) = (prj.new_id(), prj.new_id());
    prj.cables.push(Cable { id, tag: "-W1".into(), cores: "1 2 3".into(), ..Default::default() });
    prj.cables[0].core_row_mut("2", || row).unwrap().spare = true;
    set(&mut prj, &Object::Cable("-W1".into()), "cable.cores", "BN BK GY").unwrap();
    assert_eq!(prj.cables[0].cores, "BN BK GY");
    assert_eq!(prj.cables[0].core_row("BK").map(|r| (r.id, r.spare)), Some((row, true)));
}

/// Roadmap 2.14: the properties panel offers the project value only where `set_project_default` takes it; a
/// binding of a PLC channel is plain text but is never set for the project.
#[test]
fn the_project_value_is_offered_only_where_it_can_be_set() {
    let mut prj = project();
    let d = PropDef { key: "custom.zone".into(), name: "Zone".into(), class: ObjectClass::Device, ..Default::default() };
    define(&mut prj, d).unwrap();
    let zone = def(&prj, "custom.zone").unwrap().clone();
    assert!(project_value_allowed(&zone, "custom.zone"));
    set_project_default(&mut prj, "custom.zone", "C").unwrap();
    let plc = def(&prj, "function.plc_address").unwrap().clone();
    assert!(!project_value_allowed(&plc, "function.plc_address[1]"));
    assert!(set_project_default(&mut prj, "function.plc_address[1]", "%I0.0").is_err());
    let narrowed = PropDef { override_levels: vec!["object".into()], ..zone };
    assert!(!project_value_allowed(&narrowed, "custom.zone"));
    define(&mut prj, narrowed).unwrap();
    assert!(set_project_default(&mut prj, "custom.zone", "D").is_err());
}
