//! Settings of a property arrangement: how every placed property text is drawn
//! (`docs/architecture/properties.md`, "Property arrangements"). Every group is
//! left out of the project file while it has its default values, so files written
//! before the settings existed load and draw as they did.

use super::*;
use serde::{Deserialize, Serialize};

/// Font family of a placed property text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropFont {
    /// The font of the drawing.
    #[default]
    Default,
    /// Every letter as wide as the others.
    Mono,
}

/// Text settings of a placed property.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PropText {
    #[serde(skip_serializing_if = "is_zero")]
    pub font: PropFont,
    /// Width of the letters to their usual width (see [`WIDTH_FACTOR`]).
    #[serde(skip_serializing_if = "is_unit")]
    pub width_factor: f32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub underline: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub layer: String,
    /// The property is placed but not drawn.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

impl Default for PropText {
    fn default() -> Self {
        PropText { font: PropFont::Default, width_factor: 1.0, bold: false, italic: false, underline: false, color: None, layer: String::new(), hidden: false }
    }
}

impl PropText {
    /// The width factor of the letters, 1 when it is not one a text can have.
    pub fn factor(&self) -> f32 {
        Some(self.width_factor).filter(|f| WIDTH_FACTOR.contains(f)).unwrap_or(1.0)
    }
}

/// Vertical part of the alignment of a placed text at its position (the horizontal
/// part is [`PlacedProp::anchor`]): together the 12 positions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropVAlign {
    Top,
    /// The middle of the text block.
    #[default]
    Middle,
    /// The baseline of the first line.
    Baseline,
    Bottom,
}

/// Which languages of the project a placed text shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropLanguages {
    /// The project's source language.
    #[default]
    Source,
    /// The source language and every further language, one below the other.
    Stacked,
    /// The same, one beside the other.
    SideBySide,
    /// One language of the project (code).
    One(String),
    /// The value as stored, no translation and no property name.
    Neutral,
}

/// Line distance of a placed text in text heights.
pub const LINE_SPACING: f32 = 1.4;
/// Gap between docked texts in mm.
pub const DOCK_GAP: f32 = 0.5;

fn is_default_spacing(v: &f32) -> bool {
    *v == LINE_SPACING
}

fn is_default_gap(v: &f32) -> bool {
    *v == DOCK_GAP
}

/// Format settings of a placed property.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PropFormat {
    #[serde(skip_serializing_if = "is_zero")]
    pub valign: PropVAlign,
    /// Degrees, counter-clockwise.
    #[serde(skip_serializing_if = "is_zero")]
    pub angle: f32,
    /// Distance of the lines in text heights.
    #[serde(skip_serializing_if = "is_default_spacing")]
    pub line_spacing: f32,
    /// Gap between docked texts in mm.
    #[serde(skip_serializing_if = "is_default_gap")]
    pub dock_gap: f32,
    #[serde(skip_serializing_if = "is_zero")]
    pub languages: PropLanguages,
}

impl Default for PropFormat {
    fn default() -> Self {
        PropFormat { valign: PropVAlign::Middle, angle: 0.0, line_spacing: LINE_SPACING, dock_gap: DOCK_GAP, languages: PropLanguages::Source }
    }
}

/// Size of the text box of a placed property.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropBoxSize {
    /// The margin of the project (a quarter of the text height around the text).
    #[default]
    Project,
    /// Fitted to the text, without margin.
    Fitted,
}

/// Text box settings of a placed property.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PropBox {
    #[serde(skip_serializing_if = "is_zero")]
    pub size: PropBoxSize,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub frame: bool,
    /// Opaque background in the paper colour.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fill: bool,
    /// Line from the text box to the symbol.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub leader: bool,
}

/// Alignment box settings of a placed property.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PropFit {
    /// Fixed width in mm, 0 = as wide as the text.
    #[serde(skip_serializing_if = "is_zero")]
    pub width: f32,
    /// Fixed height in mm, 0 = as high as the text; lines below it are left out.
    #[serde(skip_serializing_if = "is_zero")]
    pub height: f32,
    /// Line breaks of the value are replaced by blanks.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub join_lines: bool,
    /// Words wider than the box stay whole instead of being divided with a hyphen.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_hyphen: bool,
    /// The text is made smaller until it fits the fixed width and height.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shrink: bool,
}

/// How dates and times of a placed property are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateFormat {
    /// `2026-12-01`
    #[default]
    Iso,
    /// `01.12.2026`
    Dmy,
    /// `12/01/2026`
    Mdy,
}

/// Value and unit settings of a placed property.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PropValueFormat {
    /// Symbol of the unit a quantity is shown in; empty = the property's unit.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// Decimal places of numbers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u8>,
    /// A number that is zero is not shown.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub blank_zero: bool,
    #[serde(skip_serializing_if = "is_zero")]
    pub date: DateFormat,
}

