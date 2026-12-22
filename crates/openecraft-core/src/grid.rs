//! The rules of the grid operators for the meter place: the technical connection
//! conditions of a country (a national profile: VDE-AR-N 4100 and the TAB in Germany)
//! and the additions of each grid operator, as data ([`Profile`]). The bundled
//! profiles are JSON files (`data/grid/*.json`); a project brings its own or changed
//! ones along ([`Grid::profiles`], [`import`]), and a company shares them on the parts
//! server as the library [`LIBRARY`].
//!
//! The project names its country, its grid operator and its site ([`Grid`]); the site's
//! postcode or town suggests the operator ([`lookup`]). [`problems`] checks the meter
//! cabinets of the project against the rules in effect: meter mountings, connection
//! point zone, room for additional devices, meter wiring, selective main circuit
//! breakers, main switches, surge arrester, transformer-rated metering above the limit
//! of direct metering, the network system, a control field and the free module
//! spaces of the distribution; then the rule-set checks a profile carries ([`Profile::checks`]).

use crate::issue::{Issue, Severity};
use crate::model::electrical::Earthing;
use crate::model::panel::Enclosure;
use crate::model::Project;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_parts::cabinet::{self, MeterMounting, PanelData, PanelRole};
use openecraft_parts::{FnKind, Part};
use std::sync::OnceLock;
pub use crate::model::grid::{Document, Grid, Network, Profile, Requirements, Site};

/// Name of the library of grid operator profiles on the parts server.
pub const LIBRARY: &str = "grid_operators";

const FILES: [&str; 2] = [include_str!("../data/grid/de.json"), include_str!("../data/grid/europe.json")];

/// The bundled profiles: the national ones and those of the grid operators.
pub fn bundled() -> &'static [Profile] {
    static ALL: OnceLock<Vec<Profile>> = OnceLock::new();
    ALL.get_or_init(|| FILES.iter().flat_map(|f| serde_json::from_str::<Vec<Profile>>(f).expect("bundled grid profiles")).collect())
}

/// True if the profile is a national one (no grid operator).
pub fn is_national(p: &Profile) -> bool {
    !p.id.contains('-')
}

/// The profiles to choose from: the bundled ones, a profile of the project in the
/// place of a bundled one of the same id, then the other ones of the project.
pub fn library(prj: &Project) -> Vec<Profile> {
    merged(&prj.grid.profiles)
}

/// The bundled profiles with `own` in the place of those of the same id.
pub fn merged(own: &[Profile]) -> Vec<Profile> {
    let mut out: Vec<Profile> = bundled().iter().map(|b| own.iter().find(|o| o.id == b.id).unwrap_or(b).clone()).collect();
    out.extend(own.iter().filter(|o| !bundled().iter().any(|b| b.id == o.id)).cloned());
    out
}

/// The countries with a national profile: (country code, name).
pub fn countries(lib: &[Profile]) -> Vec<(String, String)> {
    lib.iter().filter(|p| is_national(p)).map(|p| (p.country.clone(), p.name.clone())).collect()
}

/// The grid operators of a country.
pub fn operators<'a>(lib: &'a [Profile], country: &str) -> Vec<&'a Profile> {
    let mut v: Vec<&Profile> = lib.iter().filter(|p| !is_national(p) && p.country.eq_ignore_ascii_case(country)).collect();
    v.sort_by(|a, b| crate::model::natural_cmp(&a.name, &b.name));
    v
}

/// The rules in effect for a site: the national profile, the operator's and the
/// requirements of both.
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub national: Option<Profile>,
    pub operator: Option<Profile>,
    pub rules: Requirements,
}

impl Rules {
    /// Name of the rules for messages: the operator's, else the national one.
    pub fn name(&self) -> String {
        self.operator.as_ref().or(self.national.as_ref()).map(|p| p.name.clone()).unwrap_or_default()
    }

