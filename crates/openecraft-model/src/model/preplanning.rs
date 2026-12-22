//! Data of `crate::preplanning` that the project file holds (see `docs/architecture.md`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Pre-planning of a plant before the schematic: a tree of segments (plant, area,
/// unit, …) with the devices planned in them, and segment templates.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preplanning {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub segments: Vec<Segment>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<SegmentTemplate>,
    /// The project's segment definitions (roadmap 2.28, a library kind); a key of a built-in one
    /// takes its place.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub definitions: Vec<SegmentDefinition>,
}

impl Preplanning {
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty() && self.templates.is_empty() && self.definitions.is_empty()
    }

    /// The hidden ids of the segments and planned devices.
    pub fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.segments.iter().flat_map(|s| std::iter::once(s.id).chain(s.devices.iter().map(|d| d.id))).filter(|id| *id != 0)
    }

    /// Whether a planned device has an ID, was refined into a device or is a planning object of
    /// another kind, in a container or at a level, or a segment has a level or an order: the
    /// builds of the file formats before [`crate::model::NEWEST_FORMAT`] would drop them.
    pub fn newest_format(&self) -> bool {
        let planned = |d: &PlannedDevice| d.id != 0 || d.refined != 0 || d.object != PlanningKind::Function || d.parent != 0 || d.level != 0 || !d.sort_key.is_empty();
        self.segments.iter().any(|s| s.level != 0 || !s.sort_key.is_empty() || s.devices.iter().any(planned))
    }

    /// Whether it holds segment definitions, an object made from one (also in a template) or a `refines` link with its
    /// transfer, macro or hashes: the builds of 2026.12.20 (0.1.7) would drop them on a save.
    pub fn holds_newest(&self) -> bool {
        let planned = |d: &PlannedDevice| !d.definition.is_empty() || d.transfer != 0 || !d.macro_key.is_empty() || !d.hash.is_empty();
        !self.definitions.is_empty()
            || self.templates.iter().any(|t| t.devices.iter().any(planned))
            || self.segments.iter().any(|s| !s.definition.is_empty() || s.devices.iter().any(planned))
    }
}

/// A planning segment: its place in the tree, its structure and planned devices.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Segment {
    pub id: u64,
    /// Parent segment (0 = top level).
    pub parent: u64,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Function (`=` without the sign) of the devices; empty: the parent's.
    #[serde(skip_serializing_if = "String::is_empty", with = "super::structure_refs::function")]
    pub function: String,
    /// Location (`+` without the sign); empty: the parent's.
    #[serde(skip_serializing_if = "String::is_empty", with = "super::structure_refs::location")]
    pub location: String,
    /// Level of detail, 0 for the roughest (roadmap 2.28).
    #[serde(skip_serializing_if = "is_level_zero")]
    pub level: u32,
    /// Order among the segments of its parent (before the name).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sort_key: String,
    /// Key of the segment definition it was made from (empty: none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub definition: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<PlannedDevice>,
}

/// What a planning object is (roadmap 2.28, `planning_objects` of `docs/architecture/domain-model.md`).
/// A [`Segment`] is of kind `segment`; a [`PlannedDevice`] of one of the others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanningKind {
    Segment,
    #[default]
    Function,
    Loop,
    Container,
    ConnectionPlan,
}

impl PlanningKind {
    pub const ALL: [PlanningKind; 5] = [PlanningKind::Segment, PlanningKind::Function, PlanningKind::Loop, PlanningKind::Container, PlanningKind::ConnectionPlan];

    pub fn key(self) -> &'static str {
        match self {
            PlanningKind::Segment => "segment",
            PlanningKind::Function => "function",
            PlanningKind::Loop => "loop",
            PlanningKind::Container => "container",
            PlanningKind::ConnectionPlan => "connection_plan",
        }
    }

    pub fn parse(key: &str) -> Option<PlanningKind> {
        PlanningKind::ALL.into_iter().find(|k| k.key() == key.trim())
    }
}

/// A device planned in a segment: a planning object of a kind other than `segment`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlannedDevice {
    /// Hidden id of the planned device (0: none given yet); kept when it is refined to detail.
    #[serde(skip_serializing_if = "is_none")]
    pub id: u64,
    /// Hidden id of the device it was refined into (roadmap 2.28, the `refines` link; 0: not refined).
    #[serde(skip_serializing_if = "is_none")]
    pub refined: u64,
    /// Device tag within the segment's structure (`-M1`).
    pub tag: String,
    /// What it is: motor, valve, sensor, …
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Planned power, kW (consumption budget).
    #[serde(skip_serializing_if = "is_zero")]
    pub power: f32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub voltage: String,
    /// Planned part number.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
    /// Page macro that generates its schematic.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub macro_name: String,
    /// Kind of planning object (never `segment`).
    #[serde(skip_serializing_if = "is_function")]
    pub object: PlanningKind,
    /// Hidden id of the container in the same segment it is in (0: the segment itself).
    #[serde(skip_serializing_if = "is_none")]
    pub parent: u64,
    /// Level of detail, 0 for the roughest.
    #[serde(skip_serializing_if = "is_level_zero")]
    pub level: u32,
    /// Order among the objects of its parent.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sort_key: String,
    /// Key of the segment definition it was made from (empty: none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub definition: String,
    /// The transfers to detail of the `refines` link: 1 for the refinement, one more for every
    /// update applied since (0: not refined).
    #[serde(skip_serializing_if = "is_none")]
    pub transfer: u64,
    /// The page macro the device was made from (empty: refined into a device drawn by hand).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub macro_key: String,
    /// Hash of each planning value at the last transfer, by property (`description`, `part`): a
    /// device value with another hash was changed by hand since.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hash: BTreeMap<String, u32>,
}

fn is_function(k: &PlanningKind) -> bool {
    *k == PlanningKind::Function
}

fn is_level_zero(v: &u32) -> bool {
    *v == 0
}

fn is_none(v: &u64) -> bool {
    *v == 0
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// A segment definition (roadmap 2.28, library kind `segment_definition`): the kind of planning
/// object it makes, the default values of its properties and the definitions of the children made
/// with it, so that definitions nest.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SegmentDefinition {
    pub key: String,
    pub name: String,
    pub kind: PlanningKind,
    /// Default values by property (`description`, `function`, `location` of a segment; `kind`,
    /// `description`, `power`, `voltage`, `part`, `macro` of another object).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<DefinitionChild>,
    /// Made by a user or a company, not shipped.
    #[serde(skip_serializing_if = "no")]
    pub user_defined: bool,
}

/// A child of a segment definition: the definition of the objects made, how many and their order.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DefinitionChild {
    pub key: String,
    /// How many (0 counts as 1).
    #[serde(skip_serializing_if = "is_none_u32")]
    pub count: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sort_key: String,
}

fn no(b: &bool) -> bool {
    !*b
}

fn is_none_u32(v: &u32) -> bool {
    *v == 0
}

/// A reusable set of planned devices.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SegmentTemplate {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub devices: Vec<PlannedDevice>,
}
