#![allow(unused_imports)]
use openecraft_core::ops::*;
// uses of the module
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_core::geom::{on_segment_interior, P, R, GRID};
use openecraft_core::model::*;
use openecraft_core::model::released::Refusal;
use openecraft_core::model::structure::Aspect;
use openecraft_core::sections;
use openecraft_core::symlib::Symbols;
use openecraft_core::symbols::{ContactKind, Func, PinKind, SymbolDef};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use openecraft_core::model::ops::Clip;
use openecraft_core::ops::emit::{delete_ops, emit, move_ops, paste_ops, place_symbol_ops, rotate_ops};

#[test]
fn explicit_macro_accessories_do_not_replace_local_articles_or_add_automatic_parts() {
    let mut prj=Project::default();let mut clip=Clip::new();
    clip.symbols.push(SymbolInst {id:1,sym:"term".into(),tag:"-X1".into(),label:"1".into(),..Default::default()});
    let part=|number:&str,count,total|PartRef {number:number.into(),count,total, ..Default::default()};
    prj.devices.insert("-X1".into(),DeviceData {parts:vec![part("LOCAL",4,false)],..Default::default()});
    clip.devices.insert("-X1".into(),DeviceData {parts:vec![part("INCOMING",1,false),part("ACCESSORY",2,true)],..Default::default()});
    paste(&mut prj,0,&clip,p(20.,20.));
    assert_eq!(PartRef::materials(&prj.devices["-X1"].parts),PartRef::materials(&[part("LOCAL",4,false)]));
    clip.device_part_additions.insert("-X1".into(),BTreeSet::from(["INCOMING".into(),"ACCESSORY".into(),"UNASSIGNED".into()]));
    paste(&mut prj,0,&clip,p(40.,20.));
    assert_eq!(PartRef::materials(&prj.devices["-X1"].parts),PartRef::materials(&[part("LOCAL",4,false),part("ACCESSORY",2,true)]));
    prj.devices.get_mut("-X1").unwrap().parts[1].count=7;
    paste(&mut prj,0,&clip,p(60.,20.));
    assert_eq!(PartRef::materials(&prj.devices["-X1"].parts),PartRef::materials(&[part("LOCAL",4,false),part("ACCESSORY",7,true)]));
}

#[test]
fn controlled_temporary_renames_keep_cables_consistent_during_batch_operations() {
    let mut prj=cable_rename_project(false);
    let temporary="\u{1}0";
    assert!(rename_problem(&prj,"-W1",temporary).is_some());
    rename_device(&mut prj,"-W1",temporary);
    assert_eq!(prj.cables[0].tag,temporary);assert_eq!(prj.pages[0].symbols[0].tag,temporary);
    assert_eq!(prj.pages[0].wires[0].cable,temporary);
    rename_device(&mut prj,temporary,"-W2");
    assert_eq!(prj.cables[0].tag,"-W2");assert_eq!(prj.pages[0].symbols[0].tag,"-W2");
    assert_eq!(prj.device_own("-Child", "device.material_owner").unwrap_or_default(),"-W2");
}

/// A `:` separates the pin of a connection point (`-A1:3`), so a tag must not hold one: a
/// device `-A1:B` beside `-A1` would make the harness end `-A1:B:3` name the wrong device.
#[test]
fn a_device_tag_must_not_hold_the_pin_separator() {
    assert!(check_tag("-A1").is_ok());
    assert!(check_tag("-A1:B").unwrap_err().contains(':'));
    assert!(check_renamed_tag("-A1", "-A1:B").is_err());
}

#[test]
fn renaming_preserves_an_imported_prefix_without_allowing_new_spaced_names() {
    let old="+A1 TEST UNIT-W1.01.1";
    assert!(check_tag(old).is_err());
    assert!(check_renamed_tag(old,"+A1 TEST UNIT-W2").is_ok());
    assert!(check_renamed_tag("+CAB-Old Group-K1","+CAB-Old Group-K2").is_ok());
    for invalid in ["+B2 TEST UNIT-W2","+A1 TEST UNIT-W 2","+A1 TEST UNIT-W2;other"] {
        assert!(check_renamed_tag(old,invalid).is_err(),"{invalid}");
    }
    let mut prj=cable_rename_project(false);
    prj.cables[0].tag=old.into();prj.pages[0].symbols[0].tag=old.into();
    prj.pages[0].symbols[0].values.insert("function.cable".into(),old.into());prj.pages[0].wires[0].cable=old.into();
    rename_symbol_device(&mut prj,11,"+A1 TEST UNIT-W2").unwrap();
    rename_symbol_device(&mut prj,11,old).unwrap();assert_eq!(prj.cables[0].tag,old);
}

fn cable_rename_project(shared:bool)->Project {
    let mut prj=Project::default();
    prj.cables.push(Cable {id:10,tag:"-W1".into(),..Default::default()});
    prj.pages[0].symbols.push(SymbolInst {id:11,tag:"-W1".into(),values:[("function.cable".into(),"-W1".into())].into(),..Default::default()});
    prj.pages[0].wires.push(Wire {id:12,a:p(40.,40.),b:p(80.,40.),cable:"-W1".into(),core:"BN".into(),..Default::default()});
    prj.devices.entry("-Child".into()).or_default().values.insert("device.material_owner".into(),"-W1".into());
    prj.layout.enclosures.push(openecraft_core::panel::Enclosure {owner_device:"-W1".into(),items:vec![openecraft_core::panel::PanelItem {owner_device:"-W1".into(),..Default::default()}],..Default::default()});
    if shared {
        prj.devices.entry("-W1".into()).or_default();
        prj.pages[0].symbols.push(SymbolInst {id:13,tag:"-W1".into(),..Default::default()});
    }
    prj
}

#[test]
fn generic_rename_uses_the_cable_identity_when_no_ordinary_device_shares_it() {
    let mut prj=cable_rename_project(false);
    assert!(rename_problem(&prj,"-W1","-W2").is_none());rename_device(&mut prj,"-W1","-W2");
    assert_eq!(prj.cables[0].tag,"-W2");assert_eq!(prj.pages[0].symbols[0].tag,"-W2");
    assert_eq!(prj.pages[0].wires[0].cable,"-W2");assert_eq!(prj.pages[0].wires[0].core,"BN");
    assert_eq!(prj.device_own("-Child", "device.material_owner").unwrap_or_default(),"-W2");
    assert_eq!(prj.layout.enclosures[0].owner_device,"-W2");assert_eq!(prj.layout.enclosures[0].items[0].owner_device,"-W2");
    remove_cable(&mut prj,0);
    assert!(prj.device_own("-Child", "device.material_owner").unwrap_or_default().is_empty());
    assert!(prj.layout.enclosures[0].owner_device.is_empty());
}

#[test]
fn selected_cable_rename_preserves_the_shared_ordinary_device_and_its_ownership() {
    let mut prj=cable_rename_project(true);
    assert!(rename_symbol_device(&mut prj,11,"-W2").unwrap());
    assert_eq!(prj.cables[0].tag,"-W2");assert_eq!(prj.pages[0].symbols[0].tag,"-W2");
    assert_eq!(prj.pages[0].symbols[1].tag,"-W1");assert!(prj.devices.contains_key("-W1"));
    assert_eq!(prj.device_own("-Child", "device.material_owner").unwrap_or_default(),"-W1");
    assert_eq!(prj.layout.enclosures[0].owner_device,"-W1");
    assert!(rename_symbol_device(&mut prj,13,"-K1").unwrap());
    assert_eq!(prj.cables[0].tag,"-W2");assert_eq!(prj.pages[0].symbols[0].tag,"-W2");
    assert_eq!(prj.pages[0].symbols[1].tag,"-K1");assert_eq!(prj.device_own("-Child", "device.material_owner").unwrap_or_default(),"-K1");
}

#[test]
fn selected_cable_renames_validate_all_references_and_missing_inventory_atomically() {
    let mut prj=cable_rename_project(true);let before=prj.clone();
    for (id,new) in [(11,""),(11,"bad tag"),(999,"-W2")] {
        assert!(rename_symbol_device(&mut prj,id,new).is_err());assert_eq!(prj,before);
    }
    prj.pages[0].locked=true;let before=prj.clone();
    assert!(rename_symbol_device(&mut prj,11,"-W2").is_err());assert_eq!(prj,before);
    prj.pages[0].locked=false;prj.cables.clear();let before=prj.clone();
    assert!(rename_symbol_device(&mut prj,11,"-W2").is_err());assert_eq!(prj,before);
}

#[test]
fn duplicate_wire_cleanup_keeps_distinct_label_layouts_with_reversed_ends() {
    use openecraft_core::model::wiring::WireLabel;
    let mut prj=Project::default();
    prj.pages[0].wires=vec![
        Wire {id:1,a:p(40.,40.),b:p(80.,40.),core:"BN".into(),labels:vec![WireLabel {along:0.25,..Default::default()}],..Default::default()},
        Wire {id:2,a:p(80.,40.),b:p(40.,40.),core:"BN".into(),labels:vec![WireLabel {along:0.25,..Default::default()}],..Default::default()},
    ];
    cleanup_wires(&mut prj.pages[0]);
    assert_eq!(prj.pages[0].wires.len(),1);
    let wire=&prj.pages[0].wires[0];
    assert_eq!(wire.labels.len(),2);
    assert_eq!(wire.labels.iter().map(|label|label.position(wire)).collect::<Vec<_>>(),[p(50.,39.),p(70.,39.)]);
    let selected=BTreeSet::from([1]);
    rotate(&prj.symbol_table(),&mut prj.pages[0],&selected);
    assert!(prj.pages[0].wires[0].labels.iter().all(|label|label.angle==270.));
}
use openecraft_core::geom::p;

#[test]
fn invalid_cable_tag_drafts_do_not_change_inventory_or_drawing_references() {
    let mut prj=Project {cables:vec![Cable {id:10,tag:"-W1".into(),..Default::default()},Cable {id:20,tag:"-W2".into(),..Default::default()}],..Default::default()};
    prj.pages[0].wires.push(Wire {id:30,cable:"-W1".into(),core:"BN".into(),..Default::default()});
    prj.pages[0].symbols.push(SymbolInst {id:31,tag:"-W1".into(),values:BTreeMap::from([("function.cable".into(),"-W1".into())]).into(),..Default::default()});
    let baseline=prj.clone();
    for value in [""," ","-W2","W3","-W 3","-W3;4"] {
        assert!(rename_project_cable(&mut prj,10,value).is_err());assert_eq!(prj,baseline,"{value}");
    }
    assert!(rename_project_cable(&mut prj,99,"-W3").is_err());assert_eq!(prj,baseline);
    assert!(!rename_project_cable(&mut prj,10," -W1 ").unwrap());assert_eq!(prj,baseline);
    prj.pages[0].locked=true;let released=prj.clone();
    assert!(rename_project_cable(&mut prj,10,"-W3").is_err());assert_eq!(prj,released);
    prj.pages[0].locked=false;assert!(rename_project_cable(&mut prj,10," -W3 ").unwrap());
    assert_eq!(prj.cables[0].tag,"-W3");assert_eq!(prj.pages[0].wires[0].cable,"-W3");
    assert_eq!(prj.pages[0].symbols[0].values["function.cable"],"-W3");assert_eq!(prj.pages[0].wires[0].core,"BN");
}

#[test]
fn explicit_cable_marker_articles_retarget_even_when_the_old_article_is_shared() {
    let mut prj=Project::default();
    prj.cables.push(Cable {tag:"-Shared".into(),part:"OLD".into(),..Default::default()});
    prj.devices.insert("-Shared".into(),DeviceData {parts:vec![PartRef {number:"OLD".into(),count:1,total:false, ..Default::default()}],..Default::default()});
    for (id,tag,bound) in [(1,"-Shared",true),(2,"Custom caption",true),(3,"-Shared",false)] {
        let mut symbol=SymbolInst {id,tag:tag.into(),values:BTreeMap::from([("function.part_number".into(),"OLD".into())]).into(),..Default::default()};
        if bound {symbol.values.insert("function.cable".into(),"-Shared".into());}
        prj.pages[0].symbols.push(symbol);
    }
    assert!(apply_project_cable_part(&mut prj,0,&Part {number:"NEW".into(),..Default::default()}));
    for symbol in &prj.pages[0].symbols[..2] {
        assert_eq!(symbol.values["function.part_number"],"NEW");assert_eq!(symbol.selected_part_number(&prj),Some("NEW"));
    }
    assert_eq!(prj.pages[0].symbols[2].values["function.part_number"],"OLD");
    assert_eq!(prj.pages[0].symbols[2].selected_part_number(&prj),Some("OLD"));
}

#[test]
fn cable_renames_follow_explicit_markers_definitions_and_inactive_options() {
    use openecraft_core::model::options::{Item,ModelOption,Parked};
    let mut prj=Project::default();
    prj.cables.push(Cable {id:100,tag:"-Shared".into(),cores:"BN BU".into(),..Default::default()});
    prj.pages[0].symbols=vec![SymbolInst {id:1,tag:"-Shared".into(),values:BTreeMap::from([("function.cable".into(),"-Shared".into())]).into(),..Default::default()},
                            SymbolInst {id:2,tag:"-Shared".into(),function_text:"Motor".into(),..Default::default()}];
    prj.devices.insert("-Shared".into(),DeviceData::default());
    prj.field.places.push(openecraft_core::field::Place {tag:"-Shared".into(),..Default::default()});
    prj.field.route_mut("-Shared").via.push(9);
    prj.field.accessories.push(openecraft_core::field::Accessory {cable:"-Shared".into(),at:"-Shared".into(),..Default::default()});
    prj.pages[0].wires.push(Wire {id:3,cable:"-Shared".into(),core:"BN".into(),..Default::default()});
    prj.pages[0].conn_defs.push(ConnDef {id:4,cable:"-Shared".into(),core:"BU".into(),..Default::default()});
    prj.pages[0].cable_defs.push(CableDef {id:5,cable:"-Shared".into(),shield:true,..Default::default()});
    let mut parked_page=prj.pages[0].clone();parked_page.id=50;
    let items=vec![Item::Page(Box::new(parked_page)),Item::Symbol(Box::new(prj.pages[0].symbols[0].clone())),
                   Item::Wire(Box::new(prj.pages[0].wires[0].clone())),Item::ConnDef(prj.pages[0].conn_defs[0].clone()),
                   Item::CableDef(prj.pages[0].cable_defs[0].clone())];
    prj.model_options.options.push(ModelOption {parked:items.into_iter().map(|item|Parked {page:1,index:0,item,order:vec![]}).collect(),..Default::default()});
    prj.cables[0].tag="-W10".into();rename_cable(&mut prj,"-Shared","-W10");
    assert_eq!(prj.pages[0].symbols[0].tag,"-W10");assert_eq!(prj.pages[0].symbols[0].values["function.cable"],"-W10");
    assert_eq!(prj.pages[0].symbols[1].tag,"-Shared");assert!(prj.devices.contains_key("-Shared"));
    assert_eq!(prj.field.places[0].tag,"-Shared");assert_eq!(prj.field.accessories[0].at,"-Shared");
    assert_eq!(prj.field.routes[0].cable,"-W10");assert_eq!(prj.field.accessories[0].cable,"-W10");
    assert_eq!(prj.pages[0].conn_defs[0].cable,"-W10");assert_eq!(prj.pages[0].cable_defs[0].cable,"-W10");
    let text=serde_json::to_string(&prj).unwrap();assert!(!text.contains("\"cable\":\"-Shared\""));
    let mut reopened:Project=serde_json::from_str(&text).unwrap();remove_cable(&mut reopened,0);
    assert!(reopened.pages[0].symbols[0].tag.is_empty());assert!(!reopened.pages[0].symbols[0].values.contains_key("function.cable"));
    assert!(reopened.pages[0].conn_defs[0].cable.is_empty() && reopened.pages[0].conn_defs[0].core.is_empty());
    assert!(reopened.pages[0].wires[0].core.is_empty());assert!(reopened.pages[0].cable_defs[0].cable.is_empty());
    assert_eq!(reopened.pages[0].symbols[1].tag,"-Shared");
    assert!(reopened.field.routes.is_empty() && reopened.field.accessories.is_empty());
    assert_eq!(reopened.field.places[0].tag,"-Shared");
    let text=serde_json::to_string(&reopened).unwrap();assert!(!text.contains("\"cable\":\"-W10\""));
}

