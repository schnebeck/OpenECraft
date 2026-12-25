//! Data of `crate::routing3d` that the project file holds (see `docs/architecture.md`).

use serde::{Deserialize, Serialize};
use openecraft_parts::vec3::V3;
use openecraft_i18n::tr;
use openecraft_i18n::{tr_fmt, tr_const};

/// Ends at which the shield of a cable is connected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShieldEnds {
    #[default]
    Both,
    First,
    Second,
    None,
}

/// A routing reservation: a box of an enclosure (enclosure coordinates).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reservation {
    pub id: u64,
    pub name: String,
    pub min: V3,
    pub max: V3,
    pub mode: ReserveMode,
}

/// What a reservation keeps the space for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReserveMode {
    /// Nothing is routed through it (room for later devices, the swing of the door).
    #[default]
    Keepout,
    /// Only this class is routed through it.
    For(Class),
}

/// Segregation class of what is routed: classes that must keep apart avoid each
/// other's neighbourhood ([`RoutingRules::segregation`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Class {
    /// Mains and motor circuits (phase, neutral, PE, more than 50 V AC / 120 V DC).
    Power,
    /// Control circuits (24 V DC …).
    #[default]
    Control,
    /// Signals, analogue values, bus and network cables, shielded cables.
    Signal,
    /// Hoses and pipes.
    Fluid,
}

/// Rules of the 3D routing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoutingRules {
    /// Edge length of the routing grid, mm.
    pub grid: f32,
    /// Distance of the lines the control points of all routes snap to, mm; 0: none.
    pub point_grid: f32,
    /// Distance routes keep from devices, rails and busbars, mm.
    pub clearance: f32,
    /// A way through free air costs this many times the way in a duct or path.
    pub free_factor: f32,
    /// Distance between classes that keep apart (power – signal, power – fluid), mm.
    pub segregation: f32,
    /// A way closer than the segregation distance costs this many times more.
    pub segregation_factor: f32,
    /// Wires are routed in 3D as well (otherwise through the cable ducts on the plate).
    pub wires_3d: bool,
    /// Opt in to retaining impossible ahead searches when channel fill changes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reuse_failed_searches: bool,
    /// The cable ducts are filled from their floor up; otherwise the wires lie in them as
    /// high as they come through the walls.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fill_from_floor: bool,
    /// Wires to the door run straight out of their connection points there and in a loop
    /// round the hinge as long as the way round it; otherwise the loop is taken as 150 mm.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hinge_loop: bool,
    /// Smallest bend radius as a multiple of the outer diameter: wires, cables, tubes.
    pub bend_wire: f32,
    pub bend_cable: f32,
    pub bend_tube: f32,
    /// Cut lengths are rounded up to these steps (mm): wires, cables, tubes.
    pub cut_wire: f32,
    pub cut_cable: f32,
    pub cut_tube: f32,
    /// Length added to each cable end in the enclosure (stripping, connection), mm.
    pub cable_reserve: f32,
    /// Length of a shield pigtail where there is no shield clamp, mm.
    pub pigtail: f32,
    /// How cables, wires and tubes are laid in rooms unless set for one of them
    /// ([`super::panel::Layout::laying`]).
    #[serde(skip_serializing_if = "Laying::is_surface")]
    pub laying: Laying,
    /// Depth of the slots cut into the walls for flush-mounted lines: the line lies this
    /// deep behind the surface of the wall (its middle half its thickness less), mm.
    pub slot_depth: f32,
    /// Depth of the lines laid in the floor below its surface (in the screed or on the
    /// raw floor below it), mm.
    pub floor_depth: f32,
    /// The installation zones flush-mounted lines run in (by default those of DIN
    /// 18015-3).
    pub zones: Vec<InstallationZone>,
}

/// How a cable, wire or tube is laid in a room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Laying {
    /// On the walls, the ceiling and the floor, in cable ducts and along pipe runs.
    #[default]
    Surface,
    /// Flush-mounted in slots in the walls, along the installation zones.
    Wall,
    /// Flush-mounted in the floor, down and up the walls in the vertical zones.
    Floor,
}

