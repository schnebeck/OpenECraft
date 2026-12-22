//! Data of `crate::electrofluid` that the project file holds (see `docs/architecture.md`).

use serde::{Deserialize, Serialize};
use openecraft_i18n::tr;

/// Fluid devices mounted together: the valves of a valve terminal in slot order, the
/// components of a service unit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DeviceGroup {
    /// Device tag of the group, e.g. `-KH1`.
    pub tag: super::device_ref::DeviceText,
    pub kind: GroupKind,
    pub description: String,
    /// Device tags of the members in slot order.
    pub members: Vec<super::device_ref::DeviceText>,
    /// Places of the group (valve terminal); 0 = not limited.
    pub slots: u32,
    /// Part number of the base (sub-base, manifold block).
    pub part: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum GroupKind {
    #[default]
    ValveTerminal,
    ServiceUnit,
    Manifold,
    PowerUnit,
    Other,
}

impl GroupKind {
    pub const ALL: [GroupKind; 5] = [GroupKind::ValveTerminal, GroupKind::ServiceUnit, GroupKind::Manifold, GroupKind::PowerUnit, GroupKind::Other];

    pub fn title(self) -> &'static str {
        match self {
            GroupKind::ValveTerminal => tr("Valve terminal"),
            GroupKind::ServiceUnit => tr("Service unit"),
            GroupKind::Manifold => tr("Manifold"),
            GroupKind::PowerUnit => tr("Hydraulic power unit"),
            GroupKind::Other => tr("Other"),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            GroupKind::ValveTerminal => "valve_terminal",
            GroupKind::ServiceUnit => "service_unit",
            GroupKind::Manifold => "manifold",
            GroupKind::PowerUnit => "power_unit",
            GroupKind::Other => "other",
        }
    }

    pub fn from_code(code: &str) -> Option<GroupKind> {
        let c = code.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        GroupKind::ALL.into_iter().find(|k| k.code() == c)
    }
}
