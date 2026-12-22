use super::*;
use crate::{default_catalog, FnKind};
use crate::portal::catalog_id;
use crate::productgroups::group_id;

#[test]
fn bundled_catalogs_are_consistent() {
    let bundles = all().unwrap();
    assert_eq!(bundles.len(), FILES.len());
    let generic = default_catalog();
    let mut numbers: Vec<String> = generic.iter().map(|p| p.number.clone()).collect();
    for (bundle, id) in bundles.iter().zip(ids()) {
        let c = &bundle.catalog;
        assert_eq!((c.id.as_str(), catalog_id(id)), (id, id.to_string()));
        assert!(!c.manufacturer.is_empty() && !c.version.is_empty() && !bundle.parts.is_empty(), "{id}");
        for p in &bundle.parts {
            assert!(!numbers.contains(&p.number), "duplicate {}", p.number);
            numbers.push(p.number.clone());
            // MANUFACTURER.ORDER, or a number made from the type if the order number is unknown.
            let (prefix, rest) = p.number.split_once('.').unwrap_or_default();
            assert!(!prefix.is_empty() && (rest == p.order_number || p.order_number.is_empty()), "{}: number is not MANUFACTURER.ORDER", p.number);
            assert!(!rest.is_empty() && !rest.contains(['/', ' ']), "{}: number", p.number);
            assert_eq!(p.manufacturer, c.manufacturer, "{}", p.number);
            assert_eq!(p.catalog, c.id, "{}", p.number);
            assert!(group_id(&p.group).is_some(), "{}: unknown group {}", p.number, p.group);
            // Mounting material (ducts) is placed without a device tag.
            let mounting = p.group == "Mounting";
            assert!(!p.description.is_empty() && (mounting || !p.identifier.is_empty()), "{}", p.number);
            // Terminals take their designation from the device tag; accessories have no functions.
            assert!(p.functions.iter().all(|f| f.kind == FnKind::Terminal || !f.pin_list().is_empty()), "{}: function template", p.number);
            assert!(!p.functions.is_empty() || mounting || matches!(p.subgroup.as_str(), "Accessories" | "End bracket"), "{}: no functions", p.number);
            // Accessories pair with parts of their catalog or of the generic one (a
            // module carrying the transformers the distribution system operator brings).
            for a in p.accessories.iter().chain(&p.fits) {
                assert!(bundle.parts.iter().chain(&generic).any(|q| &q.number == a), "{}: accessory {a} missing", p.number);
            }
            assert!(!p.accessory || !crate::accessory::mains_of(bundle.parts.iter().chain(&generic), p).is_empty(), "{}: accessory fits nothing", p.number);
            // Every part with dimensions has a generated model, mounting material too.
            assert_eq!(p.model_3d.is_some(), p.width > 0.0 && p.height > 0.0 && p.depth > 0.0, "{}: generated model", p.number);
            // Units are written alike in every catalog (the facets list each spelling).
            let texts = format!("{} {}", p.description, p.tech_data);
            assert!(!texts.contains(" mm2") && !texts.contains(".0 mm²"), "{}: write cross-sections as 2.5 mm²", p.number);
        }
    }
}

#[test]
fn unknown_catalogs_are_refused() {
    let err = load("nobody").unwrap_err();
    assert!(err.contains("siemens"), "{err}");
    assert_eq!(load("SIEMENS").unwrap().catalog.id, "siemens");
}

#[test]
fn victron_devices_are_wall_mountable() {
    let victron = load("victron").unwrap();
    let wall: Vec<&str> = victron.parts.iter().filter(|p| p.wall_mountable()).map(|p| p.number.as_str()).collect();
    assert!(wall.contains(&"VIC.PMP482305012") && wall.contains(&"VIC.SCC115035210"), "{wall:?}");
    // The BMV-712 display goes into a front panel.
    let bmv = victron.parts.iter().find(|p| p.number == "VIC.BAM030712000").unwrap();
    assert!(!bmv.wall_mountable() && !bmv.mounting_data.door_cutouts.is_empty());
    assert!(victron.parts.iter().all(|p| p.model_3d.is_some()));
}

