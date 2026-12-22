//! Part data: product groups, function templates, commercial / technical / mounting
//! data and the parts database container.

use crate::portal::{Attachment, Lifecycle};
use crate::{AccessoryMount, ConnectionPoint, Mesh3d, Model2d, MountingData, Shared};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Product top group; also read in lower case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TopGroup {
    #[default]
    #[serde(alias = "electrical")]
    Electrical,
    #[serde(alias = "fluid")]
    Fluid,
    #[serde(alias = "mechanics")]
    Mechanics,
    #[serde(alias = "process")]
    Process,
}

impl TopGroup {
    pub const ALL: [TopGroup; 4] = [TopGroup::Electrical, TopGroup::Fluid, TopGroup::Mechanics, TopGroup::Process];

    pub fn title(self) -> &'static str {
        match self {
            TopGroup::Electrical => "Electrical engineering",
            TopGroup::Fluid => "Fluid power",
            TopGroup::Mechanics => "Mechanics",
            TopGroup::Process => "Process engineering",
        }
    }

    /// Internal value of the EPLAN generic product group.
    pub fn eplan_id(self) -> u16 {
        self as u16 + 1
    }

    pub fn from_eplan_id(id: u16) -> Option<TopGroup> {
        TopGroup::ALL.into_iter().find(|t| t.eplan_id() == id)
    }
}

/// Suggested product groups / subgroups (free text is allowed as well).
pub const PRODUCT_GROUPS: &[(&str, &[&str])] = &[
    ("Relays, contactors", &["Power contactor", "Auxiliary contact block", "Relay", "Timer relay", "Safety relay"]),
    ("Safety devices", &["Motor protection switch", "Circuit breaker", "Residual current device", "Fuse", "Overload relay", "Auxiliary switch", "Main switch", "Surge protection"]),
    ("Sensors, switches, pushbuttons", &["Pushbutton", "Emergency stop", "Selector switch", "Key switch", "Proximity sensor", "Position switch", "Pressure switch", "Temperature switch", "Level switch", "Transmitter", "Contact block"]),
    ("Signal devices", &["Indicator lamp", "Horn"]),
    ("Measuring instruments", &["Ammeter", "Voltmeter", "Current transformer", "Battery monitor", "System monitoring"]),
    ("Motors", &["Three-phase motor", "Single-phase motor", "Brake motor", "DC motor"]),
    ("Drives", &["Frequency converter", "Soft starter"]),
    ("Power supplies, transformers", &["Power supply", "Control transformer", "Battery", "DC-DC converter", "Inverter / charger", "Solar charge controller", "PV module"]),
    ("Installation devices", &["Socket outlet", "Enclosure heater", "KNX actuator", "KNX system device"]),
    ("Terminals", &["Feed-through terminal", "PE terminal", "N terminal", "Disconnect terminal", "Fuse terminal", "End bracket", "Jumper", "Accessories"]),
    ("Connectors", &["Plug connector"]),
    ("PLC", &["Digital input module", "Digital output module", "Analog input module", "Analog output module", "CPU", "Bus coupler"]),
    ("Valves", &["Solenoid valve", "Directional valve"]),
    ("Fluid power components", &["Cylinder", "Pump", "Service unit"]),
    ("Passive components", &["Resistor", "Capacitor", "Varistor"]),
    ("Semiconductors", &["Diode"]),
    (
        "Mounting",
        &[
            "Mounting rail", "Cable duct", "Enclosure", "Busbar system", "Busbar holder", "PE busbar", "Plinth", "Side panel", "Rear wall", "Baying kit",
            "Gland plate", "Cable gland", "Cable clamp rail", "Rail standoff", "Plate standoff", "Filter fan", "Outlet filter", "Enclosure light", "Door handle",
            "Document holder", "Screw", "Nut", "Washer", "Rivet nut", "Blind rivet", "PV mounting rail", "Roof hook", "PV rail connector", "PV end clamp",
            "PV middle clamp", "PV mounting base", "Ballast", "Wind deflector",
        ],
    ),
    ("Cables", &["Power cable", "Control cable"]),
    ("Wiring material", &["Ferrule"]),
    ("Marking", &["Device marker", "Legend plate", "Terminal marker", "Wire marker", "Cable marker"]),
];

