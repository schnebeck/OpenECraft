//! Buildings pane, in tabs: the plot with its boundary and reference point, freestanding
//! PV arrays and the links between buildings; a building with its levels, the rooms on
//! them, shafts and stairs; its roofs (with roof windows and PV arrays); its earthing
//! and lightning protection; the floor plans on paper under its levels; the electrical
//! installation of a level. Each tab shows the site plan of all of them ([`openecraft_core::panel::plot`], [`openecraft_core::panel::buildings`],
//! [`openecraft_core::panel::stairs`], [`openecraft_core::panel::roofs`],
//! [`openecraft_core::panel::solar`]).
//!
//! Drawing writes nothing: what is typed or dragged is an edit that stays open until the
//! gesture ends ([`open_site`]), and every click is a [`Step`] run after drawing as one
//! undo step ([`buildings_step`]).

use openecraft_core::panel::solar::PvMountingExt;
use openecraft_core::panel::EnclosureExt;
use super::{edit_copy, plugins_ui};
use crate::panel_ui::SiteTool;
use crate::session::Session;
use egui::RichText;
use openecraft_api::Plugins;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::installation as inst;
use openecraft_core::model::{PageKind, Project};
use openecraft_core::parts::vec3;
use openecraft_core::panel::solar::strings;
use openecraft_core::panel::{self, buildings as bld, earthing, floorplan, lightning, plot, roofs, solar, stairs, ElectrodeKind, FloorPlan, GeoReference, Layout, LinkKind, Opening, PvMounting, RoofShape, StairKind, Turn};
use openecraft_core::wallscan::Scan;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_ui::icons::{self, Icon};
use openecraft_ui::ui_kit;
use serde_json::json;
use std::collections::HashMap;
use std::fmt::Debug;

/// The tabs of the Buildings pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Site,
    Building,
    Roofs,
    Earthing,
    FloorPlan,
    Installation,
}

impl Tab {
    pub const ALL: [Tab; 6] = [Tab::Site, Tab::Building, Tab::Roofs, Tab::Earthing, Tab::FloorPlan, Tab::Installation];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Site => tr("Site"),
            Tab::Building => tr("Building"),
            Tab::Roofs => tr("Roofs"),
            Tab::Earthing => tr("Earthing"),
            Tab::FloorPlan => tr("Floor plan on paper"),
            Tab::Installation => tr("Electrical installation"),
        }
    }

    /// What the tab is about, as its tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            Tab::Site => tr("The plot with its boundary and reference point, freestanding PV arrays and the links between buildings"),
            Tab::Building => tr("The building with its levels, shafts and stairs"),
            Tab::Roofs => tr("The roofs of the building with their windows and PV arrays"),
            Tab::Earthing => tr("Earthing and lightning protection"),
            Tab::FloorPlan => tr("A scan or drawing under a level, its scale and the rooms found in it"),
            Tab::Installation => tr("Socket outlets, switches, lights and heating elements of a level and their circuits"),
        }
    }
}

#[derive(Default)]
pub struct BuildingsUi {
    pub open: bool,
    /// The tab shown.
    pub tab: Tab,
    /// Index of the building shown.
    pub sel: usize,
    /// Level shown in the site plan (id), 0 for all levels.
    pub level: u64,
    /// The building entries of a new link.
    pub link: (u64, u64),
    pub kind: LinkKind,
    pub status: String,
    /// Kind of a new stair and shape of a new roof.
    pub stair_kind: StairKind,
    pub roof_shape: RoofShape,
    /// The floor plans on paper under the levels.
    pub floor: super::floor_plan_ui::FloorPlanUi,
    /// The installation of the level shown.
    pub inst: super::installation_ui::InstallationUi,
}

/// An entry of a list of the layout that was clicked: its row, and its id for when the
/// rows moved since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    pub row: usize,
    pub id: u64,
}

impl At {
    pub fn new(row: usize, id: u64) -> At {
        At { row, id }
    }

    /// Its row in `list`: the row clicked while it holds the entry of the id, otherwise
    /// the first entry of the id.
    pub fn find<T>(self, list: &[T], id: impl Fn(&T) -> u64) -> Option<usize> {
        list.get(self.row).is_some_and(|x| id(x) == self.id).then_some(self.row).or_else(|| list.iter().position(|x| id(x) == self.id))
    }
}

/// A roof: its building and itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoofAt {
    pub building: At,
    pub roof: At,
}

/// A PV array: its roof (`None`: freestanding on the plot) and itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArrayAt {
    pub roof: Option<RoofAt>,
    pub array: At,
}

impl ArrayAt {
    /// The array at `at` in `layout`.
    pub fn of(layout: &Layout, at: solar::ArrayRef) -> Option<ArrayAt> {
        let a = solar::array(layout, at)?;
        let roof = at.roof.map(|(bi, k)| {
            let b = &layout.buildings[bi];
            RoofAt { building: At::new(bi, b.id), roof: At::new(k, b.roofs[k].id) }
        });
        Some(ArrayAt { roof, array: At::new(at.index, a.id) })
    }
}

fn building_of(layout: &Layout, at: At) -> Result<usize, String> {
    at.find(&layout.buildings, |b| b.id).ok_or_else(|| tr("No such building").to_string())
}

fn roof_of(layout: &Layout, at: RoofAt) -> Result<(usize, usize), String> {
    let bi = building_of(layout, at.building)?;
    let k = at.roof.find(&layout.buildings[bi].roofs, |r| r.id).ok_or_else(|| tr("No such roof").to_string())?;
    Ok((bi, k))
}

fn array_of(layout: &Layout, at: ArrayAt) -> Result<solar::ArrayRef, String> {
    let roof = at.roof.map(|r| roof_of(layout, r)).transpose()?;
    let index = solar::arrays_at(layout, roof).and_then(|list| at.array.find(list, |a| a.id)).ok_or_else(|| tr("No such PV array").to_string())?;
    Ok(solar::ArrayRef { roof, index })
}

/// Removes the entry `at` from `list` when it is still there.
fn remove_at<T>(list: &mut Vec<T>, at: At, id: impl Fn(&T) -> u64) {
    if let Some(k) = at.find(list, id) {
        list.remove(k);
    }
}

/// Where a device of the schematic is placed: on the item placed without a device tag
/// (its id), or in a room at a point of the plant, with the part for a device without one.
#[derive(Clone, Debug)]
pub enum Target {
    Item(u64),
    Room { room: At, part: String, at: [f32; 2] },
}

/// A click of the Buildings pane, or of the properties of a PV array, a roof or an earth
/// electrode, that changes the project: run by [`buildings_step`] as one undo step named
/// by [`Step::command`]. A new building runs the command `add_building` of the buildings
/// plugin and is refused while it is switched off; every other click addresses its entry
/// by row and id, which the commands, naming buildings, levels and roofs, cannot, and is a
/// step of the pane.
#[derive(Clone, Debug)]
pub enum Step {
    /// A new building with the first free name.
    AddBuilding,
    RemoveBuilding(At),
    /// A level on top of the building, or (`basement`) below its lowest one.
    AddLevel { building: At, basement: bool },
    /// Removes the level of the id from the building.
    RemoveLevel(At, u64),
    /// A new room on the level of the id.
    AddRoom(u64),
    /// Puts the room on the level of the id.
    PutRoom(At, u64),
    /// Takes the room out of its building.
    TakeOutRoom(At),
    AddShaft(At),
    RemoveShaft(At, At),
    AddStair(At, StairKind),
    RemoveStair(At, At),
    AddRoof(At, RoofShape),
    RemoveRoof(RoofAt),
    /// A roof window where the roof was clicked in the 3D view (the building's floor
    /// plan), otherwise where it goes by default.
    AddRoofWindow(RoofAt, Option<[f32; 2]>),
    RemoveRoofWindow(RoofAt, At),
    /// A PV array on the roof (`None`: freestanding on the plot), where clicked or where
    /// it goes by default.
    AddPvArray(Option<RoofAt>, Option<[f32; 2]>),
    RemovePvArray(ArrayAt),
    AddPvString(ArrayAt),
    RemovePvString(ArrayAt, At),
    AddElectrode(At, ElectrodeKind),
    RemoveElectrode(At, At),
    /// Gives the building a lightning protection system (`true`) or takes it away.
    Lightning(At, bool),
    AddAirRod(At),
    RemoveAirRod(At, At),
    RemoveBoundary,
    /// A reference point at the origin of the plant (`true`), or none.
    Reference(bool),
    AddLink { from: u64, to: u64, kind: LinkKind },
    RemoveLink(At),
    /// A page with the installation plan of the level of the id.
    InstallationPage(u64),
    /// Puts the floor plan under the level of the id (`None`: removes it), as the step
    /// `command` (put, turned, its area or scale).
    FloorPlan { level: u64, plan: Option<Box<FloorPlan>>, command: &'static str },
    /// Makes rooms on the level of what was found in its floor plan.
    MakeRooms { level: u64, plan: Box<FloorPlan>, scan: Box<Scan> },
    /// Writes the lengths of the cables of the circuits into the cable list.
    WriteCableLengths(Vec<inst::Circuit>),
    /// Places device `tag` of the circuit.
    PlaceDevice { circuit: Box<inst::Circuit>, tag: String, at: Target },
    /// Puts the part into the room at the point of the plant: into the schematic behind
    /// the protective device `breaker` with a cable from the device `from` (`None`: the
    /// one before it), or (`breaker` `None`) into the room only.
    PutIn { part: String, room: At, at: [f32; 2], breaker: Option<String>, from: Option<String> },
}

impl Step {
    /// The name of its undo step.
    pub fn command(&self) -> &'static str {
        match self {
            Step::AddBuilding => "add_building",
            Step::RemoveBuilding(_) => "remove_building",
            Step::AddLevel { basement: false, .. } => "add_level",
            Step::AddLevel { basement: true, .. } => "add_basement",
            Step::RemoveLevel(..) => "remove_level",
            Step::AddRoom(_) => "add_room",
            Step::PutRoom(..) => "place_on_level",
            Step::TakeOutRoom(_) => "take_room_off_level",
            Step::AddShaft(_) => "add_shaft",
            Step::RemoveShaft(..) => "remove_shaft",
            Step::AddStair(..) => "add_stair",
            Step::RemoveStair(..) => "remove_stair",
            Step::AddRoof(..) => "add_roof",
            Step::RemoveRoof(_) => "remove_roof",
            Step::AddRoofWindow(..) => "add_roof_window",
            Step::RemoveRoofWindow(..) => "remove_roof_window",
            Step::AddPvArray(..) => "add_pv_array",
            Step::RemovePvArray(_) => "remove_pv_array",
            Step::AddPvString(_) => "add_pv_string",
            Step::RemovePvString(..) => "remove_pv_string",
            Step::AddElectrode(..) => "add_earth_electrode",
            Step::RemoveElectrode(..) => "remove_earth_electrode",
            Step::Lightning(..) => "set_lightning_protection",
            Step::AddAirRod(_) => "add_air_rod",
            Step::RemoveAirRod(..) => "remove_air_rod",
            Step::RemoveBoundary => "remove_plot_boundary",
            Step::Reference(true) => "add_reference_point",
            Step::Reference(false) => "remove_reference_point",
            Step::AddLink { .. } => "add_site_link",
            Step::RemoveLink(_) => "remove_site_link",
            Step::InstallationPage(_) => "add_installation_page",
            Step::FloorPlan { command, .. } => command,
            Step::MakeRooms { .. } => "trace_floor_plan",
            Step::WriteCableLengths(_) => "write_cable_lengths",
            Step::PlaceDevice { .. } => "place_installation_device",
            Step::PutIn { .. } => "put_in_installation",
        }
    }
}

/// What a step did: the id of the entry it added, and the message to show.
#[derive(Debug, Default, PartialEq)]
pub struct Done {
    pub added: Option<u64>,
    pub note: String,
}

/// Why the buildings cannot be changed.
pub fn plugin_off() -> &'static str {
    tr("The plugin Buildings is switched off")
}

/// Whether the buildings plugin is switched on: what the pane changes besides the
/// installation is what its commands do.
pub fn buildings_on(plugins: &Plugins) -> bool {
    plugins.command("add_building").is_some()
}

