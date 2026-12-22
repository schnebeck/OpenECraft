use super::*;

#[test]
fn bundled_profiles_read_and_overlay_the_national_rules() {
    let lib = library(&Project::default());
    assert!(countries(&lib).iter().any(|(c, _)| c == "DE"));
    let r = rules_for(&lib, "DE", "de-bayernwerk").unwrap();
    assert_eq!(r.mountings(), vec![MeterMounting::Ehz]);
    assert_eq!(r.rules.main_breaker_default, Some(35.0));
    assert!(rules_for(&lib, "", "").is_none());
}

#[test]
fn postcodes_suggest_the_operator() {
    let lib = library(&Project::default());
    let found = lookup(&lib, "DE", "10115", "");
    assert_eq!(found[0].0.id, "de-stromnetz-berlin");
    assert!(lookup(&lib, "DE", "99999", "").is_empty());
    assert_eq!(lookup(&lib, "DE", "", "Braunschweig")[0].1, Match::Town);
}

#[test]
fn a_project_without_a_grid_connection_has_no_messages() {
    assert!(problems(&Project::default()).is_empty());
}

#[test]
fn an_operator_without_a_profile_gets_one_of_its_own() {
    let lib = merged(&[]);
    let p = own_profile(&lib, "de", "Stadtwerke Groß-Gerau");
    assert_eq!((p.id.as_str(), p.country.as_str(), p.verified), ("de-stadtwerke-gross-gerau", "DE", false));
    assert!(!is_national(&p));
    let mut own = vec![p];
    own.push(own_profile(&merged(&own), "DE", "Stadtwerke Gross Gerau"));
    assert_eq!(own[1].id, "de-stadtwerke-gross-gerau-2");
    assert_eq!(own_profile(&lib, "DE", "!!").id, "de-operator");
    // The national rules apply to it.
    let r = rules_for(&merged(&own), "DE", &own[0].id).unwrap();
    assert_eq!(r.rules, r.national.unwrap().rules);
    assert_eq!(operator_named(&lib, "de", "netze bw  gmbh").map(|p| p.id.as_str()), Some("de-netze-bw"));
}

#[test]
fn the_postcode_names_the_city_operator_else_the_one_of_the_region() {
    let lib = merged(&[]);
    let ids = |code: &str, town: &str| lookup(&lib, "DE", code, town).into_iter().map(|(p, m)| (p.id.clone(), m)).collect::<Vec<_>>();
    assert_eq!(ids("20095", ""), [("de-hamburger-energienetze".to_string(), Match::Postcode)]);
    assert_eq!(ids("80331", ""), [("de-swm-infrastruktur".to_string(), Match::Postcode)]);
    // Kiel's own operator by its town; a village of the region by the region.
    assert_eq!(ids("", "Kiel")[0].1, Match::Town);
    assert_eq!(ids("24392", ""), [("de-schleswig-holstein-netz".to_string(), Match::Region)]);
    // A region shared by several operators suggests none.
    assert!(ids("44999", "").is_empty());
    let at = lookup(&lib, "AT", "1010", "");
    assert_eq!(at[0].0.id, "at-wiener-netze");
    // Every postcode lies in the ranges of one operator at most.
    for c in ["DE", "AT", "CH"] {
        for (i, a) in operators(&lib, c).iter().enumerate() {
            for b in &operators(&lib, c)[i + 1..] {
                for r in &a.postcodes {
                    let from = r.split('-').next().unwrap();
                    assert!(!b.postcodes.iter().any(|q| in_range(q, from)), "{} {} {}", a.id, b.id, r);
                }
            }
        }
    }
}

#[test]
fn the_checks_of_the_profiles_in_effect_run_national_first() {
    use crate::rules::{Check, Level, Op, Scope};
    let check = |msg: &str| Check::new(Scope::Enclosure, &[], ("part", Op::NotEmpty, ""), Level::Error, msg);
    let mut prj = Project::default();
    prj.layout.enclosures.push(Enclosure { name: "=MC".into(), ..Default::default() });
    prj.grid.country = "DE".into();
    let mut national = bundled().iter().find(|p| p.id == "de").unwrap().clone();
    national.checks.push(check("A part is named"));
    let local = Profile { id: "de-local".into(), name: "Local grid".into(), country: "DE".into(), checks: vec![check("A cabinet part is named")], ..Default::default() };
    assert!(prj.file_format() < crate::model::NEWEST_FORMAT);
    add_profiles(&mut prj, vec![national, local]);
    // The builds of 0.1.7 would drop the checks of the profiles: the project needs the newest format.
    assert_eq!(prj.file_format(), crate::model::NEWEST_FORMAT);
    let texts = |prj: &Project| problems(prj).iter().filter(|i| i.severity == Severity::Error).map(|i| i.message()).collect::<Vec<_>>();
    let name = bundled().iter().find(|p| p.id == "de").unwrap().name.clone();
    assert_eq!(texts(&prj), [format!("=MC: A part is named ({name})")]);
    prj.grid.operator = "de-local".into();
    assert_eq!(texts(&prj), [format!("=MC: A part is named ({name})"), "=MC: A cabinet part is named (Local grid)".to_string()]);
    // The profile file keeps its checks.
    assert_eq!(import(&export(&prj.grid.profiles)).unwrap(), prj.grid.profiles);
}