    /// The meter mountings allowed (both when the rules say nothing).
    pub fn mountings(&self) -> Vec<MeterMounting> {
        self.rules.meter_mountings.clone().filter(|m| !m.is_empty()).unwrap_or_else(|| MeterMounting::ALL.to_vec())
    }

    /// Every profile involved has been read in its documents.
    pub fn verified(&self) -> bool {
        self.national.iter().chain(&self.operator).all(|p| p.verified)
    }
}

/// The rules of a country and an operator (by id) out of `lib`; `None` without a
/// country.
pub fn rules_for(lib: &[Profile], country: &str, operator: &str) -> Option<Rules> {
    if country.trim().is_empty() {
        return None;
    }
    let national = lib.iter().find(|p| is_national(p) && p.country.eq_ignore_ascii_case(country.trim())).cloned();
    let operator = lib.iter().find(|p| !operator.is_empty() && p.id == operator.trim()).cloned();
    let base = national.as_ref().map(|p| p.rules.clone()).unwrap_or_default();
    let rules = operator.as_ref().map(|o| o.rules.over(&base)).unwrap_or(base);
    Some(Rules { national, operator, rules })
}

/// The rules the project follows.
pub fn rules(prj: &Project) -> Option<Rules> {
    rules_for(&library(prj), &prj.grid.country, &prj.grid.operator)
}

/// How an operator was found for a site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    Postcode,
    Town,
    /// The operator serves most places of the postcode's region.
    Region,
}

impl Match {
    pub fn key(self) -> &'static str {
        match self {
            Match::Postcode => "postcode",
            Match::Town => "town",
            Match::Region => "region",
        }
    }
}

/// The grid operators of a country that serve a postcode or a town, by their lists;
/// without one those that serve most of the postcode's region (a hint: the operator's
/// own information decides).
pub fn lookup<'a>(lib: &'a [Profile], country: &str, postcode: &str, town: &str) -> Vec<(&'a Profile, Match)> {
    let code = postcode.trim();
    let town = town.trim().to_lowercase();
    let mut out = Vec::new();
    for p in operators(lib, country) {
        if !code.is_empty() && p.postcodes.iter().any(|r| in_range(r, code)) {
            out.push((p, Match::Postcode));
        } else if !town.is_empty() && p.towns.iter().any(|t| t.to_lowercase() == town) {
            out.push((p, Match::Town));
        }
    }
    if out.is_empty() && code.len() > 2 {
        out.extend(operators(lib, country).into_iter().filter(|p| p.regions.iter().any(|r| !r.trim().is_empty() && code.starts_with(r.trim()))).map(|p| (p, Match::Region)));
    }
    out
}

/// True if postcode `code` is in range `from-to` or is the code itself.
fn in_range(range: &str, code: &str) -> bool {
    let (from, to) = range.split_once('-').map(|(a, b)| (a.trim(), b.trim())).unwrap_or((range.trim(), range.trim()));
    if from.len() != code.len() || to.len() != code.len() {
        return false;
    }
    match (from.parse::<u64>(), to.parse::<u64>(), code.parse::<u64>()) {
        (Ok(a), Ok(b), Ok(c)) => (a..=b).contains(&c),
        _ => code.eq_ignore_ascii_case(from),
    }
}

/// Profiles from a JSON file: one profile or a list of them.
pub fn import(text: &str) -> Result<Vec<Profile>, String> {
    let list = serde_json::from_str::<Vec<Profile>>(text).or_else(|_| serde_json::from_str::<Profile>(text).map(|p| vec![p])).map_err(|e| tr_fmt!("Not a valid grid operator profile file: {}", e))?;
    if let Some(p) = list.iter().find(|p| p.id.trim().is_empty() || p.country.trim().is_empty()) {
        return Err(tr_fmt!("The profile {} has no id or no country", p.name));
    }
    Ok(list)
}

pub fn export(profiles: &[Profile]) -> String {
    serde_json::to_string_pretty(profiles).unwrap_or_default()
}