/// Runs the click `step` as one undo step, an edit still open committed first. A step
/// that cannot be made gives the reason and changes nothing.
#[allow(clippy::too_many_lines)]
pub fn buildings_step(session: &mut Session, plugins: &Plugins, step: Step) -> Result<Done, String> {
    let mut done = Done::default();
    let command = step.command();
    let installation = matches!(step, Step::InstallationPage(_) | Step::WriteCableLengths(_) | Step::PlaceDevice { .. } | Step::PutIn { .. });
    if !installation && !buildings_on(plugins) {
        return Err(plugin_off().to_string());
    }
    match step {
        Step::AddBuilding => {
            if session.has_open_ops() {
                session.commit(true);
            }
            let name = bld::free_building_name(&session.prj.layout);
            plugins_ui::run_named(session, plugins, command, json!({ "name": name }))?;
            done.added = session.prj.layout.buildings.iter().find(|b| b.name == name).map(|b| b.id);
        }
        Step::RemoveBuilding(b) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            bld::remove_building(prj, bi);
            Ok(())
        })?,
        Step::AddLevel { building, basement } => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, building)?;
            let elevation = basement.then(|| prj.layout.buildings[bi].levels.first().map_or(0.0, |l| l.elevation) - bld::LEVEL_HEIGHT);
            done.added = Some(bld::add_level(prj, bi, None, elevation, None)?);
            Ok(())
        })?,
        Step::RemoveLevel(b, id) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            bld::remove_level(prj, bi, id)
        })?,
        Step::AddRoom(level) => edit_copy(session, command, |prj| {
            let name = panel::free_name(&prj.layout, "+ROOM");
            let ri = bld::add_room(prj, &name, Some(level))?;
            done.added = Some(prj.layout.enclosures[ri].id);
            Ok(())
        })?,
        Step::PutRoom(room, level) => edit_copy(session, command, |prj| match room.find(&prj.layout.enclosures, |e| e.id) {
            Some(ri) => bld::set_room_level(prj, ri, Some(level), None),
            None => Ok(()),
        })?,
        Step::TakeOutRoom(room) => edit_copy(session, command, |prj| match room.find(&prj.layout.enclosures, |e| e.id) {
            Some(ri) => bld::set_room_level(prj, ri, None, None),
            None => Ok(()),
        })?,
        Step::AddShaft(b) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            let levels = &prj.layout.buildings[bi].levels;
            let (lo, hi) = (levels.first().map_or(0, |l| l.id), levels.last().map_or(0, |l| l.id));
            done.added = Some(bld::add_shaft(prj, bi, None, 0.0, 0.0, bld::SHAFT_SIZE, bld::SHAFT_SIZE, lo, hi)?);
            Ok(())
        })?,
        Step::RemoveShaft(b, s) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            remove_at(&mut prj.layout.buildings[bi].shafts, s, |s| s.id);
            Ok(())
        })?,
        Step::AddStair(b, kind) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            let bottom = prj.layout.buildings[bi].levels.first().map_or(0, |l| l.id);
            done.added = Some(stairs::add_stair(prj, bi, kind, 0.0, 0.0, bottom, None)?);
            Ok(())
        })?,
        Step::RemoveStair(b, s) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            remove_at(&mut prj.layout.buildings[bi].stairs, s, |s| s.id);
            Ok(())
        })?,
        Step::AddRoof(b, shape) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            done.added = Some(roofs::add_roof(prj, bi, shape)?);
            Ok(())
        })?,
        Step::RemoveRoof(r) => edit_copy(session, command, |prj| {
            let (bi, k) = roof_of(&prj.layout, r)?;
            prj.layout.buildings[bi].roofs.remove(k);
            Ok(())
        })?,
        Step::AddRoofWindow(r, at) => edit_copy(session, command, |prj| {
            let (bi, k) = roof_of(&prj.layout, r)?;
            done.added = Some(roofs::add_window(prj, bi, k, at)?);
            Ok(())
        })?,
        Step::RemoveRoofWindow(r, w) => edit_copy(session, command, |prj| {
            let (bi, k) = roof_of(&prj.layout, r)?;
            remove_at(&mut prj.layout.buildings[bi].roofs[k].windows, w, |w| w.id);
            Ok(())
        })?,
        Step::AddPvArray(roof, at) => edit_copy(session, command, |prj| {
            done.added = Some(match roof {
                Some(r) => {
                    let (bi, k) = roof_of(&prj.layout, r)?;
                    solar::add_array(prj, bi, k, at)?
                }
                None => solar::add_ground_array(prj, at)?,
            });
            Ok(())
        })?,
        Step::RemovePvArray(a) => edit_copy(session, command, |prj| {
            let at = array_of(&prj.layout, a)?;
            if let Some(list) = solar::arrays_at_mut(&mut prj.layout, at.roof) {
                list.remove(at.index);
            }
            Ok(())
        })?,
        Step::AddPvString(a) => edit_copy(session, command, |prj| {
            let at = array_of(&prj.layout, a)?;
            done.added = Some(strings::add_string(prj, at)?);
            Ok(())
        })?,
        Step::RemovePvString(a, s) => edit_copy(session, command, |prj| {
            let at = array_of(&prj.layout, a)?;
            if let Some(array) = solar::array_mut(&mut prj.layout, at) {
                remove_at(&mut array.strings, s, |s| s.id);
            }
            Ok(())
        })?,
        Step::AddElectrode(b, kind) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            done.added = Some(earthing::add_electrode(prj, bi, kind, None)?);
            Ok(())
        })?,
        Step::RemoveElectrode(b, e) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            remove_at(&mut prj.layout.buildings[bi].electrodes, e, |e| e.id);
            Ok(())
        })?,
        Step::Lightning(b, on) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            let lp = &mut prj.layout.buildings[bi].lightning;
            if lp.is_some() != on {
                *lp = on.then(panel::Lightning::default);
            }
            Ok(())
        })?,
        Step::AddAirRod(b) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            done.added = Some(lightning::add_rod(prj, bi, None)?);
            Ok(())
        })?,
        Step::RemoveAirRod(b, r) => edit_copy(session, command, |prj| {
            let bi = building_of(&prj.layout, b)?;
            if let Some(lp) = prj.layout.buildings[bi].lightning.as_mut() {
                remove_at(&mut lp.rods, r, |r| r.id);
            }
            Ok(())
        })?,
        Step::RemoveBoundary => edit_copy(session, command, |prj| {
            prj.layout.plot.outline.clear();
            Ok(())
        })?,
        Step::Reference(on) => edit_copy(session, command, |prj| {
            let r = &mut prj.layout.plot.reference;
            if r.is_some() != on {
                *r = on.then(GeoReference::default);
            }
            Ok(())
        })?,
        Step::AddLink { from, to, kind } => edit_copy(session, command, |prj| {
            done.added = Some(bld::add_site_link(prj, from, to, kind, Vec::new(), None)?);
            Ok(())
        })?,
        Step::RemoveLink(l) => edit_copy(session, command, |prj| {
            remove_at(&mut prj.layout.site_links, l, |l| l.id);
            Ok(())
        })?,
        Step::InstallationPage(level) => edit_copy(session, command, |prj| {
            let i = openecraft_core::ops::add_page(prj, PageKind::InstallationPlan(level), prj.pages.len());
            done.added = Some(prj.pages[i].id);
            done.note = tr_fmt!("Page {} added", prj.pages[i].name);
            Ok(())
        })?,
        Step::FloorPlan { level, plan, command } => edit_copy(session, command, |prj| {
            if let Some(p) = &plan {
                if command == "put_floor_plan" {
                    done.note = tr_fmt!("Floor plan {} put under level {}", p.image.name, super::floor_plan_ui::level_name(prj, level));
                }
            }
            floorplan::set_plan(prj, level, plan.map(|p| *p))
        })?,
        Step::MakeRooms { level, plan, scan } => edit_copy(session, command, |prj| {
            let t = floorplan::trace_scan(prj, level, &plan, &scan)?;
            done.note = tr_fmt!("{} rooms made with {} doors and {} windows", t.rooms.len(), t.doors, t.windows);
            if !t.skipped.is_empty() {
                done.note = format!("{} ({})", done.note, tr_fmt!("{} rooms not made: {}", t.skipped.len(), t.skipped.join("; ")));
            }
            Ok(())
        })?,
        Step::WriteCableLengths(circuits) => edit_copy(session, command, |prj| {
            done.note = tr_fmt!("{} cables written", inst::write_cables(prj, &circuits));
            Ok(())
        })?,
        Step::PlaceDevice { circuit, tag, at } => edit_copy(session, command, |prj| match at {
            Target::Item(item) => inst::link_device(prj, &circuit, &tag, item),
            Target::Room { room, part, at } => {
                let ri = room.find(&prj.layout.enclosures, |e| e.id).ok_or_else(|| tr("Click in a room").to_string())?;
                inst::place_device(prj, &circuit, &tag, ri, &part, at).map(|_| ())
            }
        })?,
        Step::PutIn { part, room, at, breaker, from } => edit_copy(session, command, |prj| {
            let ri = room.find(&prj.layout.enclosures, |e| e.id).ok_or_else(|| tr("Click in a room").to_string())?;
            done.note = match breaker {
                Some(breaker) => {
                    let opts = inst::Options { from, ..Default::default() };
                    tr_fmt!("{} is in the schematic", inst::add_device(prj, &breaker, &part, ri, at, &opts)?)
                }
                None => {
                    inst::place(prj, ri, &part, at)?;
                    tr("Placed").to_string()
                }
            };
            Ok(())
        })?,
    }
    Ok(done)
}

/// Runs the click `step` of the pane and shows what it did: in the status of the pane,
/// of the floor plans or of the installation. A step refused leaves the pane as it was
/// and shows why.
pub fn run_step(session: &mut Session, plugins: &Plugins, st: &mut BuildingsUi, step: Step) {
    let command = step.command();
    let floor = match &step {
        Step::FloorPlan { level, .. } | Step::MakeRooms { level, .. } => Some(*level),
        _ => None,
    };
    let installation = matches!(step, Step::WriteCableLengths(_) | Step::PlaceDevice { .. } | Step::PutIn { .. });
    let placed = match &step {
        Step::PlaceDevice { circuit, tag, .. } => Some((circuit.clone(), tag.clone())),
        _ => None,
    };
    let removed = match &step {
        Step::RemoveBuilding(b) => Some(b.row),
        _ => None,
    };
    let result = buildings_step(session, plugins, step);
    if let Some(level) = floor {
        st.floor.done(command, level, result.map(|d| d.note));
        return;
    }
    if installation {
        match (result, placed) {
            (Ok(_), Some((circuit, tag))) => st.inst.placed(&circuit, &tag),
            (Ok(d), None) => st.inst.status = d.note,
            (Err(e), _) => st.inst.status = e,
        }
        return;
    }
    match result {
        Ok(d) => {
            st.status = d.note;
            if command == "add_building" {
                if let Some(bi) = d.added.and_then(|id| session.prj.layout.buildings.iter().position(|b| b.id == id)) {
                    st.sel = bi;
                }
            }
            if let Some(row) = removed {
                st.sel = row.saturating_sub(1);
            }
        }
        Err(e) => st.status = e,
    }
}

/// What typing or dragging changed that a function of the buildings checks.
#[derive(Clone, Debug)]
pub enum Change {
    /// The elevation or height of the level of the id of the building.
    Level { building: At, id: u64, elevation: Option<f32>, height: Option<f32> },
    /// The settings of the floor plan under the level of the id.
    Plan(u64, Box<FloorPlan>),
}

/// Whether `a` and `b` hold the same values, a value that is not a number too (`==`
/// never finds it equal to itself): their `Debug` text gives every float back as it is.
pub fn same<T: PartialEq + Debug>(a: &T, b: &T) -> bool {
    a == b || format!("{a:?}") == format!("{b:?}")
}

/// `row` checked by `check` when it was changed from `was`: a row drawn as it is stays
/// as it is, so that a value a check would change makes no edit by itself.
pub fn checked_if_changed<T: Clone + PartialEq + Debug>(row: &mut T, was: &T, check: impl FnOnce(T) -> T) {
    if !same(row, was) {
        *row = check(row.clone());
    }
}

/// The plot, the buildings, the links between them and the PV design of `layout`: what
/// the pane edits in place, in a layout of their own.
pub fn site_of(layout: &Layout) -> Layout {
    Layout { plot: layout.plot.clone(), buildings: layout.buildings.clone(), site_links: layout.site_links.clone(), pv_design: layout.pv_design, ..Layout::default() }
}

fn same_site(a: &Layout, b: &Layout) -> bool {
    (a.plot == b.plot && a.buildings == b.buildings && a.site_links == b.site_links && a.pv_design == b.pv_design) || site_of(a).same(&site_of(b))
}

fn put_site(layout: &mut Layout, site: Layout) {
    layout.plot = site.plot;
    layout.buildings = site.buildings;
    layout.site_links = site.site_links;
    layout.pv_design = site.pv_design;
}