#[test]
fn device_rename_preserves_a_shared_explicit_cable_marker_and_its_route() {
    let mut prj=Project::default();
    prj.cables.push(Cable {tag:"-Shared".into(),..Default::default()});
    prj.pages[0].symbols=vec![SymbolInst {id:1,tag:"-Shared".into(),values:BTreeMap::from([("function.cable".into(),"-Shared".into())]).into(),..Default::default()},
                            SymbolInst {id:2,tag:"-Shared".into(),..Default::default()}];
    prj.field.route_mut("-Shared").via.push(9);
    prj.field.places.push(openecraft_core::field::Place {tag:"-Shared".into(),..Default::default()});
    prj.field.accessories.push(openecraft_core::field::Accessory {cable:"-Shared".into(),at:"-Shared".into(),..Default::default()});
    rename_device(&mut prj,"-Shared","-M10");
    assert_eq!(prj.pages[0].symbols[0].tag,"-Shared");assert_eq!(prj.pages[0].symbols[0].values["function.cable"],"-Shared");
    assert_eq!(prj.pages[0].symbols[1].tag,"-M10");assert_eq!(prj.cables[0].tag,"-Shared");
    assert_eq!(prj.field.routes[0].cable,"-Shared");assert_eq!(prj.field.places[0].tag,"-M10");
    assert_eq!(prj.field.accessories[0].cable,"-Shared");assert_eq!(prj.field.accessories[0].at,"-M10");
}

#[test]
fn applying_a_cable_article_retargets_its_explicit_functions_and_preserves_shared_motor_selection() {
    let mut prj=Project::default();
    prj.cables.push(Cable {id:10,tag:"-Shared".into(),part:"OLD".into(),length:25.,cores:"BN BU".into(),..Default::default()});
    prj.devices.insert("-Shared".into(),DeviceData {parts:vec![PartRef {number:"MOTOR".into(),count:1,total:false, ..Default::default()}],..Default::default()});
    for (id,number) in [(1,"OLD"),(2,"MOTOR"),(3,"MISSING")] {
        prj.pages[0].symbols.push(SymbolInst {id,tag:"-Shared".into(),values:BTreeMap::from([("function.part_number".into(),number.into())]).into(),..Default::default()});
    }
    let before=serde_json::to_value(&prj).unwrap();
    let part=Part {number:"NEW".into(),tech_data:"Outer diameter: 6.3 mm".into(),..Default::default()};
    assert!(!apply_project_cable_part(&mut prj,99,&part));assert_eq!(serde_json::to_value(&prj).unwrap(),before);
    assert!(apply_project_cable_part(&mut prj,0,&part));
    let symbols=&prj.pages[0].symbols;
    assert_eq!(symbols[0].selected_part_number(&prj),Some("NEW"));
    assert_eq!(symbols[1].selected_part_number(&prj),Some("MOTOR"));
    assert_eq!(symbols[2].values["function.part_number"],"MISSING");
    assert_eq!(prj.cables[0].length,25.);assert_eq!(prj.cables[0].cores,"BN BU");
    assert_eq!(prj.cables[0].diameter,6.3);assert_eq!(prj.devices["-Shared"].parts[0].number,"MOTOR");
    // The direct text editor uses the same reference operation after changing the value.
    prj.cables[0].part.clear();assert_eq!(retarget_cable_part_references(&mut prj,"-Shared","NEW",""),1);
    assert_eq!(prj.pages[0].symbols[0].values["function.part_number"],"");
    assert!(apply_project_cable_part(&mut prj,0,&part));
    assert_eq!(prj.pages[0].symbols[0].selected_part_number(&prj),Some("NEW"));
}

#[test]
fn ordinary_device_article_references_are_not_retargeted_as_cable_material() {
    let mut prj=Project::default();
    prj.devices.insert("-Shared".into(),DeviceData {parts:vec![PartRef {number:"OLD".into(),count:1,total:false, ..Default::default()}],..Default::default()});
    prj.pages[0].symbols.push(SymbolInst {tag:"-Shared".into(),values:BTreeMap::from([("function.part_number".into(),"OLD".into())]).into(),..Default::default()});
    assert_eq!(retarget_cable_part_references(&mut prj,"-Shared","OLD","NEW"),0);
    assert_eq!(prj.pages[0].symbols[0].selected_part_number(&prj),Some("OLD"));
}

#[test]
fn portable_cables_keep_core_links_and_reserve_incoming_tags_across_structures() {
    let mut prj=Project::default();prj.pages[0].function="DST".into();prj.pages[0].location="NEW".into();
    prj.cables.push(Cable {id:90,tag:"=DST+NEW-W1".into(),description:"Existing".into(),..Default::default()});
    let mut clip=Clip::new();clip.function="SRC".into();clip.location="OLD".into();
    for (id,tag) in [(1,"=SRC+OLD-W1"),(2,"=SRC+OLD-W2")] {
        clip.cables.push(Cable {id,tag:tag.into(),cores:"BN BU".into(),length:25.,part:"C1".into(),diameter:6.3,..Default::default()});
        clip.symbols.push(SymbolInst {id:id+10,sym:"coil".into(),tag:tag.into(),pos:p(id as f32*10.,0.),
            values:BTreeMap::from([("function.cable".into(),tag.into())]).into(),..Default::default()});
        clip.wires.push(Wire {id:id+20,a:p(0.,id as f32*5.),b:p(40.,id as f32*5.),cable:tag.into(),core:"BN".into(),..Default::default()});
    }
    clip.conn_defs.push(ConnDef {id:40,pos:p(20.,5.),cable:"=SRC+OLD-W1".into(),core:"BU".into(),..Default::default()});
    clip.cable_defs.push(CableDef {id:41,a:p(20.,0.),b:p(20.,20.),cable:"=SRC+OLD-W1".into(),..Default::default()});
    let clip=Clip::from_text(&clip.to_text()).unwrap();
    for _ in 0..2 {paste(&mut prj,0,&clip,p(80.,40.));}
    assert_eq!(prj.cables.iter().map(|c|c.tag.as_str()).collect::<Vec<_>>(),
        ["=DST+NEW-W1","=DST+NEW-W3","=DST+NEW-W2","=DST+NEW-W4","=DST+NEW-W5"]);
    assert_eq!(prj.cables[0].description,"Existing");
    for (i,wire) in prj.pages[0].wires.iter().enumerate() {
        let cable=&prj.cables[i+1];assert_eq!(wire.cable,cable.tag);assert_eq!(wire.core,"BN");
        assert_eq!(prj.pages[0].symbols[i].tag,cable.tag);assert_eq!(cable.part,"C1");assert_eq!(cable.length,25.);
        assert_eq!(prj.pages[0].symbols[i].values["function.cable"],cable.tag);
    }
    assert_eq!(prj.pages[0].conn_defs[0].cable,"=DST+NEW-W3");assert_eq!(prj.pages[0].conn_defs[0].core,"BU");
    assert_eq!(prj.pages[0].cable_defs[1].cable,"=DST+NEW-W4");
    let ids:BTreeSet<_>=prj.cables.iter().skip(1).map(|c|c.id).collect();assert_eq!(ids.len(),4);
}

#[test]
fn copied_cable_references_carry_only_used_inventory_and_catalog_data() {
    let mut prj=Project::default();
    prj.pages[0].wires.push(Wire {id:1,a:p(0.,0.),b:p(10.,0.),cable:"-W1".into(),core:"BN".into(),..Default::default()});
    prj.cables=vec![Cable {tag:"-W1".into(),part:"C1".into(),..Default::default()},Cable {tag:"-W2".into(),..Default::default()}];
    prj.parts.push(Part {number:"C1".into(),..Default::default()});
    let mut clip=copy(&prj.pages[0],&BTreeSet::from([1]));clip.include_project_data(&prj);clip.include_project_data(&prj);
    assert_eq!(clip.cables.len(),1);assert_eq!(clip.cables[0].tag,"-W1");assert_eq!(clip.parts.len(),1);
    clip.cables.clear();paste(&mut prj,0,&clip,p(40.,40.));
    assert!(prj.pages[0].wires[1].cable.is_empty());assert!(prj.pages[0].wires[1].core.is_empty());
}

#[test]
fn cleanup_preserves_overlapping_wires_with_different_contact_or_conductor_properties() {
    let mut prj=Project::default();
    let wire=Wire {id:1,a:p(0.,0.),b:p(40.,0.),..Default::default()};
    prj.pages[0].wires=vec![wire.clone(),Wire {id:2,explicit_junctions:Some(true),..wire.clone()},
        Wire {id:3,..wire.clone()},Wire {id:4,wire_type:"H07V-K".into(),..wire}];
    cleanup_wires(&mut prj.pages[0]);
    assert_eq!(prj.pages[0].wires.iter().map(|w|w.id).collect::<Vec<_>>(),[1,2,4]);
}

#[test]
fn portable_material_counts_and_properties_survive_insertion_and_fresh_device_renaming() {
    let mut prj=Project::default();let mut clip=Clip::new();
    prj.devices.insert("-K1".into(),DeviceData {description:"Existing unplaced".into(),..Default::default()});
    clip.symbols.push(SymbolInst {id:1,sym:"coil".into(),tag:"-K1".into(),..Default::default()});
    let data=DeviceData {parts:vec![PartRef {number:"PRIMARY".into(),count:1,total:false, ..Default::default()},
        PartRef {number:"PRIMARY".into(),count:0,total:true, ..Default::default()},PartRef {number:"EXTRA".into(),count:3,total:true, ..Default::default()}],
        values:BTreeMap::from([("device.rated_power".into(),"7.5".into()),("device.exclude_from_bom".into(),"true".into()),
                              ("device.material_owner".into(),"-Outside".into())]),..Default::default()};
    clip.devices.insert("-K1".into(),data.clone());
    paste(&mut prj,0,&clip,p(80.,40.));
    assert_eq!(PartRef::materials(&prj.devices["-K2"].parts),PartRef::materials(&data.parts));
    // A quantity is read in SI, also from the map the paste fills in the unit of the property (#1211).
    assert_eq!(prj.device_own("-K2", "device.rated_power").unwrap_or_default(),"7500");
    assert_eq!(prj.device_own("-K2", "device.exclude_from_bom").unwrap_or_default(),"true");
    assert!(prj.device_own("-K2", "device.material_owner").unwrap_or_default().is_empty());
    assert_eq!(prj.devices["-K1"].description,"Existing unplaced");
}

#[test]
fn portable_owner_links_follow_structure_and_renaming_without_consuming_another_incoming_tag() {
    let mut prj=Project::default();prj.pages[0].function="DST".into();prj.pages[0].location="NEW".into();
    prj.pages[0].symbols.push(SymbolInst {id:10,sym:"coil".into(),tag:"=DST+NEW-K1".into(),..Default::default()});
    let mut clip=Clip::new();clip.function="SRC".into();clip.location="OLD".into();
    for (id,tag,label) in [(1,"=SRC+OLD-K1","Owner"),(2,"=SRC+OLD-K2","Child")] {
        clip.symbols.push(SymbolInst {id,sym:"coil".into(),tag:tag.into(),label:label.into(),..Default::default()});
        clip.devices.insert(tag.into(),DeviceData::default());
    }
    clip.devices.get_mut("=SRC+OLD-K2").unwrap().values.insert("device.material_owner".into(),"=SRC+OLD-K1".into());
    clip.symbol_defs.push(openecraft_core::symlib::UserSymbol {key:"user:secondary".into(),func:Func::Auxiliary,..Default::default()});
    clip.symbols.push(SymbolInst {id:3,sym:"user:secondary".into(),tag:"=SRC+OLD-K1".into(),label:"Secondary".into(),..Default::default()});
    let inserted=paste(&mut prj,0,&clip,p(80.,40.));
    let symbols:Vec<_>=prj.pages[0].symbols.iter().filter(|s|inserted.contains(&s.id)).collect();
    let owner=symbols.iter().find(|s|s.label=="Owner").unwrap();let child=symbols.iter().find(|s|s.label=="Child").unwrap();
    assert_eq!(owner.tag,"=DST+NEW-K3");assert_eq!(child.tag,"=DST+NEW-K2");
    assert_eq!(prj.device_own(&child.tag, "device.material_owner").unwrap_or_default(),owner.tag);
    assert_eq!(symbols.iter().find(|s|s.label=="Secondary").unwrap().tag,owner.tag);
}

#[test]
fn pasting_a_device_keeps_the_articles_of_an_existing_one_and_fills_an_empty_one() {
    let mut prj=Project::default();let mut clip=Clip::new();
    clip.symbols.push(SymbolInst {id:1,sym:"term".into(),tag:"-X1".into(),label:"1".into(),..Default::default()});
    let part=|number:&str|PartRef {number:number.into(),count:1,total:false, ..Default::default()};
    clip.devices.insert("-X1".into(),DeviceData {parts:vec![part("WDU2.5")],..Default::default()});
    prj.devices.insert("-X1".into(),DeviceData {parts:vec![part("PT2.5")],..Default::default()});
    paste(&mut prj,0,&clip,p(80.,40.));
    assert_eq!(PartRef::materials(&prj.devices["-X1"].parts),PartRef::materials(&[part("PT2.5")]));
    clip.symbols[0].values.insert("function.part_number".into(),"WDU2.5".into());
    paste(&mut prj,0,&clip,p(100.,40.));
    assert_eq!(PartRef::materials(&prj.devices["-X1"].parts),PartRef::materials(&[part("PT2.5"),part("WDU2.5")]),"a selected article stays resolvable");
    clip.symbols[0].values.clear();
    prj.devices.get_mut("-X1").unwrap().parts.clear();
    paste(&mut prj,0,&clip,p(120.,40.));
    assert_eq!(PartRef::materials(&prj.devices["-X1"].parts),PartRef::materials(&[part("WDU2.5")]));
}

