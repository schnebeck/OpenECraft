//! Data of `crate::field` that the project file holds (see `docs/architecture.md`).

use serde::{Deserialize, Serialize};
use openecraft_i18n::tr;

/// Field wiring data of the project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Field {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<Node>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub segments: Vec<Segment>,
    /// Enclosures, field devices and machine parts at the nodes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<Place>,
    /// Outlines of machines, buildings and areas.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outlines: Vec<Outline>,
    /// Route definitions of single cables.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<RouteDef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bonds: Vec<Bond>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub accessories: Vec<Accessory>,
    #[serde(skip_serializing_if = "FieldRules::is_default")]
    pub rules: FieldRules,
}

/// An enclosure (location `+CAB1`), a device (`-M1`) or a machine part (`+M1`) at a
/// node of the network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub tag: String,
    pub node: u64,
    /// Length from the node to the device or into the enclosure, metres.
    pub drop: f32,
    /// Its tag as the plant layout shows it.
    #[serde(skip_serializing_if = "FieldText::is_auto")]
    pub text: FieldText,
}

/// A stretch of the route network between two nodes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Segment {
    pub id: u64,
    pub name: String,
    pub a: u64,
    pub b: u64,
    pub kind: SegmentKind,
    /// Inner width and height in mm; 0 = no limit.
    pub width: f32,
    pub height: f32,
    /// Allowed classes ([`Class::bit`]); 0 = all.
    pub classes: u8,
    /// Has a divider between the classes that must be kept apart.
    pub divider: bool,
    /// Share of the cross-section kept free, percent.
    pub reserve: f32,
    /// Part number of the carrier (bill of materials per metre).
    pub part: String,
    /// Length in metres; 0 = from the node positions.
    pub length: f32,
    /// Bend radius of the carrier in mm (drag chains); 0 = none.
    pub bend_radius: f32,
    /// Its name (and fill) as the plant layout shows it.
    #[serde(skip_serializing_if = "FieldText::is_auto")]
    pub text: FieldText,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SegmentKind {
    #[default]
    Tray,
    Ladder,
    Trunking,
    Conduit,
    /// Drag chain (energy chain) of a moving machine axis.
    DragChain,
    /// Laid in the ground.
    Buried,
    /// Free run without carrier (clipped to the machine frame).
    Free,
}

/// Outline of a machine, building or area of the plant layout.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outline {
    pub id: u64,
    pub name: String,
    /// Corner points in metres.
    pub points: Vec<[f32; 2]>,
    /// Conductive frame that must be connected to the equipotential bonding.
    pub conductive: bool,
    /// Its name as the plant layout shows it.
    #[serde(skip_serializing_if = "FieldText::is_auto")]
    pub text: FieldText,
}

/// The name of an outline, a segment or a place as text mode of the plant layout leaves it:
/// moved, turned, sized, bold, italic. Unset: where and as the plant layout draws it by itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FieldText {
    /// From its automatic place, metres of the plant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f32; 2]>,
    /// Degrees, counter-clockwise, about the point it is aligned at.
    #[serde(skip_serializing_if = "is_zero")]
    pub angle: f32,
    /// Text height in metres of the plant; 0: the height the plant layout gives it.
    #[serde(skip_serializing_if = "is_zero")]
    pub size: f32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
}