/// The plot, buildings, links and PV design of `site` (the project's, edited) and the
/// `changes` instead of the project's, as an edit that stays open while the user types or
/// drags: one undo step at the commit after the gesture. A change refused gives the reason
/// and changes nothing.
pub fn open_site(session: &mut Session, site: Layout, changes: Vec<Change>) -> Result<(), String> {
    let prj: &Project = &session.prj;
    let edited = !same_site(&site, &prj.layout);
    if !edited && changes.is_empty() {
        return Ok(());
    }
    // The changes touch the layout only: a project of the layout alone takes them.
    let mut next = Project { layout: prj.layout.clone(), ..Project::default() };
    if edited {
        put_site(&mut next.layout, site);
    }
    for c in changes {
        match c {
            Change::Level { building, id, elevation, height } => {
                let bi = building_of(&next.layout, building)?;
                bld::set_level(&mut next, bi, id, None, elevation, height)?;
            }
            Change::Plan(level, plan) => floorplan::set_plan(&mut next, level, Some(*plan))?,
        }
    }
    if next.layout.same(&prj.layout) {
        return Ok(());
    }
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::layout(prj.layout.clone()), FieldValue::layout(next.layout));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// The plot, buildings, links and PV design of the project changed by `edit`, as an edit
/// that stays open (the properties of a PV array, a roof or an earth electrode).
pub fn open_edit(session: &mut Session, edit: impl FnOnce(&mut Layout)) -> Result<(), String> {
    let mut site = site_of(&session.prj.layout);
    edit(&mut site);
    open_site(session, site, Vec::new())
}

/// What the pane asks of the editor after drawing.
#[derive(Default)]
pub struct BuildingsOut {
    /// The tool of the site plan to choose.
    pub site_tool: Option<SiteTool>,
    /// The level a floor plan file is to be opened for.
    pub open_plan: Option<u64>,
    pub ref_action: Option<super::ref_drawings_ui::RefAction>,
}

/// Draws the pane on a copy of what it edits, then makes what was typed or dragged an
/// open edit and runs the clicks, one undo step each.
#[allow(clippy::too_many_lines)]
pub fn buildings_pane(session: &mut Session, plugins: &Plugins, st: &mut BuildingsUi, ui: &mut egui::Ui, folder: Option<&std::path::Path>) -> BuildingsOut {
    let mut out = BuildingsOut::default();
    let mut steps = Vec::new();
    let mut changes = Vec::new();
    let (prj, an): (&Project, _) = (&session.prj, &session.analysis);
    let mut site = site_of(&prj.layout);
    let on = buildings_on(plugins);
    ui_kit::toolbar(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let add = ui.add_enabled_ui(on, |ui| icons::text_button(ui, Icon::Plus, tr("New building"))).inner;
            if add.on_hover_text(tr("A building with one level at ground level, beside what stands in the plant")).on_disabled_hover_text(plugin_off()).clicked() {
                steps.push(Step::AddBuilding);
            }
            ui.weak(tr("Rooms stand on the levels of a building; shafts join rooms on different levels, links join the building entries of different buildings."));
        });
    });
    if !on {
        ui.colored_label(crate::style::warning(), plugin_off());
    }
    if !st.status.is_empty() {
        ui.colored_label(crate::style::warning(), st.status.as_str());
    }
    let problems = bld::problems(prj);
    if !problems.is_empty() {
        egui::CollapsingHeader::new(RichText::new(tr_fmt!("{} problems", problems.len())).color(crate::style::warning())).id_salt("bldproblems").show(ui, |ui| {
            for p in &problems {
                ui.label(p.message());
            }
        });
    }
    let tabs: Vec<(Tab, &str, &str)> = Tab::ALL.into_iter().map(|t| (t, t.title(), t.tip())).collect();
    ui_kit::segmented_tabs_with_tips(ui, "bld_tabs", &tabs, &mut st.tab);
    ui.add_space(6.0);
    egui::ScrollArea::vertical().id_salt(("bldscroll", st.tab as u8)).auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        // With the plugin switched off the buildings are shown, not changed; the installation stays.
        ui.add_enabled_ui(on || st.tab == Tab::Installation, |ui| {
            if st.tab == Tab::Site {
                out.site_tool = ui_kit::card(ui, |ui| {
                    plot_section(ui, prj, &mut site, &mut steps).or(ground_section(ui, prj, &mut site, &mut steps))
                });
                if !prj.layout.buildings.is_empty() {
                    ui_kit::card(ui, |ui| {
                        links_section(ui, prj, &mut site, st, &mut steps);
                    });
                }
            }
            if prj.layout.buildings.is_empty() {
                ui.weak(tr("No building yet: create one with New building, then put rooms on its levels."));
                return;
            }
            st.sel = st.sel.min(prj.layout.buildings.len() - 1);
            if st.tab != Tab::Site {
                ui_kit::toolbar(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (bi, b) in prj.layout.buildings.iter().enumerate() {
                            if ui.selectable_label(st.sel == bi, b.name.as_str()).clicked() {
                                st.sel = bi;
                                st.level = 0;
                            }
                        }
                    });
                });
            }
            let b = At::new(st.sel, prj.layout.buildings[st.sel].id);
            match st.tab {
                Tab::Site | Tab::FloorPlan | Tab::Installation => {}
                Tab::Building => {
                    ui_kit::card(ui, |ui| building_section(ui, &mut site, b, &mut steps));
                    ui_kit::card(ui, |ui| levels_section(ui, prj, &mut site, b, &mut steps, &mut changes));
                    ui_kit::card(ui, |ui| shafts_section(ui, prj, &mut site, b, &mut steps));
                    ui_kit::card(ui, |ui| stairs_section(ui, prj, &mut site, st, b, &mut steps));
                }
                Tab::Roofs => ui_kit::card(ui, |ui| roofs_section(ui, prj, &mut site, st, b, &mut steps)),
                Tab::Earthing => ui_kit::card(ui, |ui| earthing_section(ui, prj, &mut site, b, &mut steps)),
            }
            out.open_plan = ui_kit::card(ui, |ui| {
                site_plan_section(ui, prj, st, an, folder, &mut out.ref_action, &mut steps, &mut changes)
            });
        });
    });
    // Without input nothing was typed or dragged: the copy drawn is not compared.
    if ui.input(|i| !i.events.is_empty()) || !changes.is_empty() {
        if let Err(e) = open_site(session, site, changes) {
            st.status = e;
        }
    }
    for step in steps {
        run_step(session, plugins, st, step);
    }
    out
}

/// A part to choose: its number, description and size (width, height, depth).
pub struct Choice {
    pub number: String,
    pub description: String,
    pub subgroup: String,
    pub size: [f32; 3],
}

/// The parts of the project and of the built-in catalog of one of `subgroups`.
pub fn choices(prj: &Project, subgroups: &[&str]) -> Vec<Choice> {
    let mut out: Vec<Choice> = Vec::new();
    for p in prj.parts.iter().chain(openecraft_core::parts::catalog()) {
        if subgroups.contains(&p.subgroup.as_str()) && !out.iter().any(|c| c.number == p.number) {
            out.push(Choice { number: p.number.clone(), description: p.description.clone(), subgroup: p.subgroup.clone(), size: [p.width, p.height, p.depth] });
        }
    }
    out
}

/// What the PV arrays show besides their own data: the parts to choose, the inverters,
/// and per array (its id) its power and the values of its strings.
pub struct PvView {
    pub modules: Vec<Choice>,
    pub systems: Vec<Choice>,
    pub inverters: Vec<String>,
    /// The earthing and equipotential bonding busbars and the generator junction boxes
    /// (devices).
    pub busbars: Vec<String>,
    pub junction_boxes: Vec<String>,
    pub powers: HashMap<u64, String>,
    pub strings: HashMap<u64, Vec<String>>,
}

impl PvView {
    pub fn of(prj: &Project) -> PvView {
        let d = &prj.layout.pv_design;
        let arrays = solar::all_arrays(&prj.layout);
        let power = |a: &panel::PvArray| match solar::peak_power(prj, a) {
            Some(kw) => tr_fmt!("{} modules, {} kWp", solar::module_count(a), format!("{kw:.2}")),
            None => tr_fmt!("{} modules", solar::module_count(a)),
        };
        let values = |a: &panel::PvArray| {
            let m = strings::module_data(prj, &a.module);
            a.strings
                .iter()
                .map(|s| match m {
                    Some(m) => {
                        let v = strings::values(&m, d, s);
                        let f = |x: f32| format!("{x:.0}");
                        tr_fmt!("U {} / {} / {} V, I {} A, {} kWp", f(v.voc_max), f(v.vmp_mean), f(v.vmp_min), format!("{:.1}", v.imp), format!("{:.2}", v.power / 1000.0))
                    }
                    None => tr("no electrical data of the module").to_string(),
                })
                .collect()
        };
        PvView {
            modules: choices(prj, &["PV module"]),
            systems: choices(prj, &[solar::Role::Rail.subgroup(), solar::Role::Base.subgroup(), solar::Role::Post.subgroup()]),
            inverters: strings::inverters(prj),
            busbars: solar::cabling::earthing_busbars(prj),
            junction_boxes: solar::cabling::junction_boxes(prj),
            powers: arrays.iter().map(|(_, _, a)| (a.id, power(a))).collect(),
            strings: arrays.iter().map(|(_, _, a)| (a.id, values(a))).collect(),
        }
    }
}

/// What was asked of a PV array in its editor: to remove it, to add a string, to remove
/// one of its strings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArrayAsks {
    pub remove: bool,
    pub add_string: bool,
    pub remove_string: Option<At>,
}

impl ArrayAsks {
    fn any(&self) -> bool {
        self.remove || self.add_string || self.remove_string.is_some()
    }

    /// The steps of what was asked of the array `at`.
    pub fn steps(self, at: ArrayAt) -> Vec<Step> {
        let mut out = Vec::new();
        if self.remove {
            out.push(Step::RemovePvArray(at));
        }
        if self.add_string {
            out.push(Step::AddPvString(at));
        }
        if let Some(s) = self.remove_string {
            out.push(Step::RemovePvString(at, s));
        }
        out
    }
}

/// The strings of a PV array: modules in series and in parallel, inverter and tracker,
/// their values; whether a string is to be added and the string to delete.
pub fn pv_strings(ui: &mut egui::Ui, a: &mut panel::PvArray, inverters: &[String], values: &[String]) -> (bool, Option<At>) {
    let mut add = false;
    ui.horizontal_wrapped(|ui| {
        ui.add_space(28.0);
        ui.label(RichText::new(tr("Strings")).weak());
        if icons::text_button(ui, Icon::Plus, tr("String")).on_hover_text(tr("The modules no string takes yet in series, on the first inverter")).clicked() {
            add = true;
        }
    });
    let mut gone = None;
    let id = a.id;
    for (s_k, s) in a.strings.iter_mut().enumerate() {
        let was = s.clone();
        ui.horizontal_wrapped(|ui| {
            ui.add_space(42.0);
            ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(30.0));
            ui.add(egui::DragValue::new(&mut s.series).range(1..=200).clamp_existing_to_range(false).suffix(" ×")).on_hover_text(tr("Modules in series"));
            ui.add(egui::DragValue::new(&mut s.parallel).range(1..=50).clamp_existing_to_range(false)).on_hover_text(tr("Strings of this kind in parallel"));
            let shown = if s.inverter.is_empty() { tr("No inverter").to_string() } else { s.inverter.to_string() };
            egui::ComboBox::from_id_salt(("bldpvstring", id, s_k)).selected_text(shown).width(90.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut s.inverter, Default::default(), tr("No inverter"));
                for t in inverters {
                    ui.selectable_value(&mut s.inverter, t.as_str().into(), t.as_str());
                }
            })
            .response
            .on_hover_text(tr("Inverter or charge controller (devices with PV input data)"));
            ui.add(egui::DragValue::new(&mut s.mppt).range(1..=64).clamp_existing_to_range(false).prefix("MPPT ")).on_hover_text(tr("Its MPP tracker (input), from 1"));
            ui.label(values.get(s_k).map_or("", String::as_str)).on_hover_text(tr("Highest voltage (open circuit at the lowest temperature), mean and lowest voltage (at maximum power at the mean and the highest temperature), current at maximum power, peak power"));
            if icons::button(ui, Icon::Delete, tr("Delete string")).clicked() {
                gone = Some(At::new(s_k, s.id));
            }
        });
        checked_if_changed(s, &was, strings::checked_string);
    }
    (add, gone)
}

