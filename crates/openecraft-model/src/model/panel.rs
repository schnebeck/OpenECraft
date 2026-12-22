//! Data of `crate::panel` that the project file holds (see `docs/architecture.md`).

use super::is_zero;

fn is_on(b: &bool) -> bool {
    *b
}
use serde::{Deserialize, Serialize};
use openecraft_i18n::{tr, tr_fmt};
use crate::geom::{p, P, R};
use openecraft_i18n::tr_const;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub enclosures: Vec<Enclosure>,
    /// Additional wire length per connection (stripping, reserve loops) in mm.
    pub wire_reserve: f32,
    /// Wire ends get ferrules (production wire list, bill of materials, 3D view), where
    /// no other termination is chosen for them (`terminations`).
    pub ferrules: bool,
    /// With ferrules: two wires ending at the same connection point share a twin
    /// ferrule, where neither has a termination chosen for it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub twin_ferrules: bool,
    /// Colour code of the ferrules (`crate::production::FerruleCode::ferrules`).
    #[serde(skip_serializing_if = "FerruleCode::is_din")]
    pub ferrule_code: FerruleCode,
    /// Terminations chosen for wire ends (ring terminals, …), see
    /// `crate::production::termination_of`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub terminations: Vec<WireTermination>,
    /// Connections whose ends were exchanged: the source each has now (see
    /// `netlist::ends`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub connection_sources: Vec<ConnectionSource>,
    /// Highest fill level of the cable ducts in percent (project check).
    pub duct_fill_limit: f32,
    /// Screws, nuts and rivet nuts of the fastening systems in the bill of materials.
    pub hardware: bool,
    /// A new cable that leaves an enclosure gets a cable gland of its size in the
    /// bottom where no free gland takes it (`crate::routing3d::glands`); on by default.
    #[serde(skip_serializing_if = "is_on")]
    pub auto_glands: bool,
    /// 3D macros of the project (groups of items to insert again).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub macros: Vec<PanelMacro>,
    /// Rules of the 3D routing.
    #[serde(skip_serializing_if = "super::routing3d::RoutingRules::is_default")]
    pub routing: super::routing3d::RoutingRules,
    /// Routes frozen for production.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub frozen: Vec<super::routing3d::FrozenRoute>,
    /// Control points cables and tubes are led through, by the key of their route.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<super::routing3d::RouteControl>,
    /// How single cables, wires and tubes are laid in rooms (by the key of their route),
    /// where not as the routing rules say ([`super::routing3d::RoutingRules::laying`]).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub laying: std::collections::BTreeMap<super::device_ref::RouteText, super::routing3d::Laying>,
    /// Cell temperatures the strings of the PV arrays are designed for.
    #[serde(skip_serializing_if = "PvDesign::is_default")]
    pub pv_design: PvDesign,
    /// Rules of the layout checks: clearances, collision classes, heights, thermal
    /// and manufacturing limits.
    #[serde(skip_serializing_if = "PanelRules::is_default")]
    pub checks: PanelRules,
    /// Machines, machining strategy, copper bars, jobs and production feedback.
    #[serde(skip_serializing_if = "super::manufacturing::Manufacturing::is_default")]
    pub manufacturing: super::manufacturing::Manufacturing,
    /// Buildings of the plant: their levels and shafts; rooms stand on their levels
    /// (see `crate::panel::buildings`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub buildings: Vec<Building>,
    /// Ways for cables and pipes between buildings, from a building entry of one to a
    /// building entry of another.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub site_links: Vec<SiteLink>,
    /// Ids of the schematic pages the installation draws the devices of its final
    /// circuits on, one per protective device (see `crate::installation::add_device`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub installation_pages: Vec<u64>,
    /// The plot the plant stands on: its boundary, which the buildings stay inside, and
    /// the reference point that ties the plant to a geographic coordinate system (see
    /// `crate::panel::plot`).
    #[serde(skip_serializing_if = "Plot::is_default")]
    pub plot: Plot,
    /// The daylight of the plot for the lighting calculation (see
    /// `crate::lighting::daylight`).
    #[serde(skip_serializing_if = "super::lighting::Daylight::is_default")]
    pub daylight: super::lighting::Daylight,
    /// A year of weather at the place of the plot, for the daylight over a year.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<super::lighting::WeatherYear>,
}

/// Colour code of the insulating collars of ferrules; the sizes are those of
/// DIN 46228-4 (sizes and parts in `crate::production`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FerruleCode {
    /// DIN 46228-4, the colours of UL 486F-E as well.
    #[default]
    Din,
    /// NF C 63-023, the French colour code.
    French,
    /// The special colour series of the manufacturers (also called German colour code).
    Special,
}

impl FerruleCode {
    pub fn is_din(&self) -> bool {
        *self == FerruleCode::Din
    }
}

/// How a wire end is terminated: stripped bare, with a ferrule or a crimped terminal
/// (sizes and parts in `crate::production`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Termination {
    /// Stripped, the bare conductor.
    Bare,
    /// Insulated ferrule (DIN 46228-4).
    Ferrule,
    /// Twin ferrule: two wires in one ferrule.
    TwinFerrule,
    /// Ring terminal (cable lug); uninsulated tubular cable lug from 10 mm².
    Ring,
    /// Fork (spade) terminal.
    Fork,
    /// Pin terminal.
    Pin,
    /// Flat plug (male tab 6.3 mm).
    Blade,
    /// Flat receptacle (female 6.3 mm).
    Receptacle,
}

/// The termination of the wire ends at a connection point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WireTermination {
    /// Connection point (`-K1:13`), or a device (`-K1`: all its connection points); bound to the device by id in memory.
    pub at: super::device_ref::DeviceText,
    /// The other end of the wire (`-X1:3`): only that wire; empty: every wire at `at`.
    #[serde(default, skip_serializing_if = "str::is_empty")]
    pub to: super::device_ref::DeviceText,
    pub kind: Termination,
}

/// The source and the target of a connection, set by exchanging its ends: connection
/// points (`-K1:13`, `-X1:3`) as `netlist::pin_designation` writes them, bound to their devices by id in memory.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConnectionSource {
    pub source: super::device_ref::DeviceText,
    pub target: super::device_ref::DeviceText,
}

impl ConnectionSource {
    /// Whether it is the connection between `a` and `b`, either way round.
    pub fn joins(&self, a: &str, b: &str) -> bool {
        (self.source == a && self.target == b) || (self.source == b && self.target == a)
    }
}

/// The plot (parcel of land) of the plant.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plot {
    /// Name, e.g. the cadastral parcel.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Corners of its boundary in the plant (x, z in mm); empty for none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<[f32; 2]>,
    /// The georeferenced point everything is measured from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<GeoReference>,
    /// Freestanding (ground-mounted) PV arrays on it, their places in the plant (see
    /// `crate::panel::solar`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub solar: Vec<PvArray>,
}

impl Plot {
    pub fn is_default(&self) -> bool {
        *self == Plot::default()
    }
}

/// A point of the plant with its coordinates in a geographic (projected) coordinate
/// reference system: the plant's x and z are measured from it towards east and north,
/// turned by the direction of grid north.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeoReference {
    /// Name, e.g. a survey point.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Where it is in the plant: x and z of the floor plan, mm.
    pub x: f32,
    pub z: f32,
    /// Its height above the plant's ground level (±0), mm.
    #[serde(skip_serializing_if = "is_zero")]
    pub y: f32,
    /// Its easting and northing in the coordinate reference system, m.
    pub easting: f64,
    pub northing: f64,
    /// Its height above the datum of the coordinate reference system (sea level), m.
    pub height: f64,
    /// Coordinate reference system, e.g. "EPSG:25832" (ETRS89 / UTM zone 32N).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub crs: String,
    /// Direction of grid north in the plant, degrees counter-clockwise seen from above
    /// from -z (at 0 north is towards the rear, at 90 towards -x).
    #[serde(skip_serializing_if = "is_zero")]
    pub north: f32,
    /// Its latitude and longitude (WGS 84), degrees, if known (IFC export).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
}

/// A building of the plant: levels on top of each other on which its rooms stand, and
/// shafts through its levels. Building coordinates: x and z of the floor plan from the
/// building's place in the plant, y up from its ground level (±0).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Building {
    pub id: u64,
    /// Location designation, e.g. "+B1".
    pub name: String,
    pub description: String,
    /// Place of the building's origin in the plant (mm, like the place of a line-up).
    pub site: SitePlace,
    /// The levels from the lowest up.
    pub levels: Vec<Level>,
    pub shafts: Vec<Shaft>,
    /// Stairs from level to level (see `crate::panel::stairs`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stairs: Vec<Stair>,
    /// Roofs over the building; they cut the ceilings of the rooms below them (see
    /// `crate::panel::roofs`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub roofs: Vec<Roof>,
    /// Earth electrodes: foundation and ring earth electrodes, earth rods (see
    /// `crate::panel::earthing`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub electrodes: Vec<Electrode>,
    /// Lightning protection system (see `crate::panel::lightning`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lightning: Option<Lightning>,
}

/// Material of an earth electrode or of the conductors and rods of a lightning
/// protection system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Material {
    /// Hot-dip galvanised steel.
    #[default]
    GalvanisedSteel,
    /// Stainless steel V4A.
    StainlessSteel,
    Copper,
    /// Copper-bonded steel (earth rods).
    CopperBondedSteel,
    Aluminium,
}

/// How an air-termination rod stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RodBase {
    /// Held by a rod holder on the roof or on the ridge.
    #[default]
    Holder,
    /// On a concrete base (flat roofs, without piercing the covering).
    ConcreteBase,
}

/// What an earth electrode is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ElectrodeKind {
    /// In the concrete of the foundation slab of the lowest level: a closed ring along
    /// the outer walls, divided into meshes.
    #[default]
    Foundation,
    /// In the soil round the building, outside its walls.
    Ring,
    /// An earth rod driven vertically into the soil.
    Rod,
}

/// An earth electrode of a building.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Electrode {
    pub id: u64,
    /// Name, e.g. "E1".
    pub name: String,
    pub kind: ElectrodeKind,
    /// Foundation: how far inside the outer walls, ring: how far outside them, mm.
    pub distance: f32,
    /// Ring: depth below the ground level; rod: depth of its top, mm.
    pub depth: f32,
    /// Foundation: the largest mesh, mm.
    pub mesh: f32,
    /// Rod: its place in the building's floor plan and its length, mm.
    pub x: f32,
    pub z: f32,
    pub length: f32,
    /// Its material; none: that of its kind (foundation galvanised steel, ring and rod
    /// stainless steel).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    /// Rod: its diameter; foundation and ring: of a round wire, 0 for a flat strip, mm.
    pub diameter: f32,
    /// Part of its strip, wire or rod; empty: the one of its material and diameter.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
    /// Device (main earthing busbar) it is connected to, e.g. "=GRID+HR-X1".
    #[serde(skip_serializing_if = "str::is_empty")]
    pub busbar: super::device_ref::DeviceText,
}

impl Default for Electrode {
    fn default() -> Self {
        Electrode { id: 0, name: String::new(), kind: ElectrodeKind::Foundation, distance: 100.0, depth: 500.0, mesh: 20_000.0, x: 0.0, z: 0.0, length: 3000.0, material: None, diameter: 0.0, part: String::new(), busbar: Default::default() }
    }
}