/// Kinds of functions in a function template. Placed symbols map onto these kinds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FnKind {
    Coil,
    MainContacts3,
    MainContacts4,
    MainContact,
    No,
    Nc,
    Changeover,
    NoOnDelay,
    NcOnDelay,
    NoOffDelay,
    NcOffDelay,
    PushbuttonNo,
    PushbuttonNc,
    SwitchNo,
    SwitchNc,
    Disconnector3,
    /// Written as `Disconnector3`, the name the versions before 4-pole main switches know, and
    /// told from it by the connection points when read ([`FnKind::for_points`]).
    #[serde(rename(serialize = "Disconnector3"))]
    Disconnector4,
    Sensor,
    SensorNc,
    Transmitter,
    Thermistor,
    Breaker1,
    Breaker2,
    Breaker3,
    Breaker4,
    ResidualCurrent,
    MotorProtection,
    Overload,
    Fuse,
    Fuse3,
    SurgeProtection,
    Motor3,
    Motor1,
    MotorDc,
    Brake,
    FrequencyConverter,
    SoftStarter,
    Heater,
    SocketOutlet,
    Signal,
    Meter,
    PowerSupply,
    Transformer,
    CurrentTransformer,
    Battery,
    PvGenerator,
    Terminal,
    PlcInput,
    PlcOutput,
    PlcAnalogInput,
    PlcAnalogOutput,
    Valve,
    Actuator,
    DirectionalValve,
    Cylinder,
    Pump,
    FluidComponent,
    PlugPin,
    #[default]
    Generic,
}

impl FnKind {
    pub const ALL: [FnKind; 59] = [
        FnKind::Coil,
        FnKind::MainContacts3,
        FnKind::MainContacts4,
        FnKind::MainContact,
        FnKind::No,
        FnKind::Nc,
        FnKind::Changeover,
        FnKind::NoOnDelay,
        FnKind::NcOnDelay,
        FnKind::NoOffDelay,
        FnKind::NcOffDelay,
        FnKind::PushbuttonNo,
        FnKind::PushbuttonNc,
        FnKind::SwitchNo,
        FnKind::SwitchNc,
        FnKind::Disconnector3,
        FnKind::Disconnector4,
        FnKind::Sensor,
        FnKind::SensorNc,
        FnKind::Transmitter,
        FnKind::Thermistor,
        FnKind::Breaker1,
        FnKind::Breaker2,
        FnKind::Breaker3,
        FnKind::Breaker4,
        FnKind::ResidualCurrent,
        FnKind::MotorProtection,
        FnKind::Overload,
        FnKind::Fuse,
        FnKind::Fuse3,
        FnKind::SurgeProtection,
        FnKind::Motor3,
        FnKind::Motor1,
        FnKind::MotorDc,
        FnKind::Brake,
        FnKind::FrequencyConverter,
        FnKind::SoftStarter,
        FnKind::Heater,
        FnKind::SocketOutlet,
        FnKind::Signal,
        FnKind::Meter,
        FnKind::PowerSupply,
        FnKind::Transformer,
        FnKind::CurrentTransformer,
        FnKind::Battery,
        FnKind::PvGenerator,
        FnKind::Terminal,
        FnKind::PlcInput,
        FnKind::PlcOutput,
        FnKind::PlcAnalogInput,
        FnKind::PlcAnalogOutput,
        FnKind::Valve,
        FnKind::Actuator,
        FnKind::DirectionalValve,
        FnKind::Cylinder,
        FnKind::Pump,
        FnKind::FluidComponent,
        FnKind::PlugPin,
        FnKind::Generic,
    ];