/// The PV arrays of a roof or (`freestanding`) of the plot: place, modules, mounting,
/// mounting system and strings of each; what was asked of each array (its row and id).
pub fn pv_arrays(ui: &mut egui::Ui, arrays: &mut [panel::PvArray], freestanding: bool, view: &PvView) -> Vec<(At, ArrayAsks)> {
    let mut out = Vec::new();
    for (a_k, a) in arrays.iter_mut().enumerate() {
        let asks = pv_array(ui, a, freestanding, view);
        if asks.any() {
            out.push((At::new(a_k, a.id), asks));
        }
    }
    out
}

/// A PV array on a roof or (`freestanding`) on the plot: place, modules, mounting,
/// mounting system, earthing and strings; what was asked of it.
#[allow(clippy::too_many_lines)]
pub fn pv_array(ui: &mut egui::Ui, a: &mut panel::PvArray, freestanding: bool, view: &PvView) -> ArrayAsks {
    let was = a.clone();
    let id = a.id;
    let (modules, systems) = (&view.modules, &view.systems);
    let mut asks = ArrayAsks::default();
    ui.horizontal_wrapped(|ui| {
        ui.add_space(14.0);
        ui.add(egui::TextEdit::singleline(&mut a.name).desired_width(40.0));
        if freestanding {
            ui.label(tr(PvMounting::Ground.title()));
        } else {
            egui::ComboBox::from_id_salt(("bldpvmount", id)).selected_text(tr(a.mounting.title())).show_ui(ui, |ui| {
                for m in PvMounting::ROOF {
                    ui.selectable_value(&mut a.mounting, m, tr(m.title()));
                }
            });
        }
        egui::ComboBox::from_id_salt(("bldpvmodule", id)).selected_text(a.module.as_str()).width(170.0).show_ui(ui, |ui| {
            for c in modules {
                if ui.selectable_label(a.module == c.number, c.number.as_str()).on_hover_text(c.description.as_str()).clicked() {
                    a.module = c.number.clone();
                    if c.size[0] > 0.0 && c.size[1] > 0.0 {
                        (a.module_width, a.module_length) = (c.size[0].min(c.size[1]), c.size[0].max(c.size[1]));
                    }
                    if c.size[2] > 0.0 {
                        a.module_height = c.size[2];
                    }
                }
            }
        })
        .response
        .on_hover_text(tr("Module part; its size comes from the part"));
        ui.label(view.powers.get(&id).map_or("", String::as_str));
        if icons::button(ui, Icon::Delete, tr("Delete PV array")).clicked() {
            asks.remove = true;
        }
    });
    let ground = a.mounting == PvMounting::Ground;
    ui.horizontal_wrapped(|ui| {
        ui.add_space(28.0);
        ui.add(egui::DragValue::new(&mut a.x).speed(10.0).prefix("x ").suffix(" mm"));
        let middle = if freestanding { tr("Middle of the PV array in the plant") } else { tr("Middle of the PV array in the floor plan of the building") };
        ui.add(egui::DragValue::new(&mut a.z).speed(10.0).prefix("z ").suffix(" mm")).on_hover_text(middle);
        ui.add(egui::DragValue::new(&mut a.columns).range(1..=200).clamp_existing_to_range(false).suffix(" ×")).on_hover_text(tr("Modules side by side in a row"));
        if ground {
            ui.add(egui::DragValue::new(&mut a.stack).range(1..=10).clamp_existing_to_range(false).suffix(" ×")).on_hover_text(tr("Modules on top of each other on a table"));
            ui.add(egui::DragValue::new(&mut a.rows).range(1..=100).clamp_existing_to_range(false)).on_hover_text(tr("Rows of tables behind each other"));
        } else {
            ui.add(egui::DragValue::new(&mut a.rows).range(1..=100).clamp_existing_to_range(false)).on_hover_text(tr("Rows of modules (east-west: rows of pairs)"));
        }
        ui.checkbox(&mut a.landscape, tr("landscape")).on_hover_text(tr("The long side of the modules along the rows"));
    });
    ui.horizontal_wrapped(|ui| {
        ui.add_space(28.0);
        if a.mounting.is_tilted() {
            ui.label(tr("Tilt"));
            ui.add(egui::DragValue::new(&mut a.tilt).speed(0.5).range(0.0..=60.0).clamp_existing_to_range(false).suffix(" °"));
            ui.label(tr("Facing"));
            ui.add(egui::DragValue::new(&mut a.azimuth).speed(1.0).suffix(" °")).on_hover_text(tr("Direction the modules face, counter-clockwise seen from above (0: towards the front)"));
            ui.label(tr("Row distance"));
            ui.add(egui::DragValue::new(&mut a.row_gap).speed(10.0).range(0.0..=20_000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("From row to row; 0: free of shade in winter"));
            if ground {
                ui.label(tr("Lower edge"));
                ui.add(egui::DragValue::new(&mut a.clearance).speed(10.0).range(300.0..=5000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Height of the lower edge of the modules above the ground"));
                ui.label(tr("Post distance"));
                ui.add(egui::DragValue::new(&mut a.span).speed(10.0).range(300.0..=3000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Greatest distance of the posts along a table"));
            } else {
                ui.label(tr("Ballast"));
                ui.add(egui::DragValue::new(&mut a.ballast).speed(0.5).range(0.0..=500.0).clamp_existing_to_range(false).suffix(" kg")).on_hover_text(tr("Ballast per module"));
            }
        } else {
            ui.label(tr("Hook distance"));
            ui.add(egui::DragValue::new(&mut a.span).speed(10.0).range(300.0..=3000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Greatest distance of the roof hooks along a rail"));
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.add_space(28.0);
        ui.label(tr("Mounting system"));
        let main = a.mounting.main_role();
        let shown = if a.system.is_empty() { tr("Generic").to_string() } else { a.system.clone() };
        let hint = if ground { tr("The post; its accessories are the table beams, rails and clamps") } else { tr("The rail or mounting base; its accessories are the hooks, clamps and ballast") };
        egui::ComboBox::from_id_salt(("bldpvsystem", id)).selected_text(shown).width(150.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut a.system, String::new(), tr("Generic"));
            for c in systems.iter().filter(|c| c.subgroup == main.subgroup()) {
                ui.selectable_value(&mut a.system, c.number.clone(), c.number.as_str()).on_hover_text(c.description.as_str());
            }
        })
        .response
        .on_hover_text(hint);
        ui.label(tr("Device"));
        let mut device = a.device.to_string();
        if ui.add(egui::TextEdit::singleline(&mut device).desired_width(90.0)).on_hover_text(tr("Device (PV generator) the modules belong to; its parts then count them in the bill of materials")).changed() {
            a.device.set(device);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.add_space(28.0);
        ui.label(tr("Earthing busbar"));
        let shown = if a.earthing.is_empty() { tr("None").to_string() } else { a.earthing.to_string() };
        egui::ComboBox::from_id_salt(("bldpvearth", id)).selected_text(shown).width(120.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut a.earthing, Default::default(), tr("None"));
            for t in &view.busbars {
                ui.selectable_value(&mut a.earthing, t.as_str().into(), t.as_str());
            }
        })
        .response
        .on_hover_text(tr("Device the earthing conductor of the mounting runs to (earthing or equipotential bonding busbar); empty: none"));
        ui.label(tr("Generator junction box"));
        let shown = if a.combiner.is_empty() { tr("None").to_string() } else { a.combiner.to_string() };
        egui::ComboBox::from_id_salt(("bldpvgak", id)).selected_text(shown).width(120.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut a.combiner, Default::default(), tr("None"));
            for t in &view.junction_boxes {
                ui.selectable_value(&mut a.combiner, t.as_str().into(), t.as_str());
            }
        })
        .response
        .on_hover_text(tr("Generator junction box (device) the strings run to, from there a DC main cable to each inverter; empty: none"));
    });
    let values = view.strings.get(&id).map_or(&[][..], Vec::as_slice);
    (asks.add_string, asks.remove_string) = pv_strings(ui, a, &view.inverters, values);
    checked_if_changed(a, &was, solar::checked_array);
    asks
}

/// The cell temperatures the strings of all PV arrays are designed for.
pub fn pv_design_row(ui: &mut egui::Ui, d: &mut panel::PvDesign) {
    let was = *d;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(tr("Cell temperatures of the strings")).weak());
        ui.add(egui::DragValue::new(&mut d.t_min).speed(0.5).range(-60.0..=40.0).clamp_existing_to_range(false).suffix(" °C")).on_hover_text(tr("Lowest: the highest open-circuit voltage"));
        ui.add(egui::DragValue::new(&mut d.t_mean).speed(0.5).range(-40.0..=70.0).clamp_existing_to_range(false).suffix(" °C")).on_hover_text(tr("Mean: typical operation"));
        ui.add(egui::DragValue::new(&mut d.t_max).speed(0.5).range(0.0..=110.0).clamp_existing_to_range(false).suffix(" °C")).on_hover_text(tr("Highest: the lowest voltage"));
    });
    if !same(d, &was) {
        d.t_mean = d.t_mean.clamp(d.t_min, d.t_max.max(d.t_min));
    }
}

/// The freestanding PV arrays on the plot (rows of tables on posts), each with its
/// strings; the tool of the site plan to choose.
pub fn ground_section(ui: &mut egui::Ui, prj: &Project, site: &mut Layout, steps: &mut Vec<Step>) -> Option<SiteTool> {
    let mut tool = None;
    let view = PvView::of(prj);
    egui::CollapsingHeader::new(RichText::new(tr("Freestanding PV arrays")).strong()).id_salt("bldgroundpv").default_open(true).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if icons::text_button(ui, Icon::Plus, tr("PV array")).on_hover_text(tr("Rows of tilted tables on posts in front of what stands in the plant, facing the front; move it to its place")).clicked() {
                steps.push(Step::AddPvArray(None, None));
            }
            if icons::text_button(ui, Icon::Pin, tr("Place in the site plan")).on_hover_text(tr("Click where the middle of a freestanding PV array goes in the site plan")).clicked() {
                tool = Some(SiteTool::PvArray);
            }
        });
        if site.plot.solar.is_empty() {
            ui.weak(tr("No freestanding PV array yet: rows of tilted tables on rammed posts on the plot."));
        }
        for (array, asks) in pv_arrays(ui, &mut site.plot.solar, true, &view) {
            steps.extend(asks.steps(ArrayAt { roof: None, array }));
        }
        // The temperatures here unless the roofs show them.
        let on_roofs = prj.layout.buildings.iter().flat_map(|b| &b.roofs).any(|r| !r.solar.is_empty());
        if !on_roofs && !prj.layout.plot.solar.is_empty() {
            pv_design_row(ui, &mut site.pv_design);
        }
    });
    tool
}

