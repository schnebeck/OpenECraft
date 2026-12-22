use openecraft_core::netlist::*;
use openecraft_core::model::Project;
use openecraft_core::geom::p;
use openecraft_core::model::{SymbolInst, Wire};
use openecraft_core::symlib::{UserPin, UserSymbol};


#[test]
fn parallel_core_routes_reach_connections_and_regenerated_cable_reports_without_spurs() {
    let mut prj=Project::default();
    prj.symbols.push(UserSymbol {key:"user:point".into(),pins:vec![UserPin::default()],..Default::default()});
    for (id,x) in [(1,-10.),(2,50.)] {
        prj.pages[0].symbols.push(SymbolInst {id,sym:"user:point".into(),tag:format!("-A{id}"),pos:p(x,0.),..Default::default()});
    }
    for (id,a,b) in [(8,p(-10.,0.),p(0.,0.)),(9,p(40.,0.),p(50.,0.))] {
        prj.pages[0].wires.push(Wire {id,a,b,color:"RD".into(),explicit_junctions:Some(true),..Default::default()});
    }
    for (id,a,b,core) in [(10,p(0.,0.),p(40.,0.),"OG"),(11,p(0.,0.),p(0.,20.),""),
                         (12,p(0.,20.),p(40.,20.),"WH"),(13,p(40.,20.),p(40.,0.),""),
                         (14,p(0.,0.),p(-20.,0.),""),(15,p(-20.,0.),p(-20.,20.),"BU")] {
        prj.pages[0].wires.push(Wire {id,a,b,explicit_junctions:Some(true),
            cable:if core.is_empty() {String::new()} else {"-W1".into()},core:core.into(),color:core.into(),..Default::default()});
    }
    prj.cables.push(openecraft_core::model::Cable {id:90,tag:"-W1".into(),cores:"OG WH BU".into(),..Default::default()});
    let nl=Netlist::build(&prj,true);let open=Netlist::build(&prj,false);let connections=connections(&prj,&nl,&open);
    assert_eq!(connections.len(),2);
    let by_core:std::collections::BTreeMap<_,_>=connections.iter().map(|c|(c.core.as_str(),c)).collect();
    assert_eq!(by_core.keys().copied().collect::<Vec<_>>(),["OG","WH"]);
    assert_eq!(*by_core["OG"].wires,[(0,8),(0,10),(0,9)]);
    assert_eq!(*by_core["WH"].wires,[(0,8),(0,11),(0,12),(0,13),(0,9)]);
    assert_eq!(by_core["OG"].color,"OG");assert_eq!(by_core["WH"].color,"WH");
    assert!(connections.iter().all(|c|c.route_traced && c.cable=="-W1"));
    // Two cores between the same connection points share the key; wires without a core are one connection.
    assert_eq!(connections[0].key,ConnectionKey::new((1,0),(2,0)));assert_eq!(connections[0].key,connections[1].key);
    let mut plain=prj.clone();
    for w in &mut plain.pages[0].wires {w.cable.clear();w.core.clear();}
    let (nl,open)=(Netlist::build(&plain,true),Netlist::build(&plain,false));
    let one=openecraft_core::netlist::connections(&plain,&nl,&open);
    assert_eq!(one.iter().map(|c|c.key).collect::<Vec<_>>(),[connections[0].key]);
    let analysis=openecraft_analysis::builtin_analysis(&prj);
    assert_eq!(analysis.connection(&connections[0].key),Some(&connections[0]),"the first of them");
    let report=analysis.report(&prj,openecraft_core::model::ReportKind::CableConnections).unwrap();
    for core in ["OG","WH"] {
        assert!(report.rows.iter().any(|row|row[0]=="-W1" && row[4]==core && !row[3].is_empty() && !row[5].is_empty()));
    }
}

/// The number of connections of a project.
fn count(prj: &Project) -> usize {
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    connections(prj, &nl, &open).len()
}

#[test]
fn connections_of_the_demo_and_the_examples_stay_as_before_their_wires_were_shared() {
    // Taken with the connections that cloned the wires of their net for each pair (before #1305's follow-up), when
    // their values were also compared once (#1321): a change of the examples or of what connections() finds updates
    // these numbers on purpose. Their values change with any field of a connection, so they are not pinned here.
    let expected: &[(&str, usize)] = &[
        ("demo", 34),
        ("lamp_circuit", 5),
        ("self_holding_relay", 15),
        ("star_delta_starter", 53),
        ("conveyor", 34),
        ("pneumatic_press", 16),
        ("pump_station", 50),
        ("engineering_workflow", 36),
        ("cabinet_lineup", 55),
        ("electrical_room", 59),
        ("pump_room", 59),
        ("building_services", 363),
        ("connector_handling", 59),
        ("pv_transformer_metering", 162),
        ("industrial_main_distribution", 276),
        ("plant_buildings", 59),
        ("office_building", 59),
        ("office_installation_plans", 59),
        ("mounting_planes", 15),
        ("office_lighting", 0),
        ("bench_project(60)", 1149),
    ];
    let mut all = vec![("demo", openecraft_core::sample::demo_project())];
    all.extend(openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key, (e.build)())));
    all.push(("bench_project(60)", openecraft_core::sample::bench_project(60, 1)));
    let got: Vec<(&str, usize)> = all.iter().map(|(k, prj)| (*k, count(prj))).collect();
    assert_eq!(got, expected, "{}", got.iter().map(|(k, n)| format!("(\"{k}\", {n}),\n")).collect::<String>());
}

#[test]
fn connections_of_one_net_share_its_wire_list() {
    let prj = openecraft_core::sample::bench_project(20, 1);
    let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
    let all = connections(&prj, &nl, &open);
    let untraced: Vec<_> = all.iter().filter(|c| !c.route_traced && !c.wires.is_empty()).collect();
    let lists: std::collections::HashSet<*const (usize, u64)> = untraced.iter().map(|c| c.wires.as_ptr()).collect();
    assert!(untraced.len() > 2 * lists.len(), "{} connections, {} lists", untraced.len(), lists.len());
    for (x, y) in untraced.iter().zip(&untraced[1..]) {
        assert_eq!(x.wires == y.wires, std::sync::Arc::ptr_eq(&x.wires, &y.wires), "equal lists are one");
    }
}