/// The lightning protection system of a building: air-termination conductors on the
/// ridges and hips (a mesh on flat roofs) and air-termination rods, down conductors
/// along the outer walls with test joints, connected to the earth electrodes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lightning {
    /// Class of the lightning protection system, I … IV (1 … 4).
    pub class: u8,
    /// Number of down conductors; 0: as many as the class needs for the perimeter.
    pub down_conductors: u32,
    /// Material of the conductors; none: aluminium.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    /// Diameter of the conductors (round wire), mm.
    pub diameter: f32,
    /// Part of the conductors (round wire); empty: the one of their material and diameter.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
    /// Mounting hardware: the parts of the conductor holders on the roof and on the walls
    /// (empty: generic) and their greatest distance, mm.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub roof_holder: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wall_holder: String,
    pub holder_spacing: f32,
    /// Height of the test joints above the ground, mm.
    pub test_joint: f32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rods: Vec<AirRod>,
}

impl Default for Lightning {
    fn default() -> Self {
        Lightning { class: 3, down_conductors: 0, material: None, diameter: 8.0, part: String::new(), roof_holder: String::new(), wall_holder: String::new(), holder_spacing: 1000.0, test_joint: 1000.0, rods: Vec::new() }
    }
}

/// An air-termination rod on a roof.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AirRod {
    pub id: u64,
    pub name: String,
    /// Its foot in the building's floor plan, mm.
    pub x: f32,
    pub z: f32,
    /// Height above the covering, mm.
    pub height: f32,
    /// Its material (none: aluminium) and diameter, mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    pub diameter: f32,
    pub base: RodBase,
    /// Its part; empty: the one of its material and diameter.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
}

impl Default for AirRod {
    fn default() -> Self {
        AirRod { id: 0, name: String::new(), x: 0.0, z: 0.0, height: 1500.0, material: None, diameter: 16.0, base: RodBase::Holder, part: String::new() }
    }
}

/// How a stair runs from its foot to its head.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StairKind {
    /// One straight flight.
    #[default]
    Straight,
    /// Two flights at a right angle with a quarter landing between them.
    QuarterLanding,
    /// Three flights, turned twice at a right angle, with two quarter landings.
    TwoQuarterLandings,
    /// Two flights side by side running in opposite directions, with a half landing.
    HalfLanding,
    /// Winding steps round a newel.
    Spiral,
}

/// The side a stair turns to on the way up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Turn {
    #[default]
    Left,
    Right,
}

/// A stair of a building from the floor of one level up to the floor of another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stair {
    pub id: u64,
    pub name: String,
    pub kind: StairKind,
    pub turn: Turn,
    /// Middle of the front edge of its lowest step in the building's floor plan, mm.
    pub x: f32,
    pub z: f32,
    /// Direction of its first flight, degrees counter-clockwise seen from above: at 0
    /// it runs up towards +x.
    pub angle: f32,
    /// Width of its flights, mm.
    pub width: f32,
    /// Going (depth) of a step, mm.
    pub tread: f32,
    /// Ids of the level it starts on and of the level it leads up to.
    pub bottom: u64,
    pub top: u64,
}

impl Default for Stair {
    fn default() -> Self {
        Stair { id: 0, name: String::new(), kind: StairKind::Straight, turn: Turn::Left, x: 0.0, z: 0.0, angle: 0.0, width: 1000.0, tread: 270.0, bottom: 0, top: 0 }
    }
}

/// The form of a roof.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoofShape {
    Flat,
    /// Mono-pitch (shed) roof: one slope from the low eaves up to the high side.
    Shed,
    /// Gable roof: two slopes up to the ridge, gables at the ends.
    #[default]
    Gable,
    /// Hip roof: slopes on all four sides, a ridge along the longer side.
    Hip,
    /// Pyramid (tent) roof: four slopes up to one point.
    Pyramid,
}

/// A roof over a rectangle of a building's floor plan. The underside of its slopes
/// starts at the height of the eaves over the edges of the rectangle and rises at the
/// pitch towards the ridge; it may reach down through several levels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Roof {
    pub id: u64,
    pub name: String,
    pub shape: RoofShape,
    /// Rear left corner and size of the rectangle it covers (the outer walls) in the
    /// building's floor plan, mm.
    pub x: f32,
    pub z: f32,
    pub width: f32,
    pub depth: f32,
    /// The ridge (gable, hip) or the slope (shed: it rises across it) runs along z
    /// instead of x.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub along_z: bool,
    /// Shed roofs: the low eaves at the rear (or left) instead of the front (or right).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flip: bool,
    /// Height of the underside of the roof over the edges of the rectangle above the
    /// building's ground level, mm.
    pub eaves: f32,
    /// Pitch of the slopes, degrees.
    pub pitch: f32,
    /// How far it reaches out over the walls, mm.
    pub overhang: f32,
    /// Thickness of the roof (rafters, insulation, covering), mm.
    pub thickness: f32,
    /// Roof windows in its slopes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<RoofWindow>,
    /// Solar (PV) arrays on it (see `crate::panel::solar`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub solar: Vec<PvArray>,
}

impl Default for Roof {
    fn default() -> Self {
        Roof { id: 0, name: String::new(), shape: RoofShape::Gable, x: 0.0, z: 0.0, width: 10_000.0, depth: 8000.0, along_z: false, flip: false, eaves: 3000.0, pitch: 35.0, overhang: 400.0, thickness: 300.0, windows: Vec::new(), solar: Vec::new() }
    }
}

/// How the modules of a PV array are mounted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PvMounting {
    /// On rails parallel to the covering, fastened to the roof with roof hooks.
    #[default]
    Parallel,
    /// Flat roofs: rows of modules tilted towards one side on ballasted mounting bases.
    Tilted,
    /// Flat roofs: pairs of modules tilted towards both sides (east-west) on ballasted
    /// mounting bases.
    EastWest,
    /// Freestanding on the ground: rows of tilted tables, each on rails over table beams
    /// on rammed posts.
    Ground,
}

/// A solar (PV) array on a roof (rows of modules on one slope with their mounting) or
/// freestanding on the plot (rows of tables).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PvArray {
    pub id: u64,
    pub name: String,
    /// Its middle in the building's floor plan (freestanding: in the plant), mm.
    pub x: f32,
    pub z: f32,
    /// Modules side by side in a row (along the eaves, or across the direction they face).
    pub columns: u32,
    /// Rows of modules (up the slope, or behind each other; east-west: rows of pairs;
    /// freestanding: rows of tables).
    pub rows: u32,
    /// Freestanding: modules on top of each other on a table (up its slope).
    #[serde(skip_serializing_if = "is_default_stack")]
    pub stack: u32,
    /// Freestanding: height of the lower edge of the modules above the ground, mm.
    #[serde(skip_serializing_if = "is_default_clearance")]
    pub clearance: f32,
    /// The long side of the modules along the rows instead of up the slope.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub landscape: bool,
    /// Module part.
    pub module: String,
    /// Size of a module: short side, long side and frame height, mm.
    pub module_width: f32,
    pub module_length: f32,
    pub module_height: f32,
    pub mounting: PvMounting,
    /// Tilt of the modules against the roof (tilted and east-west mounting), degrees.
    pub tilt: f32,
    /// Flat roofs: the direction the modules face, degrees counter-clockwise seen from
    /// above (0: towards +z, the front).
    pub azimuth: f32,
    /// Distance from row to row (tilted and east-west mounting), mm; 0: so that a row
    /// does not shade the next one in winter.
    pub row_gap: f32,
    /// Greatest distance of the roof hooks or mounting bases along a rail (freestanding:
    /// of the posts along a table), mm.
    pub span: f32,
    /// Ballast per module (tilted and east-west mounting), kg.
    pub ballast: f32,
    /// Mounting system: part number of its rail (parallel mounting) or mounting base;
    /// its accessories are the hooks, clamps, connectors and ballast. Empty: generic.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub system: String,
    /// Device (PV generator) the modules belong to, e.g. "=PV+ROOF-G1"; its parts then
    /// count the modules in the bill of materials.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub device: super::device_ref::DeviceText,
    /// Device the earthing conductor of its mounting runs to (an earthing or equipotential
    /// bonding busbar), e.g. "=PV-PE1"; the rails or mounting bases are bonded to it at
    /// their earthing points.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub earthing: super::device_ref::DeviceText,
    /// Generator junction box (device) its strings run to, e.g. "=PV-U1"; from there a
    /// DC main cable runs to each inverter. Empty: the strings run to their inverters.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub combiner: super::device_ref::DeviceText,
    /// The strings its modules are connected in.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub strings: Vec<PvString>,
}

/// Modules on top of each other on a table of a freestanding PV array unless set.
pub const DEFAULT_STACK: u32 = 2;
/// Height of the lower edge of freestanding modules above the ground unless set, mm.
pub const DEFAULT_CLEARANCE: f32 = 800.0;

fn is_default_stack(n: &u32) -> bool {
    *n == DEFAULT_STACK
}

fn is_default_clearance(h: &f32) -> bool {
    *h == DEFAULT_CLEARANCE
}

/// A string of a PV array: modules in series, possibly several such strings in
/// parallel, on one MPP tracker of an inverter or charge controller.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PvString {
    pub id: u64,
    /// Name, e.g. "S1".
    pub name: String,
    /// Modules in series.
    pub series: u32,
    /// Strings of this kind in parallel.
    pub parallel: u32,
    /// Device tag of the inverter or charge controller.
    pub inverter: super::device_ref::DeviceText,
    /// Its MPP tracker (input), from 1.
    pub mppt: u32,
}

impl Default for PvString {
    fn default() -> Self {
        PvString { id: 0, name: String::new(), series: 1, parallel: 1, inverter: Default::default(), mppt: 1 }
    }
}

/// Cell temperatures for the design of PV strings, °C: the lowest (the highest open
/// circuit voltage), the mean (typical operation) and the highest (the lowest voltage).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PvDesign {
    pub t_min: f32,
    pub t_mean: f32,
    pub t_max: f32,
}

impl Default for PvDesign {
    fn default() -> Self {
        PvDesign { t_min: -10.0, t_mean: 25.0, t_max: 70.0 }
    }
}

impl PvDesign {
    pub fn is_default(&self) -> bool {
        *self == PvDesign::default()
    }
}

impl Default for PvArray {
    fn default() -> Self {
        PvArray {
            id: 0,
            name: String::new(),
            x: 0.0,
            z: 0.0,
            columns: 4,
            rows: 2,
            stack: DEFAULT_STACK,
            clearance: DEFAULT_CLEARANCE,
            landscape: false,
            module: "GEN.PV-430W".into(),
            module_width: 1134.0,
            module_length: 1722.0,
            module_height: 30.0,
            mounting: PvMounting::Parallel,
            tilt: 15.0,
            azimuth: 0.0,
            row_gap: 0.0,
            span: 1200.0,
            ballast: 20.0,
            system: String::new(),
            device: Default::default(),
            earthing: Default::default(),
            combiner: Default::default(),
            strings: Vec::new(),
        }
    }
}

/// A roof window (skylight) in a slope of a roof.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoofWindow {
    pub id: u64,
    /// Its middle in the building's floor plan, mm.
    pub x: f32,
    pub z: f32,
    /// Width along the eaves and length up the slope, mm.
    pub width: f32,
    pub length: f32,
    /// Part (a window of the parts database), empty for a generic one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
    /// Light transmittance of its glass and the share of the opening that is frame, 0 to
    /// 1, for the daylight calculation; `None`: what its part says, else the usual values.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transmittance: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<f32>,
    /// Its blind, for the daylight at a moment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blind: Option<super::lighting::Blind>,
}