/// The earth electrodes of a building (foundation and ring earth electrodes, earth
/// rods) and its lightning protection system with its class, down conductors and
/// air-termination rods.
#[allow(clippy::too_many_lines)]
pub fn earthing_section(ui: &mut egui::Ui, prj: &Project, site: &mut Layout, b: At, steps: &mut Vec<Step>) {
    let bi = b.row;
    let poses = panel::site_poses(prj);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(tr("Earthing and lightning protection")).strong());
        for kind in ElectrodeKind::ALL {
            if icons::text_button(ui, Icon::Plus, tr(kind.title())).clicked() {
                steps.push(Step::AddElectrode(b, kind));
            }
        }
    });
    let busbars = solar::cabling::earthing_busbars(prj);
    let lengths: Vec<f32> = prj.layout.buildings[bi].electrodes.iter().map(|e| earthing::length(&earthing::paths(prj, &poses, bi, e))).collect();
    let bd = &mut site.buildings[bi];
    if bd.electrodes.is_empty() {
        ui.weak(tr("No earth electrode yet: a foundation earth electrode in the foundation slab, a ring earth electrode round the walls or earth rods."));
    }
    for (k, e) in bd.electrodes.iter_mut().enumerate() {
        let was = e.clone();
        ui.horizontal_wrapped(|ui| {
            ui.add_space(14.0);
            ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(30.0));
            ui.label(tr(e.kind.title()));
            match e.kind {
                ElectrodeKind::Rod => {
                    ui.add(egui::DragValue::new(&mut e.x).speed(10.0).prefix("x ").suffix(" mm"));
                    ui.add(egui::DragValue::new(&mut e.z).speed(10.0).prefix("z ").suffix(" mm"));
                    ui.add(egui::DragValue::new(&mut e.length).speed(10.0).range(500.0..=30_000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Length of the rod"));
                    ui.add(egui::DragValue::new(&mut e.depth).speed(10.0).range(0.0..=5000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Depth of its top below the ground"));
                }
                ElectrodeKind::Ring => {
                    ui.add(egui::DragValue::new(&mut e.distance).speed(10.0).range(0.0..=10_000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("How far outside the outer walls"));
                    ui.add(egui::DragValue::new(&mut e.depth).speed(10.0).range(0.0..=5000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Depth below the ground"));
                }
                ElectrodeKind::Foundation => {
                    ui.add(egui::DragValue::new(&mut e.distance).speed(10.0).range(0.0..=10_000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("How far inside the outer walls"));
                    ui.add(egui::DragValue::new(&mut e.mesh).speed(100.0).range(2000.0..=50_000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Largest mesh"));
                }
            }
            if e.kind != ElectrodeKind::Rod {
                ui.weak(format!("{:.1} m", lengths.get(k).copied().unwrap_or_default() / 1000.0));
            }
            let shown = if e.busbar.is_empty() { tr("No busbar").to_string() } else { e.busbar.to_string() };
            egui::ComboBox::from_id_salt(("bldelectrode", k)).selected_text(shown).width(110.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut e.busbar, Default::default(), tr("No busbar"));
                for t in &busbars {
                    ui.selectable_value(&mut e.busbar, t.as_str().into(), t.as_str());
                }
            })
            .response
            .on_hover_text(tr("Main earthing busbar (device) it is connected to; empty: none"));
            if icons::button(ui, Icon::Delete, tr("Delete earth electrode")).clicked() {
                steps.push(Step::RemoveElectrode(b, At::new(k, e.id)));
            }
        });
        checked_if_changed(e, &was, earthing::checked);
    }
    // The lightning protection system.
    let was = bd.lightning.clone();
    let mut on = bd.lightning.is_some();
    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut on, tr("Lightning protection")).on_hover_text(tr("Air-termination conductors on the ridges and hips (a mesh on flat roofs), down conductors along the outer walls with test joints, ending on the earth electrodes")).changed() {
            steps.push(Step::Lightning(b, on));
        }
        let Some(lp) = bd.lightning.as_mut() else { return };
        egui::ComboBox::from_id_salt(("bldlpsclass", bi)).selected_text(tr_fmt!("Class {}", lightning::class_name(lp.class))).show_ui(ui, |ui| {
            for c in 1..=4u8 {
                ui.selectable_value(&mut lp.class, c, tr_fmt!("Class {}", lightning::class_name(c)));
            }
        })
        .response
        .on_hover_text(tr("Class of the lightning protection system: the distance of its down conductors, the mesh of flat roofs and the protection angle"));
        ui.label(tr("Down conductors"));
        ui.add(egui::DragValue::new(&mut lp.down_conductors).range(0..=200).clamp_existing_to_range(false)).on_hover_text(tr("Number of down conductors (0: as many as the class needs for the walls)"));
        if icons::text_button(ui, Icon::Plus, tr("Air-termination rod")).on_hover_text(tr("On the roof, joined to the air-termination conductors; move it to its place")).clicked() {
            steps.push(Step::AddAirRod(b));
        }
    });
    let (Some(lp), Some(was)) = (bd.lightning.as_mut(), was) else { return };
    for (k, r) in lp.rods.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(14.0);
            ui.add(egui::TextEdit::singleline(&mut r.name).desired_width(30.0));
            ui.add(egui::DragValue::new(&mut r.x).speed(10.0).prefix("x ").suffix(" mm"));
            ui.add(egui::DragValue::new(&mut r.z).speed(10.0).prefix("z ").suffix(" mm"));
            ui.add(egui::DragValue::new(&mut r.height).speed(10.0).range(100.0..=20_000.0).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("Height of the rod above the covering"));
            if icons::button(ui, Icon::Delete, tr("Delete air-termination rod")).clicked() {
                steps.push(Step::RemoveAirRod(b, At::new(k, r.id)));
            }
        });
    }
    checked_if_changed(lp, &was, lightning::checked);
    if let Some(g) = lightning::geometry(prj, &poses, bi) {
        let len = (g.length(lightning::LpsKind::AirTermination) + g.length(lightning::LpsKind::Roof) + g.length(lightning::LpsKind::Down)) / 1000.0;
        ui.weak(tr_fmt!("{} down conductors with test joints, {} m of conductors", g.count(lightning::LpsKind::Down), format!("{len:.1}")));
    }
}

/// The building entries of all rooms: (item id, "room – wall n").
pub fn entry_choices(prj: &Project) -> Vec<(u64, String)> {
    let layout = &prj.layout;
    panel::rooms(layout)
        .into_iter()
        .flat_map(|ri| {
            let e = &layout.enclosures[ri];
            e.items.iter().filter(|i| i.opening == Opening::Entry).map(move |i| (i.id, format!("{}  {}", e.name, e.face_title(i.face))))
        })
        .collect()
}

pub fn entry_label(choices: &[(u64, String)], id: u64) -> String {
    choices.iter().find(|c| c.0 == id).map_or_else(|| tr("(none)").to_string(), |c| c.1.clone())
}

/// A coordinate reference system shown as the example (an EPSG code, not translated).
pub const CRS_EXAMPLE: &str = "EPSG:25832";

/// The plot: its name, its boundary (drawn in the site plan) and the reference point
/// with its coordinates; gives the tool of the site plan to choose.
#[allow(clippy::too_many_lines)]
pub fn plot_section(ui: &mut egui::Ui, prj: &Project, site: &mut Layout, steps: &mut Vec<Step>) -> Option<SiteTool> {
    let mut tool = None;
    let outside: Vec<String> = plot::outside(prj)
        .into_iter()
        .map(|s| match s {
            plot::Standing::Room(i) | plot::Standing::Cabinet(i) => prj.layout.enclosures[i].name.clone(),
            plot::Standing::Roof(bi, k) => format!("{} {}", prj.layout.buildings[bi].name, prj.layout.buildings[bi].roofs[k].name),
            plot::Standing::PvArray(k) => prj.layout.plot.solar[k].name.clone(),
        })
        .collect();
    let p = &mut site.plot;
    egui::CollapsingHeader::new(RichText::new(tr("Plot")).strong()).id_salt("bldplot").default_open(true).show(ui, |ui| {
        egui::Grid::new("bldplotgrid").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
            ui.label(tr("Name"));
            ui.text_edit_singleline(&mut p.name).on_hover_text(tr("Name of the plot, e.g. the cadastral parcel"));
            ui.end_row();
            ui.label(tr("Boundary"));
            ui.horizontal(|ui| {
                if p.outline.is_empty() {
                    ui.weak(tr("none"));
                } else {
                    ui.label(tr_fmt!("{} corners, {} m², {} m round", p.outline.len(), format!("{:.1}", plot::area(&p.outline)), format!("{:.2}", plot::perimeter(&p.outline))));
                }
                if icons::text_button(ui, Icon::Polygon, tr("Draw")).on_hover_text(tr("Draw the boundary of the plot in the site plan; all buildings have to stay inside it")).clicked() {
                    tool = Some(SiteTool::Boundary);
                }
                if !p.outline.is_empty() && icons::button(ui, Icon::Delete, tr("Remove the boundary")).clicked() {
                    steps.push(Step::RemoveBoundary);
                }
            });
            ui.end_row();
        });
        if !outside.is_empty() {
            ui.colored_label(crate::style::error(), tr_fmt!("Outside the plot boundary: {}", outside.join(", ")));
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Reference point")).strong());
            if icons::text_button(ui, Icon::Pin, tr("Place in the site plan")).on_hover_text(tr("Click where it is in the site plan")).clicked() {
                tool = Some(SiteTool::Reference);
            }
            if p.reference.is_none() {
                if icons::text_button(ui, Icon::Plus, tr("At the origin")).on_hover_text(tr("A reference point at the origin of the plant")).clicked() {
                    steps.push(Step::Reference(true));
                }
            } else if icons::button(ui, Icon::Delete, tr("Remove the reference point")).clicked() {
                steps.push(Step::Reference(false));
            }
        });
        let Some(r) = &mut p.reference else {
            ui.weak(tr("Without a reference point the plant is measured from its origin, north towards the rear."));
            return;
        };
        egui::Grid::new("bldrefgrid").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
            ui.label(tr("Name"));
            ui.text_edit_singleline(&mut r.name).on_hover_text(tr("Name of the point, e.g. a survey point"));
            ui.end_row();
            ui.label(tr("Place in the plant"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut r.x).speed(50.0).prefix("x ").suffix(" mm"));
                ui.add(egui::DragValue::new(&mut r.z).speed(50.0).prefix("z ").suffix(" mm"));
                ui.add(egui::DragValue::new(&mut r.y).speed(10.0).prefix("y ").suffix(" mm"));
            })
            .response
            .on_hover_text(tr("Where the point is in the plant; y: its height above the ground level of the plant"));
            ui.end_row();
            ui.label(tr("Easting, northing"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut r.easting).speed(0.01).fixed_decimals(3).prefix("E ").suffix(" m"));
                ui.add(egui::DragValue::new(&mut r.northing).speed(0.01).fixed_decimals(3).prefix("N ").suffix(" m"));
            })
            .response
            .on_hover_text(tr("The point's coordinates in the coordinate reference system"));
            ui.end_row();
            ui.label(tr("Height above sea level"));
            ui.add(egui::DragValue::new(&mut r.height).speed(0.01).fixed_decimals(3).suffix(" m"));
            ui.end_row();
            ui.label(tr("Coordinate reference system"));
            ui.add(egui::TextEdit::singleline(&mut r.crs).hint_text(CRS_EXAMPLE).desired_width(140.0));
            ui.end_row();
            ui.label(tr("Grid north"));
            if ui.add(egui::DragValue::new(&mut r.north).speed(0.5).range(-360.0..=360.0).clamp_existing_to_range(false).suffix(" °")).on_hover_text(tr("Direction of grid north, counter-clockwise seen from above from the rear of the plant (-z)")).changed() {
                r.north = r.north.rem_euclid(360.0);
            }
            ui.end_row();
            ui.label(tr("Latitude, longitude"));
            ui.horizontal(|ui| {
                let mut known = r.latitude.is_some() && r.longitude.is_some();
                if ui.checkbox(&mut known, tr("known")).on_hover_text(tr("WGS 84, written into the site of IFC exports")).changed() {
                    (r.latitude, r.longitude) = if known { (Some(0.0), Some(0.0)) } else { (None, None) };
                }
                if let (Some(lat), Some(lon)) = (&mut r.latitude, &mut r.longitude) {
                    ui.add(egui::DragValue::new(lat).speed(0.000_01).range(-90.0..=90.0).clamp_existing_to_range(false).fixed_decimals(7).suffix(" °"));
                    ui.add(egui::DragValue::new(lon).speed(0.000_01).range(-180.0..=180.0).clamp_existing_to_range(false).fixed_decimals(7).suffix(" °"));
                }
            });
            ui.end_row();
            let g = plot::to_geo(r, [0.0; 3]);
            ui.label(tr("Origin of the plant"));
            ui.label(format!("E {:.3}  N {:.3}  {:.3} m", g[0], g[1], g[2]));
            ui.end_row();
        });
    });
    tool
}

pub fn building_section(ui: &mut egui::Ui, site: &mut Layout, b: At, steps: &mut Vec<Step>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Building")).strong());
        if icons::button(ui, Icon::Delete, tr("Delete building; its rooms stay where they stand")).clicked() {
            steps.push(Step::RemoveBuilding(b));
        }
    });
    let bd = &mut site.buildings[b.row];
    egui::Grid::new("bldprops").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
        ui.label(tr("Location"));
        ui.text_edit_singleline(&mut bd.name);
        ui.end_row();
        ui.label(tr("Description"));
        ui.text_edit_singleline(&mut bd.description);
        ui.end_row();
        ui.label(tr("Place in the plant"));
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut bd.site.x).speed(50.0).prefix("x ").suffix(" mm"));
            ui.add(egui::DragValue::new(&mut bd.site.z).speed(50.0).prefix("z ").suffix(" mm"));
            ui.add(egui::DragValue::new(&mut bd.site.angle).speed(1.0).range(-360.0..=360.0).clamp_existing_to_range(false).suffix(" °"));
        })
        .response
        .on_hover_text(tr("Origin of the building's floor plan in the plant; its rooms move with it"));
        ui.end_row();
    });
}