    pub fn title(self) -> &'static str {
        match self {
            FnKind::Coil => "Coil",
            FnKind::MainContacts3 => "Main contacts 3-pole",
            FnKind::MainContacts4 => "Main contacts 4-pole",
            FnKind::MainContact => "Main contact 1-pole",
            FnKind::No => "NO contact",
            FnKind::Nc => "NC contact",
            FnKind::Changeover => "Changeover contact",
            FnKind::NoOnDelay => "NO contact, on-delay",
            FnKind::NcOnDelay => "NC contact, on-delay",
            FnKind::NoOffDelay => "NO contact, off-delay",
            FnKind::NcOffDelay => "NC contact, off-delay",
            FnKind::PushbuttonNo => "Pushbutton NO",
            FnKind::PushbuttonNc => "Pushbutton NC",
            FnKind::SwitchNo => "Switch NO",
            FnKind::SwitchNc => "Switch NC",
            FnKind::Disconnector3 => "Main switch 3-pole",
            FnKind::Disconnector4 => "Main switch 4-pole",
            FnKind::Sensor => "Sensor",
            FnKind::SensorNc => "Sensor NC",
            FnKind::Transmitter => "Measuring transducer",
            FnKind::Thermistor => "Thermistor (PTC)",
            FnKind::Breaker1 => "Circuit breaker 1-pole",
            FnKind::Breaker2 => "Circuit breaker 2-pole",
            FnKind::Breaker3 => "Circuit breaker 3-pole",
            FnKind::Breaker4 => "Circuit breaker 4-pole",
            FnKind::ResidualCurrent => "Residual current device",
            FnKind::MotorProtection => "Motor protection switch",
            FnKind::Overload => "Overload relay",
            FnKind::Fuse => "Fuse",
            FnKind::Fuse3 => "Fuse 3-pole",
            FnKind::SurgeProtection => "Surge protective device",
            FnKind::Motor3 => "Motor 3-phase",
            FnKind::Motor1 => "Motor 1-phase",
            FnKind::MotorDc => "Motor DC",
            FnKind::Brake => "Brake",
            FnKind::FrequencyConverter => "Frequency converter",
            FnKind::SoftStarter => "Soft starter",
            FnKind::Heater => "Heating element",
            FnKind::SocketOutlet => "Socket outlet",
            FnKind::Signal => "Signal device",
            FnKind::Meter => "Measuring instrument",
            FnKind::PowerSupply => "Power supply",
            FnKind::Transformer => "Transformer",
            FnKind::CurrentTransformer => "Current transformer",
            FnKind::Battery => "Battery",
            FnKind::PvGenerator => "PV generator",
            FnKind::Terminal => "Terminal",
            FnKind::PlcInput => "PLC input",
            FnKind::PlcOutput => "PLC output",
            FnKind::PlcAnalogInput => "PLC analog input",
            FnKind::PlcAnalogOutput => "PLC analog output",
            FnKind::Valve => "Valve coil",
            FnKind::Actuator => "Actuator",
            FnKind::DirectionalValve => "Directional valve",
            FnKind::Cylinder => "Cylinder",
            FnKind::Pump => "Pump",
            FnKind::FluidComponent => "Fluid component",
            FnKind::PlugPin => "Plug pin",
            FnKind::Generic => "Generic function",
        }
    }

    pub(crate) fn short(self) -> &'static str {
        match self {
            FnKind::Coil => "Coil",
            FnKind::MainContacts3 => "Main3",
            FnKind::MainContacts4 => "Main4",
            FnKind::MainContact => "Main1",
            FnKind::No => "NO",
            FnKind::Nc => "NC",
            FnKind::Changeover => "CO",
            FnKind::NoOnDelay => "NOOD",
            FnKind::NcOnDelay => "NCOD",
            FnKind::NoOffDelay => "NOFD",
            FnKind::NcOffDelay => "NCFD",
            FnKind::PushbuttonNo => "PBNO",
            FnKind::PushbuttonNc => "PBNC",
            FnKind::SwitchNo => "SWNO",
            FnKind::SwitchNc => "SWNC",
            // One name for both, as in JSON: the connection points tell them apart.
            FnKind::Disconnector3 | FnKind::Disconnector4 => "DISC3",
            FnKind::Sensor => "Sensor",
            FnKind::SensorNc => "SensorNC",
            FnKind::Transmitter => "TX",
            FnKind::Thermistor => "PTC",
            FnKind::Breaker1 => "CB1",
            FnKind::Breaker2 => "CB2",
            FnKind::Breaker3 => "CB3",
            FnKind::Breaker4 => "CB4",
            FnKind::ResidualCurrent => "RCD",
            FnKind::MotorProtection => "MPS",
            FnKind::Overload => "OL",
            FnKind::Fuse => "Fuse",
            FnKind::Fuse3 => "Fuse3",
            FnKind::SurgeProtection => "SPD",
            FnKind::Motor3 => "M3",
            FnKind::Motor1 => "M1",
            FnKind::MotorDc => "MDC",
            FnKind::Brake => "Brake",
            FnKind::FrequencyConverter => "VFD",
            FnKind::SoftStarter => "SoftStart",
            FnKind::Heater => "Heater",
            FnKind::SocketOutlet => "Socket",
            FnKind::Signal => "Signal",
            FnKind::Meter => "Meter",
            FnKind::PowerSupply => "PSU",
            FnKind::Transformer => "Trafo",
            FnKind::CurrentTransformer => "CT",
            FnKind::Battery => "Battery",
            FnKind::PvGenerator => "PV",
            FnKind::Terminal => "Terminal",
            FnKind::PlcInput => "DI",
            FnKind::PlcOutput => "DO",
            FnKind::PlcAnalogInput => "AI",
            FnKind::PlcAnalogOutput => "AO",
            FnKind::Valve => "Valve",
            FnKind::Actuator => "Actuator",
            FnKind::DirectionalValve => "DirValve",
            FnKind::Cylinder => "Cyl",
            FnKind::Pump => "Pump",
            FnKind::FluidComponent => "Fluid",
            FnKind::PlugPin => "Pin",
            FnKind::Generic => "Generic",
        }
    }

    pub(crate) fn from_short(s: &str) -> Option<FnKind> {
        FnKind::ALL.into_iter().find(|k| k.short().eq_ignore_ascii_case(s.trim()))
    }

    /// The kind of a stored function with these connection points: a main switch with eight is
    /// a 4-pole one. Designations of two digits are auxiliary contacts (13, 14), not poles.
    pub fn for_points<'a>(self, points: impl Iterator<Item = &'a str>) -> FnKind {
        if self != FnKind::Disconnector3 {
            return self;
        }
        let points: Vec<&str> = points.collect();
        let auxiliary = points.iter().any(|p| p.parse::<u32>().is_ok_and(|d| d > 9));
        if points.len() == 8 && !auxiliary { FnKind::Disconnector4 } else { self }
    }
}

