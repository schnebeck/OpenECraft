//! Data of `crate::frame` that the project file holds (see `docs/architecture.md`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlotFrame {
    pub name: String,
    /// Authored drawing in paper millimetres, replacing the generated border and
    /// title block. Property blocks resolve against the page using this frame.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub artwork: Vec<crate::symbols::Prim>,
    /// Draw the frame, whether generated or authored.
    pub visible: bool,
    pub paper: Paper,
    pub landscape: bool,
    /// Width and height (as drawn) of custom paper in mm.
    pub custom: [f32; 2],
    /// Distance of the border from the paper edge (left and right only with
    /// `margin_y`).
    pub margin: f32,
    /// Distance of the border from the top and bottom paper edges; none: `margin`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin_y: Option<f32>,
    /// Width of the column and row strips.
    pub strip: f32,
    pub columns: usize,
    pub rows: usize,
    /// Path areas of the columns, `[left edge, width]` in paper mm, for a frame whose
    /// columns are not even (a freely drawn one); empty: `columns` even columns.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub column_areas: Vec<[f32; 2]>,
    /// Path areas of the rows, `[top edge, height]` in paper mm; empty: `rows` even rows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub row_areas: Vec<[f32; 2]>,
    pub column_labels: Labels,
    pub row_labels: Labels,
    /// Over which pages the column designations count on.
    #[serde(skip_serializing_if = "super::is_zero")]
    pub column_numbering: ColumnNumbering,
    /// Column / row strips (cross references) on schematic and overview pages.
    pub strips: bool,
    /// The row strip also right of the drawing area.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub right_strip: bool,
    /// The column strip also below the drawing area (above the title block).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bottom_strip: bool,
    /// Title block of the pages with this frame that do not choose one (e.g. a
    /// narrower one for A4 portrait); empty: the project default.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title_block: String,
    /// Height of the title block in mm on a 400 mm wide border (it shrinks with the
    /// forms on narrower frames); 0: the standard height (`frame::TITLE_H`).
    #[serde(skip_serializing_if = "super::is_zero")]
    pub title_height: f32,
    /// The rows are numbered rungs of a ladder diagram (NFPA 79), one ladder per column; none:
    /// the rows and columns carry their labels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ladder: Option<Ladder>,
}

/// How the rungs of a ladder frame are numbered: down the first column, then down the next
/// (with 30 rows on page 20: 2001 to 2030 on the left, 2031 to 2060 on the right).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ladder {
    /// The number of the first rung of a page: 0 or 1.
    pub first: u32,
    /// The rung numbers start with the page name (page 20: 2001): they name the page too.
    pub page_prefix: bool,
}

impl Default for Ladder {
    fn default() -> Self {
        Ladder { first: 1, page_prefix: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paper {
    A0,
    A1,
    A2,
    A3,
    A4,
    Letter,
    Legal,
    Tabloid,
    /// Width and height from [`PlotFrame::custom`].
    Custom,
}

/// How columns or rows are labelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Labels {
    /// 1, 2, 3 …
    Numbers,
    ZeroBasedNumbers,
    /// A, B, … Z, AA, AB …
    Letters,
}

/// Over which pages the column designations of a frame count on (path numbering).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnNumbering {
    /// Every page starts at its first column.
    #[default]
    Page,
    /// The columns continue over the pages of the project.
    Project,
    /// The columns continue over the pages with the same identifier of an aspect (and
    /// of the aspects above it); a new identifier starts again.
    Structure(super::structure::Aspect),
}