#[test]
fn merging_a_terminal_macro_fills_missing_modes_and_preserves_local_quantities_and_properties() {
    let mut prj=Project::default();let mut clip=Clip::new();
    clip.symbols.push(SymbolInst {id:1,sym:"term".into(),tag:"-X1".into(),label:"1".into(),..Default::default()});
    clip.devices.insert("-X1".into(),DeviceData {parts:vec![PartRef {number:"TB".into(),count:1,total:false, ..Default::default()},
        PartRef {number:"TB".into(),count:2,total:true, ..Default::default()}],values:BTreeMap::from([("device.note".into(),"Incoming".into())]),..Default::default()});
    prj.devices.insert("-X1".into(),DeviceData {parts:vec![PartRef {number:"TB".into(),count:1,total:false, ..Default::default()}],
        values:BTreeMap::from([("device.note".into(),"Local".into())]),..Default::default()});
    paste(&mut prj,0,&clip,p(80.,40.));
    assert_eq!(prj.devices["-X1"].parts.len(),2);assert_eq!(prj.devices["-X1"].parts[1].count,2);
    prj.devices.get_mut("-X1").unwrap().parts[1].count=5;
    paste(&mut prj,0,&clip,p(120.,40.));
    assert_eq!(prj.devices["-X1"].parts.len(),2);assert_eq!(prj.devices["-X1"].parts[1].count,5);
    assert_eq!(prj.device_own("-X1", "device.note").unwrap_or_default(),"Local");
}

#[test]
fn a_definition_that_differs_only_in_its_place_is_not_installed_twice() {
    let symbol = |key: &str, sort_key: &str| openecraft_core::symlib::UserSymbol { key: key.into(), sort_key: sort_key.into(), ..Default::default() };
    let mut project = Project::default();
    project.symbols.push(symbol("user:moved", "V"));
    let keys = openecraft_core::ops::merge_symbol_definitions(&mut project, &[symbol("user:moved", ""), symbol("user:moved", "k"), symbol("user:new", "k")]);
    assert_eq!(keys, ["user:moved", "user:moved", "user:new"]);
    assert_eq!(project.symbols.iter().map(|s| s.sort_key.as_str()).collect::<Vec<_>>(), ["V", ""], "the place of the project stays, a new one has none");
}

#[test]
fn portable_clip_installs_definitions_without_overwriting_local_edits() {
    let mut project = Project::default();
    let definition = openecraft_core::symlib::UserSymbol { key: "user:portable".into(), name: "Incoming".into(), ..Default::default() };
    let mut clip = Clip::new();
    clip.symbol_defs.push(definition.clone());
    clip.symbols.push(SymbolInst { id: 1, sym: definition.key.clone(), pos: p(10., 10.), ..Default::default() });
    project.symbols.push(openecraft_core::symlib::UserSymbol { name: "Locally edited".into(), ..definition });
    paste(&mut project, 0, &clip, p(40., 40.));
    assert_eq!(project.symbols.len(), 2);
    assert_eq!(project.symbols[0].name, "Locally edited");
    assert_eq!(project.pages[0].symbols[0].sym, "user:portable_import_1");
    paste(&mut project, 0, &clip, p(80., 40.));
    assert_eq!(project.symbols.len(), 2);
    let restored = Clip::from_text(&clip.to_text()).unwrap();
    assert_eq!(restored.symbol_defs, clip.symbol_defs);
    assert!(clip.symbol(&Project::default(),"user:portable").is_some());
}

#[test]
fn portable_clip_renames_device_assignments_and_keeps_existing_catalog_parts() {
    let mut project=Project::default();
    project.parts.push(Part {number:"P1".into(),description:"Local catalog".into(),..Default::default()});
    project.pages[0].symbols.push(SymbolInst {id:2,sym:"coil".into(),tag:"-K1".into(),..Default::default()});
    let mut clip=Clip::new();
    clip.symbols.push(SymbolInst {id:1,sym:"coil".into(),tag:"-K1".into(),..Default::default()});
    clip.parts.push(Part {number:"P1".into(),description:"Incoming".into(),..Default::default()});
    clip.parts.push(Part {number:"P2".into(),..Default::default()});
    clip.devices.insert("-K1".into(),DeviceData {parts:vec![PartRef {number:"P1".into(),..Default::default()},PartRef {number:"P2".into(),..Default::default()}],..Default::default()});
    paste(&mut project,0,&clip,p(80.,40.));
    assert_eq!(project.parts.len(),2);
    assert_eq!(project.parts[0].description,"Local catalog");
    assert_eq!(project.devices["-K2"].parts.len(),2);
    assert!(!project.devices.contains_key("-K1"));
}

#[test]
fn contact_numbering_and_tag_follow_coil() {
    let mut prj = Project::default();
    let mut ctx = PlaceCtx::default();
    let coil = prj.symbol("coil").unwrap();
    let s = new_symbol(&mut prj, 0, &ctx, &coil, p(40.0, 40.0), 0, false);
    assert_eq!(s.tag, "-K1");
    ctx.remember(&prj, &s);
    prj.pages[0].symbols.push(s);
    let no = prj.symbol("no").unwrap();
    let c1 = new_symbol(&mut prj, 0, &ctx, &no, p(80.0, 40.0), 0, false);
    assert_eq!(c1.tag, "-K1");
    assert_eq!(c1.pins, vec!["13", "14"]);
    prj.pages[0].symbols.push(c1);
    let nc = prj.symbol("nc").unwrap();
    let c2 = new_symbol(&mut prj, 0, &ctx, &nc, p(120.0, 40.0), 0, false);
    assert_eq!(c2.pins, vec!["21", "22"]);
    prj.pages[0].symbols.push(c2);
    // Time-delayed contacts: x7/x8 (NO) and x5/x6 (NC).
    let c3_def = prj.symbol("no_on").unwrap();
    let c3 = new_symbol(&mut prj, 0, &ctx, &c3_def, p(160.0, 40.0), 0, false);
    assert_eq!((c3.tag.as_str(), c3.pins.clone()), ("-K1", vec!["37".to_string(), "38".to_string()]));
    prj.pages[0].symbols.push(c3);
    let c4_def = prj.symbol("nc_off").unwrap();
    let c4 = new_symbol(&mut prj, 0, &ctx, &c4_def, p(200.0, 40.0), 0, false);
    assert_eq!(c4.pins, vec!["45", "46"]);
}

#[test]
fn plc_addresses_increment() {
    let mut prj = Project::default();
    let mut ctx = PlaceCtx::default();
    let di = prj.symbol("plc_in").unwrap();
    for expect in ["I0.0", "I0.1"] {
        let s = new_symbol(&mut prj, 0, &ctx, &di, p(40.0, 40.0), 0, false);
        assert_eq!(s.label, expect);
        ctx.remember(&prj, &s);
        prj.pages[0].symbols.push(s);
    }
}

#[test]
fn paste_renames_existing_devices() {
    let mut prj = Project::default();
    let ctx = PlaceCtx::default();
    let coil = prj.symbol("coil").unwrap();
    let s = new_symbol(&mut prj, 0, &ctx, &coil, p(40.0, 40.0), 0, false);
    let id = s.id;
    prj.pages[0].symbols.push(s);
    let clip = copy(&prj.pages[0], &BTreeSet::from([id]));
    let ids = paste(&mut prj, 0, &clip, p(80.0, 40.0));
    let new = prj.pages[0].symbols.iter().find(|s| ids.contains(&s.id)).unwrap();
    assert_eq!(new.tag, "-K2");
}

#[test]
fn rotate_single_symbol_keeps_origin() {
    let mut prj = Project::default();
    let ctx = PlaceCtx::default();
    let s_def = prj.symbol("no").unwrap();
    let s = new_symbol(&mut prj, 0, &ctx, &s_def, p(40.0, 40.0), 0, false);
    let id = s.id;
    prj.pages[0].symbols.push(s);
    rotate(&Symbols::default(), &mut prj.pages[0], &BTreeSet::from([id]));
    let s = &prj.pages[0].symbols[0];
    assert_eq!((s.pos, s.rot), (p(40.0, 40.0), 1));
}

/// Project with a second page in structure =A1+CAB1.
fn structured() -> Project {
    let mut prj = Project::default();
    let id = prj.new_id();
    let mut pg = Page::new(id, "2", "", PageKind::Schematic);
    pg.function = "A1".into();
    pg.location = "CAB1".into();
    prj.pages.push(pg);
    prj
}

#[test]
fn devices_get_the_page_structure() {
    let mut prj = structured();
    let ctx = PlaceCtx::default();
    let coil = prj.symbol("coil").unwrap();
    let a = new_symbol(&mut prj, 1, &ctx, &coil, p(40.0, 40.0), 0, false);
    assert_eq!(a.tag, "=A1+CAB1-K1");
    prj.pages[1].symbols.push(a);
    // Numbering is per structure.
    assert_eq!(new_symbol(&mut prj, 1, &ctx, &coil, p(80.0, 40.0), 0, false).tag, "=A1+CAB1-K2");
    assert_eq!(new_symbol(&mut prj, 0, &ctx, &coil, p(80.0, 40.0), 0, false).tag, "-K1");
    let term = prj.symbol("term").unwrap();
    assert_eq!(new_symbol(&mut prj, 1, &ctx, &term, p(80.0, 40.0), 0, false).tag, "=A1+CAB1-X1");
}

/// Without a strip placed or selected before, a terminal starts the next free strip at
/// number 1 and not one more terminal of `-X1` (#743).
#[test]
fn a_terminal_without_a_last_strip_starts_the_next_free_one() {
    let mut prj = structured();
    let term = prj.symbol("term").unwrap();
    let mut ctx = PlaceCtx::default();
    let place = |prj: &mut Project, ctx: &PlaceCtx, x: f32| {
        let s = new_symbol(prj, 0, ctx, &term, p(x, 40.0), 0, false);
        prj.pages[0].symbols.push(s.clone());
        (s.tag, s.label)
    };
    let is = |tag: &str, label: &str| (tag.to_string(), label.to_string());
    assert_eq!(place(&mut prj, &ctx, 40.0), is("-X1", "1"));
    assert_eq!(place(&mut prj, &ctx, 80.0), is("-X2", "1"));
    // The strip used last, or given to the command, goes on counting.
    ctx.last_strip = Some("-X1".into());
    assert_eq!(place(&mut prj, &ctx, 120.0), is("-X1", "2"));
    // A strip defined without placed terminals is taken.
    prj.strips.entry("-X3".into()).or_default();
    ctx.last_strip = None;
    assert_eq!(place(&mut prj, &ctx, 160.0), is("-X4", "1"));
    // The project's format for the letter names the strip by its place.
    prj.device_tags.by_format = true;
    prj.device_tags.letters.insert("X".into(), "{letter}{page:2}.{column}".into());
    let expected = prj.preview_device_tag(Some((0, p(200.0, 40.0))), "", "X", &BTreeSet::new());
    assert!(expected.starts_with("-X0") && expected.contains('.'), "{expected}");
    assert_eq!(place(&mut prj, &ctx, 200.0), is(&expected, "1"));
}

/// A page with a terminal of a strip on each side of (80, 80): `-X1` left, `-X2` right, `-X3`
/// above and `-X4` below (F08.10, #1064).
fn strips_around() -> Project {
    let mut prj = Project::default();
    for (tag, x, y) in [("-X1", 40.0, 80.0), ("-X2", 120.0, 80.0), ("-X3", 80.0, 40.0), ("-X4", 80.0, 120.0)] {
        let id = prj.new_id();
        prj.pages[0].symbols.push(SymbolInst { id, sym: "term".into(), tag: tag.into(), label: "1".into(), pos: p(x, y), ..Default::default() });
    }
    prj
}

#[test]
fn a_terminal_adopts_the_strip_in_the_search_direction() {
    let mut prj = strips_around();
    let term = prj.symbol("term").unwrap();
    // The strip placed last no longer counts once a direction is set.
    let ctx = PlaceCtx { last_strip: Some("-X9".into()), ..Default::default() };
    for (direction, strip) in [("left", "-X1"), ("Right", "-X2"), ("up", "-X3"), ("down", "-X4")] {
        openecraft_core::settings::set(&mut prj, openecraft_core::settings::SEARCH_DIRECTION, direction).unwrap();
        let s = new_symbol(&mut prj, 0, &ctx, &term, p(80.0, 80.0), 0, false);
        assert_eq!((s.tag.as_str(), s.label.as_str()), (strip, "2"), "{direction}");
        assert_eq!(preview_tag(&prj, 0, &term, p(80.0, 80.0)).as_deref(), Some(strip), "{direction}");
    }
    // Nothing that way: a new strip, and the preview says so.
    let s = new_symbol(&mut prj, 0, &ctx, &term, p(200.0, 200.0), 0, false);
    assert!(!["-X1", "-X2", "-X3", "-X4", "-X9"].contains(&s.tag.as_str()) && s.label == "1", "{}", s.tag);
    assert_eq!(preview_tag(&prj, 0, &term, p(200.0, 200.0)).as_deref(), Some("-X?"));
    // A strip given to the insert or the command wins over the direction.
    let given = PlaceCtx { last_strip: Some("-X9".into()), tag_given: true, ..Default::default() };
    assert_eq!(new_symbol(&mut prj, 0, &given, &term, p(80.0, 80.0), 0, false).tag, "-X9");
}

#[test]
fn the_search_direction_of_the_page_wins_over_the_project() {
    let mut prj = strips_around();
    let term = prj.symbol("term").unwrap();
    openecraft_core::settings::set(&mut prj, openecraft_core::settings::SEARCH_DIRECTION, "Left").unwrap();
    prj.pages[0].values.insert(PAGE_SEARCH_DIRECTION.into(), "Up".into());
    assert_eq!(new_symbol(&mut prj, 0, &PlaceCtx::default(), &term, p(80.0, 80.0), 0, false).tag, "-X3");
    // "As project": no value of its own.
    prj.pages[0].values.remove(PAGE_SEARCH_DIRECTION);
    assert_eq!(new_symbol(&mut prj, 0, &PlaceCtx::default(), &term, p(80.0, 80.0), 0, false).tag, "-X1");
}

#[test]
fn without_a_search_direction_a_terminal_joins_the_strip_placed_last() {
    let mut prj = strips_around();
    let term = prj.symbol("term").unwrap();
    assert_eq!(search_direction(&prj, 0), None);
    let ctx = PlaceCtx { last_strip: Some("-X2".into()), ..Default::default() };
    assert_eq!(new_symbol(&mut prj, 0, &ctx, &term, p(10.0, 10.0), 0, false).tag, "-X2");
    assert_eq!(preview_tag(&prj, 0, &term, p(80.0, 80.0)), None);
}

#[test]
fn a_contact_adopts_the_device_in_the_search_direction() {
    let mut prj = Project::default();
    let (coil, no) = (prj.symbol("coil").unwrap(), prj.symbol("no").unwrap());
    let id = prj.new_id();
    prj.pages[0].symbols.push(SymbolInst { id, sym: "coil".into(), tag: "-K7".into(), pos: p(40.0, 80.0), ..Default::default() });
    let ctx = PlaceCtx { last_main: HashMap::from([(coil.letter.to_string(), "-K1".to_string())]), ..Default::default() };
    prj.pages[0].values.insert(PAGE_SEARCH_DIRECTION.into(), "Left".into());
    assert_eq!(new_symbol(&mut prj, 0, &ctx, &no, p(100.0, 80.0), 0, false).tag, "-K7");
    // A main function keeps a tag of its own.
    assert_ne!(new_symbol(&mut prj, 0, &ctx, &coil, p(100.0, 80.0), 0, false).tag, "-K7");
}