impl FieldText {
    /// Nothing set by hand.
    pub fn is_auto(&self) -> bool {
        *self == Self::default()
    }
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// A bonding conductor between two bonding points (names of [`points`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bond {
    pub id: u64,
    pub a: String,
    pub b: String,
    pub kind: BondKind,
    /// Cross-section in mm², e.g. "6" or "16".
    pub cross_section: String,
    /// Length in metres.
    pub length: f32,
    /// Part number of the conductor (bill of materials per metre).
    pub part: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BondKind {
    /// Protective bonding to the main earthing terminal (IEC 60364-5-54).
    #[default]
    Main,
    /// Supplementary protective bonding between conductive parts.
    Supplementary,
    /// Functional bonding (EMC, no protective function).
    Functional,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FieldRules {
    /// Length added at each cable end, metres.
    pub reserve: f32,
    /// Length inside an enclosure from the cable entry to the terminals, metres.
    pub cabinet: f32,
    /// Cut lengths rounded up to this step, metres.
    pub cut: f32,
    /// Maximum fill of a carrier, percent of its cross-section.
    pub fill: f32,
    /// Bend radius of cables in drag chains as a multiple of the diameter.
    pub bend_factor: f32,
    /// Name of the main earthing terminal.
    pub main_earth: String,
    /// Metal carriers that meet at a node are connected to each other.
    pub continuity: bool,
}

/// An accessory of a cable at one end (device tag of the end) or at both ends.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accessory {
    pub id: u64,
    pub cable: super::device_ref::CableText,
    /// Device tag of the end; empty = at both ends.
    pub at: String,
    /// The device of `at` by id, in memory only (set the text with [`Accessory::set_at`]).
    #[serde(skip)]
    pub at_device: super::device_ref::DeviceRef,
    pub kind: AccessoryKind,
    pub part: String,
    /// Quantity per end.
    pub count: u32,
}

impl Accessory {
    /// Sets the device tag of the end (empty: both ends). The accessory is unbound until
    /// [`crate::Project::bind_devices`] (which every commit runs) looks the tag up.
    pub fn set_at(&mut self, tag: impl Into<String>) {
        self.at = tag.into();
        self.at_device = Default::default();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccessoryKind {
    #[default]
    Gland,
    /// Cable gland with shield contact.
    EmcGland,
    Connector,
    StrainRelief,
    ShieldClamp,
    ProtectiveHose,
    EndSleeve,
    Marker,
    Other,
}

/// Route definition of a cable: nodes it must pass in this order and segments it must
/// not use.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteDef {
    pub cable: super::device_ref::CableText,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub via: Vec<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub avoid: Vec<u64>,
}

/// A point of the route network: junction, branch, wall or floor penetration, the
/// point where an enclosure or a device is reached. Coordinates in metres, z is the
/// height above the floor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Node {
    pub id: u64,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Default for FieldRules {
    fn default() -> Self {
        FieldRules { reserve: 0.5, cabinet: 1.5, cut: 0.5, fill: 40.0, bend_factor: 10.0, main_earth: "MET".into(), continuity: true }
    }
}

impl FieldRules {
    pub fn is_default(&self) -> bool {
        *self == FieldRules::default()
    }
}

impl Field {
    /// Every measure of the field (positions, lengths, sizes and rules), in a fixed order.
    fn floats_mut(&mut self) -> Vec<&mut f32> {
        let mut v: Vec<&mut f32> = Vec::new();
        for n in &mut self.nodes {
            v.extend([&mut n.x, &mut n.y, &mut n.z]);
        }
        for s in &mut self.segments {
            v.extend([&mut s.width, &mut s.height, &mut s.reserve, &mut s.length, &mut s.bend_radius]);
        }
        v.extend(self.places.iter_mut().map(|p| &mut p.drop));
        v.extend(self.outlines.iter_mut().flat_map(|o| o.points.iter_mut().flatten()));
        v.extend(self.bonds.iter_mut().map(|b| &mut b.length));
        let r = &mut self.rules;
        v.extend([&mut r.reserve, &mut r.cabinet, &mut r.cut, &mut r.fill, &mut r.bend_factor]);
        v
    }

    /// Whether `self` and `other` hold the same values, a measure that is not a number too (`==` never finds such a
    /// field equal to itself).
    pub fn same(&self, other: &Field) -> bool {
        self == other || {
            let (mut a, mut b) = (self.clone(), other.clone());
            let bare = |f: &mut Field| f.floats_mut().into_iter().map(|v| std::mem::replace(v, 0.0).to_bits()).collect::<Vec<u32>>();
            bare(&mut a) == bare(&mut b) && a == b
        }
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty() && self.places.is_empty() && self.outlines.is_empty() && self.bonds.is_empty() && self.accessories.is_empty() && self.routes.is_empty()
    }

    pub fn node(&self, id: u64) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn segment(&self, id: u64) -> Option<&Segment> {
        self.segments.iter().find(|s| s.id == id)
    }

    /// Name of a node, `N<id>` without one.
    pub fn node_name(&self, id: u64) -> String {
        match self.node(id) {
            Some(n) if !n.name.is_empty() => n.name.clone(),
            _ => format!("N{id}"),
        }
    }