/// A level (storey) of a building.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Level {
    pub id: u64,
    /// Name, e.g. "B1", "GF", "L1".
    pub name: String,
    /// Height of the top of its floor above the building's ground level, mm (negative
    /// for basements).
    pub elevation: f32,
    /// Height from its floor to the floor of the level above, mm (ceiling slab
    /// included).
    pub height: f32,
    /// The floor plan of the level drawn on paper (a scan or picture) under its rooms
    /// (see `crate::panel::floorplan`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<FloorPlan>,
    /// Reference drawings under the level (DXF / DWG of other trades), placed in the
    /// building's floor plan.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ref_drawings: Vec<super::RefDrawing>,
    /// The escape routes of the level for the emergency lighting (see
    /// `crate::lighting::emergency`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub escape_routes: Vec<super::lighting::EscapeRoute>,
}

/// A floor plan on paper put under a level: the rooms are drawn on it or found in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FloorPlan {
    /// The picture: a grey PNG file (its name that of the file it came from).
    pub image: super::document::Document,
    /// Its width and height in pixels.
    pub px: [u32; 2],
    /// Size of a pixel on the paper, mm (25.4 / dpi of the scan).
    pub paper: f32,
    /// Scale of the drawing: 1 : `scale` (100 for 1:100).
    pub scale: f32,
    /// Where its top left corner lies in the building's floor plan, mm, and its turn
    /// about it (degrees, counter-clockwise seen from above like a room's).
    pub x: f32,
    pub z: f32,
    pub angle: f32,
    /// The part of the picture the rooms are found in (pixels: left, top, right,
    /// bottom); all of it when `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<[u32; 4]>,
    /// How strongly it is shown, 0 … 1 (0: hidden).
    pub opacity: f32,
    /// The smallest room the detection keeps, m² (`None`: 1 m²; a WC or a closet is
    /// smaller).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_room: Option<f32>,
}

impl FloorPlan {
    /// Size of a pixel in the building, mm.
    pub fn mm_per_px(&self) -> f32 {
        self.paper * self.scale
    }
}

/// A vertical shaft (riser) through levels of a building: cables, tubes and pipes run
/// through it from a room on one level into the rooms above and below that it
/// passes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shaft {
    pub id: u64,
    pub name: String,
    /// Rear left corner in the building's floor plan and size, mm.
    pub x: f32,
    pub z: f32,
    pub width: f32,
    pub depth: f32,
    /// Ids of its lowest and its highest level.
    pub bottom: u64,
    pub top: u64,
}

/// What carries the cables and pipes between two buildings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LinkKind {
    /// Cable trench, buried in the ground.
    #[default]
    Trench,
    /// Protective conduit or duct bank in the ground.
    Conduit,
    /// Cable bridge or tray above the ground.
    Bridge,
}

/// A way between two buildings: from building entry `a` (the id of an entry in an
/// outer wall of a room) to building entry `b` of a room of another building, through
/// the corners `points` in the plant.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteLink {
    pub id: u64,
    pub name: String,
    pub kind: LinkKind,
    pub a: u64,
    pub b: u64,
    /// Corners between the two entries (x, z in the plant, mm).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<[f32; 2]>,
    /// Length of the way, mm; 0: along its corners from entry to entry.
    #[serde(skip_serializing_if = "is_zero")]
    pub length: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Enclosure {
    pub id: u64,
    /// Location designation, e.g. "+CAB1".
    pub name: String,
    pub part: String,
    /// Device whose primary article is represented by this enclosure body.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub device_tag: String,
    /// Device accounting for this body as an additional article, not its mounting parent.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub owner_device: String,
    /// The device of `device_tag` by id, in memory only (set the text with [`Enclosure::set_device_tag`]).
    #[serde(skip)]
    pub device: super::device_ref::DeviceRef,
    /// The device of `owner_device` by id, in memory only (set the text with [`Enclosure::set_owner_device`]).
    #[serde(skip)]
    pub owner: super::device_ref::DeviceRef,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bom_excluded: bool,
    pub width: f32,
    pub height: f32,
    pub depth: f32,
    /// The source specifies no implicit mounting plate; explicit plate items still draw.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_implicit_plate: bool,
    /// Mounting-face origin in the enclosure frame; absent uses the legacy plate datum.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mounting_origin: Option<[f32;3]>,
    /// Width and height of the mounting plate, mm; absent: the enclosure less the
    /// mounting origin on both sides (a centred plate).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mounting_size: Option<[f32; 2]>,
    /// Space kept free behind the door (door-mounted devices, handles), mm.
    pub door_clearance: f32,
    /// The edge the door is hinged at, seen from the front.
    #[serde(skip_serializing_if = "DoorHinge::is_left")]
    pub door_hinge: DoorHinge,
    /// The leaves of a door of several leaves (a double door), from the left seen from
    /// the front; none: one leaf over the whole front, hinged at `door_hinge`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub door_leaves: Vec<DoorLeaf>,
    pub items: Vec<PanelItem>,
    /// Installation and temperatures for the climate calculation.
    #[serde(skip_serializing_if = "super::climate::Climate::is_default")]
    pub climate: super::climate::Climate,
    /// Rooms: use, working plane and reflectances for the lighting calculation.
    #[serde(skip_serializing_if = "super::lighting::RoomLighting::is_default")]
    pub lighting: super::lighting::RoomLighting,
    /// Rooms: furniture that shades and reflects light (see `crate::lighting`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub obstructions: Vec<super::lighting::Obstruction>,
    /// Rooms: areas where the light has to reach values of their own.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub task_areas: Vec<super::lighting::TaskArea>,
    /// Rooms: the people whose glare is rated; none: seats are assumed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub observers: Vec<super::lighting::Observer>,
    /// Rooms: luminaires fitted with an emergency unit, with their light in emergency
    /// operation.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub emergency_units: Vec<super::lighting::EmergencyUnit>,
    /// Rooms: the glass of the windows that is not what their part or the usual values say.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub glazings: Vec<super::lighting::Glazing>,
    /// Rooms: the blinds of their windows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blinds: Vec<super::lighting::Blind>,
    /// Enclosure system and its components (plinth, side panels, gland plate).
    #[serde(skip_serializing_if = "Build::is_default")]
    pub build: Build,
    /// Groups (assemblies) of items.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<ItemGroup>,
    /// Id of the enclosure this one is bayed to with its left side: it stands right of
    /// that one in a line-up. 0 for none.
    #[serde(skip_serializing_if = "is_zero")]
    pub bayed_to: u64,
    /// Routing paths through the free space (3D routing).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<super::routing3d::RoutingPath>,
    /// Space kept free, or for one class only (3D routing).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reservations: Vec<super::routing3d::Reservation>,
    /// Height of the enclosure's bottom (without plinth) above the floor, mm; unknown
    /// for wall mounted enclosures (heights are not checked).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elevation: Option<f32>,
    /// Place of the line-up in the room (set on its left enclosure); otherwise from the
    /// plant layout or next to the other line-ups ([`site_poses`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<SitePlace>,
    /// A cabinet or a room (see `crate::panel::rooms`).
    #[serde(skip_serializing_if = "EnclosureKind::is_cabinet")]
    pub kind: EnclosureKind,
    /// Id of the room the line-up stands in (set on its left enclosure), 0 for none;
    /// `site` is then measured from the room's rear left inside corner.
    #[serde(skip_serializing_if = "is_zero")]
    pub room: u64,
    /// Rooms: corners of the floor plan (x, z in mm, inside surfaces of the walls, walls
    /// at right angles); empty for the rectangle of `width` × `depth`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<[f32; 2]>,
    /// Rooms: walls inside the room.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inner_walls: Vec<InnerWall>,
    /// Rooms: the texts of the floor plan that text mode moved, turned or formatted.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plan_texts: Vec<RoomText>,
    /// Rooms: id of the level of a building the room is on, 0 for none; `site` is then
    /// measured in the building's floor plan and the room stands on the level's floor.
    #[serde(skip_serializing_if = "is_zero")]
    pub level: u64,
    /// Cabinets: mounting planes beside the mounting plate, the door and the walls
    /// (see `crate::panel::planes`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub planes: Vec<MountingPlane>,
    /// Ratings of the assembly (IEC 61439): set on the left enclosure of a line-up,
    /// they hold for the whole line-up (see `crate::assembly`).
    #[serde(skip_serializing_if = "AssemblyRatings::is_default")]
    pub ratings: AssemblyRatings,
    /// Cabinets: form of internal separation of the section (IEC 61439-2, 8.101) that
    /// its partitions and barriers have to give (see `crate::panel::separation`); none:
    /// not declared, not checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub separation: Option<Separation>,
}

/// The ratings of a power switchgear and controlgear assembly (IEC 61439-1, 5;
/// IEC 61439-2), as its manufacturer declares them. 0 or empty: not declared.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssemblyRatings {
    /// Rated current of the assembly InA, A.
    #[serde(skip_serializing_if = "is_zero")]
    pub current: f32,
    /// Rated diversity factor RDF; 0: by the number of outgoing circuits
    /// (IEC 61439-2, table 101).
    #[serde(skip_serializing_if = "is_zero")]
    pub diversity: f32,
    /// Rated short-time withstand current Icw, kA.
    #[serde(skip_serializing_if = "is_zero")]
    pub icw: f32,
    /// Its time, s; 0: 1 s.
    #[serde(skip_serializing_if = "is_zero")]
    pub icw_time: f32,
    /// Rated peak withstand current Ipk, kA.
    #[serde(skip_serializing_if = "is_zero")]
    pub ipk: f32,
    /// Rated conditional short-circuit current Icc, kA: with a short-circuit
    /// protective device at or upstream of the incoming terminals.
    #[serde(skip_serializing_if = "is_zero")]
    pub icc: f32,
    /// The largest rated current of that protective device the Icc holds for, A; 0:
    /// any.
    #[serde(skip_serializing_if = "is_zero")]
    pub icc_protection: f32,
    /// Degree of protection (IEC 60529), e.g. "IP54".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ip: String,
}

impl AssemblyRatings {
    pub fn is_default(&self) -> bool {
        *self == AssemblyRatings::default()
    }

    /// The time of the rated short-time withstand current, s.
    pub fn icw_seconds(&self) -> f32 {
        if self.icw_time > 0.0 { self.icw_time } else { 1.0 }
    }
}

/// What an [`Enclosure`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EnclosureKind {
    #[default]
    Cabinet,
    /// A room of a building: cabinets stand in it; its walls (`Wall(n)` along its
    /// outline) and ceiling (`Roof`) carry rails, cable ducts and wall-mounted devices.
    /// It has no mounting plate, door or floor slab.
    Room,
    /// Open mounting assembly: dimensions bound its working canvas, without a shell.
    Assembly,
}

impl EnclosureKind {
    pub fn is_cabinet(&self) -> bool {
        *self == EnclosureKind::Cabinet
    }
}

/// A group (assembly) of items in an enclosure.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemGroup {
    pub id: u64,
    pub name: String,
    /// Macro it was inserted from.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
}

