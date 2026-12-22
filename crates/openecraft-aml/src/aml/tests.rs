use super::*;
use crate::sample::demo_project;

fn configured() -> Project {
    let mut prj = demo_project();
    let (cpu, et1) = (prj.new_id(), prj.new_id());
    prj.plc.stations.push(Station { id: cpu, name: "CPU".into(), tag: "-A0".into(), device: "GEN.CPU-PN".into(), ..Default::default() });
    prj.plc.stations.push(Station { id: et1, name: "ET1".into(), kind: StationKind::IoDevice, device: "GEN.IM-PN".into(), comment: "Remote <I/O>".into(), ..Default::default() });
    prj.plc_cards.insert("-A1".into(), PlcCard { station: cpu, ..Default::default() });
    prj.plc_cards.insert("-A2".into(), PlcCard { station: et1, ..Default::default() });
    plc_hw::auto_configure(&mut prj, false);
    prj.plc.connections[0].cable = "-W10".into();
    prj
}

#[test]
fn export_has_devices_modules_subnets_and_tags() {
    let prj = configured();
    let text = export(&prj, &Netlist::build(&prj, true));
    let root = xml::parse(&text).unwrap();
    assert_eq!(root.attr("SchemaVersion"), Some("2.15"));
    let devices: Vec<&Element> = root.descendants("InternalElement").into_iter().filter(|e| role_of(e) == "Device").collect();
    assert_eq!(devices.iter().map(|d| d.attr("Name").unwrap()).collect::<Vec<_>>(), ["CPU", "ET1"]);
    let di = root.descendants("InternalElement").into_iter().find(|e| e.attr("Name") == Some("-A1")).unwrap();
    assert_eq!(number(di, "PositionNumber"), Some(2));
    assert_eq!(value(di, "TypeIdentifier").as_deref(), Some("OrderNumber:PLC-DI16"));
    assert_eq!(io_ranges(di), [(true, 0, 2)]);
    let subnet = root.descendants("InternalElement").into_iter().find(|e| role_of(e) == "Subnet").unwrap();
    assert_eq!(subnet.children("InternalLink").count(), 3, "two node links, one port link");
    let tags = root.descendants("InternalElement").into_iter().filter(|e| role_of(e) == "Tag").count();
    assert_eq!(tags, 5);
    assert!(text.contains("Remote &lt;I/O&gt;"));
}

#[test]
fn round_trip_into_an_empty_configuration() {
    let prj = configured();
    let text = export(&prj, &Netlist::build(&prj, true));
    let mut copy = demo_project();
    for pg in &mut copy.pages {
        for s in pg.symbols.iter_mut().filter(|s| s.tag == "-A1") {
            s.function_text = "old".into();
        }
    }
    let res = import(&mut copy, &text).unwrap();
    assert_eq!((res.stations, res.modules, res.networks, res.connections), (2, 2, 1, 1));
    assert_eq!(res.texts, 3, "texts of -A1 come back from the tag table");
    // The IDs are each project's own: compared by name.
    let (a, b) = (prj.plc.by_name(), copy.plc.by_name());
    assert_eq!((&b.stations, &b.networks, &b.connections), (&a.stations, &a.networks, &a.connections));
    for card in ["-A1", "-A2"] {
        let (a, b) = (prj.plc.card_named(&prj.plc_cards[card]), copy.plc.card_named(&copy.plc_cards[card]));
        assert_eq!((&a.station_name, &a.rack_number, &a.slot, a.start_byte, a.output_byte), (&b.station_name, &b.rack_number, &b.slot, b.start_byte, b.output_byte));
    }
    assert!(copy.plc.descriptions.is_empty(), "all order numbers are known");
    assert!(plc_hw::problems(&copy).is_empty(), "{:?}", plc_hw::problems(&copy).iter().map(|i| i.message()).collect::<Vec<_>>());
}