#[test]
fn hager_signal_contact_fits_several_rccbs() {
    let hager = load("hager").unwrap();
    let cz = hager.parts.iter().find(|p| p.number == "HAG.CZ001").unwrap();
    assert!(cz.accessory && cz.accessory_mount == crate::AccessoryMount::Left);
    let mains: Vec<&str> = crate::accessory::mains_of(&hager.parts, cz).iter().map(|p| p.number.as_str()).collect();
    assert_eq!(mains, ["HAG.CCA216D", "HAG.CDA440D", "HAG.CDA463D"]);
}

#[test]
fn hager_breaker_and_fuse_switch_take_their_accessories() {
    let hager = load("hager").unwrap();
    let get = |n: &str| hager.parts.iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"));
    // The coupling switch of the grid protection: motor operator in front, release
    // and auxiliary switch in its slots.
    let breaker = get("HAG.HNT161GR");
    let mounts: Vec<(&str, crate::AccessoryMount)> =
        crate::accessory::accessories_of(&hager.parts, breaker).iter().map(|p| (p.number.as_str(), p.accessory_mount)).collect();
    use crate::AccessoryMount::*;
    // The 230 V release of the P630 fits the P250 too (it names both).
    assert_eq!(mounts, [("HAG.HXT041H", Front), ("HAG.HXA011H", Inside), ("HAG.HXA021H", Inside), ("HAG.HXA014H", Inside)]);
    // The NH1 fuse switch disconnector stands on its univers N module.
    let module = get("HAG.UE31E1B");
    assert_eq!(module.accessory_mount, Behind);
    assert!(crate::accessory::fits(module, get("HAG.LT153")));
    // The cabinet comes with its plinth.
    assert_eq!(get("HAG.FR25S2").tech_value("Plinth"), Some("200"));
    // The current transformers clip in behind the poles of the NH1 - NH3 strips.
    let ct = get("HAG.LVZW150");
    assert_eq!(ct.accessory_mount, Behind);
    let strips: Vec<&str> = crate::accessory::mains_of(&hager.parts, ct).iter().map(|p| p.number.as_str()).collect();
    assert_eq!(strips, ["HAG.LVSG1CPX", "HAG.LVSG2CPX", "HAG.LVSG3CPX"]);
}

#[test]
fn striebel_john_wall_cabinets_take_the_panels_of_their_size() {
    let sj = load("striebel_john").unwrap();
    let get = |n: &str| sj.parts.iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"));
    let cabinet = get("SJ.2CPX052032R9999");
    assert_eq!((cabinet.type_number.as_str(), cabinet.width, cabinet.height, cabinet.depth), ("A37", 800.0, 1100.0, 215.0));
    assert_eq!((cabinet.tech_value("Fields"), cabinet.tech_value("Rows"), cabinet.tech_value("EAN")), (Some("3"), Some("7"), Some("4011617520320")));
    // The cabinets of 5 to 9 rows and 1 to 5 field widths, 150 mm a row and 250 mm a field.
    let cabinets: Vec<&Part> = sj.parts.iter().filter(|p| p.subgroup == "Enclosure").collect();
    assert_eq!(cabinets.len(), 25);
    let number = |p: &Part, key: &str| -> f32 { p.tech_value(key).unwrap_or_else(|| panic!("{}: {key}", p.number)).parse().unwrap() };
    for c in &cabinets {
        assert_eq!((c.width, c.height, c.depth), (250.0 * number(c, "Fields") + 50.0, 150.0 * number(c, "Rows") + 50.0, 215.0), "{}", c.number);
        assert!(c.wall_mountable() || c.mounting == "Wall", "{}", c.number);
    }
    // A panel fits the cabinets of its rows that are at least as wide as it is, and no other.
    let panels: Vec<&Part> = sj.parts.iter().filter(|p| p.subgroup.ends_with(" panel")).collect();
    for p in &panels {
        let (rows, fields) = (number(p, "Rows"), number(p, "Fields"));
        assert!((5.0..=9.0).contains(&rows) && (1.0..=3.0).contains(&fields), "{}", p.number);
        assert!(p.width == 0.0 || (p.width, p.height) == (250.0 * fields, 150.0 * rows), "{}", p.number);
        for c in &cabinets {
            let fits = number(c, "Rows") == rows && number(c, "Fields") >= fields;
            assert_eq!(crate::accessory::fits(p, c), fits, "{} in {}", p.type_number, c.type_number);
        }
    }
    // Every other part fits a cabinet; the cabinet of 3 fields and 7 rows takes all that is not a panel of another height.
    let accessories = crate::accessory::accessories_of(&sj.parts, cabinet);
    let others = panels.iter().filter(|p| p.tech_value("Rows") != Some("7")).count();
    assert_eq!(accessories.len(), sj.parts.len() - cabinets.len() - others);
    let panels_of = |t: &str| crate::accessory::accessories_of(&sj.parts, sj.parts.iter().find(|p| p.type_number == t).unwrap()).iter().filter(|p| p.subgroup.ends_with(" panel")).count();
    assert_eq!((panels_of("A15"), panels_of("A16"), panels_of("A18"), panels_of("A19"), panels_of("A39")), (2, 8, 1, 71, 93));
    // The complete meter panels: wired, for electronic meters or with 3-point mounting.
    let meters = |fields: &str| panels.iter().filter(|p| p.subgroup == "Meter panel" && p.tech_value("Rows") == Some("7") && p.tech_value("Fields") == Some(fields)).count();
    assert_eq!((meters("1"), meters("2"), meters("3")), (46, 46, 14));
    let complete = get("SJ.2CPX054079R9999");
    assert_eq!((complete.type_number.as_str(), complete.width, complete.tech_value("Meter places")), ("BF37B6", 750.0, Some("6 (eHZ, BKE-I)")));
    assert!(complete.model_3d.is_some() && complete.description.contains("complete and wired"));
    assert_eq!(get("SJ.2CPX037639R9999").type_number, "1V3A");
    assert_eq!((get("SJ.2CPX052404R9999").type_number.as_str(), get("SJ.2CPX052404R9999").tech_value("Fields")), ("CR37", Some("3")));
    let meter = get("SJ.2CPX054061R9999");
    assert_eq!((meter.width, meter.height, meter.depth, meter.model_3d.is_some()), (250.0, 1050.0, 160.0, true));
    assert!(sj.parts.iter().all(|p| p.price > 0.0 && p.tech_value("EAN").is_none_or(|e| e.len() == 13)));
}