#[test]
fn a_connection_point_in_a_device_box_previews_the_device_of_the_box() {
    let mut prj = Project::default();
    let b = openecraft_core::device_boxes::add_box(&mut prj, 0, p(40.0, 40.0), p(80.0, 64.0), "", "").unwrap();
    let tag = prj.pages[0].symbols.iter().find(|s| s.id == b).unwrap().tag.clone();
    assert!(!tag.is_empty());
    // Nothing lies to the right: without the box the point would start a new device.
    prj.pages[0].values.insert(PAGE_SEARCH_DIRECTION.into(), "Right".into());
    let point = prj.symbol(openecraft_core::symbols::DEVICE_POINT).unwrap();
    assert_eq!(new_symbol(&mut prj, 0, &PlaceCtx::default(), &point, p(48.0, 40.0), 0, false).tag, tag);
    assert_eq!(preview_tag(&prj, 0, &point, p(48.0, 40.0)), Some(tag));
}

#[test]
fn paste_moves_devices_into_the_target_structure() {
    let mut prj = structured();
    let ctx = PlaceCtx::default();
    let s_def = prj.symbol("coil").unwrap();
    let s = new_symbol(&mut prj, 0, &ctx, &s_def, p(40.0, 40.0), 0, false);
    let id = s.id;
    prj.pages[0].symbols.push(s);
    let clip = copy(&prj.pages[0], &BTreeSet::from([id]));
    let ids = paste(&mut prj, 1, &clip, p(80.0, 40.0));
    let new = prj.pages[1].symbols.iter().find(|s| ids.contains(&s.id)).unwrap();
    assert_eq!(new.tag, "=A1+CAB1-K1");
}

#[test]
fn page_structure_change_renames_its_devices() {
    let mut prj = structured();
    let ctx = PlaceCtx::default();
    let s_def = prj.symbol("coil").unwrap();
    let s = new_symbol(&mut prj, 1, &ctx, &s_def, p(40.0, 40.0), 0, false);
    prj.pages[1].symbols.push(s);
    // A contact of the coil on the other page follows the device.
    let contact_def = prj.symbol("no").unwrap();
    let mut contact = new_symbol(&mut prj, 0, &ctx, &contact_def, p(80.0, 40.0), 0, false);
    contact.tag = "=A1+CAB1-K1".into();
    prj.pages[0].symbols.push(contact);
    prj.devices.insert("=A1+CAB1-K1".into(), DeviceData { description: "pump".into(), ..Default::default() });
    let dt = openecraft_core::structure::Dt::parse_structure;
    set_page_structure(&mut prj, 1, &dt("=A2+CAB1"), true);
    assert_eq!((prj.pages[1].function.as_str(), prj.pages[1].location.as_str()), ("A2", "CAB1"));
    assert_eq!(prj.all_tags(), vec!["=A2+CAB1-K1".to_string()]);
    assert_eq!(prj.devices["=A2+CAB1-K1"].description, "pump");
    // Without moving, the tags stay.
    set_page_structure(&mut prj, 1, &dt("=A3"), false);
    assert_eq!(prj.all_tags(), vec!["=A2+CAB1-K1".to_string()]);
    // Installation site and product move along as well.
    set_page_structure(&mut prj, 1, &dt("=A2++HALL1+CAB1-U1"), false);
    let s_def = prj.symbol("coil").unwrap();
    let mut s = new_symbol(&mut prj, 1, &ctx, &s_def, p(40.0, 80.0), 0, false);
    s.tag = "=A2++HALL1+CAB1-U1-K2".into();
    prj.pages[1].symbols.push(s);
    set_page_structure(&mut prj, 1, &dt("=A2++HALL2+CAB1-U3"), true);
    assert!(prj.all_tags().contains(&"=A2++HALL2+CAB1-U3-K2".to_string()), "{:?}", prj.all_tags());
}

#[test]
fn wires_get_free_cores_in_order() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.cables.push(Cable { id, tag: "-W1".into(), cores: "BN BK GY GNYE".into(), ..Default::default() });
    for (id, x) in [(10, 60.0), (11, 40.0), (12, 50.0)] {
        prj.pages[0].wires.push(Wire { id, a: p(x, 10.0), b: p(x, 30.0), ..Default::default() });
    }
    // BK is already used by another wire.
    prj.pages[0].wires.push(Wire { id: 13, a: p(0.0, 0.0), b: p(0.0, 9.0), cable: "-W1".into(), core: "BK".into(), ..Default::default() });
    assert_eq!(assign_cores(&mut prj, 0, &BTreeSet::from([10, 11, 12]), "-W1"), 3);
    let core = |id: u64| prj.pages[0].wires.iter().find(|w| w.id == id).unwrap().core.clone();
    assert_eq!((core(11), core(12), core(10)), ("BN".into(), "GY".into(), "GNYE".into()));
    // No free core left, unknown cable.
    prj.pages[0].wires.push(Wire { id: 14, a: p(70.0, 10.0), b: p(70.0, 30.0), ..Default::default() });
    assert_eq!(assign_cores(&mut prj, 0, &BTreeSet::from([14]), "-W1"), 0);
    assert_eq!(assign_cores(&mut prj, 0, &BTreeSet::from([14]), "-W9"), 0);
}

#[test]
#[allow(deprecated)]
fn paste_drops_numbers_and_cores() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 5, a: p(0.0, 0.0), b: p(0.0, 20.0), number: "7".into(), cable: "-W1".into(), core: "BN".into(), ..Default::default() });
    prj.next_id = 6;
    let clip = copy(&prj.pages[0], &BTreeSet::from([5]));
    let ids = paste(&mut prj, 0, &clip, p(40.0, 0.0));
    let w = prj.pages[0].wires.iter().find(|w| ids.contains(&w.id)).unwrap();
    assert!(w.number.is_empty() && w.cable.is_empty() && w.core.is_empty());
}

#[test]
fn rename_device_updates_the_panel_layout() {
    let mut prj = openecraft_core::sample::demo_project();
    rename_device(&mut prj, "-K1", "-K10");
    assert!(prj.layout.find_device("-K10").is_some());
    assert!(prj.layout.find_device("-K1").is_none());
}

#[test]
fn add_page_numbers_after_the_highest_page() {
    let mut prj = Project::default();
    prj.pages[0].name = "7".into();
    let at = add_page(&mut prj, PageKind::Report(ReportKind::DeviceList.into()), 0);
    assert_eq!(at, 0);
    assert_eq!(prj.pages[0].name, "8");
    assert_eq!(prj.pages[0].kind, PageKind::Report(ReportKind::DeviceList.into()));
    assert_eq!(add_page(&mut prj, PageKind::Schematic, 99), 2);
}

#[test]
fn released_and_last_pages_are_not_deleted() {
    let mut prj = Project::default();
    assert!(delete_page(&mut prj, 0).is_err(), "last page");
    add_page(&mut prj, PageKind::Schematic, 1);
    prj.pages[1].locked = true;
    assert_eq!(delete_page(&mut prj, 1).unwrap_err(), "Released pages cannot be deleted");
    assert_eq!(delete_page(&mut prj, 0).unwrap().name, "1");
    assert_eq!(prj.pages.len(), 1);
}

#[test]
fn cables_keep_their_wires_consistent() {
    let mut prj = Project::default();
    let tag = add_cable(&mut prj, "");
    assert_eq!(tag, "-W1");
    assert_eq!(add_cable(&mut prj, ""), "-W2");
    prj.pages[0].wires.push(Wire { id: 50, a: p(0.0, 0.0), b: p(0.0, 8.0), cable: "-W1".into(), core: "BN".into(), ..Default::default() });
    prj.cables[0].tag = "-W10".into();
    rename_cable(&mut prj, "-W1", "-W10");
    assert_eq!(prj.pages[0].wires[0].cable, "-W10");
    assert_eq!(remove_cable(&mut prj, 0).tag, "-W10");
    let w = &prj.pages[0].wires[0];
    assert!(w.cable.is_empty() && w.core.is_empty());
    assert_eq!(prj.cables.len(), 1);

    let mut part = openecraft_core::parts::Part { number: "GEN.CABLE".into(), type_number: "H05VV-F".into(), ..Default::default() };
    part.tech_data = "Cores: BK BU GNYE
Cross-section: 0.75 mm²".into();
    apply_cable_part(&mut prj.cables[0], &part);
    let c = &prj.cables[0];
    assert_eq!((c.part.as_str(), c.cable_type.as_str()), ("GEN.CABLE", "H05VV-F"));
    assert_eq!((c.cores.as_str(), c.cross_section.as_str()), ("BK BU GNYE", "0.75 mm²"));
}

#[test]
fn cable_part_selection_uses_declared_diameter_and_clears_stale_geometry() {
    let mut cable=Cable {diameter:12.5,..Default::default()};
    let mut part=openecraft_core::parts::Part {number:"C".into(),tech_data:"Outer diameter: 6,3 mm".into(),..Default::default()};
    apply_cable_part(&mut cable,&part);
    assert_eq!(cable.diameter,6.3);
    for data in ["", "Outer diameter: unknown", "Outer diameter: -6", "Outer diameter: NaN", "Outer diameter: inf"] {
        cable.diameter=9.;part.tech_data=data.into();apply_cable_part(&mut cable,&part);
        assert_eq!(cable.diameter,0.,"missing or invalid dimensions use the routing estimate");
    }
}

#[test]
fn pages_move_to_another_position() {
    let mut prj = openecraft_core::sample::demo_project();
    let names: Vec<String> = prj.pages.iter().map(|p| p.name.clone()).collect();
    assert_eq!(move_page(&mut prj, 0, 2), 2);
    assert_eq!(prj.pages[2].name, names[0]);
    assert_eq!(prj.pages[0].name, names[1]);
    assert_eq!(move_page(&mut prj, 2, 0), 0);
    assert_eq!(prj.pages.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), names);
    assert_eq!(move_page(&mut prj, 99, 0), 99, "out of range: unchanged");
}

#[test]
fn rotating_a_selection_turns_its_texts() {
    let mut prj = openecraft_core::model::Project::default();
    let id = prj.new_id();
    prj.pages[0].texts.push(openecraft_core::model::TextItem { id, pos: openecraft_core::geom::p(100.0, 100.0), text: "T".into(), ..Default::default() });
    let symbols = prj.symbol_table();
    let sel: std::collections::BTreeSet<u64> = [id].into_iter().collect();
    rotate(&symbols, &mut prj.pages[0], &sel);
    assert_eq!(prj.pages[0].texts[0].angle, 270.0, "clockwise like the symbols");
    rotate(&symbols, &mut prj.pages[0], &sel);
    rotate(&symbols, &mut prj.pages[0], &sel);
    rotate(&symbols, &mut prj.pages[0], &sel);
    assert_eq!(prj.pages[0].texts[0].angle, 0.0);
}

#[test]
fn sub_pages_follow_their_page() {
    let mut prj = openecraft_core::sample::demo_project();
    let three = prj.pages.iter().position(|p| p.name == "3").unwrap();
    prj.pages[three].function = "A2".into();
    let a = add_subpage(&mut prj, three);
    assert_eq!((a, prj.pages[a].name.as_str()), (three + 1, "3.1"));
    assert_eq!(prj.pages[a].function, "A2", "in the structure of its page");
    let b = add_subpage(&mut prj, three);
    assert_eq!((b, prj.pages[b].name.as_str()), (three + 2, "3.2"));
    let c = add_subpage(&mut prj, a);
    assert_eq!(prj.pages[c].name, "3.3", "a sub-page of a sub-page belongs to the main page");
}

#[test]
fn new_pages_join_the_section_of_the_page_before() {
    let mut prj = Project::default();
    let a = sections::add(&mut prj, 0, "");
    let at = add_page(&mut prj, PageKind::Schematic, 1);
    sections::move_page(&mut prj, at, a).unwrap();
    assert_eq!(prj.pages[1].name, "1.2");
    let at = add_page(&mut prj, PageKind::Schematic, 2);
    assert_eq!((prj.pages[at].section, prj.pages[at].name.as_str()), (a, "1.3"));
    let at = add_subpage(&mut prj, 1);
    assert_eq!((at, prj.pages[at].name.as_str()), (2, "1.2.a"), "lettered once there are sections");
    let at = add_subpage(&mut prj, 2);
    assert_eq!(prj.pages[at].name, "1.2.b");
    let at = add_page(&mut prj, PageKind::Schematic, 0);
    assert_eq!((prj.pages[at].section, prj.pages[at].name.as_str()), (0, "2"));
    assert_eq!(next_page_name(&prj, prj.pages.len()), "1.4");
    assert_eq!(letters(27), "ab");
    assert_eq!(move_page(&mut prj, 2, 1), 2, "pages move within their section only");
    assert_eq!(move_page(&mut prj, 1, 0), 0);
    let b = sections::add(&mut prj, a, "");
    let at = add_page_in(&mut prj, PageKind::Schematic, b);
    assert_eq!((at, prj.pages[at].name.as_str()), (prj.pages.len() - 1, "1.1.1"));
    let at = add_page_in(&mut prj, PageKind::Schematic, a);
    assert_eq!((at, prj.pages[at].name.as_str()), (6, "1.4"));
}

#[test]
fn devices_on_released_pages_are_not_renamed() {
    let mut prj = openecraft_core::sample::demo_project();
    assert_eq!(rename_problem(&prj, "-K1", "-K1"), None);
    assert_eq!(rename_problem(&prj, "-K1", "-K9"), None);
    assert!(rename_problem(&prj, "-K1", "-S1").unwrap().contains("already exists"));
    let page = prj.pages.iter().position(|pg| pg.symbols.iter().any(|s| s.tag == "-K1")).unwrap();
    prj.pages[page].locked = true;
    assert!(rename_problem(&prj, "-K1", "-K9").unwrap().contains("released"));
}

#[test]
fn paste_lands_where_its_offset_says() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 5, a: p(0.0, 0.0), b: p(0.0, 20.0), ..Default::default() });
    prj.next_id = 6;
    let clip = copy(&prj.pages[0], &BTreeSet::from([5]));
    // A point off the connection point grid (1 mm grid): the offset keeps the 4 mm grid.
    let at = p(41.0, 9.0);
    let d = paste_offset(&clip, at);
    assert_eq!(d, p(40.0, 8.0));
    let ids = paste(&mut prj, 0, &clip, at);
    let w = prj.pages[0].wires.iter().find(|w| ids.contains(&w.id)).unwrap();
    assert_eq!((w.a, w.b), (p(0.0, 0.0) + d, p(0.0, 20.0) + d));
}