const TIA_EXPORT: &str = r#"<CAEXFile FileName="x.aml" SchemaVersion="2.15">
 <InstanceHierarchy Name="Project">
  <InternalElement ID="d1" Name="PLC_1">
   <InternalElement ID="r1" Name="Rack_0">
    <Attribute Name="TypeIdentifier"><Value>System:Rack.S71500</Value></Attribute>
    <InternalElement ID="c1" Name="PLC_1">
     <Attribute Name="PositionNumber"><Value>1</Value></Attribute>
     <Attribute Name="TypeIdentifier"><Value>OrderNumber:6ES7 515-2AM02-0AB0/V2.9</Value></Attribute>
     <InternalElement ID="if1" Name="PROFINET interface_1">
      <Attribute Name="NetworkAddress"><Value>192.168.0.10</Value></Attribute>
      <ExternalInterface ID="n1" Name="Node" RefBaseClassPath="AutomationProjectConfigurationInterfaceClassLib/LogicalEndPoint" />
      <InternalElement ID="p1" Name="Port_1">
       <ExternalInterface ID="pi1" Name="CommunicationPortInterface" RefBaseClassPath="CommunicationInterfaceClassLib/CommunicationPortInterface" />
      </InternalElement>
     </InternalElement>
    </InternalElement>
    <InternalElement ID="m1" Name="DI 32x24VDC HF_1">
     <Attribute Name="PositionNumber"><Value>2</Value></Attribute>
     <Attribute Name="TypeIdentifier"><Value>OrderNumber:6ES7 521-1BL00-0AB0/V2.2</Value></Attribute>
     <Attribute Name="Address"><Attribute Name="1">
      <Attribute Name="StartAddress"><Value>10</Value></Attribute><Attribute Name="Length"><Value>32</Value></Attribute><Attribute Name="IoType"><Value>Input</Value></Attribute>
     </Attribute></Attribute>
    </InternalElement>
   </InternalElement>
   <RoleRequirements RefBaseRoleClassPath="AutomationProjectConfigurationRoleClassLib/Device" />
  </InternalElement>
  <InternalElement ID="s1" Name="PN/IE_1">
   <Attribute Name="Type"><Value>Ethernet</Value></Attribute>
   <ExternalInterface ID="sn" Name="LogicalEndPoint" RefBaseClassPath="AutomationProjectConfigurationInterfaceClassLib/LogicalEndPoint" />
   <InternalLink Name="Link" RefPartnerSideA="if1:Node" RefPartnerSideB="s1:LogicalEndPoint" />
   <RoleRequirements RefBaseRoleClassPath="AutomationProjectConfigurationRoleClassLib/Subnet" />
  </InternalElement>
 </InstanceHierarchy>
</CAEXFile>"#;

#[test]
fn foreign_files_with_unknown_hardware() {
    // Layout of a TIA Portal export: rack as system type, ports as device items,
    // CAEX 2.15 links with `ID:Interface` references.
    let text = TIA_EXPORT;
    let mut prj = Project::default();
    let res = import(&mut prj, text).unwrap();
    assert_eq!((res.stations, res.modules, res.networks), (1, 1, 1));
    let st = &prj.plc.stations[0];
    assert_eq!((st.name.as_str(), st.kind, prj.plc.bus_name(st.bus), st.address.as_str()), ("PLC_1", StationKind::Controller, "PN/IE_1", "192.168.0.10"));
    assert_eq!(st.device, "6ES7 515-2AM02-0AB0");
    let card = &prj.plc_cards["DI 32x24VDC HF_1"];
    assert_eq!((card.slot.as_str(), card.start_byte, card.device.as_str()), ("2", 10, "6ES7 521-1BL00-0AB0"));
    let di = plc_hw::find_description(&prj, &card.device).unwrap();
    assert_eq!((di.kind, di.inputs, di.input_bytes), (ModuleKind::DigitalInput, 32, 4));
    assert_eq!(plc_hw::find_description(&prj, &st.device).unwrap().ports[0].name, "Port_1");
    assert!(import(&mut prj, "<Root/>").is_err());
}

/// Roadmap 2.30 PR 4: the stored address areas of a card move with the start byte the file gives.
#[test]
fn an_import_moves_the_stored_address_areas_with_the_start_bytes() {
    let mut prj = Project::default();
    let mut card = PlcCard::default();
    card.set_areas(vec![plc_hw::AddressArea::new(true, 0, 32)]);
    prj.plc_cards.insert("DI 32x24VDC HF_1".into(), card);
    import(&mut prj, TIA_EXPORT).unwrap();
    let card = &prj.plc_cards["DI 32x24VDC HF_1"];
    assert_eq!((card.start_byte, card.areas.clone()), (10, vec![plc_hw::AddressArea::new(true, 10, 32)]));
}

/// The comments of two analog channels of an EPLAN macro card go out to AutomationML and come back.
#[test]
fn function_texts_of_a_macro_card_survive_automationml() {
    use crate::netlist::Netlist;
    use openecraft_core::{ops, plc, symlib::ema};
    let source = r#"<EplanPxfRoot Name="Analog" Type="WindowMacro"><MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0">
    <ESymLib ID="0" Name="SPECIAL"/><O4><O26>
    <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="3" A1383="7" A185="9" A186="U1-"><S61x183 A1061="1"/><P11 P20407="AI Standard Channel 1.Value"/><S40x1201 A762="8/0"/></O17>
    <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="4" A185="1" A186="U1+"><S61x183 A1061="1"/><P11 P20405="INT" P20407="AI Standard Channel 1.Value"/></O17>
    </O26></O4></MacroVariant></EplanPxfRoot>"#;
    let vs = ema::decode(source).unwrap();
    let mut prj = Project::new_default();
    ema::import_project(&mut prj, &vs);
    let def = prj.symbol(&vs[0].symbol.key).unwrap();
    let s = ops::new_symbol(&mut prj, 0, &Default::default(), &def, openecraft_core::geom::p(40., 40.), 0, false);
    let tag = s.tag.clone();
    prj.pages[0].symbols.push(s);
    plc::readdress(&mut prj, &tag);
    let mut second = prj.pages[0].symbols[0].clone();
    second.id = prj.new_id();
    second.tag = "-A2".into();
    second.function_text = "Pressure".into();
    prj.pages[0].symbols[0].function_text = "Temperature".into();
    prj.pages[0].symbols.push(second);
    plc_hw::auto_configure(&mut prj, false);
    let aml = export(&prj, &Netlist::build(&prj, true));
    for s in &mut prj.pages[0].symbols {
        s.function_text.clear();
    }
    assert_eq!(import(&mut prj, &aml).unwrap().texts, 2);
    assert_eq!(prj.pages[0].symbols[0].function_text, "Temperature");
    assert_eq!(prj.pages[0].symbols[1].function_text, "Pressure");
}