impl Laying {
    pub fn is_surface(&self) -> bool {
        *self == Laying::Surface
    }
}

/// Where an installation zone lies in a room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ZoneKind {
    /// Along the walls, from `from` to `to` above the floor.
    #[default]
    AboveFloor,
    /// Along the walls, from `from` to `to` below the ceiling.
    BelowCeiling,
    /// Up the walls, from `from` to `to` beside the corners of the room.
    BesideCorners,
    /// Up the walls, from `from` to `to` beside the doors.
    BesideDoors,
    /// Up the walls, from `from` to `to` beside the windows.
    BesideWindows,
    /// In the floor along the walls, from `from` to `to` away from them.
    Floor,
    /// In the ceiling along the walls, from `from` to `to` away from them (shown, not
    /// routed through).
    Ceiling,
}

/// An installation zone: a band of the walls, the floor or the ceiling of a room in
/// which flush-mounted lines run (DIN 18015-3).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InstallationZone {
    /// Short name, e.g. "ZW-u".
    pub name: String,
    pub kind: ZoneKind,
    /// The band from `from` to `to` (see [`ZoneKind`]), mm.
    pub from: f32,
    pub to: f32,
    /// Lines run in it (the middle zone of kitchens only where it is switched on).
    pub on: bool,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// A routing path drawn in an enclosure: a channel through free space (cable tray,
/// cable clamp rail, tube guide) that routes prefer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoutingPath {
    pub id: u64,
    pub name: String,
    pub kind: PathKind,
    /// Corner points in enclosure coordinates (x right, y down from the top left
    /// front corner, z from the rear wall).
    pub points: Vec<V3>,
    /// Width of the path: diameter of the space its contents may take, mm.
    pub width: f32,
    /// Classes allowed on the path; empty: all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<Class>,
    /// Share of the capacity kept free for later additions, percent.
    pub reserve: f32,
    /// The face of a room the path runs along (pipe runs, see
    /// `crate::panel::add_pipe_run`); `None` for paths through an enclosure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<super::panel::Face>,
    /// Nothing is routed along it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
    /// Length for the wires and hoses it leads from cable duct to cable duct, mm; 0: as
    /// drawn.
    #[serde(skip_serializing_if = "is_zero")]
    pub length: f32,
}

/// A place where wires, cables and tubes cross from a door leaf to the cabinet, over the
/// hinge of the leaf (roadmap 2.27). Nothing is routed through it yet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DoorCrossing {
    pub id: u64,
    pub name: String,
    /// Index of its leaf from the left (`crate::panel::doors::leaves`); the leaf may be gone.
    pub leaf: usize,
    /// Its middle at the hinge, down from the top edge of the door, mm.
    pub y: f32,
    /// Width along the hinge, mm.
    pub width: f32,
    /// Length of the loop round the hinge, mm; 0: as without a crossing (worked out or
    /// 150 mm, [`RoutingRules::hinge_loop`]).
    #[serde(skip_serializing_if = "is_zero")]
    pub length: f32,
    pub kind: PathKind,
    /// Classes it admits; empty: all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<Class>,
}

/// What a routing path or a door crossing is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PathKind {
    #[default]
    Any,
    Wires,
    Cables,
    Tubes,
}

/// A route frozen for production: the recalculation keeps it while it is still
/// possible and its ends have not moved.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FrozenRoute {
    /// Key of the route (`crate::routing3d::RoutedItem::key`), bound to its devices or cable by id in memory.
    pub key: super::device_ref::RouteText,
    pub kind: RouteKind,
    /// Id of the enclosure the points are relative to.
    pub enclosure: u64,
    /// Corner points relative to that enclosure.
    pub points: Vec<V3>,
    /// Length when it was frozen, mm.
    pub length: f32,
    /// A route through a room into its cabinets: its legs, each relative to its own
    /// enclosure (`points` is then empty).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub legs: Vec<FrozenLeg>,
}

/// A leg of a frozen route (see [`FrozenRoute::legs`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FrozenLeg {
    /// Id of the enclosure (cabinet or room) the points are relative to.
    pub enclosure: u64,
    pub points: Vec<V3>,
}