#[test]
fn pasted_devices_keep_the_letters_of_their_tag() {
    let mut prj = Project::default();
    let ctx = PlaceCtx::default();
    let coil = prj.symbol("coil").unwrap();
    let mut s = new_symbol(&mut prj, 0, &ctx, &coil, p(40.0, 40.0), 0, false);
    s.tag = "-Q1".into();
    let id = s.id;
    prj.pages[0].symbols.push(s);
    let clip = copy(&prj.pages[0], &BTreeSet::from([id]));
    let ids = paste(&mut prj, 0, &clip, p(80.0, 40.0));
    let new = prj.pages[0].symbols.iter().find(|s| ids.contains(&s.id)).unwrap();
    assert_eq!(new.tag, "-Q2");
}

#[test]
fn the_wires_of_one_connection_share_a_core() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.cables.push(Cable { id, tag: "-W1".into(), cores: "BN BK GY".into(), ..Default::default() });
    // An L of two wires, a T of three (one ends on another) and a single wire.
    let wires = [(10, (40.0, 10.0), (40.0, 30.0)), (11, (40.0, 30.0), (60.0, 30.0)), (12, (80.0, 10.0), (80.0, 50.0)), (13, (80.0, 30.0), (100.0, 30.0)), (14, (120.0, 10.0), (120.0, 30.0))];
    for (id, a, b) in wires {
        prj.pages[0].wires.push(Wire { id, a: p(a.0, a.1), b: p(b.0, b.1), ..Default::default() });
    }
    assert_eq!(assign_cores(&mut prj, 0, &BTreeSet::from([10, 11, 12, 13, 14]), "-W1"), 5);
    let core = |prj: &Project, id: u64| prj.pages[0].wires.iter().find(|w| w.id == id).unwrap().core.clone();
    let cores: Vec<String> = [10, 11, 12, 13, 14].iter().map(|&i| core(&prj, i)).collect();
    assert_eq!(cores, ["BN", "BN", "BK", "BK", "GY"]);
    // A new segment of a connection takes the core the connection has.
    prj.pages[0].wires.push(Wire { id: 15, a: p(60.0, 30.0), b: p(60.0, 50.0), ..Default::default() });
    assert_eq!(assign_cores(&mut prj, 0, &BTreeSet::from([15]), "-W1"), 1);
    assert_eq!(core(&prj, 15), "BN");
}

#[test]
fn renaming_reaches_lists_of_tags_and_inactive_options() {
    let mut prj = openecraft_core::sample::demo_project();
    let (pi, tag) = prj.pages.iter().enumerate().find_map(|(i, p)| p.symbols.iter().find(|s| s.tag.starts_with("-K")).map(|s| (i, s.tag.clone()))).unwrap();
    prj.pct_loops.push(openecraft_core::model::process::PctLoop { devices: vec![tag.as_str().into()], ..Default::default() });
    let subsystem = openecraft_core::model::safety::Subsystem { devices: vec![tag.as_str().into()], channel2: vec![tag.as_str().into()], ..Default::default() };
    prj.electrical.safety.push(openecraft_core::model::safety::SafetyFunction { subsystems: vec![subsystem], ..Default::default() });
    prj.review.requests.push(openecraft_core::model::review::ChangeRequest { id: 1, rev: 1, devices: vec![tag.as_str().into()], ..Default::default() });
    let sym = prj.pages[pi].symbols.iter().find(|s| s.tag == tag).unwrap().id;
    openecraft_core::options::define(&mut prj, "Opt", "", "").unwrap();
    openecraft_core::options::assign(&mut prj, "Opt", &[sym]).unwrap();
    openecraft_core::options::set_active(&mut prj, "Opt", false).unwrap();
    rename_device(&mut prj, &tag, "-K99");
    assert_eq!(prj.pct_loops[0].devices, ["-K99"]);
    let s = &prj.electrical.safety[0].subsystems[0];
    assert_eq!((s.devices.as_slice(), s.channel2.as_slice()), (&["-K99".into()][..], &["-K99".into()][..]));
    assert_eq!((prj.review.requests[0].devices.as_slice(), prj.review.requests[0].rev), (&["-K99".into()][..], 2));
    openecraft_core::options::set_active(&mut prj, "Opt", true).unwrap();
    assert_eq!(prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.id == sym).map(|s| s.tag.as_str()), Some("-K99"));
}

/// Regression (plan 2.20 PR 4): a number set by hand stays with the connection when the wire
/// that holds its point goes, and that point is no item to select.
#[test]
fn a_fixed_number_stays_when_its_wire_is_deleted() {
    let mut prj = Project::default();
    let j = p(20.0, 0.0);
    prj.pages[0].wires = vec![Wire { id: 1, a: p(0.0, 0.0), b: j, ..Default::default() }, Wire { id: 2, a: j, b: p(40.0, 0.0), ..Default::default() }, Wire { id: 3, a: j, b: p(20.0, 20.0), ..Default::default() }];
    prj.fix_next_id();
    openecraft_core::conndef::set_number(&mut prj, &[(0, 3)], "5", true);
    openecraft_core::conndef::set_number(&mut prj, &[(0, 2)], "6", false);
    let on_line = |c: &openecraft_core::model::ConnDef, wires: &[Wire]| wires.iter().any(|w| w.id == c.line && c.lies_on(w));
    let page = &mut prj.pages[0];
    assert!(page.conn_defs.iter().all(|c| !all_ids(page).contains(&c.id)), "hidden points are not selected");
    delete(page, &BTreeSet::from([3]));
    let points: Vec<(u64, &str, bool)> = page.conn_defs.iter().map(|c| (c.line, c.number.as_str(), on_line(c, &page.wires))).collect();
    assert_eq!(points, [(1, "5", true), (2, "6", true)], "onto a wire at its end that holds none");
    // Automatic numbers come back with the next numbering.
    delete(page, &BTreeSet::from([2]));
    assert_eq!(page.conn_defs.iter().map(|c| c.number.as_str()).collect::<Vec<_>>(), ["5"]);
    // A wire of no length that goes in the cleanup.
    page.wires.push(Wire { id: 4, a: p(0.0, 0.0), b: p(0.0, 0.0), ..Default::default() });
    page.conn_defs[0].line = 4;
    page.wires.retain(|w| w.id != 1);
    page.wires.push(Wire { id: 5, a: p(0.0, 0.0), b: p(0.0, 30.0), ..Default::default() });
    cleanup_wires(page);
    assert_eq!((page.conn_defs[0].line, on_line(&page.conn_defs[0], &page.wires)), (5, true));
}

#[test]
fn cleanup_merges_numbered_duplicates_and_keeps_their_points() {
    let mut prj=Project::default();
    let wire=Wire {id:1,a:p(0.,0.),b:p(40.,0.),..Default::default()};
    prj.pages[0].wires=vec![wire.clone(),Wire {id:2,..wire.clone()},Wire {id:3,..wire}];
    prj.fix_next_id();
    openecraft_core::conndef::set_number(&mut prj, &[(0, 3)], "3", true);
    cleanup_wires(&mut prj.pages[0]);
    assert_eq!(prj.pages[0].wires.iter().map(|w|w.id).collect::<Vec<_>>(),[1], "a number is no property of the wire");
    assert_eq!(prj.pages[0].conn_defs.iter().map(|c|(c.line,c.number.as_str())).collect::<Vec<_>>(),[(1,"3")]);
}

#[test]
fn renamed_cable_cores_keep_their_wires() {
    let mut prj = Project::default();
    prj.cables.push(Cable { id: 1, tag: "-W1".into(), cores: "1 2 3 4".into(), ..Default::default() });
    for (id, core) in [(1, "1"), (2, "2"), (3, "3"), (4, "4"), (5, "2")] {
        prj.pages[0].wires.push(Wire { id, cable: "-W1".into(), core: core.into(), ..Default::default() });
    }
    prj.pages[0].wires.push(Wire { id: 6, cable: "-W2".into(), core: "1".into(), ..Default::default() });
    let old = prj.cables[0].core_list();
    prj.cables[0].cores = "BN BK GY GNYE".into();
    assert_eq!(remap_cable_cores(&mut prj, "-W1", &old), 5);
    let cores: Vec<&str> = prj.pages[0].wires.iter().map(|w| w.core.as_str()).collect();
    assert_eq!(cores, ["BN", "BK", "GY", "GNYE", "BK", "1"], "wires of one core share the new one, other cables stay");
    // Cores the cable still has keep their wires, the others take the free ones in order.
    let old = prj.cables[0].core_list();
    prj.cables[0].cores = "1 2 3 GNYE".into();
    assert_eq!(remap_cable_cores(&mut prj, "-W1", &old), 4);
    let cores: Vec<&str> = prj.pages[0].wires.iter().take(5).map(|w| w.core.as_str()).collect();
    assert_eq!(cores, ["1", "2", "3", "GNYE", "2"]);
    // Fewer cores: a core without a free one keeps its name for the check to report.
    let old = prj.cables[0].core_list();
    prj.cables[0].cores = "BN BU".into();
    remap_cable_cores(&mut prj, "-W1", &old);
    let cores: Vec<&str> = prj.pages[0].wires.iter().take(4).map(|w| w.core.as_str()).collect();
    assert_eq!(cores, ["BN", "BU", "3", "GNYE"]);
    assert_eq!(remap_cable_cores(&mut prj, "-W9", &old), 0);
}

#[test]
fn a_new_cable_needs_a_free_valid_tag() {
    let mut prj = Project::default();
    prj.cables.push(Cable { id: 1, tag: "-W1".into(), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 2, sym: "coil".into(), tag: "-K1".into(), ..Default::default() });
    assert!(new_cable_problem(&prj, "-W2").is_none());
    assert!(new_cable_problem(&prj, "-W1").unwrap().contains("already exists"));
    assert!(new_cable_problem(&prj, "-K1").unwrap().contains("already exists"));
    assert!(new_cable_problem(&prj, "W 2").is_some());
}

#[test]
fn sheet_wire_bounds_and_rotation_follow_bend() {
    let mut prj = Project::default();
    let pg = &mut prj.pages[0];
    pg.wires.push(Wire {id: 1, a: p(0.,0.), b: p(40.,0.), bend: Some([p(0.,16.), p(0.,16.)]), ..Default::default()});
    let symbols = Symbols::default();
    assert!((item_bounds(&symbols, pg, 1).unwrap().max.y - 12.).abs() < 0.01);
    let direction = pg.wires[0].point_at(0.5) - pg.wires[0].a;
    rotate(&symbols, pg, &BTreeSet::from([1]));
    let w = &pg.wires[0];
    assert!((w.point_at(0.5) - w.a).dist(direction.transform(1, false)) < 0.01);
}

#[test]
fn the_blank_start_page_of_a_new_project_is_found() {
    let mut prj = openecraft_core::project_templates::builtin("Empty (IEC 60204-1)").unwrap();
    assert_eq!(blank_page(&prj), Some(0));
    assert_eq!(blank_page(&openecraft_core::project_templates::builtin("Machine").unwrap()), None, "no schematic page first");
    let id = prj.new_id();
    prj.pages[0].texts.push(TextItem { id, text: "Note".into(), ..Default::default() });
    assert_eq!(blank_page(&prj), None, "a page with content");
    prj.pages[0].texts.clear();
    add_page(&mut prj, PageKind::Schematic, 1);
    assert_eq!(blank_page(&prj), None, "a project of several pages");
}

#[test]
fn an_installation_plan_of_a_missing_level_is_described_without_a_trailing_blank() {
    let mut prj = Project::default();
    let i = add_page(&mut prj, PageKind::InstallationPlan(999), 0);
    assert_eq!(prj.pages[i].description, tr("Installation plan"));
}

#[test]
fn the_levels_of_a_copied_block_keep_one_number() {
    let mut prj = Project::default();
    let mut clip = Clip::new();
    for (id, level) in [(1, None), (2, Some(2)), (3, Some(3))] {
        clip.symbols.push(SymbolInst { id, sym: "term".into(), tag: "-X1".into(), label: "1".into(), level, ..Default::default() });
    }
    paste(&mut prj, 0, &clip, p(20., 20.));
    paste(&mut prj, 0, &clip, p(80., 20.));
    let keys: Vec<String> = prj.pages[0].symbols.iter().map(|s| s.terminal_key()).collect();
    assert_eq!(keys, ["1", "1@2", "1@3", "2", "2@2", "2@3"]);
}

#[test]
fn two_copied_terminals_on_one_level_keep_their_own_numbers() {
    let mut prj = Project::default();
    let mut clip = Clip::new();
    for id in [1, 2] {
        clip.symbols.push(SymbolInst { id, sym: "term".into(), tag: "-X1".into(), label: "1".into(), ..Default::default() });
    }
    paste(&mut prj, 0, &clip, p(20., 20.));
    let keys: Vec<String> = prj.pages[0].symbols.iter().map(|s| s.terminal_key()).collect();
    assert_eq!(keys, ["1", "2"]);
}

/// Copies everything on the first page with the project data it uses.
fn copy_all(prj: &Project) -> Clip {
    let ids: BTreeSet<u64> = prj.pages[0].symbols.iter().map(|s| s.id).collect();
    let mut clip = copy(&prj.pages[0], &ids);
    clip.include_project_data(prj);
    clip
}

fn place(prj: &mut Project, id: u64, sym: &str, tag: &str, label: &str, level: Option<u8>) {
    let pos = p(20. * id as f32, 20.);
    prj.pages[0].symbols.push(SymbolInst { id, sym: sym.into(), pos, tag: tag.into(), label: label.into(), level, ..Default::default() });
}

fn labels_of(prj: &Project, tag: &str) -> Vec<String> {
    prj.pages[0].symbols.iter().filter(|s| s.tag == tag).map(|s| s.terminal_key()).collect()
}

/// The keys of the terminals of a strip in strip order.
fn strip_order(prj: &Project, tag: &str) -> Vec<String> {
    openecraft_core::strips::terminals(prj, tag).into_iter().map(|t| t.key).collect()
}

/// The designations of the pins of a plug in plug order.
fn plug_order(prj: &Project, tag: &str) -> Vec<String> {
    openecraft_core::plugs::pins(prj, tag).into_iter().map(|p| p.label).collect()
}

