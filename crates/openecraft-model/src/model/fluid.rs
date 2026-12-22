//! Data of `crate::fluid` that the project file holds (see `docs/architecture.md`).


use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use openecraft_i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum Medium {
    #[default]
    CompressedAir,
    Vacuum,
    HydraulicOil,
    Water,
    /// Domestic hot water.
    HotWater,
    /// Water of a heating circuit (flow and return of a boiler or heat pump).
    HeatingWater,
    Coolant,
    Lubricant,
    Gas,
    Steam,
    /// Product of the process plant.
    Product,
}

/// Configuration of a hose / tube / pipe, stored on its wires (all wires of the
/// connection carry the same).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct HoseConfig {
    pub line: LineType,
    /// Part number of the hose / tube / pipe (sold by the metre).
    pub part: String,
    /// End fittings at the start and the end of the hose.
    pub fitting_a: String,
    pub fitting_b: String,
    /// Maximum operating pressure in bar; 0 = not set.
    pub pressure: f32,
    /// Smallest bend radius in mm; 0 = not set.
    pub bend_radius: f32,
}

/// Hose (flexible, with fittings), tube (cut to length, push-in or compression
/// fittings) or pipe (rigid piping).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum LineType {
    #[default]
    Hose,
    Tube,
    Pipe,
}


/// Defaults of hoses that do not set their own values, the hose numbering, device
/// groups and the links to the electrical devices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FluidSettings {
    pub medium: Medium,
    /// Nominal size, e.g. "8 mm" (outer diameter) or "DN25".
    pub size: String,
    pub color: String,
    /// Put in front of the counted hose numbers, e.g. "H".
    pub prefix: String,
    /// Operating pressure of the system in bar; 0 = not set (ratings are not checked).
    pub pressure: f32,
    /// Added to each end of a tube for its cut length (insertion depth), mm.
    pub allowance: f32,
    /// Valve terminals, service units, manifolds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<super::electrofluid::DeviceGroup>,
    /// Fluid device tag → electrical devices that actuate or monitor it (solenoid
    /// coils, position and pressure switches); the keys are bound to their devices by id in memory too.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub links: BTreeMap<super::device_ref::DeviceText, Vec<super::device_ref::DeviceText>>,
}

impl Default for FluidSettings {
    fn default() -> Self {
        FluidSettings {
            medium: Medium::CompressedAir,
            size: "8 mm".into(),
            color: "BU".into(),
            prefix: "H".into(),
            pressure: 0.0,
            allowance: 0.0,
            groups: Vec::new(),
            links: BTreeMap::new(),
        }
    }
}

impl FluidSettings {
    pub fn is_default(&self) -> bool {
        *self == FluidSettings::default()
    }
}

impl HoseConfig {
    pub fn is_default(&self) -> bool {
        *self == HoseConfig::default()
    }
}

impl LineType {
    pub const ALL: [LineType; 3] = [LineType::Hose, LineType::Tube, LineType::Pipe];

    pub fn title(self) -> &'static str {
        match self {
            LineType::Hose => tr("Hose"),
            LineType::Tube => tr("Tube"),
            LineType::Pipe => tr("Pipe"),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            LineType::Hose => "hose",
            LineType::Tube => "tube",
            LineType::Pipe => "pipe",
        }
    }

    pub fn from_code(code: &str) -> Option<LineType> {
        let c = code.trim().to_ascii_lowercase();
        LineType::ALL.into_iter().find(|t| t.code() == c)
    }
}

impl Medium {
    pub const ALL: [Medium; 11] = [
        Medium::CompressedAir,
        Medium::Vacuum,
        Medium::HydraulicOil,
        Medium::Water,
        Medium::HotWater,
        Medium::HeatingWater,
        Medium::Coolant,
        Medium::Lubricant,
        Medium::Gas,
        Medium::Steam,
        Medium::Product,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Medium::CompressedAir => tr("Compressed air"),
            Medium::Vacuum => tr("Vacuum"),
            Medium::HydraulicOil => tr("Hydraulic oil"),
            Medium::Water => tr("Water"),
            Medium::HotWater => tr("Hot water"),
            Medium::HeatingWater => tr("Heating water"),
            Medium::Coolant => tr("Coolant"),
            Medium::Lubricant => tr("Lubricant"),
            Medium::Gas => tr("Gas"),
            Medium::Steam => tr("Steam"),
            Medium::Product => tr("Product"),
        }
    }

    /// Name in files and on the command line.
    pub fn code(self) -> &'static str {
        match self {
            Medium::CompressedAir => "compressed_air",
            Medium::Vacuum => "vacuum",
            Medium::HydraulicOil => "hydraulic_oil",
            Medium::Water => "water",
            Medium::HotWater => "hot_water",
            Medium::HeatingWater => "heating_water",
            Medium::Coolant => "coolant",
            Medium::Lubricant => "lubricant",
            Medium::Gas => "gas",
            Medium::Steam => "steam",
            Medium::Product => "product",
        }
    }

    pub fn from_code(code: &str) -> Option<Medium> {
        let c = code.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        Medium::ALL.into_iter().find(|m| m.code() == c)
    }

    /// Exhausts may stay open to the atmosphere.
    pub fn is_pneumatic(self) -> bool {
        matches!(self, Medium::CompressedAir | Medium::Vacuum)
    }
}