/// How a wire, cable or tube is laid by hand; one without it is laid by the automatic
/// routing. Either it is led through control points (added on its route or placed one
/// after the other in the panel layout), in order from its start to its end, or it
/// follows another route side by side. It keeps its bend radius and clear of everything.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteControl {
    /// Key of the route (`crate::routing3d::RoutedItem::key`), bound to its devices or cable by id in memory.
    pub key: super::device_ref::RouteText,
    pub points: Vec<ControlPoint>,
    /// The stretch from the last control point to the end runs straight, at any angle.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub slant_end: bool,
    /// The automatic routing lays that stretch ([`ControlPoint::auto`]).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto_end: bool,
    /// Key of the route this one runs beside: all its way, or from and to where its own
    /// `points` say ([`ControlPoint::joint`]); those before and after lead it there. Without
    /// such a point its own ones lead it only where that route is gone and had no control
    /// points it could take over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follow: Option<super::device_ref::RouteText>,
    /// The routes it runs beside on the further stretches its `points` mark, one for each, in
    /// their order (`follow`: on the first one); see [`RouteControl::beside`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub further: Vec<super::device_ref::RouteText>,
    /// Its layer in the cable ducts: it lies under the routes of higher layers and over those
    /// of lower ones. 0: that of all routes nothing is set for.
    #[serde(skip_serializing_if = "super::is_zero")]
    pub layer: i32,
    /// Cables: where the sheath ends at the first and at the second end. From there on the
    /// cores run one by one, each a route of its own; without it they part at the device.
    #[serde(skip_serializing_if = "unstripped")]
    pub strip: [Option<ControlPoint>; 2],
}

fn unstripped(strip: &[Option<ControlPoint>; 2]) -> bool {
    *strip == [None; 2]
}

/// A rule of the ordered list of routing rules (`Layout::route_rules`, roadmap 2.27): the
/// cable ducts and routing paths what it applies to takes, in order, or avoids. The order of
/// the list is the priority. A step that cannot be followed is skipped and reported
/// (`crate::panel::route_rules`); it stays here until it is removed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteRule {
    pub id: u64,
    pub applies_to: RuleTarget,
    pub steps: Vec<RouteStep>,
}

/// What a routing rule applies to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RuleTarget {
    /// One wire by its two ends (`-K1:2|-X1:1`, `crate::routing3d::wire_key`), either way round.
    Wire(super::device_ref::RouteText),
    /// Every wire of the potential (as the wiring shows it), and a cable all of whose cores carry it.
    Potential(String),
    /// Every wire and cable of the class.
    Class(Class),
    /// Every cable.
    Cables,
    /// Every wire that is no core of a cable.
    Wires,
}

impl Default for RuleTarget {
    fn default() -> Self {
        RuleTarget::Wire(Default::default())
    }
}

impl RouteRule {
    /// The key of the one wire it applies to, bound to its devices by id in memory; `None` for a general rule.
    pub fn wire(&self) -> Option<&super::device_ref::RouteText> {
        match &self.applies_to {
            RuleTarget::Wire(key) => Some(key),
            _ => None,
        }
    }

    pub fn wire_mut(&mut self) -> Option<&mut super::device_ref::RouteText> {
        match &mut self.applies_to {
            RuleTarget::Wire(key) => Some(key),
            _ => None,
        }
    }
}

/// A step of a routing rule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteStep {
    pub take: Take,
    /// Id of the cable duct or routing path; it may outlive it.
    pub object: u64,
}

/// What a step does with its duct or path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Take {
    #[default]
    Through,
    Avoid,
}

/// A control point of a route (see [`RouteControl`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControlPoint {
    /// Id of the enclosure (cabinet or room) the point is relative to.
    pub enclosure: u64,
    /// Free in space: enclosure coordinates. On a surface (`on`): where it lies on it and
    /// how far it is lifted off it (0: the route lies on the surface, over a device in
    /// front of it).
    pub at: V3,
    /// The surface it lies on; none: free in space.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<Surface>,
    /// The stretch that leads to it runs straight, at any angle, not in right angles.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub slant: bool,
    /// The automatic routing lays the stretch that leads to it, through the cable ducts where
    /// that is best: the route is laid by hand before and after it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
    /// The route goes over to the one it follows, or leaves it, where that one comes nearest
    /// to this point ([`RouteControl::follow`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joint: Option<Joint>,
}