#[test]
fn a_pasted_strip_keeps_the_order_jumpers_and_spares_of_its_terminals() {
    let mut src = Project::default();
    for (id, label, level) in [(1, "1", None), (2, "2", None), (3, "3", Some(2))] {
        place(&mut src, id, "term", "-X1", label, level);
    }
    src.strips.insert("-X1".into(), StripData { spares: 1, ..Default::default() });
    openecraft_core::strips::set_order(&mut src, "-X1", &["3", "1", "2", "9"].map(String::from));
    for t in ["1", "2"] {
        openecraft_core::strips::set_jumper(&mut src, "-X1", t, 1);
    }
    openecraft_core::strips::set_jumper_kind(&mut src, "-X1", 1, JumperKind::Saddle).unwrap();
    let clip = copy_all(&src);
    assert_eq!(clip.strips["-X1"].links, [JumperLink::new(1, 2, JumperKind::Saddle)]);
    let clip = Clip::from_text(&clip.to_text()).unwrap();
    let numbers = |prj: &Project| openecraft_core::strips::jumper_numbers(prj, "-X1").into_iter().collect::<Vec<_>>();
    let kinds = |prj: &Project| openecraft_core::strips::strip_jumpers(prj, "-X1").into_iter().map(|j| j.kind).collect::<Vec<_>>();

    let mut prj = Project::default();
    paste(&mut prj, 0, &clip, p(20., 40.));
    assert_eq!(labels_of(&prj, "-X1"), ["1", "2", "3@2"]);
    assert_eq!(strip_order(&prj, "-X1"), ["3@2", "1", "2"]);
    assert_eq!(numbers(&prj), [("1".to_string(), 1), ("2".to_string(), 1)]);
    assert_eq!(kinds(&prj), [JumperKind::Saddle]);
    // A second insert continues the strip: next numbers, the same order after the
    // terminals there, its jumper on the new terminals, no further spare terminal.
    paste(&mut prj, 0, &clip, p(20., 80.));
    assert_eq!(labels_of(&prj, "-X1"), ["1", "2", "3@2", "4", "5", "6@2"]);
    assert_eq!(strip_order(&prj, "-X1"), ["3@2", "1", "2", "6@2", "4", "5"]);
    let strip = &prj.strips["-X1"];
    assert_eq!(numbers(&prj), [("1", 1), ("2", 1), ("4", 2), ("5", 2)].map(|(k, n)| (k.to_string(), n)));
    assert_eq!(kinds(&prj), [JumperKind::Saddle, JumperKind::Saddle]);
    assert_eq!(strip.spares, 1);
}

#[test]
fn a_pasted_strip_without_a_stored_order_keeps_the_terminals_before_it_first() {
    let mut src = Project::default();
    place(&mut src, 1, "term", "-X1", "1", None);
    place(&mut src, 2, "term", "-X1", "2", None);
    openecraft_core::strips::set_order(&mut src, "-X1", &["2", "1"].map(String::from));
    // Ids the paste does not hand out again.
    let mut prj = Project { next_id: 100, ..Default::default() };
    for id in 1..=3 {
        place(&mut prj, id, "term", "-X1", &id.to_string(), None);
    }
    paste(&mut prj, 0, &copy_all(&src), p(20., 80.));
    assert_eq!(strip_order(&prj, "-X1"), ["1", "2", "3", "5", "4"]);
    assert_eq!(prj.strips.get("-X1").map_or(0, |s| s.spares), 0);
}

#[test]
fn a_pasted_plc_point_brings_its_card_or_takes_a_free_address_on_it() {
    let mut src = Project::default();
    place(&mut src, 1, "plc_in", "-A1", "I4.0", None);
    place(&mut src, 2, "plc_in", "-A1", "I4.1", None);
    let card = PlcCard { start_byte: 4, rack_number: "0".into(), slot: "1".into(), station: 5, ..Default::default() };
    src.plc_cards.insert("-A1".into(), card.clone());
    src.plc.stations.push(openecraft_core::model::plc_hw::Station { id: 5, name: "ST1".into(), tag: "-A0".into(), ..Default::default() });
    src.plc.stations.push(openecraft_core::model::plc_hw::Station { id: 6, name: "ST2".into(), ..Default::default() });
    src.settle_racks();
    let clip = copy_all(&src);
    assert_eq!(clip.plc_stations.len(), 1);

    let mut prj = Project::default();
    paste(&mut prj, 0, &clip, p(20., 40.));
    // The IDs are each project's own: compared by name.
    assert_eq!(prj.plc.card_named(&prj.plc_cards["-A1"]), src.plc.card_named(&card));
    assert_eq!(prj.plc.by_name().stations, clip.plc_stations);
    assert_ne!(prj.plc.stations[0].id, 0, "the station gets an ID of the target");
    assert_eq!(labels_of(&prj, "-A1"), ["I4.0", "I4.1"]);
    // The card is there now: the second insert takes its next free addresses.
    prj.plc_cards.get_mut("-A1").unwrap().description = "Local".into();
    paste(&mut prj, 0, &clip, p(20., 80.));
    assert_eq!(labels_of(&prj, "-A1"), ["I4.0", "I4.1", "I4.2", "I4.3"]);
    assert_eq!(prj.plc_cards["-A1"].description, "Local");
    assert_eq!(prj.plc.stations.len(), 1);
}

/// The clip names the bus system of a station: pasted into another project, the station is on
/// that project's bus system of the name, never on the one that has the source's ID there.
#[test]
fn a_pasted_station_is_on_the_bus_system_of_its_name_in_the_target() {
    use openecraft_core::model::plc_hw::{BusSystem, Station};
    let mut src = Project::default();
    place(&mut src, 1, "plc_in", "-A1", "I4.0", None);
    src.plc_cards.insert("-A1".into(), PlcCard { station: 3, ..Default::default() });
    src.plc.networks.push(BusSystem { id: 7, name: "PN1".into(), ..Default::default() });
    src.plc.stations.push(Station { id: 3, name: "ST1".into(), bus: 7, ..Default::default() });
    let clip = copy_all(&src);
    assert_eq!((clip.plc_stations[0].bus, clip.plc_stations[0].network_name.as_str()), (0, "PN1"), "the clip names the bus system");

    let mut prj = Project::default();
    prj.plc.networks.push(BusSystem { id: 7, name: "OTHER".into(), ..Default::default() });
    prj.plc.networks.push(BusSystem { id: 9, name: "PN1".into(), ..Default::default() });
    paste(&mut prj, 0, &clip, p(20., 40.));
    let st = prj.plc.station("ST1").unwrap();
    assert_eq!((st.bus, st.network_name.as_str()), (9, ""));
    // Without a bus system of that name the name stays, and is reported.
    let mut prj = Project::default();
    paste(&mut prj, 0, &clip, p(20., 40.));
    let st = prj.plc.station("ST1").unwrap();
    assert_eq!((st.bus, st.network_name.as_str()), (0, "PN1"));
}

/// The clip names the station of a card: pasted into another project, the card is on that
/// project's station of the name, never on the one that has the source's ID there.
#[test]
fn a_pasted_card_is_on_the_station_of_its_name_in_the_target() {
    use openecraft_core::model::plc_hw::Station;
    let mut src = Project::default();
    place(&mut src, 1, "plc_in", "-A1", "I4.0", None);
    src.plc_cards.insert("-A1".into(), PlcCard { station: 3, ..Default::default() });
    src.plc.stations.push(Station { id: 3, name: "ST1".into(), ..Default::default() });
    let clip = copy_all(&src);
    assert_eq!((clip.plc_cards["-A1"].station, clip.plc_cards["-A1"].station_name.as_str()), (0, "ST1"), "the clip names the station");

    let mut prj = Project::default();
    prj.plc.stations.push(Station { id: 3, name: "OTHER".into(), ..Default::default() });
    prj.plc.stations.push(Station { id: 9, name: "ST1".into(), ..Default::default() });
    paste(&mut prj, 0, &clip, p(20., 40.));
    assert_eq!((prj.plc_cards["-A1"].station, prj.plc_cards["-A1"].station_name.as_str()), (9, ""));
    assert_eq!(prj.plc.stations.len(), 2, "no station comes along");
}

#[test]
fn a_pasted_plug_keeps_its_pin_order_and_gets_a_new_tag_where_the_plug_exists() {
    let mut src = Project::default();
    for id in 1..=3 {
        place(&mut src, id, "plug_pair", "-X10", &id.to_string(), None);
    }
    openecraft_core::plugs::move_pin(&mut src, "-X10", "3", Some("1")).unwrap();
    src.devices.insert("-X10".into(), DeviceData { description: "Motor connector".into(), ..Default::default() });
    let clip = copy_all(&src);

    let mut prj = Project::default();
    paste(&mut prj, 0, &clip, p(20., 40.));
    assert_eq!(labels_of(&prj, "-X10"), ["1", "2", "3"]);
    assert_eq!(plug_order(&prj, "-X10"), ["3", "1", "2"]);
    paste(&mut prj, 0, &clip, p(20., 80.));
    assert_eq!(labels_of(&prj, "-X10"), ["1", "2", "3"]);
    assert_eq!(labels_of(&prj, "-X11"), ["1", "2", "3"]);
    assert_eq!(plug_order(&prj, "-X11"), ["3", "1", "2"]);
    assert_eq!(prj.devices["-X11"].description, "Motor connector");
}

/// An older macro holds the order of its strip and plug by designation: inserted twice, each
/// copy keeps that order, the second after the first.
#[test]
fn an_old_macro_inserted_twice_keeps_the_order_of_each_copy() {
    let mut src = Project::default();
    for (id, label) in [(1, "1"), (2, "2"), (3, "3")] {
        place(&mut src, id, "term", "-X1", label, None);
        place(&mut src, id + 10, "plug_pair", "-X10", label, None);
    }
    let mut clip = copy_all(&src);
    clip.strips.entry("-X1".into()).or_default().order = vec!["3".into(), "1".into(), "2".into()];
    clip.plugs.entry("-X10".into()).or_default().order = vec!["2".into(), "3".into(), "1".into()];
    assert!(clip.symbols.iter().all(|s| s.sort_key.is_empty()));
    let m = openecraft_core::macros::Macro { name: "Motor".into(), clip, ..Default::default() };
    let m: openecraft_core::macros::Macro = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
    let mut prj = Project::default();
    paste(&mut prj, 0, &m.resolve(&BTreeMap::new()), p(20., 40.));
    assert_eq!(strip_order(&prj, "-X1"), ["3", "1", "2"]);
    assert_eq!(plug_order(&prj, "-X10"), ["2", "3", "1"]);
    paste(&mut prj, 0, &m.resolve(&BTreeMap::new()), p(20., 80.));
    assert_eq!(strip_order(&prj, "-X1"), ["3", "1", "2", "6", "4", "5"]);
    assert_eq!(plug_order(&prj, "-X11"), ["2", "3", "1"]);
    assert_eq!(plug_order(&prj, "-X10"), ["2", "3", "1"]);
}

#[test]
fn a_replaced_symbol_keeps_its_data_and_its_wires_follow_the_new_connection_points() {
    use openecraft_core::symlib::{UserPin, UserSymbol};
    let mut prj = Project::default();
    prj.symbols.push(UserSymbol { key: "user:di".into(), func: Func::Plc, plc_point: Some(openecraft_core::symbols::PlcPoint::DigitalInput),
        pins: vec![UserPin { pos: p(0., -8.), label: String::new(), internal: false }], ..Default::default() });
    let mut s = SymbolInst { id: 1, sym: "plc_in".into(), pos: p(60., 180.), tag: "-A1".into(), label: "I0.0".into(),
        function_text: "Start button".into(), pins: vec!["DI0".into()], ..Default::default() };
    s.values.insert("plc.symbolic".into(), "Start".into());
    s.props.push(PlacedProp { key: "plc.symbolic".into(), offset: p(8., 0.), ..Default::default() });
    prj.pages[0].symbols.push(s.clone());
    prj.pages[0].symbols.push(SymbolInst { id: 2, sym: "coil".into(), pos: p(120., 100.), tag: "-K1".into(), pins: vec!["A1".into(), "A2".into()], ..Default::default() });
    let coil = prj.symbol("coil").unwrap();
    let (a1, a2) = (coil.pin_world(0, p(120., 100.), 0, false), coil.pin_world(1, p(120., 100.), 0, false));
    prj.pages[0].wires = vec![Wire { id: 3, a: p(60., 120.), b: p(60., 176.), ..Default::default() },
        Wire { id: 4, a: a1 - p(0., 20.), b: a1, ..Default::default() }, Wire { id: 5, a: a2, b: a2 + p(0., 20.), ..Default::default() }];
    prj.devices.insert("-A1".into(), DeviceData { parts: vec![PartRef { number: "DI-CARD".into(), ..Default::default() }], ..Default::default() });
    prj.fix_next_id();

    replace_symbol(&mut prj, 0, 1, "user:di").unwrap();
    let now = &prj.pages[0].symbols[0];
    assert_eq!(now.sym, "user:di");
    assert_eq!((&now.tag, &now.label, &now.function_text, &now.pins, &now.values, &now.props), (&s.tag, &s.label, &s.function_text, &s.pins, &s.values, &s.props));
    assert_eq!(prj.pages[0].wires[0].b, p(60., 172.), "the wire end follows the connection point");
    assert_eq!(prj.devices["-A1"].parts[0].number, "DI-CARD");
    replace_symbol(&mut prj, 0, 1, "plc_in").unwrap();
    assert_eq!(prj.pages[0].wires[0].b, p(60., 176.));
    assert_eq!(prj.pages[0].symbols[0].pins, ["DI0"]);

    // A symbol with fewer connection points: the wire of the one it lacks stays open,
    // and so does no source or target preset on it.
    prj.pages[0].symbols[1].pin_ends = BTreeMap::from([(0, ConnectionEnd::Source), (1, ConnectionEnd::Target)]);
    replace_symbol(&mut prj, 0, 2, "plc_in").unwrap();
    assert_eq!((prj.pages[0].wires[1].b, prj.pages[0].wires[2].a), (a1, a2));
    assert_eq!(prj.pages[0].symbols[1].pins, ["A1"]);
    assert_eq!(prj.pages[0].symbols[1].pin_ends, BTreeMap::from([(0, ConnectionEnd::Source)]));
    // And one with more gets the designations of its new points, without the preset dropped before.
    prj.pages[0].symbols[1].pins[0] = "X1".into();
    replace_symbol(&mut prj, 0, 2, "coil").unwrap();
    assert_eq!(prj.pages[0].symbols[1].pins, ["X1", "A2"]);
    assert_eq!(prj.pages[0].symbols[1].pin_ends.get(&1), None);

    assert!(replace_symbol(&mut prj, 0, 1, "nothing").is_err());
    assert!(replace_symbol(&mut prj, 0, 1, openecraft_core::symbols::DEVICE_BOX).is_err());
    assert_eq!(prj.pages[0].symbols[0].sym, "plc_in");
}

#[test]
fn a_symbol_whose_own_definition_is_missing_is_not_replaced() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 1, sym: "user:gone".into(), pos: p(60., 180.), tag: "-A1".into(), pins: vec!["X".into()], ..Default::default() });
    prj.fix_next_id();
    let before = prj.pages[0].symbols.clone();
    assert!(replace_symbol(&mut prj, 0, 1, "plc_in").is_err());
    assert_eq!(prj.pages[0].symbols, before);
}

#[test]
fn symbols_that_name_nets_or_have_no_tag_are_only_replaced_by_their_own_kind() {
    let mut prj = Project::default();
    for (id, sym, tag, label) in [(1, "plc_in", "-A1", "I0.0"), (2, "intr", "", "1"), (3, "pot_24", "", "+24V")] {
        prj.pages[0].symbols.push(SymbolInst { id, sym: sym.into(), pos: p(60. * id as f32, 180.), tag: tag.into(), label: label.into(), ..Default::default() });
    }
    prj.fix_next_id();
    let before = prj.pages[0].symbols.clone();
    // A PLC address would become the name of an interruption point or a potential.
    assert!(replace_symbol(&mut prj, 0, 1, "intr").is_err());
    assert!(replace_symbol(&mut prj, 0, 1, "pot").is_err());
    // An interruption point or a potential would become a device without a tag.
    assert!(replace_symbol(&mut prj, 0, 2, "plc_in").is_err());
    assert!(replace_symbol(&mut prj, 0, 3, "intr").is_err());
    assert_eq!(prj.pages[0].symbols, before);
    // One potential for another keeps its name.
    replace_symbol(&mut prj, 0, 3, "pot").unwrap();
    assert_eq!((prj.pages[0].symbols[2].sym.as_str(), prj.pages[0].symbols[2].label.as_str()), ("pot", "+24V"));
}