#[test]
fn an_import_is_proposed_first_and_finds_renamed_cards_by_their_id() {
    let prj = configured();
    let text = export(&prj, &Netlist::build(&prj, true));
    let mut copy = demo_project();
    let p = propose(&copy, &text).unwrap();
    assert!(p.whole && p.system == SYSTEM);
    let keys = |k: Kind| p.rows.iter().filter(|r| r.kind == k).map(|r| (r.key.as_str(), r.action)).collect::<Vec<_>>();
    assert_eq!(keys(Kind::PlcStation), [("CPU", Action::Add), ("ET1", Action::Add)]);
    assert_eq!(keys(Kind::PlcModule), [("-A1", Action::Add), ("-A2", Action::Add)]);
    assert!(p.rows.iter().filter(|r| r.kind == Kind::PlcModule).all(|r| r.records_key && !r.foreign.is_empty()), "{p:?}");
    // The rows name the stations and bus systems, never their hidden IDs.
    let fields: Vec<&str> = p.rows.iter().flat_map(|r| &r.changes).map(|c| c.field.as_str()).collect();
    assert!(!fields.iter().any(|f| ["id", "bus", "station_id", "controller_id"].contains(f)), "{fields:?}");
    let change = |key: &str, field: &str| p.rows.iter().find(|r| r.key == key).and_then(|r| r.changes.iter().find(|c| c.field == field)).map(|c| c.new.clone());
    assert_eq!((change("-A2", "station"), change("ET1", "controller")), (Some("ET1".to_string()), Some("CPU".to_string())), "{p:?}");
    assert!(copy.plc.stations.is_empty() && copy.plc_cards.is_empty(), "a proposal changes nothing");

    import(&mut copy, &text).unwrap();
    let a1 = copy.device_id("-A1").unwrap();
    assert!(copy.foreign_keys.foreign(SYSTEM, a1).is_some(), "the card remembers its element");
    assert!(propose(&copy, &text).unwrap().rows.iter().all(|r| r.action == Action::Unchanged || r.kind != Kind::PlcModule), "nothing new the second time");

    // Renamed here: the next import finds the card by its ID instead of adding -A1 again.
    openecraft_core::ops::rename_device(&mut copy, "-A1", "-A9");
    copy.sync_device_ids();
    let res = import(&mut copy, &text).unwrap();
    assert_eq!(res.recognized, 1);
    assert!(copy.plc_cards.contains_key("-A9") && !copy.plc_cards.contains_key("-A1"));
}

#[test]
fn the_own_export_of_a_project_finds_its_renamed_cards_without_stored_keys() {
    let mut prj = configured();
    prj.info.id = "0190c5d2-1111-7000-8000-000000000001".into();
    prj.sync_device_ids();
    let text = export(&prj, &Netlist::build(&prj, true));
    let a1 = prj.device_id("-A1").unwrap();
    assert!(text.contains(&format!("ID=\"{}\" Name=\"-A1\"", prj.guid(a1))), "the card's ID is the GUID of its device");
    let mut renamed = configured();
    renamed.info.id = "0190c5d2-1111-7000-8000-000000000002".into();
    renamed.sync_device_ids();
    assert_ne!(export(&renamed, &Netlist::build(&renamed, true)), text, "another project, other IDs");
    // Without an ID the GUIDs would be those of every such project: the name based ones stay.
    let mut plain = configured();
    plain.sync_device_ids();
    let plain_a1 = plain.device_id("-A1").unwrap();
    assert!(!export(&plain, &Netlist::build(&plain, true)).contains(&plain.guid(plain_a1)));

    openecraft_core::ops::rename_device(&mut prj, "-A1", "-A9");
    prj.sync_device_ids();
    let keys = prj.foreign_keys.clone();
    let res = import(&mut prj, &text).unwrap();
    assert_eq!(res.recognized, 1);
    assert!(prj.plc_cards.contains_key("-A9") && !prj.plc_cards.contains_key("-A1"));
    assert_eq!(prj.foreign_keys, keys, "its own IDs are no keys to store");
}