/// An end of the stretch a route follows another one on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Joint {
    /// It follows it from here on.
    From,
    /// It follows it up to here.
    To,
}

impl Joint {
    fn turned(self) -> Joint {
        match self {
            Joint::From => Joint::To,
            Joint::To => Joint::From,
        }
    }
}

impl ControlPoint {
    /// It lies on the door and turns with it.
    pub fn on_door(&self) -> bool {
        self.on == Some(Surface::Face(super::panel::Face::Door))
    }
}

/// What a control point lies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Surface {
    /// A face of the enclosure: face x and y.
    Face(super::panel::Face),
    /// Side wall 0 or 1 of a cable duct (by item id), through whose slots the route passes
    /// there: along the duct from its start and the height above its base.
    Duct(u64, u8),
}

/// What is routed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RouteKind {
    #[default]
    Wire,
    Cable,
    Tube,
}

impl Default for RoutingRules {
    fn default() -> Self {
        RoutingRules {
            grid: 25.0,
            point_grid: 2.0,
            clearance: 5.0,
            free_factor: 2.0,
            segregation: 100.0,
            segregation_factor: 4.0,
            wires_3d: false,
            reuse_failed_searches: false,
            fill_from_floor: false,
            hinge_loop: false,
            bend_wire: 4.0,
            bend_cable: 4.0,
            bend_tube: 5.0,
            cut_wire: 10.0,
            cut_cable: 100.0,
            cut_tube: 50.0,
            cable_reserve: 300.0,
            pigtail: 50.0,
            laying: Laying::Surface,
            slot_depth: 30.0,
            floor_depth: 60.0,
            zones: german_zones(),
        }
    }
}

impl RoutingRules {
    pub fn is_default(&self) -> bool {
        *self == RoutingRules::default()
    }

    /// Smallest bend radius (mm) of a route of `kind` with the outer `diameter`.
    pub fn bend_radius(&self, kind: RouteKind, diameter: f32) -> f32 {
        self.bend(kind) * diameter
    }

    pub fn bend(&self, kind: RouteKind) -> f32 {
        match kind {
            RouteKind::Wire => self.bend_wire,
            RouteKind::Cable => self.bend_cable,
            RouteKind::Tube => self.bend_tube,
        }
    }

    pub fn cut(&self, kind: RouteKind) -> f32 {
        match kind {
            RouteKind::Wire => self.cut_wire,
            RouteKind::Cable => self.cut_cable,
            RouteKind::Tube => self.cut_tube,
        }
    }
}

impl ShieldEnds {
    pub const ALL: [ShieldEnds; 4] = [ShieldEnds::Both, ShieldEnds::First, ShieldEnds::Second, ShieldEnds::None];

    pub fn is_both(&self) -> bool {
        *self == ShieldEnds::Both
    }

    pub fn title(self) -> &'static str {
        match self {
            ShieldEnds::Both => tr("Both ends"),
            ShieldEnds::First => tr("First end only"),
            ShieldEnds::Second => tr("Second end only"),
            ShieldEnds::None => tr("Not connected"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ShieldEnds::Both => "both",
            ShieldEnds::First => "first",
            ShieldEnds::Second => "second",
            ShieldEnds::None => "none",
        }
    }

    pub fn from_key(key: &str) -> Option<ShieldEnds> {
        ShieldEnds::ALL.into_iter().find(|k| k.key() == key.trim().to_ascii_lowercase())
    }

    /// The shield is connected at end 0 or 1.
    pub fn connects(self, end: usize) -> bool {
        matches!((self, end), (ShieldEnds::Both, _) | (ShieldEnds::First, 0) | (ShieldEnds::Second, 1))
    }
}