/// A profile for a grid operator the library lacks, named by the user: the national
/// rules only until its additions are entered. Its id is the country and the name
/// (`de-stadtwerke-musterstadt`), with a number where `lib` has that id already.
pub fn own_profile(lib: &[Profile], country: &str, name: &str) -> Profile {
    let country = country.trim().to_uppercase();
    let plain = name.trim().to_lowercase().replace('ä', "ae").replace('ö', "oe").replace('ü', "ue").replace('ß', "ss");
    let words: Vec<String> = plain.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect();
    let base = format!("{}-{}", country.to_lowercase(), if words.is_empty() { "operator".to_string() } else { words.join("-") });
    let mut id = base.clone();
    let mut n = 2;
    while lib.iter().any(|p| p.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    Profile { id, name: name.trim().to_string(), country, ..Default::default() }
}

/// The grid operator of a country with name `name` (case and spaces aside).
pub fn operator_named<'a>(lib: &'a [Profile], country: &str, name: &str) -> Option<&'a Profile> {
    let key = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    operators(lib, country).into_iter().find(|p| key(&p.name) == key(name))
}

/// Takes profiles into the project, in the place of those of the same id; how many.
pub fn add_profiles(prj: &mut Project, profiles: Vec<Profile>) -> usize {
    let n = profiles.len();
    for p in profiles {
        prj.grid.profiles.retain(|o| o.id != p.id);
        prj.grid.profiles.push(p);
    }
    n
}

pub fn mounting_title(m: MeterMounting) -> &'static str {
    match m {
        MeterMounting::Ehz => tr("eHZ on BKE-I"),
        MeterMounting::ThreePoint => tr("3-point mounting"),
    }
}

pub fn network_title(n: Network) -> &'static str {
    match n {
        Network::Tn => tr("TN system"),
        Network::Tt => tr("TT system"),
    }
}

/// A meter place of the project: in a panel of a cabinet's field grid.
#[derive(Clone, Debug)]
pub struct MeterPlace {
    /// Enclosure name and panel part.
    pub enclosure: String,
    pub part: String,
    pub mounting: Option<MeterMounting>,
}

fn part<'a>(prj: &'a Project, number: &str) -> Option<std::borrow::Cow<'a, Part>> {
    crate::parts::find_part(prj, None, number)
}

/// The panels in the field grids of the project's enclosures.
pub fn panels(prj: &Project) -> Vec<(&Enclosure, PanelData, String)> {
    let mut out = Vec::new();
    for e in &prj.layout.enclosures {
        for it in &e.items {
            if let Some(d) = part(prj, &it.part).and_then(|p| cabinet::panel(&p)) {
                out.push((e, d, it.part.clone()));
            }
        }
    }
    out
}

/// The meter places of the project's meter panels.
pub fn meter_places(prj: &Project) -> Vec<MeterPlace> {
    let mut out = Vec::new();
    for (e, d, number) in panels(prj) {
        for _ in 0..d.meter_places {
            out.push(MeterPlace { enclosure: e.name.clone(), part: number.clone(), mounting: d.mounting });
        }
    }
    out
}

/// The parts of the project's devices with their tags.
fn device_parts(prj: &Project) -> Vec<(&str, std::borrow::Cow<'_, Part>)> {
    let mut out = Vec::new();
    for (tag, d) in &prj.devices {
        for r in &d.parts {
            if let Some(p) = part(prj, &r.number) {
                out.push((tag.as_str(), p));
            }
        }
    }
    out
}

fn has(p: &Part, k: FnKind) -> bool {
    p.functions.iter().any(|f| f.kind == k)
}

/// The free module spaces of the distribution rails of the project, % (None without
/// rails on panels).
pub fn free_modules(prj: &Project) -> Option<f32> {
    let (mut all, mut used) = (0.0, 0.0);
    for e in &prj.layout.enclosures {
        for f in crate::panel::modules::fill(prj, e).iter().filter(|f| f.distribution) {
            all += f.modules;
            used += f.used.min(f.modules);
        }
    }
    (all > 0.0).then(|| 100.0 * (all - used) / all)
}

