//! What the circuit moves, and what tells it where that is: a cylinder extends while
//! its valve is on, a conveyor carries a part while its motor runs, a tank fills while
//! its pump works. Position switches are actuated on a part of the way.
//!
//! The motions of a circuit are those the project stores
//! (`model::simulation::Motion`) and one for every cylinder whose valve has a coil in
//! the circuit (`Project::fluid`: the coils linked to the valve, the position switches
//! linked to the cylinder) or that a source of pressure reaches: the pressures of its
//! plan move that one (`super::pressure`).

use super::Circuit;
use crate::electrofluid;
use crate::issue::{Issue, Severity};
use crate::model::simulation as model;
use crate::model::Project;
use crate::netlist::Netlist;
use openecraft_i18n::tr_fmt;
use std::collections::HashSet;

/// Seconds a cylinder takes for its stroke.
pub const STROKE: f64 = 1.0;
/// The part of the way at its ends the position switches of a cylinder are actuated
/// on.
pub const END: f64 = 0.05;
/// A position switch lets go this part of the way behind the place it was actuated at.
pub const HYSTERESIS: f64 = 0.01;
const EPS: f64 = 1e-9;

/// A position switch: actuated while the position is between `from` and `to` (0 to 1).
#[derive(Clone, Debug, PartialEq)]
pub struct Cam {
    pub device: usize,
    pub from: f64,
    pub to: f64,
}

impl Cam {
    /// The switch is actuated at a position; `on`: it is so far.
    pub fn actuated(&self, position: f64, on: bool) -> bool {
        if on {
            position > self.from - HYSTERESIS + EPS && position < self.to + HYSTERESIS - EPS
        } else {
            position >= self.from - EPS && position <= self.to + EPS
        }
    }

    /// The positions at which the switch changes.
    fn edges(&self, on: bool) -> [f64; 2] {
        if on { [self.from - HYSTERESIS, self.to + HYSTERESIS] } else { [self.from, self.to] }
    }
}

/// A motion of the circuit.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub name: String,
    /// Devices that move it forward while they are on or work; a motor that turns in
    /// reverse moves it back.
    pub forward: Vec<usize>,
    pub back: Vec<usize>,
    /// It goes back by itself while nothing moves it forward.
    pub returns: bool,
    /// Seconds for the whole way.
    pub time: f64,
    pub cams: Vec<Cam>,
    /// Made for a cylinder of the project, not stored.
    pub derived: bool,
}

impl Motion {
    /// Seconds until a position switch changes or the end of the way is reached,
    /// moving in `direction` (1 forward, -1 back); `on` says which of its switches
    /// (by their place in `cams`) it actuates so far.
    pub fn next(&self, position: f64, direction: i8, on: impl Fn(usize) -> bool) -> Option<f64> {
        if direction == 0 {
            return None;
        }
        let edges = self.cams.iter().enumerate().flat_map(|(i, c)| c.edges(on(i))).chain([0.0, 1.0]).filter(|e| (0.0..=1.0).contains(e));
        let ahead = edges.map(|e| (e - position) * f64::from(direction)).filter(|d| *d > EPS).min_by(f64::total_cmp)?;
        Some(ahead * self.time)
    }

    /// The position after `seconds` moving in `direction`.
    pub fn moved(&self, position: f64, direction: i8, seconds: f64) -> f64 {
        (position + f64::from(direction) * seconds / self.time.max(1e-6)).clamp(0.0, 1.0)
    }
}

/// The switches of a motion as a text: `-BG1 95-100, -BG2 0-5` (tag and the part of
/// the way in percent).
pub fn switches_text(switches: &[model::Cam]) -> String {
    let n = super::scenario::rounded;
    switches.iter().map(|c| format!("{} {}-{}", c.device, n(c.from), n(c.to))).collect::<Vec<_>>().join(", ")
}

/// Reads the switches of a motion from a text.
pub fn parse_switches(text: &str) -> Result<Vec<model::Cam>, String> {
    let cam = |part: &str| -> Option<model::Cam> {
        let words: Vec<&str> = part.split_whitespace().collect();
        let [device, range] = words[..] else { return None };
        let (from, to) = range.split_once('-')?;
        let number = |t: &str| t.trim_end_matches('%').parse::<f64>().ok().filter(|v| (0.0..=100.0).contains(v));
        let (from, to) = (number(from)?, number(to)?);
        (from <= to).then(|| model::Cam { device: device.into(), from, to })
    };
    text.split([',', ';', '\n']).map(str::trim).filter(|p| !p.is_empty()).map(|p| cam(p).ok_or_else(|| tr_fmt!("Cannot read the position switch: {}", p))).collect()
}

/// The tags of a text: separated by spaces, commas or semicolons.
pub fn tags(text: &str) -> Vec<String> {
    text.split([' ', ',', ';', '\n', '\t']).filter(|t| !t.is_empty()).map(str::to_string).collect()
}