/// The installation zones of DIN 18015-3:2016 for the walls (horizontal 15 - 45 cm above
/// the floor and below the ceiling, the middle one 100 - 130 cm above the floor for
/// rooms with worktops, switched off; vertical 10 - 30 cm beside doors, windows and
/// corners) and the ceiling (20 - 50 cm from the walls), and a zone in the floor like
/// the one of the ceiling (the standard has none in the floor).
pub fn german_zones() -> Vec<InstallationZone> {
    let z = |name: &str, kind: ZoneKind, from: f32, to: f32, on: bool| InstallationZone { name: name.into(), kind, from, to, on };
    vec![
        z("ZW-o", ZoneKind::BelowCeiling, 150.0, 450.0, true),
        z("ZW-m", ZoneKind::AboveFloor, 1000.0, 1300.0, false),
        z("ZW-u", ZoneKind::AboveFloor, 150.0, 450.0, true),
        z("ZS-t", ZoneKind::BesideDoors, 100.0, 300.0, true),
        z("ZS-f", ZoneKind::BesideWindows, 100.0, 300.0, true),
        z("ZS-e", ZoneKind::BesideCorners, 100.0, 300.0, true),
        z("ZD-r", ZoneKind::Ceiling, 200.0, 500.0, true),
        z("ZF", ZoneKind::Floor, 200.0, 500.0, true),
    ]
}

impl ZoneKind {
    pub const ALL: [ZoneKind; 7] = [ZoneKind::AboveFloor, ZoneKind::BelowCeiling, ZoneKind::BesideCorners, ZoneKind::BesideDoors, ZoneKind::BesideWindows, ZoneKind::Floor, ZoneKind::Ceiling];

    pub fn key(&self) -> &'static str {
        match self {
            ZoneKind::AboveFloor => "above_floor",
            ZoneKind::BelowCeiling => "below_ceiling",
            ZoneKind::BesideCorners => "beside_corners",
            ZoneKind::BesideDoors => "beside_doors",
            ZoneKind::BesideWindows => "beside_windows",
            ZoneKind::Floor => "floor",
            ZoneKind::Ceiling => "ceiling",
        }
    }

    pub fn from_key(key: &str) -> Option<ZoneKind> {
        Self::ALL.into_iter().find(|k| k.key().eq_ignore_ascii_case(key.trim()))
    }

    /// Untranslated title (`tr` where shown).
    pub fn title(&self) -> &'static str {
        match self {
            ZoneKind::AboveFloor => tr_const!("Horizontal, above the floor"),
            ZoneKind::BelowCeiling => tr_const!("Horizontal, below the ceiling"),
            ZoneKind::BesideCorners => tr_const!("Vertical, beside the corners"),
            ZoneKind::BesideDoors => tr_const!("Vertical, beside the doors"),
            ZoneKind::BesideWindows => tr_const!("Vertical, beside the windows"),
            ZoneKind::Floor => tr_const!("In the floor, along the walls"),
            ZoneKind::Ceiling => tr_const!("In the ceiling, along the walls"),
        }
    }
}

impl ReserveMode {
    pub fn title(self) -> String {
        match self {
            ReserveMode::Keepout => tr("Keep free").to_string(),
            ReserveMode::For(c) => tr_fmt!("Only {}", c.title()),
        }
    }
}

impl RoutingPath {
    /// Usable cross-section in mm² (without the reserve).
    pub fn capacity(&self) -> f32 {
        std::f32::consts::PI / 4.0 * self.width * self.width * (1.0 - self.reserve.clamp(0.0, 100.0) / 100.0)
    }
}

impl PathKind {
    pub const ALL: [PathKind; 4] = [PathKind::Any, PathKind::Wires, PathKind::Cables, PathKind::Tubes];

    pub fn title(self) -> &'static str {
        match self {
            PathKind::Any => tr("Wires, cables and tubes"),
            PathKind::Wires => tr("Wires"),
            PathKind::Cables => tr("Cables"),
            PathKind::Tubes => tr("Tubes"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            PathKind::Any => "any",
            PathKind::Wires => "wires",
            PathKind::Cables => "cables",
            PathKind::Tubes => "tubes",
        }
    }

    pub fn from_key(key: &str) -> Option<PathKind> {
        PathKind::ALL.into_iter().find(|k| k.key() == key.trim().to_ascii_lowercase())
    }