#[test]
fn room_outlets_and_manifolds_go_on_the_wall_with_their_nozzles() {
    let gira = load("gira").unwrap();
    let socket = gira.parts.iter().find(|p| p.number == "GIRA.418803").unwrap();
    assert!(socket.wall_mountable() && socket.model_3d.is_some());
    assert_eq!(socket.tech_value("Mounting height"), Some("300 mm"));
    let frame = gira.parts.iter().find(|p| p.number == "GIRA.021103").unwrap();
    assert!(frame.accessory && crate::accessory::mains_of(&gira.parts, frame).len() >= 4, "the frame fits the inserts");
    let mdt = load("mdt").unwrap();
    assert!(mdt.parts.iter().filter(|p| p.wall_mountable()).count() >= 4, "push buttons and room controller");
    // A manifold of COSMO: flow and return in, each circuit out downwards.
    let cosmo = load("cosmo").unwrap();
    let hkv = cosmo.parts.iter().find(|p| p.number == "COSMO.CVS6").unwrap();
    let nozzles = crate::nozzles(hkv);
    assert_eq!(nozzles.len(), 2 + 2 * 6);
    assert_eq!((nozzles[0].pin.as_str(), nozzles[13].pin.as_str()), ("F", "R6"));
    assert!(nozzles[2..].iter().all(|n| n.dir[1] < -0.9 && n.at[1].abs() < 0.5), "the circuits leave downwards");
    assert!(cosmo.parts.iter().any(|p| p.number == "COSMO.CVB9N") && cosmo.parts.iter().any(|p| p.number == "COSMO.CBRTLTH"));
    // The generic manifolds for 2 to 12 circuits.
    let generic = default_catalog();
    let n = generic.iter().filter(|p| p.subgroup == "Heating circuit manifold").count();
    assert_eq!(n, 11);
}

