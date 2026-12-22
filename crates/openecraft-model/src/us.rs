//! The US conventions of a project (inch units, NFPA symbols, ladder rungs), off by default:
//! every project measures in millimetres and draws after IEC until it is created with them
//! (the dialogs of a new project) or its property [`UNITS`] says `in`.

use crate::model::Project;
use crate::properties::{self, Object};

/// The units lengths are shown in: `mm` (none) or `in`.
pub const UNITS: &str = "project.units";
/// Millimetres in an inch.
pub const INCH: f32 = 25.4;

/// The project shows lengths in inches.
pub fn inches(prj: &Project) -> bool {
    properties::get(prj, &Object::Project, UNITS) == "in"
}

/// The real length per millimetre on the page, the unit and the decimals of a new dimension on
/// a page of drawing scale `scale`: in inches with two places, else in millimetres as they are.
pub fn dimension_units(prj: &Project, scale: f32) -> (f32, &'static str, u8) {
    if inches(prj) {
        (scale / INCH, "in", 2)
    } else {
        (scale, "", 0)
    }
}

/// Takes up the US conventions: lengths in inches, the NFPA symbols in front of the others and
/// the ladder frame of 11 x 17 in for the pages that choose none ([`crate::frame::LADDER`]).
pub fn adopt(prj: &mut Project) -> Result<(), String> {
    properties::set(prj, &Object::Project, UNITS, "in")?;
    properties::set(prj, &Object::Project, "project.standard", "NFPA")?;
    if !prj.standards.order.iter().any(|s| s == "nfpa") {
        prj.standards.order.insert(0, "nfpa".into());
    }
    prj.forms.default_frame = crate::frame::LADDER.into();
    Ok(())
}

#[cfg(test)]
mod tests;