    /// Name of a segment, `S<id>` without one.
    pub fn segment_name(&self, id: u64) -> String {
        match self.segment(id) {
            Some(s) if !s.name.is_empty() => s.name.clone(),
            _ => format!("S{id}"),
        }
    }

    /// Length of a segment in metres: as set, otherwise the distance of its nodes.
    pub fn segment_length(&self, s: &Segment) -> f32 {
        if s.length > 0.0 {
            return s.length;
        }
        match (self.node(s.a), self.node(s.b)) {
            (Some(a), Some(b)) => ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt(),
            _ => 0.0,
        }
    }

    /// Removes a node with its segments and places.
    pub fn remove_node(&mut self, id: u64) -> bool {
        let n = self.nodes.len();
        self.nodes.retain(|x| x.id != id);
        let gone: Vec<u64> = self.segments.iter().filter(|s| s.a == id || s.b == id).map(|s| s.id).collect();
        self.segments.retain(|s| s.a != id && s.b != id);
        self.places.retain(|p| p.node != id);
        for r in &mut self.routes {
            r.via.retain(|v| *v != id);
            r.avoid.retain(|s| !gone.contains(s));
        }
        self.nodes.len() != n
    }

    pub fn remove_segment(&mut self, id: u64) -> bool {
        let n = self.segments.len();
        self.segments.retain(|s| s.id != id);
        for r in &mut self.routes {
            r.avoid.retain(|s| *s != id);
        }
        self.segments.len() != n
    }

    /// Route definition of a cable (created on demand).
    pub fn route_mut(&mut self, cable: &str) -> &mut RouteDef {
        if let Some(i) = self.routes.iter().position(|r| r.cable == cable) {
            return &mut self.routes[i];
        }
        self.routes.push(RouteDef { cable: cable.into(), ..Default::default() });
        self.routes.last_mut().expect("just pushed")
    }

    /// Cable routes and accessories, independent of device endpoint tags.
    pub fn rename_cable(&mut self,old:&str,new:&str) {
        for route in self.routes.iter_mut().filter(|route|route.cable==old) {route.cable.set(new);}
        for accessory in self.accessories.iter_mut().filter(|accessory|accessory.cable==old) {accessory.cable.set(new);}
    }
}

impl Accessory {
    /// Number of ends it is used at.
    pub fn ends(&self) -> u32 {
        if self.at.is_empty() { 2 } else { 1 }
    }

    pub fn at_end(&self, tag: &str) -> bool {
        self.at.is_empty() || self.at == tag
    }
}

impl AccessoryKind {
    pub const ALL: [AccessoryKind; 9] = [
        AccessoryKind::Gland,
        AccessoryKind::EmcGland,
        AccessoryKind::Connector,
        AccessoryKind::StrainRelief,
        AccessoryKind::ShieldClamp,
        AccessoryKind::ProtectiveHose,
        AccessoryKind::EndSleeve,
        AccessoryKind::Marker,
        AccessoryKind::Other,
    ];

    pub fn title(self) -> &'static str {
        match self {
            AccessoryKind::Gland => tr("Cable gland"),
            AccessoryKind::EmcGland => tr("EMC cable gland"),
            AccessoryKind::Connector => tr("Connector"),
            AccessoryKind::StrainRelief => tr("Strain relief"),
            AccessoryKind::ShieldClamp => tr("Shield clamp"),
            AccessoryKind::ProtectiveHose => tr("Protective hose"),
            AccessoryKind::EndSleeve => tr("End sleeve"),
            AccessoryKind::Marker => tr("Cable marker"),
            AccessoryKind::Other => tr("Other"),
        }
    }

    /// The keys of all kinds, for parameters of commands.
    pub const KEYS: [&'static str; Self::ALL.len()] = openecraft_base::enum_keys!(AccessoryKind);

    pub const fn key(self) -> &'static str {
        match self {
            AccessoryKind::Gland => "gland",
            AccessoryKind::EmcGland => "emc_gland",
            AccessoryKind::Connector => "connector",
            AccessoryKind::StrainRelief => "strain_relief",
            AccessoryKind::ShieldClamp => "shield_clamp",
            AccessoryKind::ProtectiveHose => "protective_hose",
            AccessoryKind::EndSleeve => "end_sleeve",
            AccessoryKind::Marker => "marker",
            AccessoryKind::Other => "other",
        }
    }