#[test]
fn a_replaced_library_symbol_keeps_its_scale() {
    use openecraft_core::symlib::{UserPin, UserSymbol};
    let mut prj = Project::default();
    for key in ["user:di", "user:di2"] {
        prj.symbols.push(UserSymbol { key: key.into(), func: Func::Plc, plc_point: Some(openecraft_core::symbols::PlcPoint::DigitalInput),
            pins: vec![UserPin { pos: p(0., -8.), label: String::new(), internal: false }], ..Default::default() });
    }
    prj.pages[0].symbols.push(SymbolInst { id: 1, sym: "user:di@0.5".into(), pos: p(60., 180.), tag: "-A1".into(), ..Default::default() });
    let pin = prj.symbol_table().get("user:di@0.5").unwrap().pin_world(0, p(60., 180.), 0, false);
    prj.pages[0].wires = vec![Wire { id: 2, a: p(60., 120.), b: pin, ..Default::default() }];
    prj.fix_next_id();

    replace_symbol(&mut prj, 0, 1, "user:di2").unwrap();
    assert_eq!(prj.pages[0].symbols[0].sym, "user:di2@0.5");
    assert_eq!(prj.pages[0].wires[0].b, pin, "the connection point stays where the scaled one was");
    // A factor given with the key is taken as it is; a built-in symbol has its own size.
    replace_symbol(&mut prj, 0, 1, "user:di@2").unwrap();
    assert_eq!(prj.pages[0].symbols[0].sym, "user:di@2");
    replace_symbol(&mut prj, 0, 1, "plc_in").unwrap();
    assert_eq!(prj.pages[0].symbols[0].sym, "plc_in");
}

#[test]
fn a_replaced_symbol_drops_a_function_definition_it_does_not_fit() {
    use openecraft_core::functions::{define, FunctionDef};
    let mut prj = Project::default();
    // A project definition for PLC inputs: it fits a PLC input without being its default.
    define(&mut prj, FunctionDef { key: "user.input".into(), name: "Input".into(), kind: openecraft_core::parts::FnKind::PlcInput, ..Default::default() }).unwrap();
    for (id, sym, def) in [(1, "plc_out", "user.input"), (2, "plc_in", "user.input"), (3, "plc_in", "user.gone")] {
        prj.pages[0].symbols.push(SymbolInst { id, sym: sym.into(), pos: p(60. * id as f32, 180.), function_def: def.into(), ..Default::default() });
    }
    prj.fix_next_id();
    // One that fits the new symbol is kept.
    replace_symbol(&mut prj, 0, 1, "plc_in").unwrap();
    assert_eq!(prj.pages[0].symbols[0].function_def, "user.input");
    // One that does not is cleared.
    replace_symbol(&mut prj, 0, 2, "coil").unwrap();
    assert_eq!(prj.pages[0].symbols[1].function_def, "");
    // An unknown key is not ours to drop.
    replace_symbol(&mut prj, 0, 3, "coil").unwrap();
    assert_eq!(prj.pages[0].symbols[2].function_def, "user.gone");
}

#[test]
fn clips_turn_and_mirror_with_their_symbols_and_connection_objects() {
    let mut clip = Clip::new();
    clip.anchor = Some(p(0., 0.));
    clip.symbols.push(SymbolInst { id: 1, sym: "intr".into(), pos: p(10., 0.), rot: 1, ..Default::default() });
    clip.junctions.push(Junction { id: 2, pos: p(0., 10.), dir: TeeDir::Down, variant: 1, ..Default::default() });
    clip.conn_defs.push(ConnDef { id: 3, pos: p(5., 5.), ..Default::default() });
    clip.structure_boxes.push(openecraft_core::model::structure::StructureBox { id: 4, a: p(0., 0.), b: p(10., 20.), ..Default::default() });
    for (rot, mirror) in [(0, false), (1, false), (2, false), (3, true), (0, true)] {
        let mut turned = clip.clone();
        turned.transform(rot, mirror);
        let (old, new) = (&clip.symbols[0], &turned.symbols[0]);
        // Every point of the symbol lands where the whole clip takes it.
        for q in [p(1., 0.), p(0., 2.), p(-3., 4.)] {
            let at = new.pos + q.transform(new.rot, new.mirror);
            let want = (old.pos + q.transform(old.rot, old.mirror)).transform(rot, mirror);
            assert!(at.same(want), "{rot} {mirror}: {at:?} {want:?}");
        }
        let mut j = clip.junctions[0].clone();
        if mirror {
            j.mirror();
        }
        for _ in 0..rot {
            j.turn();
        }
        j.pos = j.pos.transform(rot, mirror);
        assert_eq!(turned.junctions[0], j);
        assert_eq!(turned.conn_defs[0].pos, p(5., 5.).transform(rot, mirror));
        let b = &turned.structure_boxes[0];
        assert_eq!(R::from_points(b.a, b.b), R::from_points(p(0., 0.).transform(rot, mirror), p(10., 20.).transform(rot, mirror)));
        assert!(b.a.x <= b.b.x && b.a.y <= b.b.y);
    }
    let mut turned = clip.clone();
    turned.transform(1, false);
    assert_eq!((turned.symbols[0].rot, turned.junctions[0].dir), (2, TeeDir::Left));
}
#[test]
fn a_moved_core_keeps_its_wires_and_the_next_wire_takes_the_new_order() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.cables.push(Cable { id, tag: "-W1".into(), cores: "BN BK GY GNYE".into(), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 10, a: p(0.0, 0.0), b: p(0.0, 9.0), cable: "-W1".into(), core: "BK".into(), ..Default::default() });
    move_cable_core(&mut prj, "-W1", "GNYE", Some("BN")).unwrap();
    assert_eq!(prj.cables[0].cores, "GNYE BN BK GY");
    move_cable_core(&mut prj, "-W1", " BK ", None).unwrap();
    assert_eq!(prj.cables[0].cores, "GNYE BN GY BK");
    assert_eq!(prj.pages[0].wires[0].core, "BK");
    prj.pages[0].wires.push(Wire { id: 11, a: p(40.0, 10.0), b: p(40.0, 30.0), ..Default::default() });
    assert_eq!(assign_cores(&mut prj, 0, &BTreeSet::from([11]), "-W1"), 1);
    assert_eq!(prj.pages[0].wires[1].core, "GNYE");
    assert_eq!(move_cable_core(&mut prj, "-W1", "RD", None).unwrap_err(), "No core RD on cable -W1");
    assert_eq!(move_cable_core(&mut prj, "-W1", "BN", Some("RD")).unwrap_err(), "No core RD on cable -W1");
    assert_eq!(move_cable_core(&mut prj, "-W9", "BN", None).unwrap_err(), "No cable -W9");
    assert_eq!(prj.cables[0].cores, "GNYE BN GY BK");
}

/// #577 review: with a designation twice the first core moved, not the one clicked.
#[test]
fn a_core_designation_the_cable_has_twice_is_not_moved() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.cables.push(Cable { id, tag: "-W1".into(), cores: "BK BK GY".into(), ..Default::default() });
    assert_eq!(move_cable_core(&mut prj, "-W1", "GY", Some("BK")).unwrap_err(), "Core BK occurs more than once on cable -W1");
    assert_eq!(move_cable_core(&mut prj, "-W1", "BK", None).unwrap_err(), "Core BK occurs more than once on cable -W1");
    assert_eq!(prj.cables[0].cores, "BK BK GY");
    let cores = prj.cables[0].core_list();
    assert_eq!(core_step(&cores, 2, true), None, "GY up would go before a BK");
    assert_eq!(core_step(&cores, 1, false), None);
    assert_eq!(core_step(&cores, 0, false), None);
    let cores: Vec<String> = ["BK", "GY", "BN"].map(String::from).to_vec();
    assert_eq!(core_step(&cores, 2, true), Some(("BN".into(), Some("GY".into()))));
}

#[test]
fn a_pasted_copy_carries_no_foreign_key() {
    let mut prj = openecraft_core::sample::demo_project();
    let (pi, id) = prj.pages.iter().enumerate().find_map(|(i, pg)| pg.symbols.first().map(|s| (i, s.id))).unwrap();
    prj.foreign_keys.put("eplan", "O1", Some(id));
    let keys = prj.foreign_keys.clone();
    let sel = BTreeSet::from([id]);
    let clip = copy(&prj.pages[pi], &sel);
    assert!(!paste(&mut prj, pi, &clip, p(300.0, 200.0)).is_empty());
    let m = openecraft_core::macros::from_selection(&prj.pages[pi], &sel, "M");
    assert!(!paste(&mut prj, pi, &m.clip, p(340.0, 200.0)).is_empty());
    // The copies are new objects for the other system: the keys stay those of the original.
    assert_eq!(prj.foreign_keys, keys);
}

/// The middle of column `column` and row `row` (1-based) of page `page`'s frame.
fn cell(prj: &Project, page: usize, column: usize, row: usize) -> P {
    let f = openecraft_core::frame::of_page(prj, page);
    p(f.area().min.x + f.column_width() * (column as f32 - 0.5), f.area().min.y + f.row_height() * (row as f32 - 0.5))
}

#[test]
fn devices_placed_by_format_are_tagged_by_page_column_and_row() {
    let mut prj = Project::default();
    prj.pages[0].name = "9".into();
    prj.device_tags.by_format = true;
    prj.device_tags.format = "{letter}{page:2}.{column}{row}".into();
    let mut ctx = PlaceCtx::default();
    let coil = prj.symbol("coil").unwrap();
    let at = cell(&prj, 0, 2, 2);
    let k = new_symbol(&mut prj, 0, &ctx, &coil, at, 0, false);
    assert_eq!(k.tag, "-K09.2B");
    ctx.remember(&prj, &k);
    prj.pages[0].symbols.push(k);
    // A contact of the coil keeps the tag of its device wherever it is placed.
    let no = prj.symbol("no").unwrap();
    let far = cell(&prj, 0, 5, 4);
    let contact = new_symbol(&mut prj, 0, &ctx, &no, far, 0, false);
    assert_eq!(contact.tag, "-K09.2B");
    prj.pages[0].symbols.push(contact);
    // A second coil in the same place gets a tag of its own.
    let second = new_symbol(&mut prj, 0, &PlaceCtx::default(), &coil, at, 0, false);
    assert_eq!(second.tag, "-K09.2B.2");
    // Without the format: letters and counter, as before.
    prj.device_tags.by_format = false;
    assert_eq!(new_symbol(&mut prj, 0, &PlaceCtx::default(), &coil, at, 0, false).tag, "-K1");
}

#[test]
fn renaming_a_location_keeps_its_counter_and_no_deleted_tag_is_given_again() {
    // The example of #1062: `=A1-K7` deleted, `=A1` renamed `=PUMP`, a new contactor gets `-K8`.
    let mut prj = Project::default();
    // No sync in between: the counter is given before `=A1` has a row.
    prj.pages[0].function = "A1".into();
    let coil = prj.symbol("coil").unwrap();
    for i in 0..7 {
        let k = new_symbol(&mut prj, 0, &PlaceCtx::default(), &coil, p(40.0 + 20.0 * i as f32, 40.0), 0, false);
        prj.pages[0].symbols.push(k);
    }
    assert_eq!(prj.pages[0].symbols.last().unwrap().tag, "=A1-K7");
    prj.pages[0].symbols.retain(|s| s.tag != "=A1-K7");
    rename_level(&mut prj, Aspect::Function, "A1", "PUMP").unwrap();
    let k = new_symbol(&mut prj, 0, &PlaceCtx::default(), &coil, p(40.0, 120.0), 0, false);
    assert_eq!(k.tag, "=PUMP-K8");
}

#[test]
fn renaming_a_location_onto_one_that_exists_keeps_the_higher_counter() {
    let mut prj = Project::default();
    prj.pages[0].function = "A1".into();
    let id = prj.new_id();
    let mut b1 = Page::new(id, "2", "", PageKind::Schematic);
    b1.function = "B1".into();
    prj.pages.push(b1);
    let coil = prj.symbol("coil").unwrap();
    for (page, count) in [(0, 7), (1, 2)] {
        for i in 0..count {
            let k = new_symbol(&mut prj, page, &PlaceCtx::default(), &coil, p(40.0 + 20.0 * i as f32, 40.0), 0, false);
            prj.pages[page].symbols.push(k);
        }
    }
    // `=A1` keeps `-K3` … `-K6`, its counter stands at 8; `=B1` has `-K1` and `-K2`.
    prj.pages[0].symbols.retain(|s| !["=A1-K1", "=A1-K2", "=A1-K7"].contains(&s.tag.as_str()));
    rename_level(&mut prj, Aspect::Function, "A1", "B1").unwrap();
    let k = new_symbol(&mut prj, 1, &PlaceCtx::default(), &coil, p(40.0, 120.0), 0, false);
    assert_eq!(k.tag, "=B1-K8");
}

#[test]
fn placing_by_ops_marks_the_tag_as_given_automatically_and_undo_gives_it_again() {
    let mut prj = Project::default();
    let coil = prj.symbol("coil").unwrap();
    let (_, ops) = place_symbol_ops(&prj, 0, &PlaceCtx::default(), &coil, p(40.0, 40.0), 0, false).unwrap();
    assert!(ops.iter().any(|op| matches!(op, openecraft_core::engine::Op::Typed(openecraft_core::engine::TypedOp::Allocate { value, .. }) if value == "-K1")));
    let before = prj.clone();
    prj.apply_step(&ops).unwrap();
    assert_eq!(prj.all_tags(), ["-K1"]);
    let back: Vec<_> = ops.iter().rev().map(openecraft_core::engine::Op::inverse).collect();
    prj.apply_step(&back).unwrap();
    assert_eq!(prj, before);
    let (_, again) = place_symbol_ops(&prj, 0, &PlaceCtx::default(), &coil, p(40.0, 40.0), 0, false).unwrap();
    assert_eq!(again, ops);
}

/// A pasted definition point is bound to the pasted copy of its line, also where the
/// copy lands on another wire; one copied without its line binds to the wire it lands on.
#[test]
fn a_pasted_definition_point_keeps_its_line() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 10, a: p(20., 20.), b: p(60., 20.), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 11, a: p(20., 60.), b: p(60., 60.), ..Default::default() });
    let mut c = ConnDef { id: 12, pos: p(30., 20.), ..Default::default() };
    c.bind(&prj.pages[0].wires);
    prj.pages[0].conn_defs.push(c);
    prj.fix_next_id();
    let clip = copy(&prj.pages[0], &BTreeSet::from([10, 12]));
    let pasted = paste_mapped(&mut prj, 0, &clip, clip.anchor.unwrap_or_else(|| clip.bounds().min) + p(0., 40.));
    let point = prj.pages[0].conn_defs.iter().find(|c| c.id == pasted.ids[&12]).unwrap();
    assert_eq!((point.line, point.t), (pasted.ids[&10], 0.25), "{point:?}");
    let alone = copy(&prj.pages[0], &BTreeSet::from([12]));
    let pasted = paste_mapped(&mut prj, 0, &alone, alone.anchor.unwrap_or_else(|| alone.bounds().min));
    let point = prj.pages[0].conn_defs.iter().find(|c| c.id == pasted.ids[&12]).unwrap();
    assert_eq!(point.line, 10, "{point:?}");
}