/// One function of a function template.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredTemplate")]
pub struct FunctionTemplate {
    pub kind: FnKind,
    /// Connection point designations in symbol order, separated by blanks ("13 14").
    pub pins: String,
    pub description: String,
}

impl FunctionTemplate {
    pub fn new(kind: FnKind, pins: &str) -> FunctionTemplate {
        FunctionTemplate { kind: kind.for_points(pins.split_whitespace()), pins: pins.into(), description: String::new() }
    }

    pub fn pin_list(&self) -> Vec<String> {
        self.pins.split_whitespace().map(String::from).collect()
    }
}

/// A [`FunctionTemplate`] as it is written ([`FnKind::for_points`]).
#[derive(Default, Deserialize)]
#[serde(default)]
struct StoredTemplate {
    kind: FnKind,
    pins: String,
    description: String,
}

impl From<StoredTemplate> for FunctionTemplate {
    fn from(t: StoredTemplate) -> FunctionTemplate {
        FunctionTemplate { description: t.description, ..FunctionTemplate::new(t.kind, &t.pins) }
    }
}

/// A part of an assembly with its quantity per assembly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Component {
    pub number: String,
    pub quantity: f32,
}

impl Default for Component {
    fn default() -> Self {
        Component { number: String::new(), quantity: 1.0 }
    }
}

/// `NUM:2|NUM2:1` (quantity 1 may be left out).
pub fn components_to_text(c: &[Component]) -> String {
    c.iter().map(|c| if c.quantity == 1.0 { c.number.clone() } else { format!("{}:{}", c.number, c.quantity) }).collect::<Vec<_>>().join("|")
}