/// Place of a line-up in the room, floor plan in mm like the 3D view (x to the right,
/// z towards the front): the rear left corner of the line-up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SitePlace {
    pub x: f32,
    pub z: f32,
    /// Turn about the vertical in degrees, counter-clockwise seen from above: at 0 the
    /// fronts face +z, at 90 they face +x.
    pub angle: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelItem {
    pub id: u64,
    pub kind: ItemKind,
    /// Device tag (devices only).
    pub tag: String,
    /// One separately placed terminal of the strip; empty for the whole device.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub terminal: String,
    /// This footprint represents its own part, including unnumbered terminal blocks.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub single_part: bool,
    /// Material ownership, independent of the physical mounting relationship.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub owner_device: String,
    /// The device of `tag` by id, in memory only (set the text with [`PanelItem::set_tag`]).
    #[serde(skip)]
    pub device: super::device_ref::DeviceRef,
    /// The device of `owner_device` by id, in memory only (set the text with [`PanelItem::set_owner_device`]).
    #[serde(skip)]
    pub owner: super::device_ref::DeviceRef,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bom_excluded: bool,
    pub part: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Clockwise orientation in the face plane; none retains legacy size inference.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<PanelRotation>,
    /// Height of the item (extent away from the plate).
    pub d: f32,
    /// Base height above the plate (devices on a rail sit on the rail).
    pub z: f32,
    #[serde(default, skip_serializing_if = "openecraft_parts::RailMount::is_centered")]
    pub rail_mount: openecraft_parts::RailMount,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub seated_on_rail: bool,
    /// Keep this instance's mounting datum instead of refreshing it from its part.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rail_mount_override: bool,
    /// Mounting datum across a vertical rail (otherwise across a horizontal rail).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rail_vertical: bool,
    /// Parent mounting item; coordinates remain in the enclosure's common frame.
    #[serde(skip_serializing_if = "is_zero")]
    pub mounted_on: u64,
    /// An explicit free placement must not acquire an inferred legacy rail parent.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mounting_explicit: bool,
    /// Round cutout (diameter = width).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
    #[serde(skip_serializing_if = "is_plate")]
    pub face: Face,
    #[serde(skip_serializing_if = "Fastening::is_auto")]
    pub fastening: Fastening,
    /// The further drilling pattern of its part it is fitted with (rear connection,
    /// turned); empty: the part's own holes and cutouts.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pattern: String,
    /// Parametric position relative to the edges of its face.
    #[serde(skip_serializing_if = "Anchor::is_free")]
    pub anchor: Anchor,
    /// Group (assembly) the item belongs to, 0 for none.
    #[serde(skip_serializing_if = "is_zero")]
    pub group: u64,
    /// Collision class, empty: from the part or by kind ([`item_class`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub class: String,
    /// Cutouts in the wall of a room: a door or a window.
    #[serde(skip_serializing_if = "Opening::is_cutout")]
    pub opening: Opening,
    /// Doors and windows: how their leaf opens.
    #[serde(skip_serializing_if = "Swing::is_default")]
    pub swing: Swing,
    /// A panel of a cabinet's field grid shown without its plastic cover (taken off, as
    /// while it is wired).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub uncovered: bool,
    /// Place and look of the item's label (the tag of a device, the cross-section and cut
    /// length of a rail, duct or busbar, the part number of an accessory) where the user set
    /// them; by default the drawing places and sizes it.
    #[serde(skip_serializing_if = "ItemLabel::is_auto")]
    pub label: ItemLabel,
}

/// A text of the floor plan of a room as text mode left it: `label.offset` is the point the
/// text is aligned at from its automatic place (mm of the room), `label.size` its height in mm
/// of the room (unset: as high on the screen at every zoom as the floor plan draws it); it has
/// no box width.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomText {
    pub of: RoomTextOf,
    #[serde(default)]
    pub label: ItemLabel,
}

/// Which text of the floor plan of a room a [`RoomText`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RoomTextOf {
    /// Number and length of the wall with this index.
    Wall(u16),
    /// Number and length of the inner wall with this id.
    Inner(u64),
    /// The name of the cabinet (enclosure) with this id standing in the room.
    Cabinet(u64),
    /// The tag (or part number) of the item with this id standing on the floor.
    Item(u64),
}

/// Place and look of the label of a panel item, as far as the user set them; what is not
/// set the drawing chooses.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemLabel {
    /// Middle of the label from the middle of the item, mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<P>,
    /// Angle in degrees, counter-clockwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
    /// Text height in mm of the enclosure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    /// Width of the text box in mm, at which the text wraps (0: as wide as the text).
    #[serde(skip_serializing_if = "is_zero")]
    pub width: f32,
    /// Bold, italic and the other settings of the letters.
    #[serde(skip_serializing_if = "is_zero")]
    pub text: super::PropText,
}

impl ItemLabel {
    /// Nothing set: the drawing places and sizes the label.
    pub fn is_auto(&self) -> bool {
        *self == ItemLabel::default()
    }

    /// The numbers are usable (a file may hold anything).
    pub fn is_valid(&self) -> bool {
        self.offset.is_none_or(|o| o.x.is_finite() && o.y.is_finite())
            && self.angle.is_none_or(f32::is_finite)
            && self.size.is_none_or(|s| s.is_finite() && s > 0.0)
            && self.width.is_finite()
    }
}

impl PanelItem {
    /// Sets the device tag. The item is unbound until [`crate::Project::bind_devices`] (which every
    /// commit runs) looks the tag up: a tag that is a device joins that device.
    pub fn set_tag(&mut self, tag: impl Into<String>) {
        self.tag = tag.into();
        self.device = Default::default();
    }

    /// Sets the tag of the device that owns the material (see [`PanelItem::set_tag`]).
    pub fn set_owner_device(&mut self, tag: impl Into<String>) {
        self.owner_device = tag.into();
        self.owner = Default::default();
    }
}

impl Enclosure {
    /// Sets the tag of the device the body is the article of (see [`PanelItem::set_tag`]).
    pub fn set_device_tag(&mut self, tag: impl Into<String>) {
        self.device_tag = tag.into();
        self.device = Default::default();
    }

    /// Sets the tag of the device that owns the body as an additional article (see [`PanelItem::set_tag`]).
    pub fn set_owner_device(&mut self, tag: impl Into<String>) {
        self.owner_device = tag.into();
        self.owner = Default::default();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "i32", into = "i32")]
pub enum PanelRotation {
    #[default]
    Deg0,
    Deg90,
    Deg180,
    Deg270,
}

impl PanelRotation {
    pub fn degrees(self) -> i32 {
        match self {Self::Deg0=>0,Self::Deg90=>90,Self::Deg180=>180,Self::Deg270=>270}
    }

    pub fn from_degrees(degrees:i32)->Option<Self> {
        if degrees%90!=0 {return None}
        Some(match degrees.rem_euclid(360) {0=>Self::Deg0,90=>Self::Deg90,180=>Self::Deg180,_=>Self::Deg270})
    }

    pub fn is_quarter(self)->bool {matches!(self,Self::Deg90|Self::Deg270)}

    pub fn next(self)->Self {Self::from_degrees(self.degrees()+90).unwrap()}

    /// Rotates a top-left-origin coordinate into the turned bounding rectangle.
    pub fn map(self,[x,y]:[f32;2],[w,h]:[f32;2])->[f32;2] {
        match self {Self::Deg0=>[x,y],Self::Deg90=>[h-y,x],Self::Deg180=>[w-x,h-y],Self::Deg270=>[y,w-x]}
    }
}

impl From<PanelRotation> for i32 {
    fn from(value:PanelRotation)->Self {value.degrees()}
}

impl TryFrom<i32> for PanelRotation {
    type Error=&'static str;
    fn try_from(value:i32)->Result<Self,Self::Error> {
        Self::from_degrees(value).ok_or("Panel rotation must be a multiple of 90 degrees")
    }
}

impl super::Project {
    /// Refresh saved rail datums. Only move devices actually seated on a rail
    /// at their old datum; free or manually offset placements keep their position.
    pub fn refresh_rail_mounts(&mut self) {
        let mounts: std::collections::HashMap<_, _> = self.parts.iter().map(|p| (p.number.as_str(), p.effective_rail_mount())).collect();
        for e in &mut self.layout.enclosures {
            for i in 0..e.items.len() {
                let item = &e.items[i];
                if item.kind != ItemKind::Device {
                    continue;
                }
                let seated = e.items.iter().any(|rail| (!item.mounting_explicit || item.mounted_on==rail.id) && item.seated_on(rail));
                let item = &mut e.items[i];
                item.seated_on_rail = seated;
                if item.rail_mount_override {continue;}
                let Some(&new) = mounts.get(item.part.as_str()) else { continue };
                if seated {
                    if item.rail_vertical {item.x += item.rail_mount.center_offset - new.center_offset;}
                    else {item.y += item.rail_mount.center_offset - new.center_offset;}
                    item.z += item.rail_mount.clip_on - new.clip_on;
                }
                item.rail_mount = new;
            }
        }
    }
}

/// What a cutout is: an opening for cables, fans, … or a door or window in the wall of
/// a room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Opening {
    #[default]
    Cutout,
    /// Stands on the floor; its leaf opens as its [`Swing`] says.
    Door,
    Window,
    /// A wall penetration (core hole, cable transit): cables, tubes and pipes pass
    /// through it into the room behind the wall.
    Penetration,
    /// A building entry (house lead-in) in an outer wall: the supply cable, the water
    /// main and other service lines come into the building through it; cables and
    /// pipes of a device in the room whose other end is outside run to it.
    Entry,
}

impl Opening {
    pub fn is_cutout(&self) -> bool {
        *self == Opening::Cutout
    }
}

/// A leaf of a door of several leaves: its left edge and width across the front of the
/// enclosure, seen from the front (mm), and the edge it is hinged at. Devices on the
/// door are on the leaf under their middle and turn with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DoorLeaf {
    pub x: f32,
    pub w: f32,
    #[serde(skip_serializing_if = "DoorHinge::is_left")]
    pub hinge: DoorHinge,
}

impl DoorLeaf {
    /// Where the leaf is hinged across the front.
    pub fn hinge_x(&self) -> f32 {
        if self.hinge.is_left() { self.x } else { self.x + self.w }
    }
}

/// A sheet machined on its own: a face of an enclosure, or leaf `leaf` of a door of
/// several leaves (the door is one face for its devices; its leaves are drilled apart,
/// each from its own bottom left corner).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sheet {
    pub face: Face,
    pub leaf: Option<usize>,
}

/// The edge a cabinet's door is hinged at, seen from the front: the 3D view opens the
/// door there, the door drawing shows its hinges there and door wires run over it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DoorHinge {
    #[default]
    Left,
    Right,
}

impl DoorHinge {
    pub const ALL: [DoorHinge; 2] = [DoorHinge::Left, DoorHinge::Right];

    pub fn is_left(&self) -> bool {
        *self == DoorHinge::Left
    }

    /// Key in files and on the command line.
    pub fn key(self) -> &'static str {
        match self {
            DoorHinge::Left => "left",
            DoorHinge::Right => "right",
        }
    }

    pub fn from_key(key: &str) -> Option<DoorHinge> {
        DoorHinge::ALL.into_iter().find(|h| h.key().eq_ignore_ascii_case(key.trim()))
    }
}

/// How the leaf (sash) of a door or window opens; left and right seen from inside the
/// room (from the side of the wall it was placed on).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Swing {
    /// Hinged at its left edge, swings into the room.
    #[default]
    LeftIn,
    RightIn,
    /// Hinged at its left edge, swings out of the room.
    LeftOut,
    RightOut,
    /// Slides along the wall to the left, in front of it inside the room.
    SlideLeft,
    SlideRight,
}

impl Swing {
    pub fn is_default(&self) -> bool {
        *self == Swing::LeftIn
    }

    /// Hinged at its right edge.
    pub fn right(self) -> bool {
        matches!(self, Swing::RightIn | Swing::RightOut)
    }

    /// Swings out of the room.
    pub fn outward(self) -> bool {
        matches!(self, Swing::LeftOut | Swing::RightOut)
    }

    /// Slides instead of swinging: -1 to the left, 1 to the right, 0 for hinged leaves.
    pub fn slide(self) -> f32 {
        match self {
            Swing::SlideLeft => -1.0,
            Swing::SlideRight => 1.0,
            _ => 0.0,
        }
    }
}