/// The point of a wire dropped as a duplicate goes to the one that stays, not to a wire crossing both.
#[test]
fn the_points_of_a_duplicate_wire_go_to_the_wire_kept() {
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 9, a: p(30., 0.), b: p(30., 40.), ..Default::default() });
    for id in [10, 11] {
        prj.pages[0].wires.push(Wire { id, a: p(20., 20.), b: p(60., 20.), ..Default::default() });
    }
    prj.pages[0].conn_defs.push(ConnDef { id: 12, pos: p(30., 20.), line: 11, t: 0.25, ..Default::default() });
    cleanup_wires(&mut prj.pages[0]);
    assert_eq!(prj.pages[0].wires.iter().map(|w| w.id).collect::<Vec<_>>(), [9, 10]);
    assert_eq!((prj.pages[0].conn_defs[0].line, prj.pages[0].conn_defs[0].t), (10, 0.25));
}

#[test]
fn a_further_placement_given_another_symbol_drops_no_points_of_its_function() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 1, sym: "coil".into(), pos: p(60., 100.), tag: "-K1".into(), pins: vec!["A1".into(), "A2".into()], ..Default::default() });
    // A further placement is drawn on an overview page.
    prj.pages.push(Page::new(2, "2", "", PageKind::Overview));
    prj.pages[1].symbols.push(SymbolInst { id: 2, sym: "coil".into(), pos: p(120., 100.), tag: "-K1".into(), function: 1, pins: vec!["A1".into(), "A2".into()], ..Default::default() });
    prj.pages[0].symbols[0].set_point_value(1, "direction", "out").unwrap();
    prj.fix_next_id();
    assert_eq!(replace_symbol(&mut prj, 1, 2, "plc_in").unwrap(), [], "the points are those of the function");
    let (function, placement) = (&prj.pages[0].symbols[0], &prj.pages[1].symbols[0]);
    assert_eq!((placement.sym.as_str(), placement.point_max, placement.point_ids.len()), ("plc_in", 0, 0));
    assert_eq!((function.point_id(1), function.point_values.len()), (2, 1));
}

/// Regression: the wires left keep an automatic number when the wire that holds its point goes, but
/// get no second one.
#[test]
fn an_automatic_number_stays_with_the_wires_left() {
    let mut prj = Project::default();
    let j = p(20.0, 0.0);
    prj.pages[0].wires = vec![Wire { id: 1, a: p(0.0, 0.0), b: j, ..Default::default() }, Wire { id: 2, a: j, b: p(40.0, 0.0), ..Default::default() }, Wire { id: 3, a: j, b: p(20.0, 60.0), ..Default::default() }];
    prj.fix_next_id();
    openecraft_core::conndef::set_number(&mut prj, &[(0, 1), (0, 2), (0, 3)], "5", false);
    let points = |page: &Page| page.conn_defs.iter().map(|c| (c.line, c.number.clone())).collect::<Vec<_>>();
    assert_eq!(points(&prj.pages[0]), [(3, "5".to_string())]);
    delete(&mut prj.pages[0], &BTreeSet::from([3]));
    assert_eq!(points(&prj.pages[0]), [(1, "5".to_string())]);
    // Wire 2 gets a number of its own, as two connections joined since: that of wire 1 goes with it.
    openecraft_core::conndef::set_number(&mut prj, &[(0, 2)], "6", false);
    delete(&mut prj.pages[0], &BTreeSet::from([1]));
    assert_eq!(points(&prj.pages[0]), [(2, "6".to_string())]);
}

/// Regression: duplicates that become one wire leave one automatic number, not two that contradict.
#[test]
fn duplicates_merged_leave_one_automatic_number() {
    let mut prj = Project::default();
    let wire = Wire { id: 1, a: p(0.0, 0.0), b: p(40.0, 0.0), ..Default::default() };
    prj.pages[0].wires = vec![wire.clone(), Wire { id: 2, ..wire }];
    prj.fix_next_id();
    openecraft_core::conndef::set_number(&mut prj, &[(0, 1)], "1", false);
    openecraft_core::conndef::set_number(&mut prj, &[(0, 2)], "2", false);
    cleanup_wires(&mut prj.pages[0]);
    assert_eq!(prj.pages[0].conn_defs.iter().map(|c| (c.line, c.number.as_str())).collect::<Vec<_>>(), [(1, "1")]);
}

#[test]
fn the_replacements_of_symbols_are_those_each_of_them_takes() {
    let mut prj = Project::default();
    for (id, sym, tag) in [(1, "coil", "-K1"), (2, "coil", "-K2"), (3, "pot_24", ""), (4, "intr", "")] {
        prj.pages[0].symbols.push(SymbolInst { id, sym: sym.into(), pos: p(60. * id as f32, 180.), tag: tag.into(), ..Default::default() });
    }
    prj.fix_next_id();
    let keys = |ids: &[u64]| replacements(&prj, 0, ids).into_iter().map(|r| r.key).collect::<Vec<_>>();
    let coils = keys(&[1, 2]);
    assert!(coils.iter().any(|k| k == "coil_on") && !coils.iter().any(|k| k == "coil" || k == "pot" || k == "intr"));
    assert_eq!(replacements(&prj, 0, &[1]).iter().find(|r| r.key == "coil_on").unwrap().pins, 2);
    // A coil with a potential: they share no other kind; two kinds of their own share none.
    assert!(keys(&[1, 3]).is_empty());
    assert!(keys(&[3, 4]).is_empty());
    // Of a potential, the other potentials; the one drawn only when another symbol is drawn too.
    assert!(keys(&[3]).iter().all(|k| prj.symbol(k).unwrap().func == Func::Potential) && !keys(&[3]).contains(&"pot_24".to_string()));
    assert!(keys(&[99]).is_empty());
}

#[test]
fn a_symbol_copied_into_the_project_draws_the_symbols_at_their_scale() {
    use openecraft_core::symlib::{UserPin, UserSymbol};
    let mut prj = Project::default();
    prj.symbols.push(UserSymbol { key: "user:di".into(), name: "DI".into(), func: Func::Plc, plc_point: Some(openecraft_core::symbols::PlcPoint::DigitalInput),
        pins: vec![UserPin { pos: p(0., -8.), label: String::new(), internal: false }], sort_key: "a".into(), ..Default::default() });
    for (id, sym) in [(1, "coil"), (2, "coil"), (3, "user:di@0.5"), (4, "no")] {
        prj.pages[0].symbols.push(SymbolInst { id, sym: sym.into(), pos: p(60. * id as f32, 180.), tag: "-K1".into(), ..Default::default() });
    }
    prj.fix_next_id();
    let coil = copy_symbol_to_project(&mut prj, 0, &[1, 2]).unwrap();
    let copy = prj.symbols.iter().find(|u| u.key == coil).unwrap();
    assert_eq!((copy.name.as_str(), copy.class.is_empty()), ("Relay / contactor coil (copy)", false), "a class of its letter");
    assert!(prj.pages[0].symbols[..2].iter().all(|s| s.sym == coil));
    // A user symbol is copied as one of its own, at the scale it is drawn with.
    let di = copy_symbol_to_project(&mut prj, 0, &[3]).unwrap();
    let copy = prj.symbols.iter().find(|u| u.key == di).unwrap();
    assert_eq!((copy.name.as_str(), copy.sort_key.as_str(), copy.func), ("DI (copy)", "", Func::Plc));
    assert_eq!(prj.pages[0].symbols[2].sym, format!("{di}@0.5"));
    let before = prj.clone();
    assert!(copy_symbol_to_project(&mut prj, 0, &[1, 4]).is_err());
    assert!(copy_symbol_to_project(&mut prj, 0, &[]).is_err());
    assert!(copy_symbol_to_project(&mut prj, 0, &[99]).is_err());
    assert_eq!(prj, before);
}

#[test]
fn a_copy_keeps_the_jumper_of_a_terminal_on_an_upper_level() {
    // The clip once kept the jumpers whose key was a designation of a copied terminal: `3@2` lost its jumper.
    let mut src = Project::default();
    for (id, label, level) in [(1, "1", None), (2, "2", None), (3, "3", Some(2))] {
        place(&mut src, id, "term", "-X1", label, level);
    }
    for t in ["2", "3@2"] {
        openecraft_core::strips::set_jumper(&mut src, "-X1", t, 1);
    }
    let clip = copy_all(&src);
    assert_eq!(clip.strips["-X1"].links, [JumperLink::new(2, 3, JumperKind::PlugIn)]);
    let mut prj = Project::default();
    paste(&mut prj, 0, &clip, p(20., 40.));
    let numbers: Vec<(String, u32)> = openecraft_core::strips::jumper_numbers(&prj, "-X1").into_iter().collect();
    assert_eq!(numbers, [("2".to_string(), 1), ("3@2".to_string(), 1)]);
}

#[test]
fn an_older_clip_names_a_terminal_on_the_block_of_another_designation_by_its_designation() {
    // 1+ stands on the block of 1 at level 2: older files and clips name it `1+`, not `1+@2`.
    let mut src = Project::default();
    place(&mut src, 1, "term", "-X1", "1", None);
    place(&mut src, 2, "term", "-X1", "1+", Some(2));
    src.pages[0].symbols[1].block = 1;
    let mut clip = copy_all(&src);
    clip.strips.insert("-X1".into(), StripData { jumpers: [("1", 4), ("1+", 4)].into_iter().map(|(k, n)| (k.to_string(), n)).collect(), ..Default::default() });
    assert!(clip.has_legacy_order());
    clip.upgrade_terminal_order(&src);
    assert!(clip.strips["-X1"].jumpers.is_empty());
    assert_eq!(clip.strips["-X1"].links, [JumperLink::new(1, 2, JumperKind::PlugIn)]);
}

#[test]
fn copy_symbol_for_all_draws_every_placement_with_the_copy() {
    use openecraft_core::model::SymbolInst;
    let mut prj = Project::default();
    prj.pages.push(Default::default());
    for (page, id) in [(0, 1), (0, 2), (1, 3)] {
        prj.pages[page].symbols.push(SymbolInst { id, sym: "heater".into(), pins: vec!["1".into(), "2".into()], ..Default::default() });
    }
    prj.pages[1].symbols.push(SymbolInst { id: 4, sym: "lamp".into(), ..Default::default() });
    let done = openecraft_core::ops::copy_symbol_for_all(&mut prj, "heater", "Heater 1 kW", &BTreeSet::new()).unwrap();
    assert_eq!((done.drawn, done.locked, done.held), (3, 0, 0));
    let key = done.key;
    let copy = prj.symbols.iter().find(|u| u.key == key).unwrap();
    assert_eq!((copy.name.as_str(), copy.based_on.as_str()), ("Heater 1 kW", "heater"));
    let drawn: Vec<&str> = prj.pages.iter().flat_map(|p| p.symbols.iter().map(|s| s.sym.as_str())).collect();
    assert_eq!(drawn, [key.as_str(), key.as_str(), key.as_str(), "lamp"]);
    // The functions keep what the built-in symbol stood for.
    assert!(prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.sym == key).all(|s| !prj.function_of(s).function_def.is_empty()));
}

#[test]
fn copy_symbol_for_all_leaves_released_pages_and_pages_held_by_others() {
    use openecraft_core::model::SymbolInst;
    let mut prj = Project::default();
    prj.pages.push(Default::default());
    prj.pages.push(Default::default());
    for (page, id) in [(0, 1), (1, 2), (1, 3), (2, 4)] {
        prj.pages[page].symbols.push(SymbolInst { id, sym: "heater".into(), pins: vec!["1".into(), "2".into()], ..Default::default() });
    }
    for (i, pg) in prj.pages.iter_mut().enumerate() {
        pg.id = 100 + i as u64;
    }
    prj.pages[1].locked = true;
    let held: BTreeSet<u64> = [102].into();
    let done = openecraft_core::ops::copy_symbol_for_all(&mut prj, "heater", "", &held).unwrap();
    assert_eq!((done.drawn, done.locked, done.held), (1, 2, 1));
    let drawn: Vec<&str> = prj.pages.iter().flat_map(|p| p.symbols.iter().map(|s| s.sym.as_str())).collect();
    assert_eq!(drawn, [done.key.as_str(), "heater", "heater", "heater"]);
}

#[test]
fn replace_symbol_for_all_leaves_released_pages_and_pages_held_by_others() {
    use openecraft_core::model::SymbolInst;
    let mut prj = Project::default();
    prj.pages.push(Default::default());
    prj.pages.push(Default::default());
    for (page, id) in [(0, 1), (0, 2), (1, 3), (2, 4)] {
        prj.pages[page].symbols.push(SymbolInst { id, sym: "heater".into(), pins: vec!["1".into(), "2".into()], ..Default::default() });
    }
    prj.pages[0].symbols.push(SymbolInst { id: 5, sym: "lamp".into(), ..Default::default() });
    for (i, pg) in prj.pages.iter_mut().enumerate() {
        pg.id = 100 + i as u64;
    }
    prj.pages[1].locked = true;
    let held: BTreeSet<u64> = [102].into();
    let found = of_symbol_type(&prj, "heater", &held);
    assert_eq!((found.placed, found.released_pages, found.released, found.held), (vec![(0, 1), (0, 2)], vec![101], 1, 1));
    let done = replace_symbol_for_all(&mut prj, "heater", "lamp", &held).unwrap();
    assert_eq!(done, ReplacedForAll { replaced: 2, released: 1, generated: 0, held: 1 });
    let drawn: Vec<&str> = prj.pages.iter().flat_map(|p| p.symbols.iter().map(|s| s.sym.as_str())).collect();
    assert_eq!(drawn, ["lamp", "lamp", "lamp", "heater", "heater"]);
    // Nothing left to change: the released page refuses, an unknown symbol is named.
    let before = prj.clone();
    let err = replace_symbol_for_all(&mut prj, "heater", "lamp", &held).unwrap_err();
    assert!(err.contains("released pages"), "{err}");
    assert!(replace_symbol_for_all(&mut prj, "lamp", "no_such_symbol", &held).unwrap_err().contains("no_such_symbol"));
    assert_eq!(prj, before);
}

#[test]
fn copying_a_symbol_twice_gives_two_names() {
    use openecraft_core::model::SymbolInst;
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 1, sym: "heater".into(), pins: vec!["1".into(), "2".into()], ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 2, sym: "heater".into(), pins: vec!["1".into(), "2".into()], ..Default::default() });
    copy_symbol_to_project(&mut prj, 0, &[1]).unwrap();
    copy_symbol_to_project(&mut prj, 0, &[2]).unwrap();
    let names: Vec<&str> = prj.symbols.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["Heating element (copy)", "Heating element (copy) 2"]);
}