pub fn levels_section(ui: &mut egui::Ui, prj: &Project, site: &mut Layout, b: At, steps: &mut Vec<Step>, changes: &mut Vec<Change>) {
    let bi = b.row;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Levels")).strong());
        if icons::text_button(ui, Icon::Plus, tr("Level on top")).clicked() {
            steps.push(Step::AddLevel { building: b, basement: false });
        }
        if icons::text_button(ui, Icon::Plus, tr("Basement")).on_hover_text(tr("A level below the lowest one")).clicked() {
            steps.push(Step::AddLevel { building: b, basement: true });
        }
    });
    let room = |r: usize| At::new(r, prj.layout.enclosures[r].id);
    let free_rooms: Vec<(At, String)> = panel::rooms(&prj.layout).into_iter().filter(|&r| prj.layout.enclosures[r].level == 0).map(|r| (room(r), prj.layout.enclosures[r].name.clone())).collect();
    let levels = &prj.layout.buildings[bi].levels;
    egui::ScrollArea::horizontal().id_salt("bldlevels_scroll").show(ui, |ui| {
        egui::Grid::new("bldlevels").num_columns(5).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
            ui.label(RichText::new(tr("Name")).weak());
            ui.label(RichText::new(tr("Floor above ground")).weak());
            ui.label(RichText::new(tr("Height")).weak());
            ui.label(RichText::new(tr("Rooms")).weak());
            ui.label("");
            ui.end_row();
            for (k, l) in levels.iter().enumerate().rev() {
                // The name is edited in place (designations, not checked while typing).
                ui.add(egui::TextEdit::singleline(&mut site.buildings[bi].levels[k].name).desired_width(60.0));
                let mut elevation = l.elevation;
                if ui.add(egui::DragValue::new(&mut elevation).speed(50.0).suffix(" mm")).changed() {
                    changes.push(Change::Level { building: b, id: l.id, elevation: Some(elevation), height: None });
                }
                let mut height = l.height;
                if ui.add(egui::DragValue::new(&mut height).speed(50.0).range(1000.0..=50_000.0).clamp_existing_to_range(false).suffix(" mm")).changed() {
                    changes.push(Change::Level { building: b, id: l.id, elevation: None, height: Some(height) });
                }
                ui.horizontal(|ui| {
                    for r in bld::rooms_on(&prj.layout, l.id) {
                        ui.label(prj.layout.enclosures[r].name.as_str());
                        if icons::button(ui, Icon::Close, tr("Take the room out of the building; it stays where it stands")).clicked() {
                            steps.push(Step::TakeOutRoom(room(r)));
                        }
                    }
                    if icons::button(ui, Icon::Wall, tr("New room on this level")).clicked() {
                        steps.push(Step::AddRoom(l.id));
                    }
                    if !free_rooms.is_empty() {
                        egui::ComboBox::from_id_salt(("bldput", l.id)).selected_text(tr("Put a room here")).width(140.0).show_ui(ui, |ui| {
                            for (r, n) in &free_rooms {
                                if ui.selectable_label(false, n.as_str()).clicked() {
                                    steps.push(Step::PutRoom(*r, l.id));
                                }
                            }
                        });
                    }
                });
                if icons::button(ui, Icon::Delete, tr("Delete level; its rooms stay where they stand")).clicked() {
                    steps.push(Step::RemoveLevel(b, l.id));
                }
                ui.end_row();
            }
        });
    });
    ui.weak(tr("A room on a level stands at its place in the building's floor plan (Layout space › room properties); without one next to the other rooms of the level."));
}

pub fn shafts_section(ui: &mut egui::Ui, prj: &Project, site: &mut Layout, b: At, steps: &mut Vec<Step>) {
    let bi = b.row;
    let poses = panel::site_poses(prj);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Shafts")).strong());
        if icons::text_button(ui, Icon::Plus, tr("New shaft")).on_hover_text(tr("Through all levels; move it to its place in the building's floor plan")).clicked() {
            steps.push(Step::AddShaft(b));
        }
    });
    let was = &prj.layout.buildings[bi];
    if was.shafts.is_empty() {
        ui.weak(tr("No shaft yet: cables, tubes and pipes run through shafts from level to level."));
        return;
    }
    let joins: Vec<String> = was.shafts.iter().map(|s| bld::shaft_rooms(prj, &poses, bi, s).into_iter().map(|r| prj.layout.enclosures[r].name.clone()).collect::<Vec<_>>().join(", ")).collect();
    let levels: Vec<(u64, String)> = was.levels.iter().map(|l| (l.id, l.name.clone())).collect();
    let level_name = |id: u64| levels.iter().find(|l| l.0 == id).map_or_else(String::new, |l| l.1.clone());
    let bd = &mut site.buildings[bi];
    egui::ScrollArea::horizontal().id_salt("bldshafts_scroll").show(ui, |ui| {
        egui::Grid::new("bldshafts").num_columns(6).striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
            for t in [tr("Name"), tr("Place"), tr("Size"), tr("Levels"), tr("Joins"), ""] {
                ui.label(RichText::new(t).weak());
            }
            ui.end_row();
            for (k, s) in bd.shafts.iter_mut().enumerate() {
                ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(50.0));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut s.x).speed(10.0).prefix("x ").suffix(" mm"));
                    ui.add(egui::DragValue::new(&mut s.z).speed(10.0).prefix("z ").suffix(" mm"));
                });
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut s.width).speed(10.0).range(100.0..=20_000.0).clamp_existing_to_range(false));
                    ui.add(egui::DragValue::new(&mut s.depth).speed(10.0).range(100.0..=20_000.0).clamp_existing_to_range(false).suffix(" mm"));
                });
                ui.horizontal(|ui| {
                    for (id_source, value) in [("bot", &mut s.bottom), ("top", &mut s.top)] {
                        egui::ComboBox::from_id_salt(("bldshaft", id_source, k)).selected_text(level_name(*value)).width(60.0).show_ui(ui, |ui| {
                            for (id, n) in &levels {
                                ui.selectable_value(value, *id, n.as_str());
                            }
                        });
                    }
                });
                if joins[k].is_empty() {
                    ui.colored_label(crate::style::warning(), tr("no rooms"));
                } else {
                    ui.label(joins[k].as_str());
                }
                if icons::button(ui, Icon::Delete, tr("Delete shaft")).clicked() {
                    steps.push(Step::RemoveShaft(b, At::new(k, s.id)));
                }
                ui.end_row();
            }
        });
    });
    // Levels chosen from the top down are turned round, in a shaft changed.
    for k in 0..bd.shafts.len() {
        if !same(&bd.shafts[k], &was.shafts[k]) {
            if let Ok(s) = bld::checked_shaft(bd, bd.shafts[k].clone()) {
                bd.shafts[k] = s;
            }
        }
    }
}

/// A choice of a level of building `bi` by its id.
pub fn level_combo(ui: &mut egui::Ui, id_source: impl std::hash::Hash + std::fmt::Debug, levels: &[(u64, String)], value: &mut u64) {
    let name = levels.iter().find(|l| l.0 == *value).map_or_else(String::new, |l| l.1.clone());
    egui::ComboBox::from_id_salt(id_source).selected_text(name).width(60.0).show_ui(ui, |ui| {
        for (id, n) in levels {
            ui.selectable_value(value, *id, n.as_str());
        }
    });
}

pub fn stairs_section(ui: &mut egui::Ui, prj: &Project, site: &mut Layout, st: &mut BuildingsUi, b: At, steps: &mut Vec<Step>) {
    let bi = b.row;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Stairs")).strong());
        egui::ComboBox::from_id_salt("bldstairkind").selected_text(tr(st.stair_kind.title())).show_ui(ui, |ui| {
            for kind in StairKind::ALL {
                ui.selectable_value(&mut st.stair_kind, kind, tr(kind.title()));
            }
        });
        if icons::text_button(ui, Icon::Plus, tr("New stair")).on_hover_text(tr("From the lowest level up to the next one; move it to its place in the building's floor plan")).clicked() {
            steps.push(Step::AddStair(b, st.stair_kind));
        }
    });
    let was = &prj.layout.buildings[bi];
    if was.stairs.is_empty() {
        ui.weak(tr("No stair yet: stairs lead from the floor of one level up to the floor of another."));
        return;
    }
    let levels: Vec<(u64, String)> = was.levels.iter().map(|l| (l.id, l.name.clone())).collect();
    let risers: Vec<String> = was.stairs.iter().map(|s| stairs::geometry(was, s).map_or_else(|| tr("no valid levels").to_string(), |g| tr_fmt!("{} × {} mm", g.risers, format!("{:.0}", g.rise)))).collect();
    let bd = &mut site.buildings[bi];
    egui::ScrollArea::horizontal().id_salt("bldstairs_scroll").show(ui, |ui| {
        egui::Grid::new("bldstairs").num_columns(7).striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
            for t in [tr("Name"), tr("Kind"), tr("Foot"), tr("Width / going"), tr("Levels"), tr("Risers"), ""] {
                ui.label(RichText::new(t).weak());
            }
            ui.end_row();
            for (k, s) in bd.stairs.iter_mut().enumerate() {
                ui.add(egui::TextEdit::singleline(&mut s.name).desired_width(40.0));
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt(("bldstair", k)).selected_text(tr(s.kind.title())).width(120.0).show_ui(ui, |ui| {
                        for kind in StairKind::ALL {
                            ui.selectable_value(&mut s.kind, kind, tr(kind.title()));
                        }
                    });
                    if s.kind != StairKind::Straight {
                        egui::ComboBox::from_id_salt(("bldstairturn", k)).selected_text(tr(s.turn.title())).width(60.0).show_ui(ui, |ui| {
                            for turn in [Turn::Left, Turn::Right] {
                                ui.selectable_value(&mut s.turn, turn, tr(turn.title()));
                            }
                        });
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut s.x).speed(10.0).prefix("x ").suffix(" mm"));
                    ui.add(egui::DragValue::new(&mut s.z).speed(10.0).prefix("z ").suffix(" mm"));
                    ui.add(egui::DragValue::new(&mut s.angle).speed(1.0).range(-360.0..=360.0).clamp_existing_to_range(false).suffix(" °"));
                })
                .response
                .on_hover_text(tr("Middle of the front edge of the lowest step in the building's floor plan, and the direction of the first flight"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut s.width).speed(10.0).range(500.0..=5000.0).clamp_existing_to_range(false));
                    ui.add(egui::DragValue::new(&mut s.tread).speed(1.0).range(150.0..=500.0).clamp_existing_to_range(false).suffix(" mm"));
                });
                ui.horizontal(|ui| {
                    level_combo(ui, ("bldstairbot", k), &levels, &mut s.bottom);
                    level_combo(ui, ("bldstairtop", k), &levels, &mut s.top);
                });
                ui.label(risers[k].as_str());
                if icons::button(ui, Icon::Delete, tr("Delete stair")).clicked() {
                    steps.push(Step::RemoveStair(b, At::new(k, s.id)));
                }
                ui.end_row();
            }
        });
    });
}

pub fn roofs_section(ui: &mut egui::Ui, prj: &Project, site: &mut Layout, st: &mut BuildingsUi, b: At, steps: &mut Vec<Step>) {
    let bi = b.row;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Roofs")).strong());
        egui::ComboBox::from_id_salt("bldroofshape").selected_text(tr(st.roof_shape.title())).show_ui(ui, |ui| {
            for shape in RoofShape::ALL {
                ui.selectable_value(&mut st.roof_shape, shape, tr(shape.title()));
            }
        });
        if icons::text_button(ui, Icon::Plus, tr("New roof")).on_hover_text(tr("Over the rooms of the building with its eaves on top of the highest level")).clicked() {
            steps.push(Step::AddRoof(b, st.roof_shape));
        }
    });
    if prj.layout.buildings[bi].roofs.is_empty() {
        ui.weak(tr("No roof yet: a roof lower than the ceilings of the rooms below it slopes their ceilings, also through several levels."));
        return;
    }
    // The rooms of the building under sloped ceilings, with their lowest and highest ceiling.
    let poses = panel::site_poses(prj);
    let sloped: Vec<String> = bld::building_rooms(&prj.layout, bi)
        .into_iter()
        .filter_map(|ri| {
            let e = &prj.layout.enclosures[ri];
            let c = roofs::ceiling_with(prj, &poses, ri)?;
            let (lo, hi) = c.range(&roofs::floor_polys(e));
            Some(tr_fmt!("{}: {} – {} m", e.name, format!("{:.2}", lo / 1000.0), format!("{:.2}", hi / 1000.0)))
        })
        .collect();
    let view = PvView::of(prj);
    for (k, r) in site.buildings[bi].roofs.iter_mut().enumerate() {
        let was = r.clone();
        let asks = ui.group(|ui| roof_editor(ui, r, k, &view, false)).inner;
        checked_if_changed(r, &was, roofs::checked_roof);
        steps.extend(asks.steps(RoofAt { building: b, roof: At::new(k, r.id) }, None));
    }
    if prj.layout.buildings.iter().flat_map(|b| &b.roofs).any(|r| !r.solar.is_empty()) {
        pv_design_row(ui, &mut site.pv_design);
    }
    if !sloped.is_empty() {
        ui.label(RichText::new(tr("Rooms under sloped ceilings (lowest – highest ceiling)")).weak());
        for line in sloped {
            ui.label(line);
        }
    }
}