pub(crate) fn is_plate(f: &Face) -> bool {
    *f == Face::Plate
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Fastening {
    /// From the part data, otherwise by kind and face (see [`Fastening::resolve`]).
    #[default]
    Auto,
    /// Screwed into a tapped hole.
    Tapped,
    /// Screw through a clearance hole with nut and washers.
    Through,
    /// Screwed into a rivet nut.
    RivetNut,
    /// Nut on a welded threaded stud (no hole).
    Stud,
    /// Snapped on (rails), clamped into its cutout (door devices, fans, glands).
    Clip,
    /// Glued (self-adhesive ducts and bases).
    Adhesive,
    /// Blind rivet through the item into a plain hole (rails).
    Rivet,
}

/// Parametric position of an item on its face.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Anchor {
    pub x: Align,
    pub y: Align,
}

/// Placement along one axis of a face.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Align {
    /// Where it was put.
    #[default]
    Free,
    /// Distance of the item's start (left / top edge) from the face's start.
    Start(f32),
    /// Offset of the item's centre from the face's centre.
    Center(f32),
    /// Distance of the item's end (right / bottom edge) from the face's end.
    End(f32),
    /// From the face's start to its end with these distances: the item's length
    /// follows the face (cable ducts, rails).
    Stretch(f32, f32),
}

/// A wire's stretch in a duct.
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    pub from: f32,
    pub to: f32,
    pub area: f32,
}

/// Mounting surface of an item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Face {
    #[default]
    Plate,
    Door,
    /// Left side wall, seen from the left (the front is on the right).
    Left,
    /// Right side wall, seen from the right (the front is on the left).
    Right,
    /// Rear wall, seen from behind.
    Rear,
    /// Roof, seen from above (the front at the bottom).
    Roof,
    /// Bottom (gland plate), seen from below (the front at the bottom).
    Bottom,
    /// Wall `n` of a room's outline (from corner `n` to the next one), seen from inside
    /// the room (rooms only, not in `Face::ALL`).
    Wall(u16),
    /// Side 0 or 1 of the inner wall of a room with this id ([`InnerWall`]).
    Inner(u64, u8),
    /// The outside of wall `n` of a room's outline (the façade where the wall is an
    /// outer wall of the building), seen from outside; `z` away from the wall.
    Outside(u16),
    /// The top of a room's ceiling (the roof of the building where no room is above),
    /// seen from above like the ceiling; `z` upwards.
    RoofTop,
    /// Side 0 or 1 of the mounting plane of a cabinet with this id ([`MountingPlane`]),
    /// seen onto that side (cabinets only, not in `Face::ALL`); `z` away from the sheet.
    Plane(u64, u8),
}

/// A mounting plane inside a cabinet beside its own faces: a sheet parallel to one of
/// them that carries devices, rails and cable ducts on both of its sides, e.g. a plate
/// on stand-offs in front of the mounting plate, a partition between two walls or a
/// swing frame behind the door.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MountingPlane {
    pub id: u64,
    pub name: String,
    #[serde(skip_serializing_if = "PlaneKind::is_plate")]
    pub kind: PlaneKind,
    /// The face of the cabinet the sheet is parallel to (the mounting plate, a side,
    /// the rear wall, the roof or the bottom); its rectangle and its distance are
    /// measured on and from that face.
    #[serde(skip_serializing_if = "is_plate")]
    pub base: Face,
    /// Left and top edge of the sheet in the coordinates of its base face, mm.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Distance of the sheet from the surface of its base face (the length of its
    /// stand-offs), mm.
    pub distance: f32,
    pub thickness: f32,
    /// Part of the sheet, empty for none (not in the bill of materials).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
    /// Part of the stand-offs that hold a plate; empty: the stand-off of the catalog as
    /// long as `distance` (`crate::panel::standoff_part`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub standoff: String,
    /// Swing frames: the edge the frame is hinged at, seen from the front.
    #[serde(skip_serializing_if = "DoorHinge::is_left")]
    pub hinge: DoorHinge,
}

/// What a [`MountingPlane`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaneKind {
    /// A plate held by stand-offs on its base face.
    #[default]
    Plate,
    /// A sheet fixed to the walls around it, dividing the cabinet.
    Partition,
    /// A frame parallel to the front that swings out of the cabinet on its hinges.
    SwingFrame,
    /// A cover of insulating material (IEC 61439-1, 3.2.4) that separates like a
    /// partition and carries nothing of its own: a shroud over busbars, a cover between
    /// terminals.
    Barrier,
}

/// Forms of internal separation of an assembly (IEC 61439-2, 8.101).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Separation {
    /// No internal separation.
    Form1,
    /// Busbars separated from the functional units, terminals not from the busbars.
    Form2a,
    /// Busbars separated from the functional units and the terminals.
    Form2b,
    /// And the functional units from each other, terminals not from the busbars.
    Form3a,
    /// And the terminals from the busbars.
    Form3b,
    /// And the terminals from each other, in the compartment of their unit.
    Form4a,
    /// And the terminals from each other, outside the compartment of their unit.
    Form4b,
}

impl Separation {
    pub const ALL: [Separation; 7] =
        [Separation::Form1, Separation::Form2a, Separation::Form2b, Separation::Form3a, Separation::Form3b, Separation::Form4a, Separation::Form4b];

    /// The code of the form: "1", "2a", … "4b".
    pub fn code(&self) -> &'static str {
        match self {
            Separation::Form1 => "1",
            Separation::Form2a => "2a",
            Separation::Form2b => "2b",
            Separation::Form3a => "3a",
            Separation::Form3b => "3b",
            Separation::Form4a => "4a",
            Separation::Form4b => "4b",
        }
    }

    /// The form of a code ("2b", "Form 2b", "form2b").
    pub fn parse(text: &str) -> Option<Separation> {
        let t = text.trim().to_ascii_lowercase().replace(' ', "");
        let code = t.strip_prefix("form").unwrap_or(&t);
        Separation::ALL.into_iter().find(|s| s.code() == code)
    }
}

impl PlaneKind {
    pub fn is_plate(&self) -> bool {
        *self == PlaneKind::Plate
    }
}

/// A wall inside a room (partition): its centre line from `a` to `b` along x or z, as
/// high as the room.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InnerWall {
    pub id: u64,
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub thickness: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemKind {
    #[default]
    Device,
    Rail,
    Duct,
    /// Copper busbar system (several parallel bars on holders).
    Busbar,
    /// Opening in the mounting plate (rectangular or round).
    Cutout,
    /// Enclosure accessory without a device tag (fan, filter, cable gland, light,
    /// handle, PE bar).
    Accessory,
    /// Explicit mounting plate with its authored size, thickness and position.
    MountingPlate,
}

/// How an enclosure is built: its system and the optional components.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Build {
    /// Enclosure system ("compact", "baying", …), empty for a plain enclosure.
    pub system: String,
    /// Plinth height (mm), 0 without plinth.
    pub plinth: f32,
    /// The plinth comes with the enclosure part (part data `Plinth`), it is no part of
    /// its own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub plinth_included: bool,
    /// Side bayed to the neighbouring enclosure: no side panel, a baying kit instead.
    pub left_open: bool,
    pub right_open: bool,
    /// The bottom is a removable gland plate.
    pub gland_plate: bool,
}

/// A 3D macro: items with their positions relative to each other (and anchors).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelMacro {
    pub name: String,
    pub description: String,
    /// The face whose items are placed relative to the insertion point.
    #[serde(skip_serializing_if = "is_plate")]
    pub face: Face,
    pub items: Vec<PanelItem>,
}

/// Rules of the panel layout checks ([`super::Layout::checks`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelRules {
    /// Free gap between devices side by side (mounting clearance), mm.
    pub device_gap: f32,
    /// Free space between devices and cable ducts for the wiring, mm.
    pub duct_gap: f32,
    /// Distance of devices from the edge of the mounting plate, mm.
    pub edge_distance: f32,
    /// Free space in front of every device on the plate for operation and
    /// replacement, mm.
    pub service_space: f32,
    /// Devices between these heights above the floor (IEC 60204-1 11.2.1), mm;
    /// 0: not checked.
    pub operating_min: f32,
    pub operating_max: f32,
    /// Manual actuators on the door (IEC 60204-1 10.1.2), mm; 0: not checked.
    pub actuator_min: f32,
    pub actuator_max: f32,
    /// Terminals at least this high above the floor, mm.
    pub terminal_min: f32,
    /// Highest air temperature at devices whose parts have no data, °C; 0: not checked.
    pub device_temperature: f32,
    /// Temperature rise at the roof against the middle (IEC/TR 60890 factor c).
    pub stratification: f32,
    /// Smallest web of sheet between holes and from holes to cutouts, mm.
    pub hole_web: f32,
    /// Smallest distance of a hole's edge from the edge of the sheet, mm.
    pub hole_edge: f32,
    /// Smallest web between cutouts and from cutouts to the edge of the sheet, mm.
    pub cutout_web: f32,
    /// Shortest rail, duct or busbar to cut, mm.
    pub min_profile: f32,
    /// Stock length of rails, ducts and busbars whose parts give none, mm.
    pub stock_length: f32,
    /// The bars of the busbar systems are listed in the duct and rail totals too.
    pub busbars_in_totals: bool,
    /// Distances between collision classes, and classes that may overlap.
    pub classes: Vec<ClassRule>,
}

/// What applies between the items of two collision classes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClassRule {
    /// Class keys, `*` for any class.
    pub a: String,
    pub b: String,
    /// Smallest distance between the items, mm.
    pub distance: f32,
    /// The items may overlap (mounted into each other): no collision.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ignore: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            enclosures: Vec::new(),
            wire_reserve: 100.0,
            ferrules: true,
            twin_ferrules: false,
            ferrule_code: Default::default(),
            terminations: Vec::new(),
            connection_sources: Vec::new(),
            duct_fill_limit: 70.0,
            hardware: true,
            auto_glands: true,
            macros: Vec::new(),
            routing: Default::default(),
            frozen: Vec::new(),
            controls: Vec::new(),
            laying: Default::default(),
            pv_design: Default::default(),
            checks: PanelRules::default(),
            manufacturing: Default::default(),
            buildings: Vec::new(),
            site_links: Vec::new(),
            plot: Default::default(),
            daylight: Default::default(),
            weather: None,
            installation_pages: Vec::new(),
        }
    }
}

impl Default for Enclosure {
    fn default() -> Self {
        Enclosure {
            id: 0,
            name: "+CAB1".into(),
            part: String::new(),
            device_tag:String::new(),
            owner_device:String::new(),
            device: Default::default(),
            owner: Default::default(),
            bom_excluded:false,
            width: 600.0,
            height: 800.0,
            depth: 250.0,
            no_implicit_plate:false,
            mounting_origin:None,
            mounting_size: None,
            door_clearance: 0.0,
            door_hinge: DoorHinge::Left,
            door_leaves: Vec::new(),
            items: Vec::new(),
            climate: Default::default(),
            lighting: Default::default(),
            obstructions: Vec::new(),
            task_areas: Vec::new(),
            observers: Vec::new(),
            emergency_units: Vec::new(),
            glazings: Vec::new(),
            blinds: Vec::new(),
            build: Default::default(),
            groups: Vec::new(),
            bayed_to: 0,
            paths: Vec::new(),
            reservations: Vec::new(),
            elevation: None,
            site: None,
            kind: EnclosureKind::Cabinet,
            room: 0,
            outline: Vec::new(),
            inner_walls: Vec::new(),
            plan_texts: Vec::new(),
            level: 0,
            planes: Vec::new(),
            ratings: Default::default(),
            separation: None,
        }
    }
}

