//! Symbol libraries: the shipped IEC, NFPA / JIC, Swiss, fluid power, single-line and
//! black box symbols, read from their library files ([`shipped`]), plus the user symbols of
//! the project ([`crate::symlib`]).
//!
//! Symbols are defined in local millimetre coordinates in vertical orientation
//! (current flows top → bottom). Connection points lie on the 4 mm grid relative to
//! the symbol origin so that placed symbols connect cleanly to wires.

use openecraft_i18n::tr;
use crate::geom::{p, P, R};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

mod shipped;
pub use shipped::{alias, aliases, drawing, holds, iec_equivalent, iec_kind, read_file, shipped_class, standards_of, Alias, STANDARDS};

/// A hand-operated switch that stays in its position until it is operated again
/// (detent, turning or a key to reset it); a push button returns when it is let go.
pub fn latching(key: &str) -> bool {
    shipped::latching(iec_equivalent(key).unwrap_or(key))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContactKind {
    No,
    Nc,
    Changeover,
    MainNo,
    /// Time-delayed contacts (timer relays): delayed when the coil is energized
    /// (on-delay) or de-energized (off-delay).
    NoOnDelay,
    NcOnDelay,
    NoOffDelay,
    NcOffDelay,
}

impl ContactKind {
    /// Contact without the delay: NO, NC, changeover or main contact.
    pub fn base(self) -> ContactKind {
        match self {
            ContactKind::NoOnDelay | ContactKind::NoOffDelay => ContactKind::No,
            ContactKind::NcOnDelay | ContactKind::NcOffDelay => ContactKind::Nc,
            k => k,
        }
    }

    /// `Some(true)` = on-delay, `Some(false)` = off-delay.
    pub fn delay(self) -> Option<bool> {
        match self {
            ContactKind::NoOnDelay | ContactKind::NcOnDelay => Some(true),
            ContactKind::NoOffDelay | ContactKind::NcOffDelay => Some(false),
            _ => None,
        }
    }
}

/// Side of a plug pin symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PinKind {
    /// Mated pin and socket: socket side (connection point 1) and pin side (2).
    Pair,
    Male,
    Female,
}

/// Symbol of a freely drawn device box.
pub const DEVICE_BOX: &str = "devbox";
/// Symbol of a device connection point.
pub const DEVICE_POINT: &str = "devconn";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Func {
    /// Main function of a device. `mirror` = draws a contact image (coils, overloads).
    Main { mirror: bool },
    /// Auxiliary function, belongs to the main function with the same tag.
    Aux(ContactKind),
    /// Additional device function without a contact classification.
    Auxiliary,
    /// Local connection node; its internal bridges define the connected paths.
    Junction,
    /// Terminal: tag = terminal strip, label = terminal number.
    Terminal,
    /// PLC connection point: tag = PLC card, label = address.
    Plc,
    /// Plug pin: tag = plug, label = pin designation. Male and female pins of the
    /// same designation are mated.
    Plug(PinKind),
    /// Potential connection point: label = potential name. No device tag.
    Potential,
    /// Interruption point (page connector): label = name. No device tag.
    Interruption,
    /// Single-line / overview representation of a device that is drawn in detail
    /// elsewhere: shows cross references to the main function, its connection
    /// points are not part of the netlist.
    Overview,
    /// Drawing without a device identity or electrical connection points.
    Graphic,
    /// Device connection point: tag = device (usually the one of the device box it
    /// sits on), its connection point designation names the connection (`-A1:L`).
    /// Neither a main nor an auxiliary function; its connections are not joined.
    Connection,
}

impl Func {
    pub fn has_tag(self) -> bool {
        !matches!(self, Func::Potential | Func::Interruption | Func::Junction | Func::Graphic)
    }

    /// Interruption points: the wire continues at the points of the same name.
    pub fn is_interruption(self) -> bool {
        matches!(self, Func::Interruption)
    }

    /// Terminals and plug pins: their sides are separate connections that the
    /// potential passes through.
    pub fn is_feedthrough(self) -> bool {
        matches!(self, Func::Terminal | Func::Plug(_))
    }

