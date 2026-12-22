//! Accessories at the cable ends: cable glands (EMC glands with shield contact),
//! connectors, strain reliefs, shield clamps, protective hoses, end sleeves and
//! markers. They go into the bill of materials; glands are checked against the
//! cable diameter and shielded field cables need a shield contact where the shield is
//! connected in an enclosure.

use super::Plan;
use crate::model::Project;
use crate::issue::{Issue, Severity};
use std::collections::BTreeMap;
pub use crate::model::field::{Accessory, AccessoryKind};

/// Accessories by part number with their quantity.
pub fn material(prj: &Project) -> Vec<(String, f32, Vec<String>)> {
    let mut m: BTreeMap<String, (f32, Vec<String>)> = BTreeMap::new();
    for a in prj.field.accessories.iter().filter(|a| !a.part.is_empty()) {
        let e = m.entry(a.part.clone()).or_default();
        e.0 += (a.count.max(1) * a.ends()) as f32;
        if !e.1.iter().any(|c| *c == *a.cable) {
            e.1.push(a.cable.to_string());
        }
    }
    m.into_iter().map(|(k, (q, u))| (k, q, u)).collect()
}

/// Clamping range of a part in mm (technical data "Clamping range min" / "max").
pub fn clamping_range(prj: &Project, part: &str) -> Option<(f32, f32)> {
    crate::panel::clamping_range(prj, part)
}

/// Accessories of unknown cables, glands that do not fit the cable, and shielded field
/// cables without a shield contact at an enclosure end where the shield is connected.
pub fn problems(prj: &Project, plan: &Plan) -> Vec<Issue> {
    let mut v = Vec::new();
    for a in &prj.field.accessories {
        let Some(c) = prj.cable(&a.cable) else {
            v.push(crate::issue!(Severity::Warning, None, "Accessory {} refers to the unknown cable {}", a.kind.title(), a.cable));
            continue;
        };
        if !a.kind.clamps() {
            continue;
        }
        let Some((min, max)) = clamping_range(prj, &a.part) else { continue };
        let d = crate::routing3d::cable_diameter(c);
        if d < min || d > max {
            v.push(crate::issue!(Severity::Error, None, "Cable {} ({} mm) does not fit the clamping range of {} ({}–{} mm)", c.tag, format!("{d:.1}"), a.part, format!("{min}"), format!("{max}")));
        }
    }
    for fc in plan.cables.iter().filter(|c| c.shielded && c.routed()) {
        let Some(c) = prj.cable(&fc.cable) else { continue };
        for k in 0..2 {
            if !fc.in_enclosure[k] || !c.shield_ends.connects(k) {
                continue;
            }
            let tag = &fc.ends[k];
            let contact = prj.field.accessories.iter().any(|a| a.cable == fc.cable && a.at_end(tag) && a.kind.contacts_shield());
            if !contact {
                v.push(crate::issue!(Severity::Warning, None, "Shielded cable {} has no EMC gland, shield clamp or connector at {}", fc.cable, tag));
            }
        }
    }
    v
}