impl Default for PanelRules {
    fn default() -> Self {
        PanelRules {
            device_gap: 0.0,
            duct_gap: 0.0,
            edge_distance: 0.0,
            service_space: 0.0,
            operating_min: 400.0,
            operating_max: 2000.0,
            actuator_min: 600.0,
            actuator_max: 1700.0,
            terminal_min: 200.0,
            device_temperature: 55.0,
            stratification: 1.4,
            hole_web: 3.0,
            hole_edge: 3.0,
            cutout_web: 5.0,
            min_profile: 50.0,
            stock_length: 2000.0,
            busbars_in_totals: false,
            classes: vec![ClassRule::distance("drive", "signal", 100.0)],
        }
    }
}

impl Anchor {
    pub fn is_free(&self) -> bool {
        self.x == Align::Free && self.y == Align::Free
    }
}

impl Build {
    pub fn is_default(&self) -> bool {
        *self == Build::default()
    }
}

impl ClassRule {
    pub fn distance(a: &str, b: &str, distance: f32) -> ClassRule {
        ClassRule { a: a.into(), b: b.into(), distance, ignore: false }
    }

    pub fn matches(&self, a: &str, b: &str) -> bool {
        let m = |rule: &str, c: &str| rule.trim() == "*" || rule.trim().eq_ignore_ascii_case(c);
        (m(&self.a, a) && m(&self.b, b)) || (m(&self.a, b) && m(&self.b, a))
    }
}

impl PanelRules {
    pub fn is_default(&self) -> bool {
        *self == PanelRules::default()
    }

    /// The rule for two classes: the first that names both.
    pub fn rule(&self, a: &str, b: &str) -> Option<&ClassRule> {
        self.classes.iter().find(|r| r.matches(a, b))
    }
}

impl PanelItem {
    pub fn rect(&self) -> R {
        R::from_points(p(self.x, self.y), p(self.x + self.w, self.y + self.h))
    }

    pub fn center(&self) -> P {
        p(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn rail_anchor(&self) -> P {
        self.rail_anchor_for(self.rail_vertical)
    }

    pub fn rail_anchor_for(&self,vertical:bool)->P {
        self.center()+if vertical {p(self.rail_mount.center_offset,0.)} else {p(0.,self.rail_mount.center_offset)}
    }

    pub fn seated_on(&self, rail: &PanelItem) -> bool {
        let anchor = self.rail_anchor();
        self.kind == ItemKind::Device && rail.kind == ItemKind::Rail && self.rail_vertical!=rail.horizontal()
            && self.face == rail.face && if rail.horizontal() {(rail.x..=rail.x+rail.w).contains(&anchor.x) && (anchor.y-rail.center().y).abs()<0.01}
            else {(rail.y..=rail.y+rail.h).contains(&anchor.y) && (anchor.x-rail.center().x).abs()<0.01}
            && (self.z + self.rail_mount.clip_on - rail.z - rail.d).abs() < 0.01
    }

    pub fn seat_on(&mut self, rail: &PanelItem) {
        self.rail_vertical = !rail.horizontal();
        if rail.horizontal() {self.y = rail.center().y - self.h / 2.0 - self.rail_mount.center_offset;}
        else {self.x=rail.center().x-self.w/2.-self.rail_mount.center_offset;}
        self.z = rail.z + rail.d - self.rail_mount.clip_on;
        self.seated_on_rail = true;
        self.mounted_on = rail.id;
    }

    pub fn horizontal(&self) -> bool {
        self.w >= self.h
    }

    /// Rails and ducts: the running length.
    pub fn length(&self) -> f32 {
        self.w.max(self.h)
    }

    /// Rails and ducts: the shortest running length, longer than the cross-section
    /// (a shorter one would turn the item round).
    pub fn min_length(&self) -> f32 {
        (self.w.min(self.h) + 1.0).max(10.0)
    }

    /// Rails and ducts: sets the running length and keeps the orientation.
    pub fn set_length(&mut self, len: f32) {
        let len = len.max(self.min_length());
        if self.horizontal() {
            self.w = len;
        } else {
            self.h = len;
        }
    }

    /// Centre line of a rail / duct.
    pub fn center_line(&self) -> (P, P) {
        if self.horizontal() {
            let y = self.y + self.h / 2.0;
            (p(self.x, y), p(self.x + self.w, y))
        } else {
            let x = self.x + self.w / 2.0;
            (p(x, self.y), p(x, self.y + self.h))
        }
    }

    /// Rotates by 90° around the centre.
    pub fn rotate(&mut self) {
        let c = self.center();
        self.rotation=self.rotation.map(PanelRotation::next);
        std::mem::swap(&mut self.w, &mut self.h);
        self.x = c.x - self.w / 2.0;
        self.y = c.y - self.h / 2.0;
    }
}

impl Face {
    pub const ALL: [Face; 7] = [Face::Plate, Face::Door, Face::Left, Face::Right, Face::Rear, Face::Roof, Face::Bottom];
    pub const WALLS: [Face; 5] = [Face::Left, Face::Right, Face::Rear, Face::Roof, Face::Bottom];

    pub fn title(self) -> &'static str {
        match self {
            Face::Plate => tr("Mounting plate"),
            Face::Door => tr("Door"),
            Face::Left => tr("Left side"),
            Face::Right => tr("Right side"),
            Face::Rear => tr("Rear wall"),
            Face::Roof => tr("Roof"),
            Face::Bottom => tr("Bottom"),
            Face::Wall(_) => tr("Wall"),
            Face::Inner(..) => tr("Inner wall"),
            Face::Outside(_) => tr("Outside wall"),
            Face::RoofTop => tr("Roof top"),
            Face::Plane(..) => tr("Mounting plane"),
        }
    }

    /// Key of the face in files and on the command line (all walls of a room: `wall`,
    /// see [`room_face_key`]).
    pub fn key(self) -> &'static str {
        match self {
            Face::Plate => "plate",
            Face::Door => "door",
            Face::Left => "left",
            Face::Right => "right",
            Face::Rear => "rear",
            Face::Roof => "roof",
            Face::Bottom => "bottom",
            Face::Wall(_) => "wall",
            Face::Inner(..) => "inner",
            Face::Outside(_) => "outside",
            Face::RoofTop => "rooftop",
            Face::Plane(..) => "plane",
        }
    }

    pub fn from_key(key: &str) -> Option<Face> {
        let k = key.trim().to_lowercase();
        Face::ALL.into_iter().find(|f| f.key() == k)
    }

    /// Sort order of the faces: as in [`Face::ALL`], then the walls of a room.
    pub fn order(self) -> u16 {
        match self {
            Face::Wall(n) => Face::ALL.len() as u16 + n,
            Face::Inner(_, s) => u16::MAX - 4 + s as u16,
            Face::Outside(n) => (u16::MAX / 2).saturating_add(n),
            Face::RoofTop => u16::MAX - 1,
            Face::Plane(id, s) => Face::ALL.len() as u16 + ((id % 8192) as u16) * 2 + s as u16,
            f => Face::ALL.iter().position(|x| *x == f).unwrap_or(0) as u16,
        }
    }

    /// Side, rear, roof or bottom wall (a mounting plane is none).
    pub fn is_wall(self) -> bool {
        !matches!(self, Face::Plate | Face::Door | Face::Plane(..))
    }
}

impl Fastening {
    pub const ALL: [Fastening; 8] =
        [Fastening::Auto, Fastening::Tapped, Fastening::Through, Fastening::RivetNut, Fastening::Rivet, Fastening::Stud, Fastening::Clip, Fastening::Adhesive];

    pub fn title(self) -> &'static str {
        match self {
            Fastening::Auto => tr("Automatic"),
            Fastening::Tapped => tr("Tapped hole"),
            Fastening::Through => tr("Through hole with nut"),
            Fastening::RivetNut => tr("Rivet nut"),
            Fastening::Rivet => tr("Blind rivet"),
            Fastening::Stud => tr("Weld stud"),
            Fastening::Clip => tr("Clip / snap-on"),
            Fastening::Adhesive => tr("Adhesive"),
        }
    }

    /// Key in the part data (`Fastening: Rivet nut`) and on the command line.
    pub fn key(self) -> &'static str {
        match self {
            Fastening::Auto => "auto",
            Fastening::Tapped => "tapped",
            Fastening::Through => "through",
            Fastening::RivetNut => "rivet_nut",
            Fastening::Rivet => "rivet",
            Fastening::Stud => "stud",
            Fastening::Clip => "clip",
            Fastening::Adhesive => "adhesive",
        }
    }

    pub fn from_key(s: &str) -> Option<Fastening> {
        let k = s.trim().to_lowercase().replace([' ', '-'], "_");
        Fastening::ALL.into_iter().find(|f| f.key() == k)
    }

    pub fn is_auto(&self) -> bool {
        *self == Fastening::Auto
    }

    /// The fixing points need a hole (or a stud) in the face.
    pub fn has_points(self) -> bool {
        matches!(self, Fastening::Tapped | Fastening::Through | Fastening::RivetNut | Fastening::Stud | Fastening::Rivet)
    }

    /// Screwed or riveted: the fastenings a mounting rail can have.
    pub fn fixes(self) -> bool {
        self.has_points()
    }

    /// The fastenings offered for an item of `kind` (a rail: automatic, screwed or
    /// riveted).
    pub fn choices(kind: ItemKind) -> Vec<Fastening> {
        Fastening::ALL.into_iter().filter(|f| kind != ItemKind::Rail || f.is_auto() || f.fixes()).collect()
    }

    /// Riveted: no screw, the head of a blind rivet.
    pub fn is_rivet(self) -> bool {
        self == Fastening::Rivet
    }

    /// Operation of a fixing point in the NC lists (machine data, not translated).
    pub fn operation(self) -> &'static str {
        match self {
            Fastening::Tapped => "Drill + tap",
            Fastening::RivetNut => "Drill + rivet nut",
            Fastening::Rivet => "Drill + blind rivet",
            Fastening::Stud => "Weld stud",
            _ => "Drill",
        }
    }
}

impl Termination {
    pub const ALL: [Termination; 8] =
        [Termination::Bare, Termination::Ferrule, Termination::TwinFerrule, Termination::Ring, Termination::Fork, Termination::Pin, Termination::Blade, Termination::Receptacle];

    /// Key in the project file and on the command line.
    pub fn key(self) -> &'static str {
        match self {
            Termination::Bare => "bare",
            Termination::Ferrule => "ferrule",
            Termination::TwinFerrule => "twin_ferrule",
            Termination::Ring => "ring",
            Termination::Fork => "fork",
            Termination::Pin => "pin",
            Termination::Blade => "blade",
            Termination::Receptacle => "receptacle",
        }
    }

    pub fn from_key(key: &str) -> Option<Termination> {
        let key = key.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        Termination::ALL.into_iter().find(|t| t.key() == key)
    }

    /// Name, translated.
    pub fn title(self) -> &'static str {
        tr(match self {
            Termination::Bare => tr_const!("Bare conductor"),
            Termination::Ferrule => tr_const!("Ferrule"),
            Termination::TwinFerrule => tr_const!("Twin ferrule"),
            Termination::Ring => tr_const!("Ring terminal"),
            Termination::Fork => tr_const!("Fork terminal"),
            Termination::Pin => tr_const!("Pin terminal"),
            Termination::Blade => tr_const!("Flat plug"),
            Termination::Receptacle => tr_const!("Flat receptacle"),
        })
    }
}

impl FerruleCode {
    pub const ALL: [FerruleCode; 3] = [FerruleCode::Din, FerruleCode::French, FerruleCode::Special];