    /// All functions a symbol can have (symbol editor).
    pub const ALL: [Func; 22] = [
        Func::Main { mirror: false },
        Func::Main { mirror: true },
        Func::Aux(ContactKind::No),
        Func::Aux(ContactKind::Nc),
        Func::Aux(ContactKind::Changeover),
        Func::Aux(ContactKind::MainNo),
        Func::Aux(ContactKind::NoOnDelay),
        Func::Aux(ContactKind::NcOnDelay),
        Func::Aux(ContactKind::NoOffDelay),
        Func::Aux(ContactKind::NcOffDelay),
        Func::Terminal,
        Func::Plc,
        Func::Plug(PinKind::Pair),
        Func::Plug(PinKind::Male),
        Func::Plug(PinKind::Female),
        Func::Potential,
        Func::Interruption,
        Func::Overview,
        Func::Auxiliary,
        Func::Junction,
        Func::Graphic,
        Func::Connection,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Func::Main { mirror: false } => tr("Main function"),
            Func::Main { mirror: true } => tr("Main function with contact image"),
            Func::Aux(ContactKind::No) => tr("Auxiliary function: NO contact"),
            Func::Aux(ContactKind::Nc) => tr("Auxiliary function: NC contact"),
            Func::Aux(ContactKind::Changeover) => tr("Auxiliary function: changeover"),
            Func::Aux(ContactKind::MainNo) => tr("Auxiliary function: main contact"),
            Func::Aux(ContactKind::NoOnDelay) => tr("Auxiliary function: NO contact, on-delay"),
            Func::Aux(ContactKind::NcOnDelay) => tr("Auxiliary function: NC contact, on-delay"),
            Func::Aux(ContactKind::NoOffDelay) => tr("Auxiliary function: NO contact, off-delay"),
            Func::Aux(ContactKind::NcOffDelay) => tr("Auxiliary function: NC contact, off-delay"),
            Func::Terminal => tr("Terminal"),
            Func::Plc => tr("PLC connection point"),
            Func::Plug(PinKind::Pair) => tr("Plug: pin and socket"),
            Func::Plug(PinKind::Male) => tr("Plug: male pin"),
            Func::Plug(PinKind::Female) => tr("Plug: female socket"),
            Func::Potential => tr("Potential"),
            Func::Interruption => tr("Interruption point"),
            Func::Overview => tr("Overview / single-line"),
            Func::Auxiliary => tr("Auxiliary function"),
            Func::Junction => tr("Junction"),
            Func::Graphic => tr("Graphic (no electrical function)"),
            Func::Connection => tr("Device connection point"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Coils,
    Contacts,
    Switches,
    Protection,
    Loads,
    Terminals,
    Plugs,
    Plc,
    Potentials,
    Passive,
    /// Diodes, transistors, thyristors and optocouplers.
    Semiconductors,
    /// Electronic sensors (proximity, photoelectric) and controllers.
    Sensors,
    Measuring,
    /// Transformers, converters and rectifiers.
    Power,
    BlackBox,
    SingleLine,
    Nfpa,
    Fluid,
    /// Piping and instrumentation diagrams (ISO 10628, ISA 5.1).
    Process,
    /// Building installation plans (IEC 60617-11).
    Installation,
    /// China (GB/T 4728, device letters of GB/T 7159).
    Gb,
    /// Russia and the CIS (ESKD, device letters of GOST 2.710).
    Gost,
    /// Japan (JIS C 0617, device letters of JIS C 0401).
    Jis,
    /// Switzerland: the IEC terminals with a square outline.
    Ch,
    /// Symbols of the project symbol library (symbol editor).
    User,
}

impl Category {
    /// Categories of the built-in libraries.
    pub const ALL: [Category; 24] = [
        Category::Coils,
        Category::Contacts,
        Category::Switches,
        Category::Sensors,
        Category::Protection,
        Category::Loads,
        Category::Measuring,
        Category::Power,
        Category::Terminals,
        Category::Plugs,
        Category::Plc,
        Category::Potentials,
        Category::Passive,
        Category::Semiconductors,
        Category::BlackBox,
        Category::SingleLine,
        Category::Nfpa,
        Category::Fluid,
        Category::Process,
        Category::Installation,
        Category::Gb,
        Category::Gost,
        Category::Jis,
        Category::Ch,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Category::Coils => tr("Coils / Relays"),
            Category::Contacts => tr("Contacts"),
            Category::Switches => tr("Switches / Sensors"),
            Category::Protection => tr("Protective devices"),
            Category::Loads => tr("Motors / Loads"),
            Category::Terminals => tr("Terminals"),
            Category::Plugs => tr("Plugs"),
            Category::Plc => tr("PLC"),
            Category::Potentials => tr("Potentials / Connectors"),
            Category::Passive => tr("Passive components"),
            Category::Semiconductors => tr("Semiconductor components"),
            Category::Sensors => tr("Sensors"),
            Category::Measuring => tr("Measuring instruments"),
            Category::Power => tr("Transformers / power supplies"),
            Category::BlackBox => tr("Black boxes / PLC boxes"),
            Category::SingleLine => tr("Single-line / overview"),
            Category::Nfpa => tr("NFPA / JIC"),
            Category::Fluid => tr("Fluid power (ISO 1219)"),
            Category::Process => tr("P&ID / process (ISO 10628)"),
            Category::Installation => tr("Installation plan (IEC 60617-11)"),
            Category::Gb => tr("GB (GB/T 4728)"),
            Category::Gost => tr("GOST (ESKD)"),
            Category::Jis => tr("JIS (JIS C 0617)"),
            Category::Ch => tr("CH (Switzerland)"),
            Category::User => tr("User symbols"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FieldKind {
    Label,
    Tag,
    Pin(usize),
    TagName,
    /// Display the last N product designation levels, excluding other aspects.
    Product(usize),
    FunctionText,
}

/// A row of an instance attribute block. Empty values consume no space.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlockRow {
    Property(String),
    Field(FieldKind),
    Text(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlockAlign { Start, Middle, End }

impl BlockAlign {
    pub fn fraction(self) -> f32 {
        match self { Self::Start => 0., Self::Middle => 0.5, Self::End => 1. }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PropertyBlock {
    pub rows: Vec<BlockRow>,
    pub pos: P,
    pub step: P,
    pub size: f32,
    pub anchor: Anchor,
    pub angle: f32,
    pub align: BlockAlign,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

impl PropertyBlock {
    pub fn row_pos(&self, index: usize, lines: usize) -> P {
        self.pos + self.step * (index as f32 - lines.saturating_sub(1) as f32 * self.align.fraction())
    }
}

/// Connectivity domain of an imported or user-defined symbol.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SymbolDomain {
    #[default]
    Electrical,
    Fluid,
    Process,
}

/// The part whose picture a part picture placeholder shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureSource {
    /// The n-th part of the device (1: its main part).
    Part(usize),
    /// The part assigned to the function of the symbol.
    Function,
}

impl Default for PictureSource {
    fn default() -> Self {
        PictureSource::Part(1)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Prim {
    /// Embedded bitmap with local corners in texture order (top left clockwise).
    Image { name: String, data: openecraft_parts::Shared<String>, corners: [P; 4] },
    /// Placeholder for the product picture of a part of the device, fitted into the
    /// corners keeping its aspect ratio and drawn upright; `name` / `data` is the
    /// bitmap drawn when the part has no picture (empty: nothing).
    PartPicture {
        source: PictureSource,
        corners: [P; 4],
        #[serde(default, skip_serializing_if = "String::is_empty")]
        name: String,
        #[serde(default, skip_serializing_if = "is_empty_data")]
        data: openecraft_parts::Shared<String>,
    },
    Line { a: P, b: P, dashed: bool },
    Poly { pts: Vec<P>, closed: bool, fill: bool },
    /// Vector path with an explicit stroke from a symbol library.
    Path { pts: Vec<P>, closed: bool, fill: bool, color: Option<[u8;3]>, width: f32, dashed: bool },
    Circle { c: P, r: f32, fill: bool, #[serde(default, skip_serializing_if = "Option::is_none")] color: Option<[u8;3]> },
    Text { pos: P, text: String, size: f32, anchor: Anchor, #[serde(default, skip_serializing_if = "Option::is_none")] angle: Option<f32>, #[serde(default, skip_serializing_if = "Option::is_none")] color: Option<[u8;3]> },
    /// Instance property drawn at this position (stays horizontal when rotated).
    Field { kind: FieldKind, pos: P, size: f32, anchor: Anchor, #[serde(default, skip_serializing_if = "Option::is_none")] angle: Option<f32> },
    PropertyBlock(PropertyBlock),
}

fn is_empty_data(data: &openecraft_parts::Shared<String>) -> bool {
    data.is_empty()
}

/// Function of a fluid port, independently of its printed connection designation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortKind {
    Supply,
    Pressure,
    Working,
    Exhaust,
    Return,
    Pilot,
    Suction,
    Leakage,
    Measuring,
    Passage,
}

#[derive(Clone, Debug)]
pub struct PinDef {
    pub pos: P,
    pub label: &'static str,
    pub internal: bool,
}

/// A single channel represented by a vendor macro. The channel index is
/// zero based and independent of its physical terminal designation.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlcChannel {
    pub family: String,
    pub input: bool,
    pub index: u16,
    pub designation: String,
    pub address: String,
    pub function_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analog: Option<AnalogSignal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digital_terminal: Option<String>,
}

impl PlcChannel {
    pub fn signal_terminal(&self) -> Option<&str> {
        self.digital_terminal.as_deref().or_else(|| self.analog.as_ref().map(|a| a.terminal.as_str()))
    }
}

/// Direction and signal of a single PLC connection point (`Func::Plc` without channels).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlcPoint {
    DigitalInput,
    DigitalOutput,
    AnalogInput,
    AnalogOutput,
}

impl PlcPoint {
    pub const ALL: [PlcPoint; 4] = [PlcPoint::DigitalInput, PlcPoint::DigitalOutput, PlcPoint::AnalogInput, PlcPoint::AnalogOutput];

    pub fn input(self) -> bool {
        matches!(self, PlcPoint::DigitalInput | PlcPoint::AnalogInput)
    }

    pub fn analog(self) -> bool {
        matches!(self, PlcPoint::AnalogInput | PlcPoint::AnalogOutput)
    }

    pub fn title(self) -> &'static str {
        match self {
            PlcPoint::DigitalInput => tr("PLC digital input"),
            PlcPoint::DigitalOutput => tr("PLC digital output"),
            PlcPoint::AnalogInput => tr("PLC analog input"),
            PlcPoint::AnalogOutput => tr("PLC analog output"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AnalogSignal {
    /// Authored physical signal terminal, independent of the order of the pins.
    pub terminal: String,
    pub data_type: String,
}

/// One channel of a complete module symbol. Pin indices refer to its physical pins.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct PlcChannelDef {
    pub key: String,
    pub index: u16,
    pub input: Option<bool>,
    pub analog: bool,
    pub data_type: String,
    pub designation: String,
    pub pins: Vec<usize>,
    pub signal_pin: Option<usize>,
}

/// Side of a connection point designation, in the symbol's own orientation (before
/// rotation and mirroring), so that it turns with the symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelSide {
    Left,
    Right,
    Above,
    Below,
}

impl LabelSide {
    pub const ALL: [LabelSide; 4] = [LabelSide::Left, LabelSide::Right, LabelSide::Above, LabelSide::Below];

    pub fn name(self) -> &'static str {
        match self {
            LabelSide::Left => "left",
            LabelSide::Right => "right",
            LabelSide::Above => "above",
            LabelSide::Below => "below",
        }
    }

    pub fn from_name(name: &str) -> Option<LabelSide> {
        LabelSide::ALL.into_iter().find(|s| s.name() == name)
    }

    pub fn dir(self) -> P {
        match self {
            LabelSide::Left => P { x: -1.0, y: 0.0 },
            LabelSide::Right => P { x: 1.0, y: 0.0 },
            LabelSide::Above => P { x: 0.0, y: -1.0 },
            LabelSide::Below => P { x: 0.0, y: 1.0 },
        }
    }

    fn of_dir(d: P) -> LabelSide {
        match (d.x.round() as i32, d.y.round() as i32) {
            (x, _) if x < 0 => LabelSide::Left,
            (x, _) if x > 0 => LabelSide::Right,
            (_, y) if y < 0 => LabelSide::Above,
            _ => LabelSide::Below,
        }
    }

    /// The side on the page of a symbol turned by `rot` and mirrored.
    pub fn on_page(self, rot: u8, mirror: bool) -> LabelSide {
        LabelSide::of_dir(self.dir().transform(rot, mirror))
    }

    /// The symbol's own side of a side on the page.
    pub fn in_symbol(self, rot: u8, mirror: bool) -> LabelSide {
        LabelSide::of_dir(self.dir().untransform(rot, mirror))
    }
}

#[derive(Clone, Debug)]
pub struct SymbolDef {
    pub key: &'static str,
    pub name: &'static str,
    pub category: Category,
    /// Library of a user symbol (group in the symbol list); empty for built-in ones.
    pub library: &'static str,
    /// Default identifying letter (IEC 81346 style).
    pub letter: &'static str,
    pub func: Func,
    pub plc_point: Option<PlcPoint>,
    pub plc_channel: Option<PlcChannel>,
    pub plc_channels: Vec<PlcChannelDef>,
    pub prims: Vec<Prim>,
    pub pins: Vec<PinDef>,
    pub fluid_ports: std::collections::BTreeMap<usize, PortKind>,
    pub pin_directions: std::collections::BTreeMap<usize, u8>,
    /// Side the automatic placement tries first for the designation of a connection
    /// point, in the symbol's own orientation; absent: the usual order.
    pub pin_label_sides: std::collections::BTreeMap<usize, LabelSide>,
    /// Junction bridges define physical target paths as well as electrical continuity.
    pub directed_junction: bool,
    /// Pins that are internally connected (terminals).
    pub bridges: Vec<(usize, usize)>,
    pub default_label: &'static str,
    /// Contact numbering (13/14, 21/22, ...) is assigned automatically.
    pub auto_number: bool,
    /// Draw tag / function text next to the symbol.
    pub show_tag: bool,
    pub show_pin_labels: bool,
    pub bounds: R,
}

impl SymbolDef {
    /// The connection points of a terminal on its external (top, `false`) or internal
    /// (bottom, `true`) side, by their place in the symbol: a terminal can have more
    /// than one on a side.
    pub fn side_pins(&self, bottom: bool) -> Vec<usize> {
        (0..self.pins.len()).filter(|&i| (self.pins[i].pos.y > 0.0) == bottom).collect()
    }

    pub fn has_plc_channels(&self)->bool {
        !self.plc_channels.is_empty() && !matches!(self.func,Func::Overview|Func::Graphic)
    }

    /// The device tag is written by a field of the symbol: its tag block leaves it out.
    pub fn has_tag_field(&self) -> bool {
        self.prims.iter().any(|p| match p {
            Prim::Field { kind: FieldKind::Tag, .. } => true,
            Prim::PropertyBlock(block) => block.rows.iter().any(|row| matches!(row, BlockRow::Field(FieldKind::Tag)) || matches!(row, BlockRow::Property(key) if key == "device.tag")),
            _ => false,
        })
    }

    pub fn has_function_text_field(&self) -> bool {
        self.prims.iter().any(|p| match p {
            Prim::Field { kind: FieldKind::FunctionText, .. } => true,
            Prim::PropertyBlock(block) => block.rows.iter().any(|row| matches!(row, BlockRow::Field(FieldKind::FunctionText)) || matches!(row, BlockRow::Property(key) if key == "function.function_text")),
            _ => false,
        })
    }

    pub fn digital_input(&self) -> Option<bool> {
        match self.plc_point {
            Some(point) => (!point.analog()).then_some(point.input()),
            None => self.plc_channel.as_ref().filter(|c| c.analog.is_none()).map(|c| c.input),
        }
    }

    /// Direction of a single analog PLC point (word address such as `IW64`).
    pub fn analog_input(&self) -> Option<bool> {
        match self.plc_point {
            Some(point) => point.analog().then_some(point.input()),
            None => self.plc_channel.as_ref().filter(|c| c.analog.is_some()).map(|c| c.input),
        }
    }

    pub fn pin_world(&self, idx: usize, pos: P, rot: u8, mirror: bool) -> P {
        pos + self.pins[idx].pos.transform(rot, mirror)
    }

    pub fn pin_connection_directions(&self, idx:usize, rot:u8, mirror:bool)->u8 {
        let Some(&mask)=self.pin_directions.get(&idx) else {return 15;};
        [(1,p(0.,-1.)),(2,p(1.,0.)),(4,p(0.,1.)),(8,p(-1.,0.))].into_iter()
            .filter(|(bit,_)|mask&bit!=0).fold(0,|out,(_,vector)| {
                let q=vector.transform(rot,mirror);
                out | if q.x.abs()>q.y.abs() {if q.x>0. {2}else{8}} else if q.y>0. {4}else{1}
            })
    }

    /// The connection point of an arrow symbol (interruption point) and the direction of
    /// its arrow from it, towards the centre of the bounds; without a pin the arrow
    /// starts at the middle of the top edge.
    pub fn arrow(&self, pos: P, rot: u8, mirror: bool) -> (P, P) {
        let b = self.world_bounds(pos, rot, mirror);
        let c = b.center();
        let pin = self.pins.first().map(|pin| pos + pin.pos.transform(rot, mirror)).unwrap_or(p(c.x, b.min.y));
        (pin, c - pin)
    }

    pub fn world_bounds(&self, pos: P, rot: u8, mirror: bool) -> R {
        let corners = [
            self.bounds.min,
            p(self.bounds.max.x, self.bounds.min.y),
            self.bounds.max,
            p(self.bounds.min.x, self.bounds.max.y),
        ];
        let mut r = R::nothing();
        for c in corners {
            r.extend(pos + c.transform(rot, mirror));
        }
        r
    }

    /// Fluid power and process symbols: their connection points are ports of hoses
    /// and pipes, which form fluid nets apart from the electrical ones.
    pub fn is_fluid(&self) -> bool {
        matches!(self.category, Category::Fluid | Category::Process)
    }

    pub fn contact_kind(&self) -> Option<ContactKind> {
        match self.func {
            Func::Aux(k) => Some(k),
            _ => None,
        }
    }
}

/// Bounding box of a symbol's graphics and pins (texts are not included).
pub fn bounds_of(prims: &[Prim], pins: impl Iterator<Item = P>) -> R {
    let mut bounds = R::nothing();
    for prim in prims {
        match prim {
            Prim::Line { a, b, .. } => {
                bounds.extend(*a);
                bounds.extend(*b);
            }
            Prim::Poly { pts, .. } | Prim::Path {pts,..} => pts.iter().for_each(|q| bounds.extend(*q)),
            Prim::Image { corners, .. } | Prim::PartPicture { corners, .. } => corners.iter().for_each(|q| bounds.extend(*q)),
            Prim::Circle { c, r, .. } => {
                bounds.extend(p(c.x - r, c.y - r));
                bounds.extend(p(c.x + r, c.y + r));
            }
            Prim::Text { .. } | Prim::Field { .. } | Prim::PropertyBlock(_) => {}
        }
    }
    for q in pins {
        bounds.extend(q);
    }
    if bounds.min.x > bounds.max.x {
        bounds = R::from_points(p(-1.0, -1.0), p(1.0, 1.0));
    }
    bounds.expand(0.5)
}

/// Built-in symbols: the shipped symbol files ([`shipped`]), each key once in the first
/// standard that draws it, and the aliases of the national sets and of NFPA ([`alias`]).
pub fn library() -> &'static [SymbolDef] {
    &shipped::get().defs
}

/// A built-in symbol as a project without a list of standards draws it. User symbols of a
/// project and the drawings of its standards are found with
/// [`Project::symbol`](crate::model::Project::symbol).
pub fn builtin(key: &str) -> Option<&'static SymbolDef> {
    shipped::builtin(key)
}

/// A symbol definition: a built-in one or a user symbol of a project (shared with
/// the project's symbol table).
#[derive(Clone, Debug)]
pub enum SymbolRef {
    Builtin(&'static SymbolDef),
    User(Arc<SymbolDef>),
}

impl std::ops::Deref for SymbolRef {
    type Target = SymbolDef;

    fn deref(&self) -> &SymbolDef {
        match self {
            SymbolRef::Builtin(d) => d,
            SymbolRef::User(d) => d,
        }
    }
}

impl PortKind {
    pub const ALL: [PortKind; 10] = [Self::Supply, Self::Pressure, Self::Working, Self::Exhaust, Self::Return, Self::Pilot, Self::Suction, Self::Leakage, Self::Measuring, Self::Passage];

    pub fn title(self) -> &'static str {
        match self {
            PortKind::Supply => tr("supply"),
            PortKind::Pressure => tr("pressure"),
            PortKind::Working => tr("working"),
            PortKind::Exhaust => tr("exhaust"),
            PortKind::Return => tr("return"),
            PortKind::Pilot => tr("pilot"),
            PortKind::Suction => tr("suction"),
            PortKind::Leakage => tr("leakage"),
            PortKind::Measuring => tr("measuring"),
            PortKind::Passage => tr("in-line"),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            PortKind::Supply => "supply",
            PortKind::Pressure => "pressure",
            PortKind::Working => "working",
            PortKind::Exhaust => "exhaust",
            PortKind::Return => "return",
            PortKind::Pilot => "pilot",
            PortKind::Suction => "suction",
            PortKind::Leakage => "leakage",
            PortKind::Measuring => "measuring",
            PortKind::Passage => "in_line",
        }
    }
}