pub fn components_from_text(s: &str) -> Vec<Component> {
    s.split('|')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(|x| match x.rsplit_once(':') {
            Some((n, q)) if q.trim().replace(',', ".").parse::<f32>().is_ok() => Component { number: n.trim().to_string(), quantity: q.trim().replace(',', ".").parse().unwrap_or(1.0) },
            _ => Component { number: x.to_string(), quantity: 1.0 },
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Part {
    // General
    /// Unique key, conventionally `MANUFACTURER.TYPE`.
    pub number: String,
    pub type_number: String,
    pub order_number: String,
    pub manufacturer: String,
    pub supplier: String,
    pub description: String,
    pub note: String,
    pub top_group: TopGroup,
    pub group: String,
    pub subgroup: String,
    /// Identifying letter of devices using this part (device selection).
    pub identifier: String,
    // Commercial
    pub price: f32,
    pub currency: String,
    /// The price refers to this many units.
    pub price_unit: u32,
    pub pack_quantity: u32,
    pub quantity_unit: String,
    // Technical
    pub voltage: String,
    pub current: String,
    pub power: String,
    pub tech_data: String,
    pub certificates: String,
    /// Address of the datasheet (see also [`Part::datasheet_url`]).
    pub datasheet: String,
    /// Links to the manufacturer's pages and files: product page, manuals, EDZ, 3D
    /// models, … ([`crate::LinkKind`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<crate::PartLink>,
    // Mounting
    pub width: f32,
    pub height: f32,
    pub depth: f32,
    pub weight: f32,
    pub mounting: String,
    /// Typed mounting and placement data (clearances, holes, cutouts, power loss, …).
    #[serde(skip_serializing_if = "MountingData::is_empty")]
    pub mounting_data: MountingData,
    // Logic
    pub functions: Vec<FunctionTemplate>,
    /// Preferred project symbol key for a vendor-neutral library assignment.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub symbol: String,
    /// Symbol of the part on installation plans (a key of [`PLAN_SYMBOLS`] or another
    /// symbol of the library); empty: the one of its kind.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plan_symbol: String,
    /// Original vendor records retained alongside the normalized part data.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_data: Option<Shared<serde_json::Value>>,
    /// Group symbol macro reference in a vendor's loose parts XML.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub eplan_macro: String,
    /// Portable EPLAN representations including the native graphics and conversion diagnostics.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub eplan_variants: Vec<Shared<serde_json::Value>>,
    /// Product picture: a small JPEG in base64 ([`crate::base64`]), shown with the
    /// part's data (imported from the picture of an EDZ file).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// Part numbers of accessories.
    pub accessories: Vec<String>,
    /// The accessories the part does not work without (roadmap 2.22): selecting the part for a
    /// device adds them, and a check reports a device that lacks one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub required_accessories: Vec<String>,
    /// The part is an accessory: it only works attached to one of the parts it fits
    /// (see [`crate::accessory`]).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub accessory: bool,
    /// Where the accessory sits on the part it is attached to.
    #[serde(skip_serializing_if = "AccessoryMount::is_auto")]
    pub accessory_mount: AccessoryMount,
    /// Part numbers of the parts this accessory fits (the other direction of
    /// `accessories`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fits: Vec<String>,
    /// Parts this part is assembled from (assembly / module); the bill of materials
    /// lists them under it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<Component>,
    // Graphics
    /// Front view for mounting layouts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_2d: Option<Shared<Model2d>>,
    /// 3D model for the panel layout (shared: project snapshots compare and clone it
    /// by pointer).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_3d: Option<Shared<Mesh3d>>,
    /// Light distribution of a luminaire, read from the manufacturer's LDT or IES file
    /// ([`crate::photometry`]); it travels with the part like its 3D model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photometry: Option<Shared<crate::photometry::Photometry>>,
    /// Terminals for wiring in the panel layout; empty: generated from the function
    /// templates ([`Part::connection_points_or_default`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub connection_points: Vec<ConnectionPoint>,
    // Data portal
    /// Catalog of the parts server the part belongs to ([`crate::portal::Catalog::id`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub catalog: String,
    #[serde(skip_serializing_if = "Lifecycle::is_active")]
    pub lifecycle: Lifecycle,
    /// Part number of the part replacing this one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub successor: String,
    /// The part this one is a variant of (roadmap 2.22). With an ID ([`Part::variant`]) this part is
    /// whole; without one it takes every field left at its default from the base
    /// ([`crate::variant`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub variant_of: String,
    /// The ID of the variant among those of its base, whose part file keeps it (`2` of
    /// `SIE.3RT2015-V2`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub variant: String,
    /// Files stored on the parts server (datasheets, images, models, macros).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    /// Server revision of the last change of this part (set by the parts server, 0: unknown).
    #[serde(skip_serializing_if = "is_zero")]
    pub revision: u64,
    /// Unix time of the last change on the parts server.
    #[serde(skip_serializing_if = "is_zero")]
    pub modified: u64,
    /// Id of the part on the EPLAN Data Portal it was loaded from (the portal finds
    /// parts by this id, not by number).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub portal_id: String,
    /// The licence or the source of the data, as whoever added the part states it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub licence: String,
}

/// The symbols of installation plans (IEC 60617-11) of the built-in symbol library:
/// key and name, for choosing the plan symbol of a part.
pub const PLAN_SYMBOLS: &[(&str, &str)] = &[
    ("inst_socket", "Socket outlet with PE"),
    ("inst_socket2", "Double socket outlet with PE"),
    ("inst_socket3", "Triple socket outlet with PE"),
    ("inst_socket_switched", "Socket outlet with switch"),
    ("inst_socket_ip44", "Socket outlet, splash-proof"),
    ("inst_socket_cee", "CEE socket outlet, three-phase"),
    ("inst_switch", "Switch, 1-pole (installation)"),
    ("inst_switch2", "Two-way switch (installation)"),
    ("inst_switch_inter", "Intermediate switch (installation)"),
    ("inst_switch_series", "Series switch (installation)"),
    ("inst_switch_blind", "Blind switch (installation)"),
    ("inst_dimmer", "Dimmer (installation)"),
    ("inst_push", "Push button (installation)"),
    ("inst_lamp", "Lighting outlet"),
    ("inst_wall_light", "Wall light"),
    ("inst_downlight", "Recessed light"),
    ("inst_spot", "Spotlight"),
    ("inst_luminaire", "Luminaire, fluorescent"),
    ("inst_emergency", "Emergency light"),
    ("inst_junction", "Junction box"),
    ("inst_connection", "Device connection outlet"),
    ("inst_data", "Data outlet"),
    ("inst_aerial", "Antenna outlet"),
    ("inst_heater", "Heating element (installation)"),
    ("inst_thermostat", "Room thermostat"),
    ("inst_motor", "Motor (blind, window drive)"),
    ("inst_fan", "Fan"),
    ("inst_intercom", "Door intercom"),
    ("inst_bell", "Bell"),
    ("inst_smoke", "Smoke alarm"),
    ("inst_motion", "Motion detector"),
    ("inst_contact", "Window or door contact"),
    ("inst_board", "Distribution board"),
];

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl Default for Part {
    fn default() -> Self {
        Part {
            number: String::new(),
            type_number: String::new(),
            order_number: String::new(),
            manufacturer: String::new(),
            supplier: String::new(),
            description: String::new(),
            note: String::new(),
            top_group: TopGroup::Electrical,
            group: String::new(),
            subgroup: String::new(),
            identifier: String::new(),
            price: 0.0,
            currency: "EUR".into(),
            price_unit: 1,
            pack_quantity: 1,
            quantity_unit: "pcs".into(),
            voltage: String::new(),
            current: String::new(),
            power: String::new(),
            tech_data: String::new(),
            certificates: String::new(),
            datasheet: String::new(),
            links: Vec::new(),
            width: 0.0,
            height: 0.0,
            depth: 0.0,
            weight: 0.0,
            mounting: String::new(),
            mounting_data: MountingData::default(),
            functions: Vec::new(),
            symbol: String::new(),
            plan_symbol: String::new(),
            source_data: None,
            eplan_macro: String::new(),
            eplan_variants: Vec::new(),
            picture: String::new(),
            accessories: Vec::new(),
            required_accessories: Vec::new(),
            accessory: false,
            accessory_mount: AccessoryMount::Auto,
            fits: Vec::new(),
            components: Vec::new(),
            model_2d: None,
            model_3d: None,
            photometry: None,
            connection_points: Vec::new(),
            catalog: String::new(),
            lifecycle: Lifecycle::Active,
            successor: String::new(),
            variant_of: String::new(),
            variant: String::new(),
            attachments: Vec::new(),
            revision: 0,
            modified: 0,
            portal_id: String::new(),
            licence: String::new(),
        }
    }
}

impl Part {
    /// Whether the part takes the fields it leaves at their default from a base
    /// ([`crate::variant::resolve`]); a variant with an ID is whole.
    pub fn inherits(&self) -> bool {
        !self.variant_of.is_empty() && self.variant.is_empty()
    }

    /// Whether the part is a whole variant, which the part file of its base keeps.
    pub fn is_variant(&self) -> bool {
        !self.variant_of.is_empty() && !self.variant.is_empty()
    }

    /// Source values take precedence. The supplied Beckhoff XML uses zero even
    /// for housings with a documented off-center clip. Drawings 0000000304,
    /// 0000000305 and 0000004049 place the rail axis 63.8 mm below the top.
    pub fn effective_rail_mount(&self) -> crate::RailMount {
        let mut rail = self.mounting_data.rail;
        if rail.center_offset != 0. || (self.height - 100.).abs() > 0.1 || (self.depth - 68.).abs() > 0.1 {
            return rail;
        }
        let Some(model) = self.number.strip_prefix("BEC.") else { return rail };
        let terminal = (self.width - 12.).abs() < 0.1
            && ["EL1", "EL2", "EL3", "EL4"].iter().any(|prefix| model.starts_with(prefix))
            && self.eplan_variants.iter().any(|v| {
                if v["function_type"].as_u64() != Some(4) {
                    return false;
                }
                let Some(pins) = v["symbol"]["pins"].as_array() else { return false };
                matches!(pins.len(), 8 | 16)
                    && (1..=pins.len()).all(|n| {
                        let label = n.to_string();
                        pins.iter().any(|p| p["label"].as_str() == Some(label.as_str()))
                    })
            });
        let coupler = model == "EK1100" && (self.width - 44.1).abs() < 0.2;
        if terminal || coupler {
            rail.center_offset = 63.8 - self.height / 2.;
        }
        rail
    }

    /// Whether [`Self::eplan_variants`] holds a representation (a symbol), not only
    /// diagnostics such as a missing macro.
    pub fn has_eplan_representations(&self) -> bool {
        self.eplan_variants.iter().any(|v| v["symbol"].is_object())
    }

    /// Width, height and depth: the mounting data, or the size of the 3D model when
    /// the part has no mounting data. `None` without either.
    pub fn size(&self) -> Option<[f32; 3]> {
        let model = self.model_3d.as_ref().map(|m| m.size()).filter(|s| s[0] > 0.0 && s[1] > 0.0);
        if self.width > 0.0 && self.height > 0.0 {
            let depth = if self.depth > 0.0 { self.depth } else { model.map(|s| s[2]).unwrap_or(0.0) };
            Some([self.width, self.height, depth])
        } else {
            model
        }
    }

    /// Price of `qty` units, respecting the price unit.
    pub fn total_price(&self, qty: f32) -> f32 {
        self.price / self.price_unit.max(1) as f32 * qty
    }

    pub fn matches_text(&self, f: &str) -> bool {
        if f.is_empty() {
            return true;
        }
        let f = f.to_lowercase();
        // The name of the manufacturer is found too (`Siemens` for `SIE`).
        let name = crate::tidy::manufacturer_name(&self.manufacturer);
        self.text_fields().iter().copied().chain(name).any(|s| s.to_lowercase().contains(&f))
    }

    /// The fields [`Part::matches_text`] looks in (and the search index of the parts), named
    /// by [`TEXT_FIELDS`].
    pub fn text_fields(&self) -> [&str; TEXT_FIELDS.len()] {
        [&self.number, &self.type_number, &self.order_number, &self.manufacturer, &self.description, &self.group, &self.subgroup, &self.catalog]
    }

    /// Value of a `Name: value` line of the technical data (e.g. the cores of a cable).
    pub fn tech_value(&self, name: &str) -> Option<&str> {
        self.tech_data.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim().eq_ignore_ascii_case(name).then_some(v.trim())
        })
    }

    /// Sets the `Name: value` line of the technical data in place of the one there is;
    /// `None` removes it.
    pub fn set_tech_value(&mut self, name: &str, value: Option<&str>) {
        let is = |l: &str| l.split_once(':').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(name));
        let mut line = value.map(|v| format!("{name}: {v}"));
        let mut out = Vec::new();
        for l in self.tech_data.lines() {
            if !is(l) {
                out.push(l.to_string());
            } else if let Some(new) = line.take() {
                out.push(new);
            }
        }
        out.extend(line);
        self.tech_data = out.join("
");
    }

    pub fn template_summary(&self) -> String {
        let mut counts: BTreeMap<FnKind, usize> = BTreeMap::new();
        for f in &self.functions {
            *counts.entry(f.kind).or_default() += 1;
        }
        counts
            .iter()
            .map(|(k, n)| if *n > 1 { format!("{n}× {}", k.title()) } else { k.title().to_string() })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Reference from a device to a part: a row of the device with an id of its own (roadmap 2.22,
/// `docs/architecture/domain-model.md#part-references-and-function-templates`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartRef {
    pub number: String,
    pub count: u32,
    /// Literal quantity for the whole device or strip, without per-terminal expansion.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub total: bool,
    /// Stable id of the row, unique among the part references of the project; 0 until the
    /// project gives it one (`Project::sync_device_ids`), which also sets `role` and
    /// `accessory_of` from the part data then.
    #[serde(skip_serializing_if = "is_no_id")]
    pub id: u64,
    #[serde(skip_serializing_if = "PartRole::is_main")]
    pub role: PartRole,
    /// The id of the row this accessory accompanies; 0 for none.
    #[serde(skip_serializing_if = "is_no_id")]
    pub accessory_of: u64,
}

fn is_no_id(id: &u64) -> bool {
    *id == 0
}

/// What a part reference is to its device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartRole {
    /// The part the device's data comes from; at most one per device.
    #[default]
    Main,
    /// A further part of the device (a second module, the parts of a terminal strip).
    Further,
    /// An accessory of another row of the device (`accessory_of`).
    Accessory,
}

impl PartRole {
    pub fn is_main(&self) -> bool {
        *self == PartRole::Main
    }

    /// The name of the role in files and command results.
    pub fn name(self) -> &'static str {
        match self {
            PartRole::Main => "main",
            PartRole::Further => "further",
            PartRole::Accessory => "accessory",
        }
    }
}

impl Default for PartRef {
    fn default() -> Self {
        PartRef { number: String::new(), count: 1, total: false, id: 0, role: PartRole::Main, accessory_of: 0 }
    }
}

impl PartRef {
    /// What the rows count, without their ids and roles: part number, count and counting mode.
    /// A copy of a device's rows counts the same with new ids.
    pub fn materials(rows: &[PartRef]) -> Vec<(&str, u32, bool)> {
        rows.iter().map(|r| (r.number.as_str(), r.count, r.total)).collect()
    }

    pub fn quantity(&self)->u32 {
        if self.total {self.count} else {self.count.max(1)}
    }
}

/// The names of the fields of [`Part::text_fields`], in their order: the search index of the
/// parts names them in its header, so that an index of other fields is built anew.
pub const TEXT_FIELDS: [&str; 8] = ["number", "type_number", "order_number", "manufacturer", "description", "group", "subgroup", "catalog"];

pub fn upsert(list: &mut Vec<Part>, part: Part) {
    match list.iter_mut().find(|p| p.number == part.number) {
        Some(existing) => *existing = part,
        None => list.push(part),
    }
}

/// A part number that does not exist yet, based on `base`.
pub fn unique_number(list: &[Part], base: &str) -> String {
    if !list.iter().any(|p| p.number == base) {
        return base.to_string();
    }
    (1..)
        .map(|i| format!("{base}_{i}"))
        .find(|n| !list.iter().any(|p| &p.number == n))
        .unwrap()
}

#[cfg(test)]
mod tests;