    /// Key in the project file and on the command line.
    pub const fn key(self) -> &'static str {
        match self {
            FerruleCode::Din => "din",
            FerruleCode::French => "french",
            FerruleCode::Special => "special",
        }
    }

    pub const KEYS: [&'static str; Self::ALL.len()] = openecraft_base::enum_keys!(Self);

    pub fn from_key(key: &str) -> Option<FerruleCode> {
        let key = key.trim().to_ascii_lowercase();
        FerruleCode::ALL.into_iter().find(|c| c.key() == key)
    }

    /// Name, translated.
    pub fn title(self) -> &'static str {
        tr(match self {
            FerruleCode::Din => tr_const!("DIN 46228-4 / UL 486F"),
            FerruleCode::French => tr_const!("NF C 63-023 (French colour code)"),
            FerruleCode::Special => tr_const!("Special colour series"),
        })
    }
}

impl Sheet {
    /// The mounting plane this sheet is.
    pub fn plane(self) -> Option<u64> {
        match self.face {
            Face::Plane(id, _) => Some(id),
            _ => None,
        }
    }
}

impl From<Face> for Sheet {
    /// The sheet of a face: of either side of a mounting plane its one sheet (side 0).
    fn from(face: Face) -> Self {
        let face = match face {
            Face::Plane(id, _) => Face::Plane(id, 0),
            f => f,
        };
        Sheet { face, leaf: None }
    }
}

impl LinkKind {
    pub const ALL: [LinkKind; 3] = [LinkKind::Trench, LinkKind::Conduit, LinkKind::Bridge];

    pub fn title(self) -> &'static str {
        match self {
            LinkKind::Trench => tr("Cable trench"),
            LinkKind::Conduit => tr("Conduit"),
            LinkKind::Bridge => tr("Cable bridge"),
        }
    }

    /// Key on the command line.
    pub fn key(self) -> &'static str {
        match self {
            LinkKind::Trench => "trench",
            LinkKind::Conduit => "conduit",
            LinkKind::Bridge => "bridge",
        }
    }

    pub fn from_key(key: &str) -> Option<LinkKind> {
        let k = key.trim().to_lowercase();
        LinkKind::ALL.into_iter().find(|x| x.key() == k)
    }
}

impl Align {
    pub const KINDS: [Align; 5] = [Align::Free, Align::Start(0.0), Align::Center(0.0), Align::End(0.0), Align::Stretch(0.0, 0.0)];

    pub fn title(self) -> &'static str {
        match self {
            Align::Free => tr("Free"),
            Align::Start(_) => tr("From start"),
            Align::Center(_) => tr("Centred"),
            Align::End(_) => tr("From end"),
            Align::Stretch(..) => tr("Stretched"),
        }
    }

    pub fn same_kind(self, other: Align) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }

    /// The same kind of placement for an item where it is now.
    pub fn capture(self, len: f32, pos: f32, size: f32) -> Align {
        match self {
            Align::Free => Align::Free,
            Align::Start(_) => Align::Start(pos),
            Align::Center(_) => Align::Center(pos + size / 2.0 - len / 2.0),
            Align::End(_) => Align::End(len - pos - size),
            Align::Stretch(..) => Align::Stretch(pos, len - pos - size),
        }
    }

    /// Command line form: `free`, `start:20`, `center:0`, `end:20`, `stretch:10,10`.
    pub fn parse(s: &str) -> Option<Align> {
        let (kind, rest) = s.trim().split_once(':').unwrap_or((s.trim(), "0"));
        let nums: Vec<f32> = rest.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        let a = nums.first().copied().unwrap_or(0.0);
        Some(match kind.to_lowercase().as_str() {
            "free" => Align::Free,
            "start" => Align::Start(a),
            "center" | "centre" => Align::Center(a),
            "end" => Align::End(a),
            "stretch" => Align::Stretch(a, nums.get(1).copied().unwrap_or(a)),
            _ => return None,
        })
    }

    pub fn text(self) -> String {
        match self {
            Align::Free => "free".into(),
            Align::Start(v) => format!("start:{v}"),
            Align::Center(v) => format!("center:{v}"),
            Align::End(v) => format!("end:{v}"),
            Align::Stretch(a, b) => format!("stretch:{a},{b}"),
        }
    }
}

impl ElectrodeKind {
    pub const ALL: [ElectrodeKind; 3] = [ElectrodeKind::Foundation, ElectrodeKind::Ring, ElectrodeKind::Rod];

    /// The keys of all kinds, for parameters of commands.
    pub const KEYS: [&'static str; Self::ALL.len()] = openecraft_base::enum_keys!(ElectrodeKind);

    pub const fn key(&self) -> &'static str {
        match self {
            ElectrodeKind::Foundation => "foundation",
            ElectrodeKind::Ring => "ring",
            ElectrodeKind::Rod => "rod",
        }
    }

    pub fn from_key(key: &str) -> Option<ElectrodeKind> {
        Self::ALL.into_iter().find(|k| k.key().eq_ignore_ascii_case(key.trim()))
    }

    /// Untranslated title (`tr` where shown).
    pub fn title(&self) -> &'static str {
        match self {
            ElectrodeKind::Foundation => tr_const!("Foundation earth electrode"),
            ElectrodeKind::Ring => tr_const!("Ring earth electrode"),
            ElectrodeKind::Rod => tr_const!("Earth rod"),
        }
    }

    /// The generic part of its strip, wire or rod.
    pub fn generic(&self) -> &'static str {
        match self {
            ElectrodeKind::Foundation => "GEN.ER-STRIP-FE30",
            ElectrodeKind::Ring => "GEN.ER-STRIP-V4A30",
            ElectrodeKind::Rod => "GEN.ER-ROD-1500",
        }
    }

    /// The subgroup of the parts of its strip, wire or rod.
    pub fn subgroup(&self) -> &'static str {
        match self {
            ElectrodeKind::Rod => "Earth rod",
            _ => "Earth electrode material",
        }
    }

    /// Default distance from the outer walls (foundation: inside, ring: outside), mm.
    pub fn default_distance(&self) -> f32 {
        match self {
            ElectrodeKind::Ring => 1000.0,
            _ => 100.0,
        }
    }
}

impl Material {
    pub const ALL: [Material; 5] = [Material::GalvanisedSteel, Material::StainlessSteel, Material::Copper, Material::CopperBondedSteel, Material::Aluminium];

    pub fn key(&self) -> &'static str {
        match self {
            Material::GalvanisedSteel => "galvanised_steel",
            Material::StainlessSteel => "stainless_steel",
            Material::Copper => "copper",
            Material::CopperBondedSteel => "copper_bonded_steel",
            Material::Aluminium => "aluminium",
        }
    }

    pub fn from_key(key: &str) -> Option<Material> {
        let key = key.trim().replace(['-', ' '], "_");
        Self::ALL.into_iter().find(|m| m.key().eq_ignore_ascii_case(&key))
    }

    /// Untranslated title (`tr` where shown).
    pub fn title(&self) -> &'static str {
        match self {
            Material::GalvanisedSteel => tr_const!("Steel, hot-dip galvanised"),
            Material::StainlessSteel => tr_const!("Stainless steel V4A"),
            Material::Copper => tr_const!("Copper"),
            Material::CopperBondedSteel => tr_const!("Copper-bonded steel"),
            Material::Aluminium => tr_const!("Aluminium"),
        }
    }

    /// Whether the technical value `Material` of a part names this material.
    pub fn names(&self, text: &str) -> bool {
        let t = text.to_lowercase();
        match self {
            Material::GalvanisedSteel => t.contains("galvanised"),
            Material::StainlessSteel => t.contains("stainless"),
            Material::Copper => t.contains("copper") && !t.contains("copper-bonded"),
            Material::CopperBondedSteel => t.contains("copper-bonded"),
            Material::Aluminium => t.contains("aluminium"),
        }
    }
}

impl PlaneKind {
    pub const ALL: [PlaneKind; 4] = [PlaneKind::Plate, PlaneKind::Partition, PlaneKind::SwingFrame, PlaneKind::Barrier];

    pub fn title(self) -> &'static str {
        match self {
            PlaneKind::Plate => tr("Plate on stand-offs"),
            PlaneKind::Partition => tr("Partition"),
            PlaneKind::SwingFrame => tr("Swing frame"),
            PlaneKind::Barrier => tr("Barrier"),
        }
    }

    /// Key in files and on the command line.
    pub fn key(self) -> &'static str {
        match self {
            PlaneKind::Plate => "plate",
            PlaneKind::Partition => "partition",
            PlaneKind::SwingFrame => "swing_frame",
            PlaneKind::Barrier => "barrier",
        }
    }

    /// Partitions and barriers divide the cabinet into compartments
    /// ([`super::separation`]); plates and swing frames do not.
    pub fn separates(self) -> bool {
        matches!(self, PlaneKind::Partition | PlaneKind::Barrier)
    }

    pub fn from_key(key: &str) -> Option<PlaneKind> {
        let k = key.trim().to_lowercase().replace(['-', ' '], "_");
        PlaneKind::ALL.into_iter().find(|x| x.key() == k)
    }
}

impl Separation {
    /// "Form 2b".
    pub fn title(self) -> String {
        tr_fmt!("Form {}", self.code())
    }

    /// What the form separates, in a sentence.
    pub fn description(self) -> &'static str {
        match self {
            Separation::Form1 => tr("No internal separation"),
            Separation::Form2a => tr("Busbars separated from the functional units; terminals not separated from the busbars"),
            Separation::Form2b => tr("Busbars separated from the functional units; terminals separated from the busbars"),
            Separation::Form3a => tr("Busbars separated from the functional units, the functional units from each other and the terminals from the functional units; terminals not separated from the busbars"),
            Separation::Form3b => tr("Busbars separated from the functional units, the functional units from each other and the terminals from the functional units and the busbars"),
            Separation::Form4a => tr("Busbars and functional units separated from each other; the terminals of each unit in its compartment, separated from the terminals of the other units"),
            Separation::Form4b => tr("Busbars and functional units separated from each other; the terminals of each unit in a compartment of their own, separated from the unit"),
        }
    }

    /// The busbars are separated from the functional units.
    pub fn busbars_from_units(self) -> bool {
        self != Separation::Form1
    }

    /// The functional units are separated from each other.
    pub fn units_from_each_other(self) -> bool {
        matches!(self, Separation::Form3a | Separation::Form3b | Separation::Form4a | Separation::Form4b)
    }

    /// The terminals for external conductors are separated from the busbars.
    pub fn terminals_from_busbars(self) -> bool {
        matches!(self, Separation::Form2b | Separation::Form3b | Separation::Form4a | Separation::Form4b)
    }

    /// The terminals are separated from all functional units (form 3) or from those of
    /// other units (form 4a) or from all of them (form 4b).
    pub fn terminals_from_units(self) -> bool {
        matches!(self, Separation::Form3a | Separation::Form3b | Separation::Form4a | Separation::Form4b)
    }

    /// The terminals of different units are separated from each other.
    pub fn terminals_from_each_other(self) -> bool {
        matches!(self, Separation::Form4a | Separation::Form4b)
    }
}

impl RoofShape {
    pub const ALL: [RoofShape; 5] = [RoofShape::Flat, RoofShape::Shed, RoofShape::Gable, RoofShape::Hip, RoofShape::Pyramid];

