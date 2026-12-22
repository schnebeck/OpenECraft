//! Data of `crate::manufacturing` that the project file holds (see `docs/architecture.md`).

use super::panel::Face;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use crate::geom::P;
use openecraft_i18n::tr;

/// Manufacturing data of the panel layout ([`crate::panel::Layout::manufacturing`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manufacturing {
    /// Machines of the project; they replace built-in machines of the same id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub machines: Vec<Machine>,
    /// Machine for the sheet metal faces (plate, door, walls).
    pub sheet_machine: String,
    /// Machine for faces that are not made on the sheet machine, by face key.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub face_machines: BTreeMap<String, String>,
    /// Machine for copper bars.
    pub bar_machine: String,
    pub strategy: Strategy,
    /// Bent and drilled copper bars.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bars: Vec<CopperBar>,
    pub bar_rules: BarRules,
    /// Jobs handed off to production.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub jobs: Vec<Job>,
    /// Feedback of the production, oldest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub feedback: Vec<Feedback>,
}

/// A manufacturing job handed off to production.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Job {
    /// `CAB1-1`, `CAB1-2`, …
    pub id: String,
    pub enclosure: String,
    pub date: String,
    /// Project revision at the hand-off.
    pub revision: String,
    pub programs: Vec<ProgramRef>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProgramRef {
    pub name: String,
    pub machine: String,
    /// Face key, `bars` for the copper bars.
    pub face: String,
    pub operations: usize,
    pub time: f32,
    /// Time factor of the machine in the estimate.
    pub factor: f32,
    pub checksum: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CopperBar {
    pub id: u64,
    /// Enclosure the bar is mounted in (name).
    pub enclosure: String,
    pub name: String,
    pub width: f32,
    pub thickness: f32,
    /// Number of equal bars (e.g. one per phase).
    pub count: u32,
    /// Outer lengths of the straight segments (up to the virtual sharps), mm.
    pub segments: Vec<f32>,
    /// One bend between two segments.
    pub bends: Vec<Bend>,
    pub holes: Vec<BarHole>,
    /// Diameter of a hole at both ends (0: none).
    pub end_holes: f32,
    /// Where the bar is in its enclosure; none: not placed (only made).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<BarPlace>,
}

/// The place of a copper bar in its enclosure, in the coordinates of a face (face x,
/// face y, distance into the enclosure), mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarPlace {
    pub face: Face,
    /// Centre of the start of the bar (middle of its width and thickness).
    pub at: [f32; 3],
    /// Direction of the first segment.
    pub along: [f32; 3],
    /// Direction across the width at the start, towards the edge that positive
    /// [`BarHole::across`] and edgewise bends turn to; flat-wise bends of a positive angle
    /// turn towards across × along (into the enclosure for
    /// `crate::panel::copper::default_across`).
    pub across: [f32; 3],
    /// Offset of each further bar of the count from the one before.
    pub pitch: [f32; 3],
    /// What the start of the bar is joined to: a device tag or the name of another bar
    /// of the enclosure; empty: nothing.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub start_joint: super::device_ref::DeviceText,
    /// What the end of the bar is joined to.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub end_joint: super::device_ref::DeviceText,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarHole {
    /// Straight segment of the bar (from 0).
    pub segment: usize,
    /// Distance from the start of the segment (outer dimension), mm.
    pub at: f32,
    pub diameter: f32,
    /// Distance of the centre from the middle of the bar across its width, mm: positive
    /// towards the upper edge of the flat bar drawn from its start to the right.
    #[serde(skip_serializing_if = "super::is_zero")]
    pub across: f32,
    /// Length of a slot along the bar (end to end; its width is the diameter), mm; 0 for
    /// a round hole.
    #[serde(skip_serializing_if = "super::is_zero")]
    pub slot: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bend {
    /// Bend angle in degrees (deviation from straight); negative bends the other way.
    pub angle: f32,
    /// Bent about the bar's thickness (on edge) instead of flat.
    pub edgewise: bool,
    /// Inner radius in mm, 0: from the rules.
    pub radius: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Strategy {
    pub cutouts: Method,
    /// Threads are cut on the machine; otherwise they are only drilled.
    pub tap: bool,
    /// Round holes larger than this are milled although a drill exists, mm.
    pub drill_max: f32,
    /// Largest difference between a hole and its drill or punch, mm.
    pub tolerance: f32,
    /// Overlap of neighbouring nibbling hits (0 … 0.9 of the tool size).
    pub nibble_overlap: f32,
    /// Improves the path between the hits of a tool (2-opt) after the nearest neighbour.
    pub optimize: bool,
}

/// How openings without a matching single tool are made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// A punch of the opening's size if there is one, else the contour (milled on
    /// machining centres, nibbled on punching machines).
    #[default]
    Auto,
    /// Always the contour, also when a punch of the size exists.
    Contour,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feedback {
    pub job: String,
    /// Program file; empty for the whole job.
    pub program: String,
    /// Operation (sequence number); 0 for the whole program.
    pub seq: usize,
    /// Device tag or item the feedback is about.
    pub item: String,
    pub status: Status,
    /// Measured deviation of the position, mm.
    pub dx: f32,
    pub dy: f32,
    /// Actual machine time, s (0: unknown).
    pub time: f32,
    pub message: String,
    pub date: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Done,
    Started,
    Failed,
    /// Made, but has to be reworked.
    Rework,
    Skipped,
}

/// A program of a job.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// File name.
    pub name: String,
    pub machine: String,
    /// The face; None for the copper bars.
    pub face: Option<Face>,
    /// The leaf of a door of several leaves.
    pub leaf: Option<usize>,
    /// Key of the sheet: the face's, `door_left`, `bars`, ….
    pub sheet: String,
    pub operations: usize,
    /// Estimated machine time, s.
    pub time: f32,
    /// Time factor of the machine in the estimate.
    pub factor: f32,
    pub problems: Vec<String>,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Operation {
    /// Sequence number in the program, from 1.
    pub seq: usize,
    pub item: u64,
    /// Tool number, None for studs and manual work.
    pub tool: Option<u32>,
    /// Face coordinates (origin top left, y down).
    pub pos: P,
    pub kind: OpKind,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tool {
    /// Tool number (pocket / station).
    pub number: u32,
    pub kind: ToolKind,
    /// Diameter, width of rectangular punches, nominal diameter of taps.
    pub diameter: f32,
    /// Height of rectangular punches.
    pub height: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    #[default]
    Drill,
    Tap,
    /// End mill: round contours and rectangular cutouts.
    Mill,
    PunchRound,
    /// Rectangular or square punch (width × height).
    PunchRect,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OpKind {
    Drill { diameter: f32 },
    Tap { thread: String },
    /// One hit of a punch (round or rectangular; `turned`: by 90°).
    Punch { turned: bool },
    /// Hits along the contour of an opening, in order.
    Nibble { hits: Vec<P> },
    /// Circular milling of a round opening (centre at the operation's position).
    MillCircle { diameter: f32 },
    /// Contour milling of a rectangular opening.
    MillRect { w: f32, h: f32 },
    /// Weld stud: set by the stud welder, not on the machine.
    Stud { thread: String },
    /// The machine cannot make it.
    Manual { what: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarRules {
    /// Position of the neutral fibre (0 … 1 of the thickness); 0: DIN 6935.
    pub k_factor: f32,
    /// Inner radius of bends without one, as a multiple of the thickness.
    pub radius: f32,
    /// Smallest inner radius, multiple of the thickness.
    pub min_radius: f32,
    /// Shortest straight length next to a bend, mm.
    pub min_flange: f32,
    /// Springback of copper, percent of the angle.
    pub springback: f32,
    /// Stock length of the bars, mm.
    pub stock_length: f32,
    /// Saw cut, mm.
    pub kerf: f32,
    /// Centre of the end holes from the bar end, multiple of the width (0.5 … 2).
    pub end_distance: f32,
    /// Smallest web from a hole to the edges of the bar and between two holes, multiple
    /// of the thickness (at least 1 mm).
    pub min_web: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Machine {
    /// Unique, snake_case.
    pub id: String,
    pub name: String,
    pub kind: MachineKind,
    pub dialect: Dialect,
    /// Working area (x × y) in mm; the length of bars on busbar machines.
    pub area: (f32, f32),
    /// Thickest sheet or bar in mm.
    pub max_thickness: f32,
    pub tools: Vec<Tool>,
    /// Rapid traverse, mm/min.
    pub rapid: f32,
    /// Milling feed, mm/min.
    pub feed: f32,
    /// Time of one drilling, tapping, punching or bending operation, s.
    pub hit_time: f32,
    /// Time of a tool change, s.
    pub tool_change: f32,
    /// Correction of the time estimate, calibrated from the production feedback.
    pub time_factor: f32,
}

/// Program format of the machine's controller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dialect {
    /// ISO G-code (DIN 66025) with drilling and tapping cycles.
    #[default]
    Iso,
    /// Heidenhain conversational (Klartext) with cycles 200 and 207.
    Heidenhain,
    /// ISO punching code: one hit per block.
    Punch,
    /// Neutral operation list (CSV), also for busbar machines.
    Csv,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MachineKind {
    /// Drilling and milling centre for sheets.
    #[default]
    Machining,
    /// Punching machine (turret or single punch) for sheets.
    Punching,
    /// Cutting, punching and bending of copper bars.
    Busbar,
}

impl Default for BarPlace {
    fn default() -> Self {
        BarPlace { face: Face::Plate, at: [0.0; 3], along: [1.0, 0.0, 0.0], across: [0.0, -1.0, 0.0], pitch: [0.0; 3], start_joint: Default::default(), end_joint: Default::default() }
    }
}

impl Default for BarRules {
    fn default() -> Self {
        BarRules { k_factor: 0.0, radius: 1.0, min_radius: 1.0, min_flange: 25.0, springback: 2.0, stock_length: 4000.0, kerf: 3.0, end_distance: 1.0, min_web: 0.5 }
    }
}

impl Default for Machine {
    fn default() -> Self {
        Machine {
            id: String::new(),
            name: String::new(),
            kind: MachineKind::Machining,
            dialect: Dialect::Iso,
            area: (2000.0, 1500.0),
            max_thickness: 4.0,
            tools: Vec::new(),
            rapid: 20000.0,
            feed: 600.0,
            hit_time: 2.0,
            tool_change: 8.0,
            time_factor: 1.0,
        }
    }
}

impl Default for Manufacturing {
    fn default() -> Self {
        Manufacturing {
            machines: Vec::new(),
            sheet_machine: DEFAULT_SHEET.into(),
            face_machines: BTreeMap::new(),
            bar_machine: DEFAULT_BAR.into(),
            strategy: Strategy::default(),
            bars: Vec::new(),
            bar_rules: BarRules::default(),
            jobs: Vec::new(),
            feedback: Vec::new(),
        }
    }
}

impl Default for Strategy {
    fn default() -> Self {
        Strategy { cutouts: Method::Auto, tap: true, drill_max: 13.0, tolerance: 0.1, nibble_overlap: 0.2, optimize: true }
    }
}

impl Manufacturing {
    pub fn is_default(&self) -> bool {
        *self == Manufacturing::default()
    }

    /// Id of the machine a face is made on.
    pub fn machine_of(&self, face: Face) -> &str {
        self.face_machines.get(face.key()).unwrap_or(&self.sheet_machine)
    }
}

/// The machines a new project makes its sheets and bars on.
pub const DEFAULT_SHEET: &str = "drill_mill_iso";
pub const DEFAULT_BAR: &str = "busbar_cnc";

impl Feedback {
    pub fn deviation(&self) -> f32 {
        (self.dx * self.dx + self.dy * self.dy).sqrt()
    }
}

impl Status {
    pub const ALL: [Status; 5] = [Status::Done, Status::Started, Status::Failed, Status::Rework, Status::Skipped];

    pub fn key(self) -> &'static str {
        match self {
            Status::Done => "done",
            Status::Started => "started",
            Status::Failed => "failed",
            Status::Rework => "rework",
            Status::Skipped => "skipped",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Status::Done => tr("Done"),
            Status::Started => tr("Started"),
            Status::Failed => tr("Failed"),
            Status::Rework => tr("Rework"),
            Status::Skipped => tr("Skipped"),
        }
    }

    /// Status from the words of machines and MES systems.
    pub fn parse(s: &str) -> Option<Status> {
        match s.trim().to_lowercase().as_str() {
            "done" | "ok" | "finished" | "completed" | "complete" | "fertig" | "1" => Some(Status::Done),
            "started" | "running" | "in_progress" | "active" => Some(Status::Started),
            "failed" | "error" | "nok" | "nio" | "fehler" | "0" => Some(Status::Failed),
            "rework" | "repair" | "nacharbeit" => Some(Status::Rework),
            "skipped" | "skip" | "cancelled" | "canceled" => Some(Status::Skipped),
            _ => None,
        }
    }
}

impl Machine {
    /// The tool of a kind whose size is closest to `size` within `tolerance`.
    pub fn tool(&self, kind: ToolKind, size: f32, tolerance: f32) -> Option<&Tool> {
        self.tools
            .iter()
            .filter(|t| t.kind == kind && (t.diameter - size).abs() <= tolerance + 1e-4)
            .min_by(|a, b| (a.diameter - size).abs().total_cmp(&(b.diameter - size).abs()))
    }

    /// The largest tool of a kind not larger than `max`.
    pub fn largest(&self, kind: ToolKind, max: f32) -> Option<&Tool> {
        self.tools.iter().filter(|t| t.kind == kind && t.diameter <= max + 1e-4 && (kind != ToolKind::PunchRect || t.height <= max + 1e-4)).max_by(|a, b| a.diameter.total_cmp(&b.diameter))
    }

    pub fn tool_by_number(&self, number: u32) -> Option<&Tool> {
        self.tools.iter().find(|t| t.number == number)
    }
}

impl Tool {
    /// A rectangular punch fits a w × h opening (either way round).
    pub fn fits_rect(&self, w: f32, h: f32) -> bool {
        let close = |a: f32, b: f32| (a - b).abs() < 0.05;
        self.kind == ToolKind::PunchRect && ((close(self.diameter, w) && close(self.height, h)) || (close(self.diameter, h) && close(self.height, w)))
    }
}

impl ToolKind {
    pub fn title(self) -> &'static str {
        match self {
            ToolKind::Drill => tr("Drill"),
            ToolKind::Tap => tr("Tap"),
            ToolKind::Mill => tr("End mill"),
            ToolKind::PunchRound => tr("Round punch"),
            ToolKind::PunchRect => tr("Rectangular punch"),
        }
    }

    /// Letter of the tool lists (`D4.2`, `M5`, `F10`, `R22.5`, `Q92x92`).
    pub fn letter(self) -> char {
        match self {
            ToolKind::Drill => 'D',
            ToolKind::Tap => 'M',
            ToolKind::Mill => 'F',
            ToolKind::PunchRound => 'R',
            ToolKind::PunchRect => 'Q',
        }
    }
}

impl Dialect {
    pub const ALL: [Dialect; 4] = [Dialect::Iso, Dialect::Heidenhain, Dialect::Punch, Dialect::Csv];

    pub fn key(self) -> &'static str {
        match self {
            Dialect::Iso => "iso",
            Dialect::Heidenhain => "heidenhain",
            Dialect::Punch => "punch",
            Dialect::Csv => "csv",
        }
    }

    pub fn from_key(s: &str) -> Option<Dialect> {
        Dialect::ALL.into_iter().find(|d| d.key() == s.trim())
    }

    /// File extension of the programs.
    pub fn extension(self) -> &'static str {
        match self {
            Dialect::Iso => "nc",
            Dialect::Heidenhain => "h",
            Dialect::Punch => "pun",
            Dialect::Csv => "csv",
        }
    }
}

impl MachineKind {
    pub const ALL: [MachineKind; 3] = [MachineKind::Machining, MachineKind::Punching, MachineKind::Busbar];

    pub fn title(self) -> &'static str {
        match self {
            MachineKind::Machining => tr("Drilling and milling centre"),
            MachineKind::Punching => tr("Punching machine"),
            MachineKind::Busbar => tr("Busbar machine"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            MachineKind::Machining => "machining",
            MachineKind::Punching => "punching",
            MachineKind::Busbar => "busbar",
        }
    }

    pub fn from_key(s: &str) -> Option<MachineKind> {
        MachineKind::ALL.into_iter().find(|k| k.key() == s.trim())
    }
}

impl OpKind {
    /// Machine readable name (CSV lists, feedback).
    pub fn key(&self) -> &'static str {
        match self {
            OpKind::Drill { .. } => "drill",
            OpKind::Tap { .. } => "tap",
            OpKind::Punch { .. } => "punch",
            OpKind::Nibble { .. } => "nibble",
            OpKind::MillCircle { .. } => "mill_circle",
            OpKind::MillRect { .. } => "mill_rect",
            OpKind::Stud { .. } => "stud",
            OpKind::Manual { .. } => "manual",
        }
    }

    /// Hits of drills, taps and punches (time estimate).
    pub fn hits(&self) -> usize {
        match self {
            OpKind::Drill { .. } | OpKind::Tap { .. } | OpKind::Punch { .. } => 1,
            OpKind::Nibble { hits } => hits.len(),
            _ => 0,
        }
    }
}

impl Method {
    pub fn key(self) -> &'static str {
        match self {
            Method::Auto => "auto",
            Method::Contour => "contour",
        }
    }

    pub fn from_key(s: &str) -> Option<Method> {
        [Method::Auto, Method::Contour].into_iter().find(|m| m.key() == s.trim())
    }
}