    pub fn accepts(self, kind: RouteKind) -> bool {
        matches!((self, kind), (PathKind::Any, _) | (PathKind::Wires, RouteKind::Wire) | (PathKind::Cables, RouteKind::Cable) | (PathKind::Tubes, RouteKind::Tube))
    }
}

impl RouteKind {
    pub fn title(self) -> &'static str {
        match self {
            RouteKind::Wire => tr("Wire"),
            RouteKind::Cable => tr("Cable"),
            RouteKind::Tube => tr("Tube"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            RouteKind::Wire => "wire",
            RouteKind::Cable => "cable",
            RouteKind::Tube => "tube",
        }
    }
}

impl Class {
    pub const ALL: [Class; 4] = [Class::Power, Class::Control, Class::Signal, Class::Fluid];

    pub fn title(self) -> &'static str {
        match self {
            Class::Power => tr("Power"),
            Class::Control => tr("Control"),
            Class::Signal => tr("Signal"),
            Class::Fluid => tr("Fluid"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Class::Power => "power",
            Class::Control => "control",
            Class::Signal => "signal",
            Class::Fluid => "fluid",
        }
    }

    pub fn from_key(key: &str) -> Option<Class> {
        Class::ALL.into_iter().find(|c| c.key() == key.trim().to_ascii_lowercase())
    }

    pub fn bit(self) -> u8 {
        1 << self as u8
    }

    /// The two classes must be kept apart: power from signals and from fluids.
    pub fn keeps_apart(self, other: Class) -> bool {
        matches!((self, other), (Class::Power, Class::Signal) | (Class::Signal, Class::Power) | (Class::Power, Class::Fluid) | (Class::Fluid, Class::Power))
    }

    /// Bits of the classes this one keeps apart from.
    pub fn apart_bits(self) -> u8 {
        Class::ALL.into_iter().filter(|c| self.keeps_apart(*c)).fold(0, |m, c| m | c.bit())
    }
}

impl Laying {
    pub const ALL: [Laying; 3] = [Laying::Surface, Laying::Wall, Laying::Floor];

    pub fn key(&self) -> &'static str {
        match self {
            Laying::Surface => "surface",
            Laying::Wall => "wall",
            Laying::Floor => "floor",
        }
    }

    pub fn from_key(key: &str) -> Option<Laying> {
        Self::ALL.into_iter().find(|l| l.key().eq_ignore_ascii_case(key.trim()))
    }

    /// Untranslated title (`tr` where shown).
    pub fn title(&self) -> &'static str {
        match self {
            Laying::Surface => tr_const!("Surface-mounted"),
            Laying::Wall => tr_const!("Flush-mounted in the wall"),
            Laying::Floor => tr_const!("Flush-mounted in the floor"),
        }
    }
}

/// A control point and, where one of its joints is, the route it goes over to there or leaves
/// ([`RouteControl::edit_points`]).
pub type MarkedPoint = (ControlPoint, Option<super::device_ref::RouteText>);

/// A stretch a route runs beside another one on ([`RouteControl::beside`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beside<'a> {
    pub route: &'a super::device_ref::RouteText,
    /// The numbers of the control points where it goes over to that route and where it leaves
    /// it; none: from its start, up to its end.
    pub from: Option<usize>,
    pub to: Option<usize>,
}

/// The stretches the joints of `points` mark. One that is not ended ends where the next one
/// begins, and one without a begin after another one begins where that ends.
fn beside_stretches(points: &[ControlPoint]) -> Vec<(Option<usize>, Option<usize>)> {
    let mut out: Vec<(Option<usize>, Option<usize>)> = Vec::new();
    let mut open = false;
    for (n, joint) in points.iter().enumerate().filter_map(|(n, p)| Some((n, p.joint?))) {
        match joint {
            Joint::From => {
                if let Some(last) = out.last_mut().filter(|_| open) {
                    last.1 = Some(n);
                }
                out.push((Some(n), None));
            }
            Joint::To if open => {
                if let Some(last) = out.last_mut() {
                    last.1 = Some(n);
                }
            }
            Joint::To => out.push((out.last().and_then(|l| l.1), Some(n))),
        }
        open = joint == Joint::From;
    }
    out
}