    pub fn key(&self) -> &'static str {
        match self {
            RoofShape::Flat => "flat",
            RoofShape::Shed => "shed",
            RoofShape::Gable => "gable",
            RoofShape::Hip => "hip",
            RoofShape::Pyramid => "pyramid",
        }
    }

    pub fn from_key(key: &str) -> Option<RoofShape> {
        Self::ALL.into_iter().find(|k| k.key().eq_ignore_ascii_case(key.trim()))
    }

    /// Untranslated title (`tr` where shown).
    pub fn title(&self) -> &'static str {
        match self {
            RoofShape::Flat => tr_const!("Flat roof"),
            RoofShape::Shed => tr_const!("Shed roof"),
            RoofShape::Gable => tr_const!("Gable roof"),
            RoofShape::Hip => tr_const!("Hip roof"),
            RoofShape::Pyramid => tr_const!("Pyramid roof"),
        }
    }
}

impl PvMounting {
    pub const ALL: [PvMounting; 4] = [PvMounting::Parallel, PvMounting::Tilted, PvMounting::EastWest, PvMounting::Ground];
    /// The mountings on a roof (freestanding arrays stand on posts).
    pub const ROOF: [PvMounting; 3] = [PvMounting::Parallel, PvMounting::Tilted, PvMounting::EastWest];

    pub fn key(&self) -> &'static str {
        match self {
            PvMounting::Parallel => "parallel",
            PvMounting::Tilted => "tilted",
            PvMounting::EastWest => "east_west",
            PvMounting::Ground => "ground",
        }
    }

    pub fn from_key(key: &str) -> Option<PvMounting> {
        let key = key.trim().replace('-', "_");
        Self::ALL.into_iter().find(|m| m.key().eq_ignore_ascii_case(&key))
    }

    /// Untranslated title (`tr` where shown).
    pub fn title(&self) -> &'static str {
        match self {
            PvMounting::Parallel => tr_const!("Parallel to the roof on roof hooks"),
            PvMounting::Tilted => tr_const!("Tilted on a flat roof"),
            PvMounting::EastWest => tr_const!("East-west on a flat roof"),
            PvMounting::Ground => tr_const!("Freestanding on posts"),
        }
    }

    /// Tilted on mounting bases (flat roofs) or on posts (freestanding).
    pub fn is_tilted(&self) -> bool {
        *self != PvMounting::Parallel
    }
}

impl Turn {
    pub fn key(&self) -> &'static str {
        match self {
            Turn::Left => "left",
            Turn::Right => "right",
        }
    }

    pub fn from_key(key: &str) -> Option<Turn> {
        [Turn::Left, Turn::Right].into_iter().find(|k| k.key().eq_ignore_ascii_case(key.trim()))
    }

    /// Untranslated title (`tr` where shown).
    pub fn title(&self) -> &'static str {
        match self {
            Turn::Left => tr_const!("Left"),
            Turn::Right => tr_const!("Right"),
        }
    }
}

impl StairKind {
    pub const ALL: [StairKind; 5] = [StairKind::Straight, StairKind::QuarterLanding, StairKind::TwoQuarterLandings, StairKind::HalfLanding, StairKind::Spiral];

    pub fn key(&self) -> &'static str {
        match self {
            StairKind::Straight => "straight",
            StairKind::QuarterLanding => "quarter_landing",
            StairKind::TwoQuarterLandings => "two_quarter_landings",
            StairKind::HalfLanding => "half_landing",
            StairKind::Spiral => "spiral",
        }
    }

    pub fn from_key(key: &str) -> Option<StairKind> {
        Self::ALL.into_iter().find(|k| k.key().eq_ignore_ascii_case(key.trim()))
    }

    /// Untranslated title (`tr` where shown).
    pub fn title(&self) -> &'static str {
        match self {
            StairKind::Straight => tr_const!("Straight"),
            StairKind::QuarterLanding => tr_const!("Turned once (quarter landing)"),
            StairKind::TwoQuarterLandings => tr_const!("Turned twice (two quarter landings)"),
            StairKind::HalfLanding => tr_const!("Half landing (two flights)"),
            StairKind::Spiral => tr_const!("Spiral"),
        }
    }
}

impl Layout {
    /// Whether `self` and `other` hold the same layout, with a value that is not a number too (`==` never finds such
    /// a layout equal to itself). A field or an entry of a list that is not `==` compares by its `Debug` text, which
    /// gives every float back as it is, `NaN` too, so that a real change formats only what changed, not the whole
    /// layout; the files of floor plans and drawings under the levels compare by their content, not as text. Every
    /// field is named: a new one does not build until it is compared here.
    pub fn same(&self, other: &Layout) -> bool {
        fn one<T: PartialEq + std::fmt::Debug>(a: &T, b: &T) -> bool {
            a == b || format!("{a:?}") == format!("{b:?}")
        }
        fn list<T: PartialEq>(a: &[T], b: &[T], same: impl Fn(&T, &T) -> bool) -> bool {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x == y || same(x, y))
        }
        fn files(b: &Building) -> impl Iterator<Item = &super::document::Document> + '_ {
            b.levels.iter().flat_map(|lv| lv.plan.iter().map(|p| &p.image).chain(lv.ref_drawings.iter().map(|r| &r.file)))
        }
        // The hours of a year of weather compare as a file too.
        fn text(b: &Building) -> String {
            let mut b = b.clone();
            for lv in &mut b.levels {
                if let Some(p) = &mut lv.plan {
                    p.image = Default::default();
                }
                lv.ref_drawings.iter_mut().for_each(|r| r.file = Default::default());
            }
            format!("{b:?}")
        }
        fn building(a: &Building, b: &Building) -> bool {
            files(a).eq(files(b)) && text(a) == text(b)
        }
        if self == other {
            return true;
        }
        let Layout { enclosures, wire_reserve, ferrules, twin_ferrules, ferrule_code, terminations, connection_sources, duct_fill_limit, hardware, auto_glands, macros, routing, frozen, controls, laying, pv_design, checks, manufacturing, buildings, site_links, installation_pages, plot, daylight, weather } = self;
        list(enclosures, &other.enclosures, one)
            && one(wire_reserve, &other.wire_reserve)
            && *ferrules == other.ferrules
            && *twin_ferrules == other.twin_ferrules
            && *ferrule_code == other.ferrule_code
            && list(terminations, &other.terminations, one)
            && connection_sources == &other.connection_sources
            && one(duct_fill_limit, &other.duct_fill_limit)
            && *hardware == other.hardware
            && *auto_glands == other.auto_glands
            && list(macros, &other.macros, one)
            && one(routing, &other.routing)
            && list(frozen, &other.frozen, one)
            && list(controls, &other.controls, one)
            && one(laying, &other.laying)
            && one(pv_design, &other.pv_design)
            && one(checks, &other.checks)
            && one(manufacturing, &other.manufacturing)
            && list(buildings, &other.buildings, building)
            && list(site_links, &other.site_links, one)
            && *installation_pages == other.installation_pages
            && one(plot, &other.plot)
            && one(daylight, &other.daylight)
            && match (weather, &other.weather) {
                (Some(a), Some(b)) => a.hours == b.hours && one(&(&a.place, a.latitude, a.longitude, a.zone), &(&b.place, b.latitude, b.longitude, b.zone)),
                (a, b) => a.is_none() && b.is_none(),
            }
    }

    pub fn placed_tags(&self) -> HashSet<&str> {
        self.enclosures
            .iter()
            .flat_map(|e| e.items.iter())
            .filter(|i| i.kind == ItemKind::Device)
            .map(|i| i.tag.as_str())
            .collect()
    }

    /// Enclosure index and item of a placed device.
    pub fn find_device(&self, tag: &str) -> Option<(usize, &PanelItem)> {
        self.enclosures.iter().enumerate().find_map(|(ei, e)| {
            e.items.iter().find(|i| i.kind == ItemKind::Device && i.tag == tag).map(|i| (ei, i))
        })
    }
}

impl Enclosure {
    pub fn is_assembly(&self)->bool {self.kind==EnclosureKind::Assembly}

    pub fn is_room(&self) -> bool {
        self.kind == EnclosureKind::Room
    }

    /// The cable ducts of the face are channels of the 3D routing: on every face of a
    /// room; in a cabinet on the mounting plate, the mounting planes and the walls (the
    /// wires of the door run along the door to its hinge).
    pub fn routes_in_ducts_of(&self, face: Face) -> bool {
        self.is_room() || face != Face::Door
    }

    /// The face is one items can lie flat on like on the mounting plate: the mounting
    /// plate or a side of a mounting plane.
    pub fn is_plate_face(&self, face: Face) -> bool {
        face == Face::Plate || matches!(face, Face::Plane(..))
    }

    pub fn item(&self, id: u64) -> Option<&PanelItem> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn group(&self, id: u64) -> Option<&ItemGroup> {
        self.groups.iter().find(|g| g.id == id)
    }
}

impl ItemKind {
    pub fn title(self) -> &'static str {
        match self {
            ItemKind::Device => tr("Device"),
            ItemKind::Rail => tr("Mounting rail"),
            ItemKind::Duct => tr("Cable duct"),
            ItemKind::Busbar => tr("Busbar system"),
            ItemKind::Cutout => tr("Cutout"),
            ItemKind::Accessory => tr("Accessory"),
            ItemKind::MountingPlate => tr("Mounting plate"),
        }
    }

    /// Drawing / picking order: higher is on top.
    pub fn layer(self) -> u8 {
        match self {
            ItemKind::Cutout => 1,
            ItemKind::MountingPlate => 0,
            ItemKind::Rail => 2,
            ItemKind::Duct => 3,
            ItemKind::Busbar => 4,
            ItemKind::Accessory => 5,
            ItemKind::Device => 6,
        }
    }

    /// Profiles drawn from a start to an end point.
    pub fn is_profile(self) -> bool {
        matches!(self, ItemKind::Rail | ItemKind::Duct | ItemKind::Busbar)
    }
}

impl Swing {
    pub const ALL: [Swing; 6] = [Swing::LeftIn, Swing::RightIn, Swing::LeftOut, Swing::RightOut, Swing::SlideLeft, Swing::SlideRight];

    pub fn title(self) -> &'static str {
        match self {
            Swing::LeftIn => tr("Hinged left, opens inwards"),
            Swing::RightIn => tr("Hinged right, opens inwards"),
            Swing::LeftOut => tr("Hinged left, opens outwards"),
            Swing::RightOut => tr("Hinged right, opens outwards"),
            Swing::SlideLeft => tr("Sliding to the left"),
            Swing::SlideRight => tr("Sliding to the right"),
        }
    }

    /// Key on the command line.
    pub fn key(self) -> &'static str {
        match self {
            Swing::LeftIn => "left_in",
            Swing::RightIn => "right_in",
            Swing::LeftOut => "left_out",
            Swing::RightOut => "right_out",
            Swing::SlideLeft => "slide_left",
            Swing::SlideRight => "slide_right",
        }
    }

    pub fn from_key(key: &str) -> Option<Swing> {
        let k = key.trim().to_lowercase();
        Swing::ALL.into_iter().find(|o| o.key() == k)
    }
}

impl Opening {
    pub const ALL: [Opening; 5] = [Opening::Cutout, Opening::Door, Opening::Window, Opening::Penetration, Opening::Entry];

    pub fn title(self) -> &'static str {
        match self {
            Opening::Cutout => tr("Cutout"),
            Opening::Door => tr("Door"),
            Opening::Window => tr("Window"),
            Opening::Penetration => tr("Wall penetration"),
            Opening::Entry => tr("Building entry"),
        }
    }

    /// Key on the command line.
    pub fn key(self) -> &'static str {
        match self {
            Opening::Cutout => "cutout",
            Opening::Door => "door",
            Opening::Window => "window",
            Opening::Penetration => "penetration",
            Opening::Entry => "entry",
        }
    }

    pub fn from_key(key: &str) -> Option<Opening> {
        let k = key.trim().to_lowercase();
        Opening::ALL.into_iter().find(|o| o.key() == k)
    }
}