#[test]
fn pv_modules_of_longi_and_jinko_go_on_the_roof() {
    for (id, n) in [("longi", 3), ("jinko", 3)] {
        let c = load(id).unwrap();
        let modules: Vec<&Part> = c.parts.iter().filter(|p| p.subgroup == "PV module").collect();
        assert_eq!(modules.len(), n, "{id}");
        for p in modules {
            assert_eq!((p.width, p.height, p.depth, p.mounting.as_str()), (1134.0, 1722.0, 30.0, "Roof"), "{}", p.number);
            assert!(p.power.ends_with(" Wp") && p.tech_value("Open-circuit voltage").is_some() && p.functions[0].kind == FnKind::PvGenerator, "{}", p.number);
        }
    }
    let longi = load("longi").unwrap();
    let p = longi.parts.iter().find(|p| p.number == "LONGI.LR5-54HTH-430M").unwrap();
    assert_eq!((p.power.as_str(), p.tech_value("Short-circuit current")), ("430 Wp", Some("14.15 A")));
    // The generic mounting: the rail and the bases carry their hooks, clamps, earthing
    // clamps and ballast.
    let generic = default_catalog();
    let rail = generic.iter().find(|p| p.number == "GEN.PV-RAIL-40").unwrap();
    assert_eq!(rail.accessories.len(), 5);
    for a in &rail.accessories {
        let acc = generic.iter().find(|p| &p.number == a).unwrap();
        assert!(acc.accessory && crate::accessory::mains_of(&generic, acc).iter().any(|m| m.number == rail.number), "{a}");
    }
}

#[test]
fn bundled_catalogs_have_logos() {
    for b in all().unwrap() {
        let svg = b.logo.unwrap_or_else(|| panic!("{}: no logo in catalogs/logos", b.catalog.id));
        let id = &b.catalog.id;
        assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"), "{id}");
        assert!(svg.contains(&format!("<title>{}</title>", b.catalog.manufacturer.replace('&', "&amp;"))), "{id}: the logo names the manufacturer");
        assert!(svg.len() < 64 * 1024, "{id}: {} bytes", svg.len());
        assert!(b.catalog.logo.is_none(), "the server sets the logo's file");
        // Nothing that runs or loads anything: no scripts, no event handlers, links only
        // inside the file or to embedded images.
        let lower = svg.to_lowercase();
        assert!(!lower.contains("<script") && !lower.contains("javascript:") && !lower.contains("<foreignobject"), "{id}");
        let handler = |w: &str| w.split_once('=').is_some_and(|(name, _)| name.len() > 2 && name.starts_with("on") && name.chars().all(|c| c.is_ascii_lowercase()));
        assert!(!lower.split_whitespace().any(handler), "{id}: event handler");
        for (i, _) in lower.match_indices("href=\"") {
            let target = &lower[i + 6..];
            assert!(target.starts_with('#') || target.starts_with("data:image/"), "{id}: link {}", &target[..target.len().min(40)]);
        }
    }
    assert_eq!(LOGOS.len(), FILES.len());
}

#[test]
fn luminaires_go_on_ceilings_and_walls_with_their_data() {
    for (id, n) in [("ledvance", 7), ("signify", 4)] {
        let b = load(id).unwrap();
        assert_eq!(b.parts.len(), n, "{id}");
        for p in &b.parts {
            assert!(p.wall_mountable() && p.model_3d.is_some(), "{}", p.number);
            assert!(p.tech_value("Luminous flux").is_some_and(|v| v.ends_with(" lm")), "{}", p.number);
            assert!(p.tech_value("EAN").is_some_and(|v| v.len() == 13), "{}", p.number);
            let ceiling = p.tech_value("Ceiling mounting") == Some("yes");
            assert!(ceiling || p.tech_value("Mounting height").is_some(), "{}: ceiling or a height on the wall", p.number);
        }
    }
    let ledvance = load("ledvance").unwrap();
    let downlight = ledvance.parts.iter().find(|p| p.number == "LDV.4058075079052").unwrap();
    assert_eq!((downlight.width, downlight.depth, downlight.tech_value("Cut-out")), (169.0, 30.0, Some("155 mm")));
    assert!(ledvance.parts.iter().any(|p| p.subgroup == "Emergency light"));
}