impl RouteControl {
    /// It leads the route: through control points of its own or beside another one.
    pub fn leads(&self) -> bool {
        !self.points.is_empty() || self.follow.is_some()
    }

    /// Nothing is set for the route.
    pub fn is_idle(&self) -> bool {
        !self.leads() && self.layer == 0 && unstripped(&self.strip)
    }

    /// It follows another route from or to a point of its own, not all its way.
    pub fn joined(&self) -> bool {
        self.follow.is_some() && self.points.iter().any(|p| p.joint.is_some())
    }

    /// The number of the control point where it goes over to the route it follows, or where
    /// it leaves it.
    pub fn joint(&self, joint: Joint) -> Option<usize> {
        self.points.iter().position(|p| p.joint == Some(joint))
    }

    /// The routes it runs beside.
    pub fn leaders(&self) -> impl Iterator<Item = &super::device_ref::RouteText> {
        self.follow.iter().chain(&self.further)
    }

    pub fn leaders_mut(&mut self) -> impl Iterator<Item = &mut super::device_ref::RouteText> {
        self.follow.iter_mut().chain(&mut self.further)
    }

    /// The stretches it runs beside another route on, in order; none where it follows none.
    pub fn beside(&self) -> Vec<Beside<'_>> {
        let Some(first) = &self.follow else { return Vec::new() };
        let stretches = beside_stretches(&self.points);
        if stretches.is_empty() {
            return vec![Beside { route: first, from: None, to: None }];
        }
        stretches.into_iter().zip(self.leaders().chain(std::iter::repeat(self.further.last().unwrap_or(first)))).map(|((from, to), route)| Beside { route, from, to }).collect()
    }

    /// Changes its points: each comes with the route it goes over to there or leaves there, by
    /// which it runs beside the same ones as before. `edit` returns what this does.
    pub fn edit_points<T>(&mut self, edit: impl FnOnce(&mut Vec<MarkedPoint>) -> T) -> T {
        let beside: Vec<_> = self.beside().into_iter().map(|b| (b.route.clone(), b.from, b.to)).collect();
        let whole = self.follow.clone().filter(|_| !self.joined());
        let route = |n: usize, p: &ControlPoint| {
            let of = |j: Joint| beside.iter().find(|b| if j == Joint::From { b.1 == Some(n) } else { b.2 == Some(n) });
            p.joint.and_then(of).map(|b| b.0.clone())
        };
        let mut points: Vec<MarkedPoint> = std::mem::take(&mut self.points).into_iter().enumerate().map(|(n, p)| (p, route(n, &p))).collect();
        let done = edit(&mut points);
        self.points = points.iter().map(|p| p.0).collect();
        let at = |n: Option<usize>, j: Joint| n.map(|n| &points[n]).filter(|p| p.0.joint == Some(j)).and_then(|p| p.1.clone());
        let mut routes = beside_stretches(&self.points).into_iter().filter_map(|(from, to)| at(from, Joint::From).or_else(|| at(to, Joint::To)));
        self.follow = routes.next();
        self.further = routes.collect();
        if self.follow.is_none() {
            // Beside the other route all its way, as before.
            self.follow = whole;
        }
        done
    }

    /// Turned round: the last control point first, each stretch as it ran.
    pub fn turn(&mut self) {
        let mut routes: Vec<_> = self.beside().into_iter().map(|b| b.route.clone()).collect();
        let mut ways: Vec<(bool, bool)> = self.points.iter().map(|p| (p.slant, p.auto)).collect();
        ways.push((self.slant_end, self.auto_end));
        ways.reverse();
        self.points.reverse();
        for (p, way) in self.points.iter_mut().zip(&ways) {
            (p.slant, p.auto) = *way;
            p.joint = p.joint.map(Joint::turned);
        }
        (self.slant_end, self.auto_end) = ways[ways.len() - 1];
        routes.reverse();
        let mut routes = routes.into_iter();
        self.follow = routes.next();
        self.further = routes.collect();
        self.strip.swap(0, 1);
    }
}

#[cfg(test)]
mod tests;