/// The messages of the check against the rules of the grid operator.
pub fn problems(prj: &Project) -> Vec<Issue> {
    let Some(r) = rules(prj) else { return Vec::new() };
    let mut out = Vec::new();
    let name = r.name();
    let rq = &r.rules;
    if !prj.grid.operator.is_empty() && r.operator.is_none() {
        out.push(crate::issue!(Severity::Warning, None, "No profile of the grid operator {} is known", prj.grid.operator));
    }
    if r.national.is_none() {
        out.push(crate::issue!(Severity::Info, None, "No national rules are known for the country {}", prj.grid.country));
    }
    let earthing = prj.electrical.supply.earthing;
    if let Some(n) = rq.network.filter(|n| !n.allows(earthing)) {
        out.push(crate::issue!(Severity::Error, None, "The supply is {}, the grid operator provides a {} ({})", earthing_code(earthing), network_title(n), name));
    }
    let places = meter_places(prj);
    let allowed = r.mountings();
    for pl in &places {
        if let Some(m) = pl.mounting.filter(|m| !allowed.contains(m)) {
            out.push(crate::issue!(Severity::Error, None, "{} {}: a meter place for {} is not allowed ({})", pl.enclosure, pl.part, mounting_title(m), name));
        }
    }
    let panels = panels(prj);
    let meter_panels: Vec<&(&Enclosure, PanelData, String)> = panels.iter().filter(|(_, d, _)| d.role == PanelRole::Meter).collect();
    if !meter_panels.is_empty() {
        if rq.apz == Some(true) && !panels.iter().any(|(_, d, _)| d.apz) {
            out.push(crate::issue!(Severity::Error, None, "The meter cabinet has no connection point zone (APZ) ({})", name));
        }
        if rq.rfz == Some(true) {
            let least = rq.rfz_height.unwrap_or(0.0);
            for (e, d, number) in &meter_panels {
                if d.rfz <= 0.0 || d.rfz + 0.5 < least {
                    out.push(crate::issue!(Severity::Error, None, "{} {}: no room for additional devices (RfZ) of {} mm ({})", e.name, number, least, name));
                }
            }
        }
        if let Some(least) = rq.meter_wiring {
            for (e, d, number) in meter_panels.iter().filter(|(_, d, _)| d.wired && d.meter_wiring > 0.0 && d.meter_wiring + 0.01 < least) {
                out.push(crate::issue!(Severity::Error, None, "{} {}: meter wiring {} mm² below {} mm² ({})", e.name, number, d.meter_wiring, least, name));
            }
        }
        let network = earthing_code(earthing);
        for (e, d, number) in meter_panels.iter().filter(|(_, d, _)| !cabinet::panel_for_network(d, network)) {
            out.push(crate::issue!(Severity::Warning, None, "{} {}: the panel is made for {}, the supply is {}", e.name, number, d.networks.join(", "), network));
        }
        if let Some(most) = rq.max_meters_per_cabinet {
            for e in &prj.layout.enclosures {
                let n = places.iter().filter(|p| p.enclosure == e.name).count() as u32;
                if n > most {
                    out.push(crate::issue!(Severity::Warning, None, "{}: {} meter places, more than {} in one cabinet ({})", e.name, n, most, name));
                }
            }
        }
        if rq.control_field == Some(true) && !panels.iter().any(|(_, d, _)| d.role == PanelRole::Control || d.control_places > 0) {
            out.push(crate::issue!(Severity::Warning, None, "The meter cabinet has no field for control devices ({})", name));
        }
    }
    let devices = device_parts(prj);
    let n = places.len();
    if n > 0 {
        let sls: Vec<(&str, &Part)> = devices.iter().map(|(t, p)| (*t, &**p)).filter(|(_, p)| cabinet::is_selective(p)).collect();
        // A transformer-rated metering has no selective main circuit breaker.
        let transformer = devices.iter().filter(|(_, p)| has(p, FnKind::CurrentTransformer)).map(|(t, _)| *t).collect::<std::collections::BTreeSet<_>>().len();
        let direct = n.saturating_sub(transformer);
        if rq.main_breaker == Some(true) && sls.len() < direct {
            out.push(crate::issue!(Severity::Error, None, "{} meter places but {} selective main circuit breakers ({})", direct, sls.len(), name));
        }
        if let Some(most) = rq.main_breaker_max {
            for (tag, p) in sls.iter().filter(|(_, p)| cabinet::current(p) > most + 0.01) {
                out.push(crate::issue!(Severity::Error, None, "{}: selective main circuit breaker {} A above {} A ({})", tag, cabinet::current(p), most, name));
            }
        }
        let three_point = places.iter().filter(|p| p.mounting == Some(MeterMounting::ThreePoint)).count();
        let need = if rq.main_switch_every_meter == Some(true) { n } else if rq.main_switch_three_point == Some(true) { three_point } else { 0 };
        let switches = devices.iter().filter(|(_, p)| (has(p, FnKind::Disconnector3) || has(p, FnKind::Disconnector4)) && cabinet::current(p) <= 125.0).count();
        if switches < need {
            out.push(crate::issue!(Severity::Error, None, "{} meter places need a main switch after the meter, there are {} ({})", need, switches, name));
        }
    }
    if rq.surge_protection == Some(true) && n > 0 {
        let spds: Vec<&Part> = devices.iter().map(|(_, p)| &**p).filter(|p| p.functions.iter().filter(|f| f.kind == FnKind::SurgeProtection).count() >= 3).collect();
        if spds.is_empty() {
            out.push(crate::issue!(Severity::Warning, None, "No surge arrester in the main supply ({})", name));
        } else if rq.surge_type1 == Some(true) && !spds.iter().any(|p| p.tech_value("Type").is_some_and(|t| t.contains('1'))) {
            out.push(crate::issue!(Severity::Warning, None, "The surge arrester of the main supply is not of type 1 ({})", name));
        }
    }
    if let Some(max) = rq.direct_metering_max {
        let rated = prj.electrical.supply.rated_current;
        let ct = devices.iter().any(|(_, p)| has(p, FnKind::CurrentTransformer));
        if rated > max + 0.01 && !ct {
            out.push(crate::issue!(Severity::Error, None, "The supply of {} A needs transformer-rated metering above {} A ({})", rated, max, name));
        }
    }
    if prj.grid.reserve > 0.0 {
        if let Some(free) = free_modules(prj).filter(|f| *f + 0.01 < prj.grid.reserve) {
            out.push(crate::issue!(Severity::Warning, None, "{} % of the module spaces of the distribution are free, {} % are to be kept free", free.round(), prj.grid.reserve));
        }
    }
    // The checks of the profiles beyond the fixed fields; none of them looks at connections.
    let sets: Vec<crate::rules::RuleSet> = r.national.iter().chain(&r.operator).filter(|p| !p.checks.is_empty()).map(|p| crate::rules::RuleSet { name: p.name.clone(), checks: p.checks.clone(), ..Default::default() }).collect();
    out.extend(crate::rules::issues(&crate::rules::verify_sets(prj, &[], &sets)));
    if !r.verified() && !out.is_empty() {
        out.push(crate::issue!(Severity::Info, None, "The rules of {} have not been compared with their documents: check them there", name));
    }
    out
}

/// The earthing system as written on drawings.
pub fn earthing_code(e: Earthing) -> &'static str {
    match e {
        Earthing::TnS => "TN-S",
        Earthing::TnC => "TN-C",
        Earthing::TnCS => "TN-C-S",
        Earthing::Tt => "TT",
        Earthing::It => "IT",
    }
}

#[cfg(test)]
mod tests;