/// What was asked of a roof in its editor: to remove it, to add a roof window or a PV
/// array, to remove one of its windows, and what was asked of its arrays.
#[derive(Debug, Default)]
pub struct RoofAsks {
    pub remove: bool,
    pub window: bool,
    pub pv: bool,
    pub remove_window: Option<At>,
    pub arrays: Vec<(At, ArrayAsks)>,
}

impl RoofAsks {
    /// The steps of what was asked of the roof `roof`; `at`: where a new roof window or
    /// PV array goes (the building's floor plan), otherwise where they go by default.
    pub fn steps(self, roof: RoofAt, at: Option<[f32; 2]>) -> Vec<Step> {
        if self.remove {
            return vec![Step::RemoveRoof(roof)];
        }
        let mut out = Vec::new();
        if self.window {
            out.push(Step::AddRoofWindow(roof, at));
        }
        if let Some(w) = self.remove_window {
            out.push(Step::RemoveRoofWindow(roof, w));
        }
        for (array, asks) in self.arrays {
            out.extend(asks.steps(ArrayAt { roof: Some(roof), array }));
        }
        if self.pv {
            out.push(Step::AddPvArray(Some(roof), at));
        }
        out
    }
}

/// A roof: its name, shape, the rectangle it covers, eaves, pitch, overhang and
/// thickness, its roof windows and its PV arrays with their strings. `at_click`: a new
/// window or array goes where the roof was clicked in the 3D view.
pub fn roof_editor(ui: &mut egui::Ui, r: &mut panel::Roof, k: usize, view: &PvView, at_click: bool) -> RoofAsks {
    let mut asks = RoofAsks::default();
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::TextEdit::singleline(&mut r.name).desired_width(40.0));
        egui::ComboBox::from_id_salt(("bldroof", k)).selected_text(tr(r.shape.title())).show_ui(ui, |ui| {
            for shape in RoofShape::ALL {
                ui.selectable_value(&mut r.shape, shape, tr(shape.title()));
            }
        });
        if matches!(r.shape, RoofShape::Gable | RoofShape::Shed) {
            ui.checkbox(&mut r.along_z, tr("along z")).on_hover_text(tr("The ridge (or the slope of a shed roof) runs along z instead of x"));
        }
        if r.shape == RoofShape::Shed {
            ui.checkbox(&mut r.flip, tr("low side at the rear")).on_hover_text(tr("The low eaves at the rear or left instead of the front or right"));
        }
        ui.label(tr_fmt!("ridge {} m", format!("{:.2}", roofs::ridge_height(r) / 1000.0)));
        if icons::button(ui, Icon::Delete, tr("Delete roof")).clicked() {
            asks.remove = true;
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Covers"));
        ui.add(egui::DragValue::new(&mut r.x).speed(10.0).prefix("x ").suffix(" mm"));
        ui.add(egui::DragValue::new(&mut r.z).speed(10.0).prefix("z ").suffix(" mm"));
        ui.add(egui::DragValue::new(&mut r.width).speed(10.0).range(500.0..=200_000.0).clamp_existing_to_range(false).prefix("w "));
        ui.add(egui::DragValue::new(&mut r.depth).speed(10.0).range(500.0..=200_000.0).clamp_existing_to_range(false).prefix("d ").suffix(" mm"));
    })
    .response
    .on_hover_text(tr("Rear left corner and size of the rectangle it covers (the outer walls) in the building's floor plan"));
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Eaves"));
        ui.add(egui::DragValue::new(&mut r.eaves).speed(10.0).suffix(" mm")).on_hover_text(tr("Height of the underside of the roof over the walls above the ground level of the building; below the ceiling of a level it slopes the ceilings of the rooms there"));
        if r.shape != RoofShape::Flat {
            ui.label(tr("Pitch"));
            ui.add(egui::DragValue::new(&mut r.pitch).speed(0.5).range(1.0..=75.0).clamp_existing_to_range(false).suffix(" °"));
        }
        ui.label(tr("Overhang"));
        ui.add(egui::DragValue::new(&mut r.overhang).speed(10.0).range(0.0..=3000.0).clamp_existing_to_range(false).suffix(" mm"));
        ui.label(tr("Thickness"));
        ui.add(egui::DragValue::new(&mut r.thickness).speed(5.0).range(50.0..=1000.0).clamp_existing_to_range(false).suffix(" mm"));
    });
    let (window_hint, pv_hint) = if at_click {
        (tr("Where the roof was clicked in the 3D view"), tr("With its middle where the roof was clicked in the 3D view"))
    } else {
        (tr("Halfway up the front or right slope; move it to its place"), tr("In the middle of the front or right slope, on a flat roof tilted towards the front; move it to its place"))
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(tr("Roof windows")).weak());
        if icons::text_button(ui, Icon::Plus, tr("Roof window")).on_hover_text(window_hint).clicked() {
            asks.window = true;
        }
    });
    for (w_k, w) in r.windows.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.add(egui::DragValue::new(&mut w.x).speed(10.0).prefix("x ").suffix(" mm"));
            ui.add(egui::DragValue::new(&mut w.z).speed(10.0).prefix("z ").suffix(" mm"));
            ui.add(egui::DragValue::new(&mut w.width).speed(5.0).range(200.0..=5000.0).clamp_existing_to_range(false).prefix("w "));
            ui.add(egui::DragValue::new(&mut w.length).speed(5.0).range(200.0..=5000.0).clamp_existing_to_range(false).prefix("l ").suffix(" mm"))
                .on_hover_text(tr("Width along the eaves and length up the slope"));
            if icons::button(ui, Icon::Delete, tr("Delete roof window")).clicked() {
                asks.remove_window = Some(At::new(w_k, w.id));
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(tr("PV arrays")).weak());
        if icons::text_button(ui, Icon::Plus, tr("PV array")).on_hover_text(pv_hint).clicked() {
            asks.pv = true;
        }
    });
    asks.arrays = pv_arrays(ui, &mut r.solar, false, view);
    asks
}

pub fn links_section(ui: &mut egui::Ui, prj: &Project, site: &mut Layout, st: &mut BuildingsUi, steps: &mut Vec<Step>) {
    ui.label(RichText::new(tr("Links between buildings")).strong());
    let choices = entry_choices(prj);
    let poses = panel::site_poses(prj);
    let lengths: Vec<Option<f32>> = prj.layout.site_links.iter().map(|l| bld::site_link_length(prj, &poses, l)).collect();
    if !site.site_links.is_empty() {
        egui::ScrollArea::horizontal().id_salt("bldlinks_scroll").show(ui, |ui| {
            egui::Grid::new("bldlinks").num_columns(6).striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
                for t in [tr("Name"), tr("Kind"), tr("From"), tr("To"), tr("Length"), ""] {
                    ui.label(RichText::new(t).weak());
                }
                ui.end_row();
                for (k, l) in site.site_links.iter_mut().enumerate() {
                    ui.add(egui::TextEdit::singleline(&mut l.name).desired_width(50.0));
                    egui::ComboBox::from_id_salt(("bldlinkkind", k)).selected_text(l.kind.title()).show_ui(ui, |ui| {
                        for kind in LinkKind::ALL {
                            ui.selectable_value(&mut l.kind, kind, kind.title());
                        }
                    });
                    ui.label(entry_label(&choices, l.a));
                    ui.label(entry_label(&choices, l.b));
                    ui.horizontal(|ui| {
                        let mut given = l.length > 0.0;
                        if ui.checkbox(&mut given, tr("given")).on_hover_text(tr("Otherwise along its way from entry to entry")).changed() {
                            l.length = if given { lengths[k].unwrap_or(1000.0).round() } else { 0.0 };
                        }
                        if given {
                            ui.add(egui::DragValue::new(&mut l.length).speed(100.0).range(1.0..=10_000_000.0).clamp_existing_to_range(false).suffix(" mm"));
                        } else {
                            ui.label(lengths[k].map_or_else(|| tr("unknown").to_string(), |v| format!("{:.1} m", v / 1000.0)));
                        }
                    });
                    if icons::button(ui, Icon::Delete, tr("Delete link")).clicked() {
                        steps.push(Step::RemoveLink(At::new(k, l.id)));
                    }
                    ui.end_row();
                }
            });
        });
    }
    if choices.len() < 2 {
        ui.weak(tr("A link joins two building entries: add building entries to the outer walls of rooms in different buildings (Layout space › Building entry)."));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for (id_source, value) in [("from", &mut st.link.0), ("to", &mut st.link.1)] {
            egui::ComboBox::from_id_salt(("bldnewlink", id_source)).selected_text(entry_label(&choices, *value)).width(180.0).show_ui(ui, |ui| {
                for (id, label) in &choices {
                    ui.selectable_value(value, *id, label.as_str());
                }
            });
        }
        egui::ComboBox::from_id_salt("bldnewlinkkind").selected_text(st.kind.title()).show_ui(ui, |ui| {
            for kind in LinkKind::ALL {
                ui.selectable_value(&mut st.kind, kind, kind.title());
            }
        });
        if icons::text_button(ui, Icon::Plus, tr("Link")).on_hover_text(tr("Cables, tubes and pipes are routed through it from one building to the other")).clicked() {
            steps.push(Step::AddLink { from: st.link.0, to: st.link.1, kind: st.kind });
        }
    });
}

/// The site plan: the rooms of all buildings seen from above (those of the level shown
/// highlighted), the shafts, the stairs reaching the level shown, the roofs with their
/// windows and the links between the buildings, the floor plan on paper under the level
/// shown and its installation. The tab of the floor plans on paper and of the
/// installation show their settings above it, for a level (the first one when all were
/// shown); gives the level a floor plan file is to be opened for.
#[allow(clippy::too_many_arguments)]
pub fn site_plan_section(ui: &mut egui::Ui, prj: &Project, st: &mut BuildingsUi, an: &openecraft_core::analysis::Analysis, folder: Option<&std::path::Path>, ref_action: &mut Option<super::ref_drawings_ui::RefAction>, steps: &mut Vec<Step>, changes: &mut Vec<Change>) -> Option<u64> {
    let layout = &prj.layout;
    let b = layout.buildings.get(st.sel)?;
    let one_level = matches!(st.tab, Tab::FloorPlan | Tab::Installation);
    if one_level && !b.levels.iter().any(|l| l.id == st.level) {
        st.level = b.levels.first().map_or(0, |l| l.id);
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Site plan")).strong());
        let shown = b.levels.iter().find(|l| l.id == st.level).map_or_else(|| tr("All levels").to_string(), |l| l.name.clone());
        egui::ComboBox::from_id_salt("bldplanlevel").selected_text(shown).show_ui(ui, |ui| {
            if !one_level {
                ui.selectable_value(&mut st.level, 0, tr("All levels"));
            }
            for l in &b.levels {
                ui.selectable_value(&mut st.level, l.id, l.name.as_str());
            }
        });
        if st.tab == Tab::Installation && st.level != 0 && ui.button(tr("New installation plan page")).on_hover_text(tr("A page with the installation plan of this level for printing and the PDF export")).clicked() {
            steps.push(Step::InstallationPage(st.level));
        }
    });

    let mut open = None;
    match st.tab {
        Tab::FloorPlan if st.level != 0 => {
            if st.floor.section(ui, prj, st.level, steps, changes) {
                open = Some(st.level);
            }
            ui.separator();
            *ref_action = super::ref_drawings_ui::section(ui, prj, openecraft_core::ref_drawing::Owner::Level(st.level), folder);
            ui.separator();
        }
        Tab::Installation if st.level != 0 => {
            st.inst.section(ui, prj, an, steps);
            ui.separator();
        }
        _ => {}
    }
    // Clicks are for the floor plan's points in its tab, for the installation in its.
    let installing = st.tab == Tab::Installation && st.level != 0 && st.inst.picking();
    if st.tab != Tab::FloorPlan {
        st.floor.stop_picking();
    }
    let (resp, size) = st.floor.site_plan(ui, prj, st.sel, st.level, installing);
    if st.level != 0 {
        if installing {
            st.inst.overlay(ui, prj, &resp, size, st.sel, st.level, steps);
        } else {
            st.inst.paint(ui, prj, an, size, st.sel, st.level);
        }
    }
    st.floor.take_area(prj, st.level, steps);
    open
}