/// The motions of the circuit of a project: the stored ones, then the cylinders.
pub fn build(prj: &Project, nl: &Netlist, c: &Circuit) -> Vec<Motion> {
    let devices = |tags: &[crate::model::device_ref::DeviceText]| tags.iter().filter_map(|t| c.find_device(t)).collect::<Vec<usize>>();
    let mut motions: Vec<Motion> = prj
        .simulation
        .motions
        .iter()
        .filter(|m| !m.name.is_empty())
        .map(|m| Motion {
            name: m.name.clone(),
            forward: devices(&m.forward),
            back: devices(&m.back),
            returns: m.returns,
            time: if m.time > 0.0 { m.time } else { STROKE },
            cams: m.switches.iter().filter_map(|s| Some(Cam { device: c.find_device(&s.device)?, from: s.from / 100.0, to: s.to / 100.0 })).collect(),
            derived: false,
        })
        .collect();
    let stored: HashSet<String> = motions.iter().map(|m| m.name.clone()).collect();
    for (tag, valves) in cylinders(prj, nl) {
        if stored.contains(&tag) {
            continue;
        }
        let coils: Vec<usize> = valves.iter().flat_map(|v| electrofluid::linked(prj, v)).filter_map(|t| c.find_device(t)).collect();
        let driven = c.fluid.cylinder(&tag).is_some_and(|k| c.fluid.cylinders[k].driven);
        if coils.is_empty() && !driven {
            continue;
        }
        let switches = devices(electrofluid::linked(prj, &tag));
        let ends = [(1.0 - END, 1.0), (0.0, END)];
        motions.push(Motion {
            name: tag,
            forward: coils.first().copied().into_iter().collect(),
            back: coils.get(1).copied().into_iter().collect(),
            // A valve with one coil has a spring.
            returns: coils.len() == 1,
            time: STROKE,
            cams: switches.into_iter().zip(ends).map(|(device, (from, to))| Cam { device, from, to }).collect(),
            derived: true,
        });
    }
    motions
}

/// The cylinders of the project with the valves their ports lead to, through
/// throttles and other fittings with two ports.
fn cylinders(prj: &Project, nl: &Netlist) -> Vec<(String, Vec<String>)> {
    // Per fluid net: the symbols at it.
    let at_net = |net: usize| nl.nets[net].pins.iter().filter_map(|pin| prj.pages.get(pin.page)?.symbols.get(pin.sym));
    let nets_of = |id: u64, pins: usize| (0..pins).filter_map(move |pin| nl.pin_net.get(&(id, pin)).copied()).filter(|&n| nl.nets[n].fluid);
    let mut found = Vec::new();
    for s in prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| !s.tag.is_empty()) {
        let Some(def) = prj.symbol(&s.sym) else { continue };
        if !matches!(def.key, "fl_cylinder" | "fl_cylinder_sa") || found.iter().any(|(tag, _)| *tag == s.tag) {
            continue;
        }
        let mut nets: Vec<usize> = nets_of(s.id, def.pins.len()).collect();
        let (mut seen, mut valves) = (nets.clone(), Vec::new());
        while let Some(net) = nets.pop() {
            for other in at_net(net).filter(|o| o.id != s.id) {
                let Some(d) = prj.symbol(&other.sym) else { continue };
                if electrofluid::is_valve(&d) {
                    if !other.tag.is_empty() && !valves.contains(&other.tag) {
                        valves.push(other.tag.clone());
                    }
                } else if d.pins.len() == 2 && !matches!(d.key, "fl_cylinder" | "fl_cylinder_sa") {
                    for n in nets_of(other.id, 2) {
                        if !seen.contains(&n) {
                            seen.push(n);
                            nets.push(n);
                        }
                    }
                }
            }
        }
        valves.sort();
        found.push((s.tag.clone(), valves));
    }
    found
}

/// A motion of the circuit as the project stores it: the stored one, or the one
/// made for a cylinder with the tags of its devices.
pub fn stored(prj: &Project, c: &Circuit, motion: &Motion) -> model::Motion {
    if let Some(m) = prj.simulation.motion(&motion.name).filter(|_| !motion.derived) {
        return m.clone();
    }
    let tag = |d: &usize| crate::model::device_ref::DeviceText::from(c.devices[*d].tag.as_str());
    model::Motion {
        name: motion.name.clone(),
        forward: motion.forward.iter().map(tag).collect(),
        back: motion.back.iter().map(tag).collect(),
        returns: motion.returns,
        time: motion.time,
        switches: motion.cams.iter().map(|cam| model::Cam { device: tag(&cam.device), from: cam.from * 100.0, to: cam.to * 100.0 }).collect(),
    }
}

/// What is wrong with the stored motions: devices the circuit does not have.
pub fn issues(prj: &Project, c: &Circuit) -> Vec<Issue> {
    let mut out = Vec::new();
    for m in &prj.simulation.motions {
        let tags = m.forward.iter().chain(&m.back).chain(m.switches.iter().map(|s| &s.device));
        for tag in tags.filter(|t| c.find_device(t).is_none()) {
            out.push(crate::issue!(Severity::Warning, None, "Motion {} of the simulation: no device {} in the circuit", m.name, tag));
        }
        if m.forward.is_empty() && m.back.is_empty() {
            out.push(crate::issue!(Severity::Warning, None, "Motion {} of the simulation: nothing moves it", m.name));
        }
    }
    out
}

#[cfg(test)]
mod tests;