#[test]
fn cee_sockets_cooker_boxes_junction_boxes_and_connectors_for_the_installation() {
    let get = |id: &str, n: &str| load(id).unwrap().parts.into_iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"));
    // CEE sockets of Mennekes: five poles on the wall at 1.05 m, modelled as CEE sockets.
    for n in ["MEN.27005", "MEN.5515", "MEN.7233"] {
        let p = get("mennekes", n);
        assert!(p.wall_mountable() && p.subgroup == "Socket outlet" && p.model_3d.is_some(), "{n}");
        assert_eq!(p.functions[0].pin_list().len(), 5, "{n}");
        assert_eq!(p.tech_value("Mounting height"), Some("1050 mm"));
    }
    assert_eq!(get("mennekes", "MEN.7233").current, "32 A");
    // The cooker connection box of Merten, flush-mounted.
    let herd = get("merten", "MER.520427");
    assert_eq!((herd.subgroup.as_str(), herd.width, herd.depth), ("Device connection box", 86.0, 42.0));
    // Spelsberg junction boxes are enclosures for the WAGO connectors inside.
    let abox = get("spelsberg", "SPE.81040001");
    assert_eq!((abox.width, abox.height, abox.depth), (152.0, 152.0, 80.0));
    assert_eq!(abox.tech_value("Junction box enclosure"), Some("yes"));
    let wago = get("wago", "WAGO.221-415");
    assert_eq!((wago.subgroup.as_str(), wago.tech_value("Conductors")), ("Splicing connector", Some("5")));
}

#[test]
fn devices_on_busbars_have_their_datasheet_sizes() {
    // Width, height and depth of the Hager product data sheets: what sits on the bars
    // of a busbar system in the examples.
    let parts = default_parts();
    for (number, size) in [
        ("HAG.LT0057", [53.0, 214.0, 106.0]),
        ("HAG.LT056", [106.0, 206.0, 104.0]),
        ("HAG.LT153", [184.0, 306.0, 110.0]),
        ("HAG.LT253", [210.0, 306.0, 130.0]),
        ("HAG.LVSG00RPX", [50.0, 671.0, 123.0]),
        ("HAG.LVSG1CPX", [100.0, 671.0, 190.0]),
        ("HAG.LVSG2CPX", [100.0, 671.0, 190.0]),
        ("HAG.LVSG3CPX", [100.0, 671.0, 190.0]),
        ("HAG.KS30C", [41.0, 51.0, 86.0]),
    ] {
        let p = parts.iter().find(|p| p.number == number).unwrap_or_else(|| panic!("{number}"));
        assert_eq!([p.width, p.height, p.depth], size, "{number}");
    }
}

#[test]
fn bundled_catalogs_link_to_the_manufacturer() {
    for b in all().unwrap() {
        assert!(crate::check_links(&b.catalog.links).is_ok(), "{}", b.catalog.id);
        for p in &b.parts {
            assert!(crate::check_links(&p.links).is_ok() && p.links.iter().all(|l| !l.url.contains(['{', '}'])), "{}: {:?}", p.number, p.links);
            // Each template gives a part with the field it needs a link.
            for t in b.part_links.iter().filter(|t| !t.misses_field(p)) {
                assert!(p.all_links().iter().any(|l| l.url == t.expand(p).url), "{}: {}", p.number, t.url);
            }
        }
    }
    let siemens = load("siemens").unwrap();
    let contactor = siemens.parts.iter().find(|p| p.order_number == "3RT2015-1BB41").unwrap();
    assert_eq!(contactor.links[0], crate::PartLink::new(crate::LinkKind::ProductPage, "https://sieportal.siemens.com/en-ww/products-services/detail/3RT2015-1BB41"));
    // Parts without an order number get no link that needs one.
    let weidmueller = load("weidmueller").unwrap();
    assert!(weidmueller.parts.iter().filter(|p| p.order_number.is_empty()).all(|p| p.links.is_empty()));
    let gira = load("gira").unwrap();
    assert_eq!(gira.parts[0].datasheet_url(), format!("https://api.katalog.gira.de/api/datasheet/getPDF/de_DE/{}", gira.parts[0].order_number));
    assert!(load("dehn").unwrap().catalog.links.iter().any(|l| l.kind == crate::LinkKind::Edz));
}

/// #1071: every bundled part passes the quality gate, warnings included, checked together so
/// that a manufacturer has one spelling in all of them.
#[test]
fn bundled_catalogs_pass_the_quality_gate() {
    let parts: Vec<Part> = all().unwrap().into_iter().flat_map(|b| b.parts).collect();
    let found: Vec<String> = crate::quality::check_parts(&parts, true).into_iter().map(|(i, f)| format!("{}: {} ({})", parts[i].number, f.message, f.check)).collect();
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn a_part_gets_the_licence_of_its_catalog() {
    let bundle = load("abb").unwrap();
    assert!(!bundle.catalog.licence.is_empty());
    assert!(bundle.parts.iter().all(|p| p.licence == bundle.catalog.licence));
}
