use openecraft_core::plc_hw::*;
use openecraft_core::sample::demo_project;

pub use openecraft_core::devdesc::BusKind;
use openecraft_core::model::*;

fn messages(prj: &Project) -> Vec<String> {
    problems(prj).into_iter().map(|i| i.message()).collect()
}

/// Controller and two remote I/O stations on one bus system of `kind`.
fn line(kind: BusKind) -> Project {
    let mut prj = demo_project();
    let bus = prj.new_id();
    prj.plc.networks.push(BusSystem { id: bus, name: "NET".into(), kind, subnet: String::new() });
    prj.plc.stations.push(Station { name: "CPU".into(), tag: "-A0".into(), bus, ..Default::default() });
    for n in ["ET1", "ET2"] {
        prj.plc.stations.push(Station { name: n.into(), kind: StationKind::IoDevice, controller_name: "CPU".into(), bus, ..Default::default() });
    }
    prj.upgrade_plc_ids();
    prj
}

#[test]
fn bus_cables_are_created_and_checked() {
    let mut prj = line(BusKind::Profinet);
    let res = auto_configure(&mut prj, true);
    assert_eq!((res.connections, res.cables), (2, 2));
    let c = &prj.plc.connections[0];
    let cable = prj.cable(&c.cable).unwrap().clone();
    assert_eq!((cable.tag.as_str(), cable.bus, cable.cores.as_str()), ("-W2", Some(BusKind::Profinet), "TD+ TD- RD+ RD-"));
    assert_eq!(cable.description, "-A0:X1 P2 - ET1:X1 P1");
    assert!(messages(&prj).is_empty(), "{:?}", messages(&prj));
    assert_eq!(create_cables(&mut prj), 0, "all connections have a cable");

    // Cable reports list the ports as ends and every core.
    let an = openecraft_analysis::checked_analysis(&prj);
    let overview = &an.report(&prj, ReportKind::CableOverview).unwrap();
    let row = overview.rows.iter().find(|r| r[0] == "-W2").unwrap();
    assert_eq!((row[2].as_str(), row[5].as_str(), row[6].as_str()), ("4/4", "-A0:X1 P2", "ET1:X1 P1"));
    let diagram = &an.report(&prj, ReportKind::CableDiagram).unwrap();
    assert_eq!(diagram.rows.iter().filter(|r| r[0] == "-W2").count(), 4);

    // Wrong cable kind, one cable for two links, missing cable.
    prj.cables.iter_mut().find(|x| x.tag == "-W2").unwrap().bus = Some(BusKind::ProfibusDp);
    prj.plc.connections[1].cable = "-W2".into();
    let m = messages(&prj);
    assert!(m.iter().any(|x| x == "Cable -W2 is a PROFIBUS DP cable on a PROFINET connection"), "{m:?}");
    assert!(m.iter().any(|x| x == "Cable -W2 is used for 2 bus connections"), "{m:?}");
    prj.plc.connections[1].cable = "-W99".into();
    assert!(messages(&prj).iter().any(|x| x == "Bus connection ET1:X1 P2 - ET2:X1 P1: cable -W99 does not exist"));

    // Renaming and deleting a cable follow on the connections.
    openecraft_core::ops::rename_cable(&mut prj, "-W2", "-W20");
    assert_eq!(prj.plc.connections[0].cable, "-W20");
    let i = prj.cables.iter().position(|x| x.tag == "-W2").unwrap();
    prj.cables[i].tag = "-W20".into();
    openecraft_core::ops::remove_cable(&mut prj, i);
    assert!(prj.plc.connections[0].cable.is_empty());
}
