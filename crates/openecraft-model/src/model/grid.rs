//! Data of `crate::grid` that the project file holds (see `docs/architecture.md`).

use super::electrical::Earthing;
use openecraft_parts::cabinet::MeterMounting;
use serde::{Deserialize, Serialize};

/// Where the installation is connected to the grid and whose rules it follows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Grid {
    /// Country of the site (ISO 3166-1 alpha-2, `DE`); empty: no grid connection planned.
    pub country: String,
    /// Id of the profile of the grid operator; empty: the national rules only.
    pub operator: String,
    pub site: Site,
    /// Profiles of grid operators the project brings along: imported ones and changed
    /// copies of the bundled ones (they take the place of a bundled one of their id).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
    /// Module spaces of the distribution to keep free, %.
    pub reserve: f32,
}

impl Grid {
    pub fn is_default(&self) -> bool {
        *self == Grid::default()
    }
}

/// Address of the site.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Site {
    pub street: String,
    pub postcode: String,
    pub town: String,
}

/// The rules of a country (a national profile) or of a grid operator there (on top of
/// the national one): the technical connection conditions as data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Profile {
    /// Stable id: the country in lower case for a national profile (`de`), else the
    /// country and the operator (`de-netze-bw`).
    pub id: String,
    pub name: String,
    pub country: String,
    /// The documents the rules are taken from.
    pub documents: Vec<Document>,
    /// Day the rules were last compared with the documents (`2026-11-30`).
    pub checked: String,
    /// The rules were read in the documents themselves (not from summaries).
    pub verified: bool,
    /// Further requirements in the words of the documents, shown as they are.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Postcodes the operator serves: ranges `10115-14199` or single codes. A hint
    /// to choose the operator by, never a proof.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub postcodes: Vec<String>,
    /// Towns the operator serves (also a hint).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub towns: Vec<String>,
    /// Leading digits of the postcodes of regions where the operator serves most places
    /// (`24`): a weaker hint, for a site no operator names by its postcode or town.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<String>,
    pub rules: Requirements,
    /// Rules beyond the fixed fields of `rules`, as rule-set checks (scope `Enclosure`
    /// for the meter cabinets); those of the national profile run before the operator's.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<super::rules::Check>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Document {
    pub title: String,
    pub url: String,
}

/// Network system the operator provides at the connection point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Network {
    /// A TN system (TN-C up to the building): the installation is TN-C-S or TN-S.
    Tn,
    Tt,
}

impl Network {
    /// True if the earthing system of the installation fits the network.
    pub fn allows(self, e: Earthing) -> bool {
        match self {
            Network::Tn => matches!(e, Earthing::TnC | Earthing::TnCS | Earthing::TnS),
            Network::Tt => e == Earthing::Tt,
        }
    }
}

/// The requirements of a profile; unset ones are those of the national profile below
/// (or none).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Requirements {
    /// Meter mountings allowed, the preferred one first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meter_mountings: Option<Vec<MeterMounting>>,
    /// Highest current of a direct metering, A; above it the metering is
    /// transformer-rated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direct_metering_max: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network: Option<Network>,
    /// A selective main circuit breaker before every meter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_breaker: Option<bool>,
    /// Rated current of the selective main circuit breakers the operator expects, A.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_breaker_default: Option<f32>,
    /// Highest rated current of the selective main circuit breakers, A.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_breaker_max: Option<f32>,
    /// A main switch after every meter for 3-point mounting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_switch_three_point: Option<bool>,
    /// A main switch after every meter, whatever its mounting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_switch_every_meter: Option<bool>,
    /// A connection point zone (APZ) in the meter cabinet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apz: Option<bool>,
    /// A room for additional devices (RfZ) on every meter place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rfz: Option<bool>,
    /// Least height of that room, mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rfz_height: Option<f32>,
    /// A field for the control devices of the operator (ripple control receiver).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control_field: Option<bool>,
    /// A surge arrester in the main supply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surge_protection: Option<bool>,
    /// That arrester is of type 1 (lightning current).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surge_type1: Option<bool>,
    /// Least cross-section of the meter wiring, mm².
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meter_wiring: Option<f32>,
    /// Most meter places in one meter cabinet before a further one is needed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_meters_per_cabinet: Option<u32>,
}

impl Requirements {
    /// These requirements with the unset ones taken from `base`.
    pub fn over(&self, base: &Requirements) -> Requirements {
        macro_rules! pick {
            ($($f:ident),*) => { Requirements { $($f: self.$f.clone().or_else(|| base.$f.clone())),* } };
        }
        pick!(
            meter_mountings,
            direct_metering_max,
            network,
            main_breaker,
            main_breaker_default,
            main_breaker_max,
            main_switch_three_point,
            main_switch_every_meter,
            apz,
            rfz,
            rfz_height,
            control_field,
            surge_protection,
            surge_type1,
            meter_wiring,
            max_meters_per_cabinet
        )
    }
}