/// Side of a text another one is docked to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DockSide {
    #[default]
    Below,
    Above,
    Left,
    Right,
}

/// A placed text docked to another one of the same symbol.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dock {
    /// Property key of the text it is docked to.
    pub to: String,
    pub side: DockSide,
}

/// Point of the symbol a placed text's offset is measured from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropBase {
    /// The insertion point of the symbol.
    #[default]
    Insertion,
    /// The middle of the symbol.
    Centre,
    /// A connection point (index).
    Pin(usize),
}

/// Position settings of a placed property (the offset is [`PlacedProp::offset`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PropPosition {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dock: Option<Dock>,
    /// How many of the texts docked to this one (the first one, two or three) are
    /// centred on it.
    #[serde(skip_serializing_if = "is_zero")]
    pub centring: u8,
    #[serde(skip_serializing_if = "is_zero")]
    pub base: PropBase,
    /// X is the middle of the column of the page path the symbol stands in.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub x_from_column: bool,
    /// Y is the middle of the row of the page path.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub y_from_row: bool,
}

/// Which text of a symbol that is not a placed property an arrangement entry styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrangedKind {
    /// The connection point designations.
    PinLabels,
    /// The contact image of a coil (the cross reference image of its contacts).
    ContactImage,
}

impl ArrangedKind {
    pub const ALL: [ArrangedKind; 2] = [ArrangedKind::PinLabels, ArrangedKind::ContactImage];

    pub fn key(self) -> &'static str {
        match self {
            ArrangedKind::PinLabels => "pin_labels",
            ArrangedKind::ContactImage => "contact_image",
        }
    }

    pub fn from_key(key: &str) -> Option<ArrangedKind> {
        ArrangedKind::ALL.into_iter().find(|k| k.key() == key.trim())
    }
}

/// Arrangement entry of a text the symbol draws itself, the connection point
/// designations or the contact image: the text settings of a placed property, the
/// text height (0 = the usual one), the angle and the shift of the texts on the page.
/// A symbol without an entry draws these texts as before. The contact image is drawn
/// upright whatever the angle: its rows, glyphs and links stay together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArrangedText {
    #[serde(skip_serializing_if = "is_zero")]
    pub text: PropText,
    /// Text height in mm, 0 = the usual one.
    #[serde(skip_serializing_if = "is_zero")]
    pub size: f32,
    /// Degrees, counter-clockwise.
    #[serde(skip_serializing_if = "is_zero")]
    pub angle: f32,
    /// Shift of the texts in page millimetres.
    #[serde(skip_serializing_if = "is_zero")]
    pub offset: P,
}

/// Look of the tag block of a placed symbol (its tag, function text and cross references) set
/// by hand. What is zero or None the page chooses.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TagText {
    /// Bold, italic and the other settings of the letters.
    #[serde(skip_serializing_if = "is_zero")]
    pub text: PropText,
    /// Height of the tag line in mm, the other lines in proportion; 0 = the usual one.
    #[serde(skip_serializing_if = "is_zero")]
    pub size: f32,
    /// Degrees, counter-clockwise, about the point the lines are aligned at on the top edge of
    /// the block.
    #[serde(skip_serializing_if = "is_zero")]
    pub angle: f32,
    /// Alignment of the lines; None: by the side of the symbol the block is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<crate::symbols::Anchor>,
    /// Width of the block in mm, at which its lines wrap; 0 = as wide as the text.
    #[serde(skip_serializing_if = "is_zero")]
    pub width: f32,
}

impl TagText {
    /// The numbers are usable (a file may hold anything).
    pub fn is_valid(&self) -> bool {
        self.size.is_finite() && self.size >= 0.0 && self.angle.is_finite() && self.width.is_finite() && self.width >= 0.0
    }
}

/// What the user set at one placed object in place of what its definition gives: only the
/// settings that were changed, so that everything else keeps following the definition. A
/// setting that is there is user defined; resetting it takes it out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserDefined {
    /// The texts the graphics of the symbol write from its device, by the name of the field
    /// (`LABEL`, `TAG`, …; a second one of a kind: `LABEL#2`).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub texts: std::collections::BTreeMap<String, TextSettings>,
}

impl UserDefined {
    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }
}

/// The settings of a text that are user defined; None: as the definition gives it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextSettings {
    /// Anchor point relative to the object, in the orientation of its symbol.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<P>,
    /// Text height in mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<crate::symbols::Anchor>,
    /// Degrees, counter-clockwise on the page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
}

impl ArrangedText {
    /// The text height: the entry's, else `usual`.
    pub fn height(&self, usual: f32) -> f32 {
        if self.size > 0.0 { self.size } else { usual }
    }
}