    pub fn from_key(key: &str) -> Option<AccessoryKind> {
        AccessoryKind::ALL.into_iter().find(|k| k.key() == key.trim().to_ascii_lowercase())
    }

    /// Makes contact with the cable shield.
    pub fn contacts_shield(self) -> bool {
        matches!(self, AccessoryKind::EmcGland | AccessoryKind::ShieldClamp | AccessoryKind::Connector)
    }

    /// Clamps the cable sheath (diameter checked against the clamping range).
    pub fn clamps(self) -> bool {
        matches!(self, AccessoryKind::Gland | AccessoryKind::EmcGland | AccessoryKind::StrainRelief)
    }
}

impl BondKind {
    pub const ALL: [BondKind; 3] = [BondKind::Main, BondKind::Supplementary, BondKind::Functional];

    pub fn title(self) -> &'static str {
        match self {
            BondKind::Main => tr("Main bonding"),
            BondKind::Supplementary => tr("Supplementary bonding"),
            BondKind::Functional => tr("Functional bonding"),
        }
    }

    /// The keys of all kinds, for parameters of commands.
    pub const KEYS: [&'static str; Self::ALL.len()] = openecraft_base::enum_keys!(BondKind);

    pub const fn key(self) -> &'static str {
        match self {
            BondKind::Main => "main",
            BondKind::Supplementary => "supplementary",
            BondKind::Functional => "functional",
        }
    }

    pub fn from_key(key: &str) -> Option<BondKind> {
        BondKind::ALL.into_iter().find(|k| k.key() == key.trim().to_ascii_lowercase())
    }

    /// Smallest copper cross-section in mm².
    pub fn minimum(self) -> f32 {
        match self {
            BondKind::Main => 6.0,
            BondKind::Supplementary => 2.5,
            BondKind::Functional => 0.0,
        }
    }
}

impl RouteDef {
    pub fn is_empty(&self) -> bool {
        self.via.is_empty() && self.avoid.is_empty()
    }
}

impl Segment {
    /// Usable cross-section in mm² with the fill limit; `None` without dimensions.
    pub fn capacity(&self, fill: f32) -> Option<f32> {
        (self.width > 0.0 && self.height > 0.0).then(|| self.width * self.height * fill / 100.0 * (1.0 - self.reserve / 100.0))
    }
}

impl SegmentKind {
    pub const ALL: [SegmentKind; 7] = [SegmentKind::Tray, SegmentKind::Ladder, SegmentKind::Trunking, SegmentKind::Conduit, SegmentKind::DragChain, SegmentKind::Buried, SegmentKind::Free];

    pub fn title(self) -> &'static str {
        match self {
            SegmentKind::Tray => tr("Cable tray"),
            SegmentKind::Ladder => tr("Cable ladder"),
            SegmentKind::Trunking => tr("Trunking"),
            SegmentKind::Conduit => tr("Conduit"),
            SegmentKind::DragChain => tr("Drag chain"),
            SegmentKind::Buried => tr("Buried"),
            SegmentKind::Free => tr("Free run"),
        }
    }

    /// The keys of all kinds, for parameters of commands.
    pub const KEYS: [&'static str; Self::ALL.len()] = openecraft_base::enum_keys!(SegmentKind);

    pub const fn key(self) -> &'static str {
        match self {
            SegmentKind::Tray => "tray",
            SegmentKind::Ladder => "ladder",
            SegmentKind::Trunking => "trunking",
            SegmentKind::Conduit => "conduit",
            SegmentKind::DragChain => "drag_chain",
            SegmentKind::Buried => "buried",
            SegmentKind::Free => "free",
        }
    }

    pub fn from_key(key: &str) -> Option<SegmentKind> {
        SegmentKind::ALL.into_iter().find(|k| k.key() == key.trim().to_ascii_lowercase())
    }

    /// Metal carriers are part of the equipotential bonding.
    pub fn metallic(self) -> bool {
        matches!(self, SegmentKind::Tray | SegmentKind::Ladder | SegmentKind::Trunking)
    }

    /// Cost of a metre against a cable carrier: free runs only where nothing else goes.
    pub fn factor(self) -> f32 {
        if self == SegmentKind::Free { 3.0 } else { 1.0 }
    }
}

#[cfg(test)]
mod tests;
