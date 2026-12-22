//! Data of `crate::safety` that the project file holds (see `docs/architecture.md`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SafetyFunction {
    pub name: String,
    pub description: String,
    /// Required performance level (PLr).
    pub required: Pl,
    pub subsystems: Vec<Subsystem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Subsystem {
    pub name: String,
    /// Device tags of a channel.
    pub devices: Vec<super::device_ref::DeviceText>,
    /// Device tags of the second channel of a redundant subsystem; empty: like the
    /// first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub channel2: Vec<super::device_ref::DeviceText>,
    pub category: Category,
    /// Average diagnostic coverage, %; 0: from the `DC` of the devices.
    pub dc: f32,
    /// Operations per year (MTTFd from B10d).
    pub operations: f32,
    /// MTTFd of a channel in years; 0: from the devices.
    pub mttfd: f32,
    /// Measures against common cause failure (at least 65 points, annex F).
    pub ccf: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum Category {
    B,
    One,
    Two,
    #[default]
    Three,
    Four,
}

/// Performance level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum Pl {
    A,
    B,
    C,
    #[default]
    D,
    E,
}

impl Category {
    pub const ALL: [Category; 5] = [Category::B, Category::One, Category::Two, Category::Three, Category::Four];

    pub fn title(self) -> &'static str {
        match self {
            Category::B => "B",
            Category::One => "1",
            Category::Two => "2",
            Category::Three => "3",
            Category::Four => "4",
        }
    }
}

impl Pl {
    pub const ALL: [Pl; 5] = [Pl::A, Pl::B, Pl::C, Pl::D, Pl::E];

    pub fn title(self) -> &'static str {
        match self {
            Pl::A => "a",
            Pl::B => "b",
            Pl::C => "c",
            Pl::D => "d",
            Pl::E => "e",
        }
    }

    pub fn parse(text: &str) -> Option<Pl> {
        let t = text.trim().trim_start_matches("PL").trim().to_ascii_lowercase();
        Pl::ALL.into_iter().find(|p| t.starts_with(p.title()))
    }

    /// Safety integrity level of IEC 62061 with the same PFHd range.
    pub fn sil(self) -> Option<u8> {
        match self {
            Pl::A => None,
            Pl::B | Pl::C => Some(1),
            Pl::D => Some(2),
            Pl::E => Some(3),
        }
    }

    /// PL of a probability of a dangerous failure per hour (table 2).
    pub fn of_pfh(pfh: f32) -> Option<Pl> {
        Some(match pfh {
            p if p < 1e-7 => Pl::E,
            p if p < 1e-6 => Pl::D,
            p if p < 3e-6 => Pl::C,
            p if p < 1e-5 => Pl::B,
            p if p < 1e-4 => Pl::A,
            _ => return None,
        })
    }

    pub fn lower(self) -> Option<Pl> {
        Pl::ALL.into_iter().rev().find(|p| *p < self)
    }
}