/// Metres with one decimal.
pub fn metres(mm: f32) -> String {
    format!("{:.1} m", mm / 1000.0)
}

/// A row of the properties of a PV array: its name and its value.
pub fn row(ui: &mut egui::Ui, name: &str, value: impl Into<egui::WidgetText>) {
    ui.label(RichText::new(name).weak());
    ui.label(value);
    ui.end_row();
}

/// Everything about the PV array at `at`: where it is, its modules and power, its
/// mounting with its material, its earthing, its strings with their values and the
/// lengths of their leads, and its problems; whether a string is to be added.
#[allow(clippy::too_many_lines)]
pub fn pv_summary(ui: &mut egui::Ui, prj: &Project, at: solar::ArrayRef) -> bool {
    let (Some(on), Some(a)) = (solar::support(&prj.layout, at.roof), solar::array(&prj.layout, at)) else { return false };
    let place = solar::place_name(&prj.layout, on);
    let part = prj.parts.iter().chain(openecraft_core::parts::catalog()).find(|p| p.number == a.module);
    let poses = panel::site_poses(prj);
    let cabling = solar::cabling::cabling(prj, &poses, on, a);
    let geometry = on.geometry(a);
    let ground = a.mounting == PvMounting::Ground;
    let placed = |tag: &str| -> String {
        if tag.is_empty() {
            return tr("None").to_string();
        }
        match solar::cabling::placed_device(prj, &poses, tag) {
            Some((e, _)) => tr_fmt!("{} in {}", tag, prj.layout.enclosures[e].name),
            None if prj.devices.contains_key(tag) => tr_fmt!("{} (not placed in the layout)", tag),
            None => tr_fmt!("{} (no such device)", tag),
        }
    };
    ui.label(RichText::new(tr("Array")).strong());
    egui::Grid::new(("pvprops", a.id)).num_columns(2).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
        row(ui, tr("Name"), a.name.as_str());
        match on {
            solar::Support::Roof(b, r) => {
                row(ui, tr("Building"), if b.description.is_empty() { b.name.clone() } else { format!("{} – {}", b.name, b.description) });
                let roof = if r.name.is_empty() { tr(r.shape.title()).to_string() } else { format!("{} ({})", r.name, tr(r.shape.title())) };
                row(ui, tr("Roof"), roof);
            }
            solar::Support::Ground => row(ui, tr("Plot"), if prj.layout.plot.name.is_empty() { tr("Freestanding").to_string() } else { tr_fmt!("{}, freestanding", prj.layout.plot.name) }),
        }
        row(ui, tr("Middle"), format!("x {:.0} mm, z {:.0} mm", a.x, a.z));
        let n = solar::module_count(a);
        let orientation = if a.landscape { tr("landscape") } else { tr("portrait") };
        if ground {
            row(ui, tr("Modules"), tr_fmt!("{} rows of tables of {} × {} = {}, {}", a.rows, a.columns, a.stack, n, orientation));
        } else {
            row(ui, tr("Modules"), tr_fmt!("{} × {} = {}, {}", a.columns, a.rows, n, orientation));
        }
        if let Some(kw) = solar::peak_power(prj, a) {
            row(ui, tr("Peak power"), format!("{kw:.2} kWp"));
        }
        let area = n as f32 * a.module_width * a.module_length / 1e6;
        row(ui, tr("Module area"), format!("{area:.1} m²"));
        if let (Some(g), solar::Support::Roof(..)) = (&geometry, on) {
            let pitch = g.plane.slope().atan().to_degrees();
            row(ui, tr("Roof pitch"), format!("{pitch:.0}°"));
        }
    });
    ui.add_space(6.0);
    ui.label(RichText::new(tr("Module")).strong());
    egui::Grid::new(("pvpropsmodule", a.id)).num_columns(2).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
        row(ui, tr("Part number"), a.module.as_str());
        if let Some(p) = part {
            if !p.manufacturer.is_empty() {
                row(ui, tr("Manufacturer"), p.manufacturer.as_str());
            }
            row(ui, tr("Description"), p.description.as_str());
        }
        if let Some(w) = solar::module_power(prj, a) {
            row(ui, tr("Power"), format!("{w:.0} Wp"));
        }
        row(ui, tr("Size"), format!("{:.0} × {:.0} × {:.0} mm", a.module_width, a.module_length, a.module_height));
        if let Some(m) = solar::strings::module_data(prj, &a.module) {
            row(ui, tr("Open-circuit voltage"), format!("{:.1} V", m.voc));
            row(ui, tr("Short-circuit current"), format!("{:.2} A", m.isc));
            row(ui, tr("Voltage at maximum power"), format!("{:.1} V", m.vmp));
            row(ui, tr("Current at maximum power"), format!("{:.2} A", m.imp));
        }
    });
    ui.add_space(6.0);
    ui.label(RichText::new(tr("Mounting")).strong());
    egui::Grid::new(("pvpropsmount", a.id)).num_columns(2).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
        row(ui, tr("Mounting"), tr(a.mounting.title()));
        if a.mounting.is_tilted() {
            row(ui, tr("Tilt"), format!("{:.0}°", a.tilt));
            row(ui, tr("Facing"), format!("{:.0}°", a.azimuth));
            if ground {
                row(ui, tr("Lower edge"), format!("{:.0} mm", a.clearance));
                row(ui, tr("Post distance"), format!("{:.0} mm", a.span));
                if let Some(g) = &geometry {
                    row(ui, tr("Posts"), g.posts.len().to_string());
                }
            } else {
                row(ui, tr("Ballast"), format!("{:.0} kg", a.ballast));
            }
        } else {
            row(ui, tr("Hook distance"), format!("{:.0} mm", a.span));
        }
        row(ui, tr("Mounting system"), if a.system.is_empty() { tr("Generic").to_string() } else { a.system.clone() });
        if let Some(g) = &geometry {
            row(ui, tr("Earthing points"), g.earth.len().to_string());
        }
        row(ui, tr("Earthing busbar"), placed(&a.earthing));
        row(ui, tr("Generator junction box"), placed(&a.combiner));
        if let Some(l) = cabling.iter().find(|l| l.lead == solar::cabling::Lead::Earth) {
            row(ui, tr("Earthing conductor"), metres(vec3::path_length(&l.points)));
        }
        if !a.device.is_empty() {
            row(ui, tr("Device"), a.device.as_str());
        }
    });
    ui.add_space(4.0);
    egui::Grid::new(("pvpropsmaterial", a.id)).num_columns(3).striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
        ui.label(RichText::new(tr("Part number")).weak());
        ui.label(RichText::new(tr("Description")).weak());
        ui.label(RichText::new(tr("Quantity")).weak());
        ui.end_row();
        for (number, qty) in solar::material(prj, a) {
            let desc = prj.parts.iter().chain(openecraft_core::parts::catalog()).find(|p| p.number == number).map_or("", |p| p.description.as_str());
            ui.label(number.as_str());
            ui.add(egui::Label::new(desc).truncate()).on_hover_text(desc);
            ui.label(if qty.fract() == 0.0 { format!("{qty:.0}") } else { format!("{qty:.2}") });
            ui.end_row();
        }
    });
    ui.add_space(6.0);
    let mut add_string = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Strings")).strong());
        if icons::text_button(ui, Icon::Plus, tr("String")).on_hover_text(tr("The modules no string takes yet in series, on the first inverter")).clicked() {
            add_string = true;
        }
    });
    if a.strings.is_empty() {
        ui.weak(tr("No string yet: the modules are not connected."));
    } else {
        let m = solar::strings::module_data(prj, &a.module);
        egui::Grid::new(("pvpropsstrings", a.id)).num_columns(6).striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
            for h in [tr("Name"), tr("Modules"), tr("Inverter"), tr("Voltage"), tr("Current"), tr("DC leads")] {
                ui.label(RichText::new(h).weak());
            }
            ui.end_row();
            for (si, s) in a.strings.iter().enumerate() {
                ui.label(s.name.as_str());
                ui.label(format!("{} × {}", s.series, s.parallel));
                ui.label(format!("{}  MPPT {}", placed(&s.inverter), s.mppt));
                match m {
                    Some(m) => {
                        let v = solar::strings::values(&m, &prj.layout.pv_design, s);
                        ui.label(format!("{:.0} / {:.0} / {:.0} V", v.voc_max, v.vmp_mean, v.vmp_min)).on_hover_text(tr("Highest voltage (open circuit at the lowest temperature), mean and lowest voltage (at maximum power at the mean and the highest temperature), current at maximum power, peak power"));
                        ui.label(format!("{:.1} A", v.imp));
                    }
                    None => {
                        ui.label("–");
                        ui.label("–");
                    }
                }
                let leads: f32 = cabling.iter().filter(|l| l.string == Some(si) && !l.to.is_empty() && matches!(l.lead, solar::cabling::Lead::Plus | solar::cabling::Lead::Minus)).map(|l| vec3::path_length(&l.points)).sum();
                ui.label(metres(leads)).on_hover_text(tr("Plus and minus leads from the modules to the inverter"));
                ui.end_row();
            }
        });
    }
    // Its problems: those of the arrays naming its place and it; of a freestanding one
    // also lying outside the plot boundary.
    let mut issues: Vec<String> = solar::problems(prj).into_iter().chain(solar::strings::problems(prj)).map(|i| i.message()).filter(|m| m.contains(place.as_str()) && m.contains(a.name.as_str())).collect();
    if at.roof.is_none() && plot::outside(prj).contains(&plot::Standing::PvArray(at.index)) {
        issues.push(tr_fmt!("The freestanding PV array {} stands outside the plot boundary", a.name));
    }
    if !issues.is_empty() {
        ui.add_space(6.0);
        for m in issues {
            ui.colored_label(crate::style::warning(), m);
        }
    }
    add_string
}

/// The parts of the project and the catalog of `subgroup` (whose technical value
/// `Mounting` is `mounting` where given): their numbers and descriptions.
pub fn parts_of(prj: &Project, subgroup: &str, mounting: Option<&str>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for p in prj.parts.iter().chain(openecraft_core::parts::catalog()) {
        let fits = p.subgroup == subgroup && mounting.is_none_or(|m| p.tech_value("Mounting").is_some_and(|v| v.trim().eq_ignore_ascii_case(m)));
        if fits && !out.iter().any(|x| x.0 == p.number) {
            out.push((p.number.clone(), p.description.clone()));
        }
    }
    out
}

/// A choice of a part: empty for the one chosen automatically (`auto`, shown).
pub fn part_combo(ui: &mut egui::Ui, id_source: impl std::hash::Hash + std::fmt::Debug, value: &mut String, auto: &str, parts: &[(String, String)]) {
    let shown = if value.is_empty() { tr_fmt!("Automatic: {}", auto) } else { value.clone() };
    egui::ComboBox::from_id_salt(id_source).selected_text(shown).width(230.0).show_ui(ui, |ui| {
        ui.selectable_value(value, String::new(), tr_fmt!("Automatic: {}", auto));
        for (n, d) in parts {
            ui.selectable_value(value, n.clone(), n.as_str()).on_hover_text(d.as_str());
        }
    });
}

/// A choice of a material.
pub fn material_combo(ui: &mut egui::Ui, id_source: impl std::hash::Hash + std::fmt::Debug, value: &mut Option<panel::Material>, current: panel::Material) {
    egui::ComboBox::from_id_salt(id_source).selected_text(tr(current.title())).width(230.0).show_ui(ui, |ui| {
        for m in panel::Material::ALL {
            if ui.selectable_label(current == m, tr(m.title())).clicked() {
                *value = Some(m);
            }
        }
    });
}

/// The material list of `rows` (part, quantity, description).
pub fn material_rows(ui: &mut egui::Ui, id_source: impl std::hash::Hash + std::fmt::Debug, rows: &[(String, f32, String)]) {
    egui::Grid::new(id_source).num_columns(3).striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
        ui.label(RichText::new(tr("Part number")).weak());
        ui.label(RichText::new(tr("Description")).weak());
        ui.label(RichText::new(tr("Quantity")).weak());
        ui.end_row();
        for (number, qty, desc) in rows {
            ui.label(number.as_str());
            ui.add(egui::Label::new(desc.as_str()).truncate()).on_hover_text(desc.as_str());
            ui.label(if qty.fract() == 0.0 { format!("{qty:.0}") } else { format!("{qty:.2}") });
            ui.end_row();
        }
    });
}
