//! The panes of the lighting area: the lighting view with the results of the rooms, which
//! are calculated beside the window, the data of the room, luminaire, piece of furniture,
//! task area, observer or escape route picked in it and the table of the rooms, their
//! task areas and their observers with the values asked for and reached, and below them
//! the emergency lighting: escape routes, open areas, high-risk task areas, and the daylight of the
//! rooms that ask for a daylight factor; and the pane of the daylight of the rooms over
//! the year of weather of the plot. A pane takes the session
//! and the state of the area; what it writes is a command of the plugin `lighting`.

use crate::session::Session;
use egui::RichText;
use openecraft_api::Plugins;
use openecraft_canvas::lighting_ui::{Action, LightingUi, Picked};
use openecraft_core::engine::Origin;
use openecraft_core::lighting::arrange;
use openecraft_core::lighting::daylight::{self, Pane as Glass};
use openecraft_core::lighting::emergency::{self, EscapeRoute, RouteResult};
use openecraft_core::lighting::furniture::{self, Obstruction, TaskArea};
use openecraft_core::lighting::glare::{self, Observer};
use openecraft_core::lighting::report::{self, EmergencyRow, Verdict};
use openecraft_core::lighting::year::Year;
use openecraft_core::lighting::{self, blind, isolines, sky, sun, weather, window_glare, Calculation, RoomLighting, SceneKind, Source};
use openecraft_core::model::lighting::{Blind, BlindKind, Daylight, Moment};
use openecraft_core::model::Project;
use openecraft_core::panel;
use openecraft_core::render::lighting_plan::{self as plan, RoomMap};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_session::lighting::{Both, How, Results, Shown, YearShown, Years};
use serde_json::{json, Map, Value};

/// What of a luminaire the pane changes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placing {
    /// Its middle in the floor plan of its room, mm.
    at: [f32; 2],
    suspension: f32,
    turn: f32,
    /// Luminous flux of its emergency unit, lm; 0: none.
    unit: f32,
}

/// Values of the data pane that are not in the project yet (a field is being dragged).
#[derive(Clone, Debug, PartialEq)]
enum Edit {
    /// A room by its id.
    Room(u64, RoomLighting),
    /// A luminaire by its item.
    Luminaire(u64, Placing),
    /// A piece of furniture by its id.
    Furniture(u64, Obstruction),
    /// A task area by its id.
    TaskArea(u64, TaskArea),
    /// An observer by its id.
    Observer(u64, Observer),
    /// An escape route by its id.
    Route(u64, EscapeRoute),
    /// A window by its id: what its glass lets through and the share of its frame.
    Glazing(u64, [f32; 2]),
    /// The blind of a window by its id.
    Blind(u64, Blind),
    /// The daylight of the plot.
    Daylight(Daylight),
}

/// What the list of what stands in a room was asked for.
enum Ask {
    Pick(Picked),
    /// A piece of furniture of this kind.
    Furniture(&'static str),
    TaskArea,
    Observer,
}

/// What a field of luminaires is arranged with in the pane of a room.
#[derive(Default)]
struct FieldChoice {
    /// Part number of the luminaire; empty: the first of the list.
    part: String,
    /// The luminaires on the ceiling stay.
    keep: bool,
    /// The luminaires to choose from, as of a revision of the project.
    parts: Option<(u64, Vec<(String, String)>)>,
    /// The room of the last field (its id) and what it gave.
    done: Option<(u64, String)>,
}

/// The state of the lighting area.
#[derive(Default)]
pub struct LightingPanes {
    pub view: LightingUi,
    pub results: Results,
    /// The rooms in emergency operation: those the emergency lighting is asked of, and
    /// all rooms shown while the view shows the emergency lighting.
    pub emergency: Results,
    /// The rooms by day: those a daylight factor is asked of, and all rooms shown while
    /// the view shows the daylight factor.
    pub daylight: Results,
    /// The rooms with their luminaires and the daylight together, while the view shows them so.
    pub both: Both,
    /// The rooms under the sun and the sky of the moment of the plot, while the view
    /// shows them so.
    pub moment: Results,
    /// The moment as the menu of the ribbon has it while a field of it is dragged.
    moment_edit: Option<Moment>,
    /// The hours of sun of a room on the day of the moment: the history revision and
    /// the room they are of.
    sun_hours: Option<((u64, u64), Option<f64>)>,
    /// The daylight of the rooms over the year of weather of the plot, asked for while
    /// the view shows it or the pane of the year is open.
    pub years: Years,
    /// The history revision the years were asked for.
    year_rev: Option<u64>,
    /// The sum of the year of weather of the plot, and the history revision it is of.
    weather: Option<(u64, Option<weather::Summary>)>,
    /// The escape routes with their light in emergency operation.
    pub routes: Vec<RouteResult>,
    /// The history revision the results were asked for, and the scene the view showed then.
    rev: Option<(u64, SceneKind)>,
    edit: Option<Edit>,
    field: FieldChoice,
}

impl LightingPanes {
    /// Has every room calculated whose result is not of its present state, and takes the
    /// results that are ready.
    pub fn refresh(&mut self, session: &Session, ctx: &egui::Context) {
        let scene = self.view.show.scene;
        let rev = (session.history.rev, scene);
        if self.rev == Some(rev) {
            self.results.poll();
            self.emergency.poll();
            self.daylight.poll();
            self.moment.poll();
        } else {
            self.calculate(session, ctx, scene);
            self.rev = Some(rev);
        }
        if scene == SceneKind::WithDaylight {
            self.both.update(&self.results, &self.daylight, session.prj.layout.daylight.outside);
        } else {
            self.both.clear();
        }
        if matches!(scene, SceneKind::Autonomy | SceneKind::SunHours) {
            self.refresh_years(session, ctx);
        }
    }

    /// Has the year of every room calculated that has none of its present state, and
    /// takes the years that are ready: beside the window where there are threads, a
    /// step with each frame where there are none.
    pub fn refresh_years(&mut self, session: &Session, ctx: &egui::Context) {
        let rev = session.history.rev;
        if self.year_rev == Some(rev) {
            self.years.poll();
        } else {
            let prj: &Project = &session.prj;
            let rooms = panel::rooms(&prj.layout);
            self.years.keep(&rooms.iter().map(|&ri| prj.layout.enclosures[ri].id).collect());
            let runner = crate::jobs::runner(ctx);
            self.years.update(if openecraft_ui::io::threads() { How::Beside(&runner) } else { How::Steps }, prj, &rooms);
            self.year_rev = Some(rev);
        }
        if self.years.running() > 0 && !openecraft_ui::io::threads() {
            ctx.request_repaint();
        }
    }

    /// The sum of the year of weather of the plot.
    fn weather_sum(&mut self, session: &Session) -> Option<weather::Summary> {
        let rev = session.history.rev;
        if self.weather.is_none_or(|w| w.0 != rev) {
            self.weather = Some((rev, session.prj.layout.weather.as_ref().and_then(weather::summary)));
        }
        self.weather.and_then(|w| w.1)
    }

    /// Starts the calculation of every room whose result is not of its present state.
    fn calculate(&mut self, session: &Session, ctx: &egui::Context, scene: SceneKind) {
        let prj: &Project = &session.prj;
        let rooms = panel::rooms(&prj.layout);
        let ids = |rooms: &[usize]| rooms.iter().map(|&ri| prj.layout.enclosures[ri].id).collect();
        self.results.keep(&ids(&rooms));
        self.results.update(Some(&crate::jobs::runner(ctx)), prj, &rooms);
        let failed = if scene == SceneKind::Emergency { rooms.clone() } else { emergency::rooms(prj) };
        self.emergency.keep(&ids(&failed));
        self.emergency.update_emergency(Some(&crate::jobs::runner(ctx)), prj, &failed);
        let by_day = if matches!(scene, SceneKind::Daylight | SceneKind::WithDaylight) { rooms } else { daylight::rooms(prj) };
        self.daylight.keep(&ids(&by_day));
        self.daylight.update_daylight(Some(&crate::jobs::runner(ctx)), prj, &by_day);
        // At the moment of the plot only while the view shows the rooms so.
        let at_moment = if scene == SceneKind::Moment { panel::rooms(&prj.layout) } else { Vec::new() };
        self.moment.keep(&ids(&at_moment));
        self.moment.update_moment(Some(&crate::jobs::runner(ctx)), prj, &at_moment);
        self.routes = emergency::routes(prj);
    }

    /// Another project is in front: its rooms are looked at anew, nothing typed is kept.
    pub fn follow_project(&mut self) {
        self.rev = None;
        self.year_rev = None;
        self.weather = None;
        self.edit = None;
        self.moment_edit = None;
        self.sun_hours = None;
        self.field.parts = None;
        self.field.done = None;
    }

    /// A room is picked: a field of luminaires can be arranged in it.
    pub fn can_arrange(&self) -> bool {
        matches!(self.view.picked, Some(Picked::Room(_)))
    }

    /// The luminaires a field can be made of, read again when the project changed.
    fn field_parts(&mut self, session: &Session) -> &[(String, String)] {
        let rev = session.history.rev;
        if self.field.parts.as_ref().is_none_or(|p| p.0 != rev) {
            self.field.parts = Some((rev, arrange::parts(&session.prj)));
        }
        self.field.parts.as_ref().map_or(&[], |p| &p.1)
    }

    /// The luminaire a field is made of: the one chosen, else the first of the list.
    fn field_part(&mut self, session: &Session) -> Option<String> {
        let chosen = self.field.part.clone();
        let parts = self.field_parts(session);
        parts.iter().find(|p| p.0 == chosen).or(parts.first()).map(|p| p.0.clone())
    }

    /// Puts the smallest field of the luminaire chosen that reaches what the room picked
    /// asks for on its ceiling. Gives the message of a command that failed.
    pub fn arrange(&mut self, session: &mut Session, plugins: &Plugins) -> Option<String> {
        let Some(Picked::Room(id)) = self.view.picked else {
            return Some(tr("Pick a room in the lighting view first").to_string());
        };
        let name = session.prj.layout.enclosures[room_index(&session.prj, id)?].name.clone();
        let Some(part) = self.field_part(session) else {
            return Some(tr("No luminaire for the ceiling with a light distribution or a luminous flux is known").to_string());
        };
        self.field.done = None;
        match run(session, plugins, "arrange_luminaires", json!({ "room": name, "part": part, "keep": self.field.keep })) {
            Ok(out) => {
                let number = |key: &str, digits: usize| format!("{:.*}", digits, out[key].as_f64().unwrap_or(0.0));
                let (n, columns, rows) = (number("luminaires", 0), number("columns", 0), number("rows", 0));
                let text = if out["reached"].as_bool() == Some(true) {
                    tr_fmt!("Luminaires: {} ({} × {}), {} lx on average, uniformity {}", n, columns, rows, number("average", 0), number("uniformity", 2))
                } else {
                    tr_fmt!("Luminaires: {} ({} × {}), {} lx on average, but the uniformity is only {}", n, columns, rows, number("average", 0), number("uniformity", 2))
                };
                self.field.done = Some((id, text));
                None
            }
            Err(e) => Some(e),
        }
    }

    /// A room or something in a room is picked: furniture and task areas go into that room.
    pub fn can_furnish(&self) -> bool {
        self.view.picked.and_then(Picked::room).is_some()
    }

    /// The room picked, or that of what is picked: its id and name.
    fn furnished(&self, session: &Session) -> Result<(u64, String), String> {
        let room = self.view.picked.and_then(Picked::room).and_then(|id| Some((id, room_index(&session.prj, id)?)));
        room.map(|(id, ri)| (id, session.prj.layout.enclosures[ri].name.clone())).ok_or_else(|| tr("Pick a room in the lighting view first").to_string())
    }

    /// Puts a piece of furniture of kind `kind` into the room picked, at a free place
    /// near its middle, and picks it. Gives the message of a command that failed.
    pub fn add_furniture(&mut self, session: &mut Session, plugins: &Plugins, kind: &str) -> Option<String> {
        let added = self.furnished(session).and_then(|(room, name)| Ok((room, run(session, plugins, "add_furniture", json!({ "room": name, "kind": kind }))?)));
        match added {
            Ok((room, out)) => {
                self.view.picked = out["id"].as_u64().map(|id| Picked::Furniture(room, id));
                None
            }
            Err(e) => Some(e),
        }
    }

    /// Adds a task area to the room picked – on top of the piece of furniture picked,
    /// else in the middle of the room – and picks it. Gives the message of a command that
    /// failed.
    pub fn add_task_area(&mut self, session: &mut Session, plugins: &Plugins) -> Option<String> {
        let on = match self.view.picked {
            Some(Picked::Furniture(_, id)) => json!(id),
            _ => Value::Null,
        };
        let added = self.furnished(session).and_then(|(room, name)| {
            let mut args = json!({ "room": name });
            if !on.is_null() {
                args["on"] = on;
            }
            Ok((room, run(session, plugins, "add_task_area", args)?))
        });
        match added {
            Ok((room, out)) => {
                self.view.picked = out["id"].as_u64().map(|id| Picked::TaskArea(room, id));
                None
            }
            Err(e) => Some(e),
        }
    }

    /// Puts an observer into the middle of the room picked – seated, looking along x –
    /// and picks it. Gives the message of a command that failed.
    pub fn add_observer(&mut self, session: &mut Session, plugins: &Plugins) -> Option<String> {
        let added = self.furnished(session).and_then(|(room, name)| Ok((room, run(session, plugins, "add_observer", json!({ "room": name }))?)));
        match added {
            Ok((room, out)) => {
                self.view.picked = out["id"].as_u64().map(|id| Picked::Observer(room, id));
                None
            }
            Err(e) => Some(e),
        }
    }

    /// Adds an escape route to the level of the room picked – from the middle of the
    /// room to its door – and picks it: its points are dragged from there. Gives the
    /// message of a command that failed.
    pub fn add_escape_route(&mut self, session: &mut Session, plugins: &Plugins) -> Option<String> {
        let added = self.furnished(session).and_then(|(_, name)| run(session, plugins, "add_escape_route", json!({ "room": name })));
        match added {
            Ok(out) => {
                if let Some(id) = out["id"].as_u64() {
                    self.view.show_route(&session.prj, id);
                }
                None
            }
            Err(e) => Some(e),
        }
    }

    /// A piece of furniture, a task area, an observer or an escape route is picked:
    /// Delete takes it out of its room or off its level.
    pub fn can_delete(&self) -> bool {
        matches!(self.view.picked, Some(Picked::Furniture(..) | Picked::TaskArea(..) | Picked::Observer(..) | Picked::Route(..)))
    }

    /// Takes the piece of furniture, the task area or the observer picked out of its
    /// room and picks the room. Gives the message of a command that failed.
    pub fn delete_picked(&mut self, session: &mut Session, plugins: &Plugins) -> Option<String> {
        let (command, room, id) = match self.view.picked {
            Some(Picked::Furniture(room, id)) => ("delete_furniture", Some(room), id),
            Some(Picked::TaskArea(room, id)) => ("delete_task_area", Some(room), id),
            Some(Picked::Observer(room, id)) => ("delete_observer", Some(room), id),
            Some(Picked::Route(_, id)) => ("delete_escape_route", None, id),
            _ => return None,
        };
        let error = run(session, plugins, command, json!({ "id": id })).err();
        if error.is_none() {
            self.view.picked = room.map(Picked::Room);
            self.edit = None;
        }
        error
    }

    /// Stops the running calculations, or starts those again that were stopped.
    pub fn toggle_calculation(&mut self) {
        if self.results.running() + self.emergency.running() + self.daylight.running() + self.moment.running() + self.years.running() > 0 {
            self.results.stop();
            self.emergency.stop();
            self.daylight.stop();
            self.moment.stop();
            self.years.stop();
        } else {
            self.results.restart();
            self.emergency.restart();
            self.daylight.restart();
            self.moment.restart();
            self.years.restart();
            self.rev = None;
            self.year_rev = None;
        }
    }

    /// Shows the rooms in scene `scene`, or as usual again when they are shown in it.
    pub fn toggle_scene(&mut self, scene: SceneKind) {
        let show = &mut self.view.show;
        show.scene = if show.scene == scene { SceneKind::Normal } else { scene };
    }

    /// Every room is calculated or being calculated: none waits for Calculate.
    pub fn calculating(&self) -> bool {
        !self.results.stopped() && !self.emergency.stopped() && !self.daylight.stopped() && !self.moment.stopped() && !self.years.stopped()
    }

    /// Another project: nothing of the one before is left.
    pub fn clear(&mut self) {
        let show = self.view.show;
        *self = LightingPanes::default();
        self.view.show = show;
    }
}

/// Runs a command of the plugin `lighting` on the project.
fn run(session: &mut Session, plugins: &Plugins, name: &str, args: Value) -> Result<Value, String> {
    let command = plugins.command(name).ok_or_else(|| tr("The plugin of the lighting calculation is switched off").to_string())?;
    session.run_command(plugins, command, Origin::Editor, args.as_object().unwrap_or(&Map::new()))
}

/// A number for a command: without the noise of an `f32`.
fn number(v: f32) -> Value {
    json!((f64::from(v) * 1000.0).round() / 1000.0)
}

fn room_index(prj: &Project, id: u64) -> Option<usize> {
    prj.layout.enclosures.iter().position(|e| e.id == id && e.is_room())
}

/// The rooms the view shows that have a result, each with it: that of the scene the
/// view shows.
fn shown_rooms(prj: &Project, st: &LightingPanes) -> Vec<(usize, Shown)> {
    let of = |room: u64| match st.view.show.scene {
        SceneKind::Normal => st.results.get(room),
        SceneKind::Emergency => st.emergency.get(room),
        SceneKind::Daylight => st.daylight.get(room),
        SceneKind::WithDaylight => st.both.get(room),
        SceneKind::Moment => st.moment.get(room),
        scene @ (SceneKind::Autonomy | SceneKind::SunHours) => st.years.map(room, scene),
    };
    st.view.rooms(prj).into_iter().filter_map(|ri| Some((ri, of(prj.layout.enclosures[ri].id)?))).collect()
}

/// The lighting view of the level chosen. Gives the message of a command that failed.
pub fn lighting_view_pane(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui) -> Option<String> {
    st.refresh(session, ui.ctx());
    let prj: &Project = &session.prj;
    st.view.settle(prj);
    let shown = shown_rooms(prj, st);
    let maps: Vec<RoomMap> = shown.iter().map(|(ri, s)| RoomMap { room: *ri, result: &s.result, current: s.current }).collect();
    let (command, key, id, x, z) = match st.view.show(ui, prj, &maps, &st.routes)? {
        Action::Delete => return st.delete_picked(session, plugins),
        Action::MoveRoutePoint { id, index, x, z } => return run(session, plugins, "set_escape_route", json!({ "id": id, "point": index + 1, "x": number(x.round()), "z": number(z.round()) })).err(),
        Action::AddRoutePoint { id, after, x, z } => return run(session, plugins, "set_escape_route", json!({ "id": id, "insert": after + 1, "x": number(x.round()), "z": number(z.round()) })).err(),
        Action::Move { item, x, z } => ("set_luminaire", "item", item, x, z),
        Action::MoveFurniture { id, x, z } => ("set_furniture", "id", id, x, z),
        Action::MoveTaskArea { id, x, z } => ("set_task_area", "id", id, x, z),
        Action::MoveObserver { id, x, z } => ("set_observer", "id", id, x, z),
    };
    let mut args = Map::new();
    args.insert(key.into(), json!(id));
    args.insert("x".into(), number(x.round()));
    args.insert("z".into(), number(z.round()));
    run(session, plugins, command, Value::Object(args)).err()
}

/// The kinds of furniture, for the menu of the ribbon: a click puts one into the room
/// picked. Gives the message of a command that failed.
pub fn lighting_furniture_menu(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui) -> Option<String> {
    let mut error = None;
    if !st.can_furnish() {
        ui.label(tr("Pick a room in the lighting view first"));
    }
    for kind in furniture::PRESETS {
        let size = tr_fmt!("{} × {} × {} mm", kind.size[0], kind.size[1], kind.size[2]);
        if ui.add_enabled(st.can_furnish(), egui::Button::new(tr(kind.name))).on_hover_text(size).clicked() {
            error = st.add_furniture(session, plugins, kind.key);
            ui.close();
        }
    }
    error
}

/// The blinds of the room picked, for the menu of the ribbon: a common blind for all of
/// its windows, all of them down or up, or none. Gives the message of a command that
/// failed.
pub fn lighting_blinds_menu(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui) -> Option<String> {
    let room = st.furnished(session).ok();
    if room.is_none() {
        ui.label(tr("Pick a room in the lighting view first"));
    }
    let mut ask = None;
    for (key, name, _) in blind::PRESETS {
        if ui.add_enabled(room.is_some(), egui::Button::new(tr(name))).clicked() {
            ask = Some(json!({ "preset": key }));
        }
    }
    ui.separator();
    if ui.add_enabled(room.is_some(), egui::Button::new(tr("All the way down"))).clicked() {
        ask = Some(json!({ "lowered": 1.0 }));
    }
    if ui.add_enabled(room.is_some(), egui::Button::new(tr("Half down"))).clicked() {
        ask = Some(json!({ "lowered": 0.5 }));
    }
    if ui.add_enabled(room.is_some(), egui::Button::new(tr("Raised"))).clicked() {
        ask = Some(json!({ "lowered": 0.0 }));
    }
    if ui.add_enabled(room.is_some(), egui::Button::new(tr("No blinds"))).clicked() {
        ask = Some(json!({ "remove": true }));
    }
    let (mut args, (_, name)) = ask.zip(room)?;
    args["room"] = json!(name);
    ui.close();
    run(session, plugins, "set_blind", args).err()
}

/// The levels with rooms, for the menu of the ribbon.
pub fn lighting_level_menu(prj: &Project, view: &mut LightingUi, ui: &mut egui::Ui) {
    let levels = plan::levels(prj);
    if levels.is_empty() {
        ui.label(tr("The project has no rooms"));
    }
    let several = levels.len() > 1;
    for (id, name) in levels {
        if ui.selectable_label(!view.all && view.level == id, name).clicked() {
            view.set_level(id);
            ui.close();
        }
    }
    if several {
        ui.separator();
        if ui.selectable_label(view.all, tr("All levels")).on_hover_text(tr("Shows the levels beside each other, in 3D as they stand")).clicked() {
            view.set_all();
            ui.close();
        }
    }
}

/// The moment the daylight of the plot is shown at, for the menu of the ribbon: the day,
/// the time of day as a slider, the sky and the time zone, and where the sun stands
/// then. A field being dragged writes when it is let go. Gives the message of a command
/// that failed.
pub fn lighting_moment_menu(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui) -> Option<String> {
    let now = session.prj.layout.daylight.moment;
    let mut m = st.moment_edit.unwrap_or(now);
    let longitude = session.prj.layout.plot.reference.as_ref().and_then(|r| r.longitude);
    ui.set_min_width(280.0);
    egui::Grid::new("lighting_moment").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Month"));
        ui.add(egui::DragValue::new(&mut m.month).range(1..=12).clamp_existing_to_range(false).speed(0.05));
        ui.end_row();
        m.month = m.month.clamp(1, 12);
        let days = sun::DAYS[usize::from(m.month) - 1];
        m.day = m.day.clamp(1, days);
        ui.label(tr("Day"));
        ui.add(egui::DragValue::new(&mut m.day).range(1..=days).clamp_existing_to_range(false).speed(0.1));
        ui.end_row();
        ui.label(tr("Time"));
        ui.add(
            egui::Slider::new(&mut m.hour, 0.0..=24.0)
                .step_by(0.25)
                .custom_formatter(|hour, _| sun::clock(hour))
                .custom_parser(|text| {
                    let (hours, minutes) = text.trim().split_once(':').unwrap_or((text.trim(), "0"));
                    Some(hours.trim().parse::<f64>().ok()? + minutes.trim().parse::<f64>().ok()? / 60.0)
                }),
        )
        .on_hover_text(tr("The time on the clocks of the place: drag it through the day"));
        ui.end_row();
        ui.label(tr("Sky"));
        ui.horizontal(|ui| {
            for (weather, _, name) in sky::WEATHERS {
                ui.selectable_value(&mut m.sky, weather, tr(name));
            }
        });
        ui.end_row();
        ui.label(tr("Time zone"));
        ui.horizontal(|ui| {
            let mut own = m.zone.is_some();
            let of_place = longitude.map_or(0.0, sun::zone_of) as f32;
            if ui.checkbox(&mut own, tr("Typed")).on_hover_text(tr("Off: the clocks run in the time zone the longitude of the plot lies in. On: what they are ahead of UTC is typed, summer time counted in")).changed() {
                m.zone = own.then_some(of_place);
            }
            match &mut m.zone {
                Some(zone) => {
                    field(ui, zone, -12.0..=14.0, 0.05, 2, " h");
                }
                None => {
                    ui.label(RichText::new(tr_fmt!("UTC {} h", format!("{of_place:+}"))).weak());
                }
            }
        });
        ui.end_row();
    });
    ui.separator();
    // Where the sun stands at the moment as the menu has it.
    let place = sun::place(&session.prj).map(|p| sun::Place { zone: m.zone.map_or_else(|| sun::zone_of(p.longitude), f64::from), ..p });
    match place.zip(sun::day_of_year(m.month, m.day)) {
        Some((place, day)) => {
            let at = sun::position(&place, day, f64::from(m.hour));
            if at.altitude > 0.0 {
                ui.label(tr_fmt!("Sun {}° above the horizon, {}° from north", format!("{:.1}", at.altitude), format!("{:.0}", at.azimuth)));
            } else {
                ui.label(tr("The sun is below the horizon"));
            }
            match sun::rise_and_set(&place, day) {
                Some([rise, set]) => ui.label(RichText::new(tr_fmt!("Sunrise {}, sunset {}", sun::clock(rise), sun::clock(set))).weak()),
                None => ui.label(RichText::new(tr("The sun does not rise or set on this day")).weak()),
            };
        }
        None => {
            ui.label(RichText::new(tr("The reference point of the plot has no latitude and longitude: the sun cannot be placed")).color(crate::style::warning()));
        }
    }
    if m == now {
        st.moment_edit = None;
        return None;
    }
    if ui.ctx().egui_is_using_pointer() || ui.ctx().egui_wants_keyboard_input() {
        st.moment_edit = Some(m);
        return None;
    }
    st.moment_edit = None;
    let mut args = json!({ "month": m.month, "day": m.day, "time": number(m.hour), "sky": sky::key(m.sky) });
    match m.zone {
        Some(zone) => args["zone"] = number(zone),
        None => args["zone_of_longitude"] = json!(true),
    }
    run(session, plugins, "set_daylight", args).err()
}

/// The daylight of a room at the moment of the plot below its figures, while the view
/// shows the rooms so: its illuminance under the sun and the sky of that hour, and how
/// long the sun shines into it on that day.
fn room_moment(ui: &mut egui::Ui, prj: &Project, shown: Option<Shown>, hours: Option<f64>) {
    ui.separator();
    ui.strong(tr("Daylight at the moment"));
    if sun::place(prj).is_none() {
        ui.label(RichText::new(tr("The reference point of the plot has no latitude and longitude: the sun cannot be placed")).color(crate::style::warning()));
        return;
    }
    let m = &prj.layout.daylight.moment;
    let [date, time] = sun::written(m);
    ui.label(RichText::new(tr_fmt!("{} at {}, {}", date, time, tr(sky::name(m.sky)))).weak());
    let Some(s) = shown.filter(|s| s.current) else {
        ui.label(RichText::new(tr("Calculating …")).weak());
        return;
    };
    let c = &s.result;
    egui::Grid::new("lighting_room_moment").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        row(ui, tr("Average"), tr_fmt!("{} lx", format!("{:.0}", c.average)));
        row(ui, tr("On half of the working plane"), tr_fmt!("{} lx", format!("{:.0}", c.median)));
        row(ui, tr("Smallest"), tr_fmt!("{} lx", format!("{:.0}", c.minimum)));
        row(ui, tr("Largest"), tr_fmt!("{} lx", format!("{:.0}", c.maximum)));
        row(ui, tr("Patches of sunlight"), c.sunlit.len().to_string());
        if !c.blinds.is_empty() {
            row(ui, tr("Blinds lowered"), c.blinds.len().to_string());
        }
        if let Some(hours) = hours {
            row(ui, tr("Sun in the room on this day"), tr_fmt!("{} h", format!("{hours:.1}")));
        }
        if let Some(seat) = c.window_glare.as_ref().and_then(|g| g.worst()) {
            ui.label(tr("Glare from the windows")).on_hover_text(tr("The daylight glare probability (DGP) at the seat where the windows glare most, and how it is felt"));
            ui.label(RichText::new(tr_fmt!("DGP {}, {}", format!("{:.2}", seat.dgp), tr(seat.class().name()))).color(glare_colour(seat.class())));
            ui.end_row();
        }
    });
    if let Some(g) = c.window_glare.as_ref().filter(|g| !g.seats.is_empty()) {
        if g.worst().is_some_and(|s| s.sun) {
            ui.label(RichText::new(tr("The sun is seen from a seat")).color(crate::style::warning()));
        }
        if g.assumed {
            ui.label(RichText::new(tr("The glare is rated at assumed seats: on a grid, seated, looking along both axes of the room")).weak());
        }
    }
}

/// The colour of a class of the glare from the windows: none above perceptible glare.
fn glare_colour(class: window_glare::Class) -> egui::Color32 {
    match class {
        window_glare::Class::Imperceptible | window_glare::Class::Perceptible => crate::style::ok(),
        window_glare::Class::Disturbing => crate::style::warning(),
        window_glare::Class::Intolerable => crate::style::error(),
    }
}

/// The daylight of a room over the year of weather of the plot below its figures, once
/// it was calculated.
fn room_year(ui: &mut egui::Ui, shown: Option<YearShown>) {
    let Some(s) = shown else { return };
    ui.separator();
    ui.strong(tr("Daylight over the year"));
    if !s.current {
        ui.label(RichText::new(tr("Calculating …")).weak());
    }
    let y = &s.year;
    egui::Grid::new("lighting_room_year").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        row(ui, tr("Hours of use"), tr_fmt!("{} to {} o'clock, {} h a year", y.times.from, y.times.to, y.used));
        row(ui, tr("Daylight autonomy"), tr_fmt!("{} %", format!("{:.0}", y.autonomy)));
        row(ui, tr("Working plane with it in half of the hours"), tr_fmt!("{} %", format!("{:.0}", y.half * 100.0)));
        row(ui, tr("Too dark"), tr_fmt!("{} %", format!("{:.0}", y.bands[0] * 100.0)));
        row(ui, tr("Too bright"), tr_fmt!("{} %", format!("{:.0}", y.bands[2] * 100.0)));
        row(ui, tr("Sun on the working plane"), tr_fmt!("{} h", format!("{:.0}", y.sun[0])));
        if let Some(hours) = y.lowered {
            row(ui, tr("Blinds as set"), tr_fmt!("{} h", hours));
        }
        if let Some(seat) = y.glare.worst() {
            ui.label(tr("Hours with glare from the windows")).on_hover_text(tr(GLARE_TIP));
            ui.label(tr_fmt!("{} % of the hours of use", format!("{:.0}", seat.share * 100.0)));
            ui.end_row();
        }
    });
}

const GLARE_TIP: &str = tr_const!("The share of the hours of use with disturbing glare from the windows – a daylight glare probability above 0.40 – at the seat with the most");

/// What the pane of the year or the menu of the weather asks of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum YearAsk {
    Nothing,
    /// A weather file is to be chosen: [`weather_loaded`] takes what it holds.
    WeatherFile,
    /// A room was picked: the lighting view is to show it.
    Show,
    /// A command failed with this message.
    Failed(String),
}

/// The year of weather read from the file `name` with the text `text` becomes that of
/// the plot. Gives what the status says of it.
pub fn weather_loaded(session: &mut Session, plugins: &Plugins, name: &str, text: &str) -> Result<String, String> {
    let out = run(session, plugins, "set_weather", json!({ "content": text, "file": name }))?;
    Ok(tr_fmt!("Year of weather of {} read", out["weather"]["place"].as_str().unwrap_or(name)))
}

/// The year of weather of the plot and what changes it.
fn weather_form(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui) -> YearAsk {
    let sum = st.weather_sum(session);
    let prj: &Project = &session.prj;
    match prj.layout.weather.as_ref() {
        Some(w) => {
            let place = if w.place.is_empty() { format!("{:.2}°, {:.2}°", w.latitude, w.longitude) } else { w.place.clone() };
            ui.label(if w.hours.name.is_empty() { tr_fmt!("{}: a year made up of typical days", place) } else { tr_fmt!("{}: the year of {}", place, w.hours.name) });
            if let Some(s) = sum {
                ui.label(RichText::new(tr_fmt!("{} h of sunshine, {} kWh/m² a year on the ground", s.sunshine, format!("{:.0}", s.global))).weak());
            }
        }
        None => {
            ui.label(RichText::new(tr("The plot has no year of weather: read a weather file of its place, or have a year made up for it")).weak());
        }
    }
    let (placed, has) = (sun::place(prj).is_some(), prj.layout.weather.is_some());
    let mut ask = YearAsk::Nothing;
    let mut args = None;
    ui.horizontal(|ui| {
        if ui.button(tr("Weather file …")).on_hover_text(tr("Reads the year of weather of a place from a weather file (EPW): the sun and the sky of each of its 8760 hours")).clicked() {
            ask = YearAsk::WeatherFile;
        }
        let made_up = ui
            .add_enabled(placed, egui::Button::new(tr("Typical days")))
            .on_hover_text(tr("Makes a year up for the place of the plot of clear, partly cloudy and overcast days: enough to compare rooms, not the weather of the place"))
            .on_disabled_hover_text(tr("The reference point of the plot has no latitude and longitude: the sun cannot be placed"));
        if made_up.clicked() {
            args = Some(json!({ "synthetic": true }));
        }
        if ui.add_enabled(has, egui::Button::new(tr("Remove"))).on_hover_text(tr("Takes the year of weather out of the project")).clicked() {
            args = Some(json!({ "remove": true }));
        }
    });
    match args.map(|args| run(session, plugins, "set_weather", args)) {
        Some(Err(e)) => YearAsk::Failed(e),
        _ => ask,
    }
}

/// The menu of the ribbon for the year of weather of the plot.
pub fn lighting_weather_menu(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui) -> YearAsk {
    ui.set_min_width(300.0);
    let rev = session.history.rev;
    let ask = weather_form(session, plugins, st, ui);
    if ask != YearAsk::Nothing || session.history.rev != rev {
        ui.close();
    }
    ask
}

/// Every hour of a year as a picture: the days from left to right, the hours of each
/// from the bottom up, in the colours of the illuminance on average over the working
/// plane; lines mark the hours of use. The hour under the pointer is told.
fn year_picture(ui: &mut egui::Ui, y: &Year) {
    use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Stroke};
    const HOUR: f32 = 6.0;
    const LEFT: f32 = 26.0;
    let width = (ui.available_width() - LEFT - 8.0).clamp(365.0, 1095.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(LEFT + width, 24.0 * HOUR + 16.0), egui::Sense::hover());
    let area = Rect::from_min_size(rect.min + vec2(LEFT, 0.0), vec2(width, 24.0 * HOUR));
    let painter = ui.painter_at(rect);
    let (text, faint) = (ui.visuals().weak_text_color(), ui.visuals().widgets.noninteractive.bg_stroke.color);
    painter.rect_filled(area, 0.0, ui.visuals().extreme_bg_color);
    let day = width / 365.0;
    let mut mesh = egui::Mesh::default();
    for d in 0..365_u32 {
        for h in 0..24 {
            let lux = y.at(d + 1, h);
            if lux >= 1.0 {
                let [r, g, b] = isolines::colour_in(SceneKind::Moment, f64::from(lux));
                let corner = pos2(area.left() + d as f32 * day, area.bottom() - (h + 1) as f32 * HOUR);
                mesh.add_colored_rect(Rect::from_min_size(corner, vec2(day, HOUR)), Color32::from_rgb(r, g, b));
            }
        }
    }
    painter.add(mesh);
    let font = FontId::proportional(10.0);
    let mut first = 0.0;
    for (month, days) in sun::DAYS.into_iter().enumerate() {
        let x = area.left() + first * day;
        if month > 0 {
            painter.vline(x, area.y_range(), Stroke::new(1.0, faint));
        }
        painter.text(pos2(x + f32::from(days) * day / 2.0, area.bottom() + 3.0), Align2::CENTER_TOP, month + 1, font.clone(), text);
        first += f32::from(days);
    }
    for hour in [0_u8, 6, 12, 18, 24] {
        painter.text(pos2(area.left() - 4.0, area.bottom() - f32::from(hour) * HOUR), Align2::RIGHT_CENTER, hour, font.clone(), text);
    }
    for hour in [y.times.from, y.times.to] {
        painter.hline(area.x_range(), area.bottom() - f32::from(hour) * HOUR, Stroke::new(1.0, ui.visuals().text_color()));
    }
    let Some(at) = resp.hover_pos().filter(|at| area.contains(*at)) else { return };
    let (d, h) = ((((at.x - area.left()) / day) as u32).min(364), (((area.bottom() - at.y) / HOUR) as usize).min(23));
    let (mut month, mut of_month) = (1, d + 1);
    for days in sun::DAYS.map(u32::from) {
        if of_month <= days {
            break;
        }
        (month, of_month) = (month + 1, of_month - days);
    }
    resp.on_hover_text_at_pointer(tr_fmt!("{} from {} to {} o'clock: {} lx", format!("{month:02}-{of_month:02}"), h, h + 1, format!("{:.0}", y.at(d + 1, h))));
}

/// The pane of the daylight over the year: the year of weather of the plot, its rooms
/// with what the daylight gives them over it, and every hour of the room picked.
pub fn lighting_year_pane(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui) -> YearAsk {
    st.refresh_years(session, ui.ctx());
    let mut ask = YearAsk::Nothing;
    let prj: &Project = &session.prj;
    let rooms = panel::rooms(&prj.layout);
    let picked = st.view.picked.and_then(Picked::room);
    let mut chosen = None;
    egui::ScrollArea::vertical().id_salt("lighting_year_pane").auto_shrink([false, false]).show(ui, |ui| {
        ask = openecraft_ui::ui_kit::card(ui, |ui| weather_form(session, plugins, st, ui));
        let prj: &Project = &session.prj;
        if prj.layout.weather.is_none() || rooms.is_empty() {
            return;
        }
        ui.add_space(6.0);
        openecraft_ui::ui_kit::card(ui, |ui| {
            egui::ScrollArea::horizontal().id_salt("lighting_year").auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("lighting_year").striped(true).num_columns(11).spacing([14.0, 4.0]).show(ui, |ui| {
                    let titles = [
                        (tr("Room"), ""),
                        (tr("Required"), ""),
                        (tr("Hours of use"), tr_const!("The hours of a year the room is in use, by its use")),
                        (tr("Daylight autonomy"), tr_const!("The share of the hours of use in which the daylight alone reaches the required illuminance, on average over the working plane")),
                        (tr("In half of the hours"), tr_const!("The share of the working plane where the daylight alone is enough in at least half of the hours of use")),
                        (tr("Too dark"), tr_const!("The share of the hours of use with less than 100 lx of daylight, over all points of the working plane")),
                        (tr("Too bright"), tr_const!("The share of the hours of use with more than 3000 lx of daylight, over all points of the working plane")),
                        (tr("Sun"), tr_const!("The hours of a year the sun shines on the working plane through the bare windows: on average over its points, and at the point with the most")),
                        (tr("Blinds"), tr_const!("The hours of use with the blinds as they are set")),
                        (tr("Glare"), GLARE_TIP),
                        (tr("Result"), ""),
                    ];
                    for (title, tip) in titles {
                        let label = ui.label(RichText::new(title).strong());
                        if !tip.is_empty() {
                            label.on_hover_text(tr(tip));
                        }
                    }
                    ui.end_row();
                    for &ri in &rooms {
                        let e = &prj.layout.enclosures[ri];
                        if ui.selectable_label(picked == Some(e.id), &e.name).on_hover_text(tr("Shows the room in the lighting view")).clicked() {
                            chosen = Some(e.id);
                        }
                        let shown = st.years.get(e.id);
                        match shown.as_ref().map(|s| &s.year) {
                            Some(y) => {
                                ui.label(tr_fmt!("{} lx", format!("{:.0}", y.target)));
                                ui.label(tr_fmt!("{} h", y.used));
                                ui.label(tr_fmt!("{} %", format!("{:.0}", y.autonomy)));
                                ui.label(tr_fmt!("{} %", format!("{:.0}", y.half * 100.0)));
                                ui.label(tr_fmt!("{} %", format!("{:.0}", y.bands[0] * 100.0)));
                                ui.label(tr_fmt!("{} %", format!("{:.0}", y.bands[2] * 100.0)));
                                ui.label(tr_fmt!("{} h, at most {} h", format!("{:.0}", y.sun[0]), format!("{:.0}", y.sun[1])));
                                ui.label(y.lowered.map_or(String::new(), |hours| tr_fmt!("{} h", hours)));
                                ui.label(y.glare.worst().map_or(String::new(), |s| tr_fmt!("{} %", format!("{:.0}", s.share * 100.0))));
                            }
                            None => (0..9).for_each(|_| {
                                ui.label("");
                            }),
                        }
                        match (st.years.progress(e.id), shown.as_ref()) {
                            (Some(done), _) => {
                                ui.add(egui::ProgressBar::new(done).desired_width(80.0).desired_height(8.0)).on_hover_text(tr("The year of the room is calculated sky patch by sky patch"));
                            }
                            (None, Some(s)) if s.current => {
                                ui.label("");
                            }
                            (None, _) if st.years.stopped() => {
                                ui.label(RichText::new(tr("Stopped")).weak()).on_hover_text(tr("Calculate in the Lighting tab starts the calculation again"));
                            }
                            (None, _) => {
                                ui.label(RichText::new(tr("Calculating …")).weak());
                            }
                        }
                        ui.end_row();
                    }
                });
            });
        });
        // Every hour of the year of the room picked, or of the first with a year.
        let of = picked.filter(|id| st.years.get(*id).is_some()).or_else(|| rooms.iter().map(|&ri| prj.layout.enclosures[ri].id).find(|id| st.years.get(*id).is_some()));
        if let Some((e, s)) = of.and_then(|id| Some((prj.layout.enclosures.iter().find(|e| e.id == id)?, st.years.get(id)?))) {
            ui.add_space(6.0);
            openecraft_ui::ui_kit::card(ui, |ui| {
                openecraft_ui::ui_kit::card_header(ui, &tr_fmt!("{}: the daylight of every hour of the year", e.name));
                egui::ScrollArea::horizontal().id_salt("lighting_year_picture").auto_shrink([false, true]).show(ui, |ui| {
                    year_picture(ui, &s.year);
                });
                ui.label(RichText::new(tr("The days from left to right, the hours of each from the bottom up, in the colours of the illuminance on average over the working plane; the lines mark the hours of use")).weak());
            });
        }
    });
    if let Some(id) = chosen {
        st.view.picked = Some(Picked::Room(id));
        if let Some(ri) = room_index(&session.prj, id) {
            st.view.show_room(&session.prj, ri);
        }
        if ask == YearAsk::Nothing {
            ask = YearAsk::Show;
        }
    }
    ask
}

/// The data of what is picked in the lighting view. Gives the message of a command that
/// failed.
pub fn lighting_data_pane(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui) -> Option<String> {
    st.refresh(session, ui.ctx());
    st.view.settle(&session.prj);
    let mut error = None;
    egui::ScrollArea::vertical().id_salt("lighting_data").auto_shrink([false, false]).show(ui, |ui| match st.view.picked {
        None => {
            ui.weak(tr("Pick a room or a luminaire in the lighting view"));
            ui.add_space(6.0);
            error = openecraft_ui::ui_kit::card(ui, |ui| plot_data(session, plugins, st, ui));
        }
        Some(Picked::Room(id)) => error = room_data(session, plugins, st, ui, id),
        Some(Picked::Luminaire(room, item)) => error = luminaire_data(session, plugins, st, ui, room, item),
        Some(Picked::Furniture(room, id)) => error = furniture_data(session, plugins, st, ui, room, id),
        Some(Picked::TaskArea(room, id)) => error = task_data(session, plugins, st, ui, room, id),
        Some(Picked::Observer(room, id)) => error = observer_data(session, plugins, st, ui, room, id),
        Some(Picked::Route(_, id)) => error = route_data(session, plugins, st, ui, id),
    });
    error
}

/// A field for a number that changes the project when it is left or let go.
fn field(ui: &mut egui::Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, speed: f64, decimals: usize, suffix: &str) -> egui::Response {
    ui.add(egui::DragValue::new(v).range(range).clamp_existing_to_range(false).speed(speed).max_decimals(decimals).update_while_editing(false).suffix(suffix))
}

fn room_form(ui: &mut egui::Ui, l: &mut RoomLighting, height: f32) {
    egui::Grid::new("lighting_room").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Use"));
        let shown = lighting::use_of(&l.usage).map_or(tr("(none)"), |u| tr(u.name));
        egui::ComboBox::from_id_salt("lighting_use").selected_text(shown).width(190.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut l.usage, String::new(), tr("(none)"));
            for u in lighting::USES {
                ui.selectable_value(&mut l.usage, u.key.to_string(), tr(u.name)).on_hover_text(tr_fmt!("{} lx, uniformity {}", u.lux, u.uniformity));
            }
        });
        ui.end_row();
        let of_use = tr("0: that of the use");
        ui.label(tr("Required illuminance"));
        field(ui, &mut l.required, 0.0..=20_000.0, 10.0, 0, " lx").on_hover_text(of_use);
        ui.end_row();
        ui.label(tr("Required uniformity"));
        field(ui, &mut l.uniformity, 0.0..=1.0, 0.01, 2, "").on_hover_text(of_use);
        ui.end_row();
        ui.label(tr("Limit of the glare rating"));
        field(ui, &mut l.glare, 0.0..=40.0, 1.0, 0, "").on_hover_text(tr("Largest glare rating (UGR) allowed, 10 to 40; 0: that of the use"));
        ui.end_row();
        ui.label(tr("Working plane"));
        field(ui, &mut l.plane, 0.0..=height.max(0.0), 10.0, 0, " mm").on_hover_text(tr("Height of the working plane above the floor"));
        ui.end_row();
        ui.label(tr("Wall zone"));
        field(ui, &mut l.wall_zone, 0.0..=5000.0, 10.0, 0, " mm").on_hover_text(tr("Strip along the walls that is no part of the working plane"));
        ui.end_row();
        ui.label(tr("Reflectance of the ceiling"));
        field(ui, &mut l.ceiling, 0.0..=1.0, 0.01, 2, "");
        ui.end_row();
        ui.label(tr("Reflectance of the walls"));
        field(ui, &mut l.walls, 0.0..=1.0, 0.01, 2, "");
        ui.end_row();
        ui.label(tr("Reflectance of the floor"));
        field(ui, &mut l.floor, 0.0..=1.0, 0.01, 2, "");
        ui.end_row();
        ui.label(tr("Maintenance factor"));
        field(ui, &mut l.maintenance, 0.0..=1.0, 0.01, 2, "").on_hover_text(tr("The share of the light that is left with aged lamps and dirty surfaces"));
        ui.end_row();
        ui.label(tr("Distance of the points"));
        field(ui, &mut l.grid, 0.0..=10_000.0, 10.0, 0, " mm").on_hover_text(tr("0: by the size of the room"));
        ui.end_row();
        ui.label(tr("Emergency lighting"));
        ui.checkbox(&mut l.open_area, tr(emergency::OPEN.name)).on_hover_text(tr("People cross the room without a marked route: its floor less a border of 500 mm has to keep 0.5 lx in emergency operation"));
        ui.end_row();
        ui.label(tr("Daylight factor"));
        field(ui, &mut l.daylight, 0.0..=100.0, 0.1, 1, " %").on_hover_text(tr("The daylight factor half of the working plane has to reach under an overcast sky; 0: that of the use"));
        ui.end_row();
        ui.label(tr("Dirt on the glass"));
        field(ui, &mut l.glass_dirt, 0.01..=1.0, 0.01, 2, "").on_hover_text(tr("The share of the daylight that dirt leaves on the glass of the windows: 0.9 for windows that are cleaned, 1 for clean glass"));
        ui.end_row();
        ui.label(tr("Outer walls"));
        field(ui, &mut l.reveal, 0.0..=2000.0, 10.0, 0, " mm").on_hover_text(tr("How thick the outer walls of the room are: the openings of its windows are as deep and hide part of the sky"));
        ui.end_row();
        ui.label(tr("Blinds over the year"));
        ui.checkbox(&mut l.blinds_fixed, tr("As set all year")).on_hover_text(tr("Off: over a year of weather the blinds are as set in the hours in which the sun shines on the working plane, and raised in the others. On: they stay as set all year"));
        ui.end_row();
    });
}

/// The daylight of the plot, shown while nothing is picked: the light outside the rooms
/// are shown at with their luminaires, and what half of the daylight hours reach.
fn plot_data(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui) -> Option<String> {
    let now = session.prj.layout.daylight;
    let mut day = match &st.edit {
        Some(Edit::Daylight(d)) => *d,
        _ => now,
    };
    ui.strong(tr("Daylight of the plot"));
    egui::Grid::new("lighting_plot_daylight").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Illuminance outside"));
        field(ui, &mut day.outside, 1.0..=150_000.0, 100.0, 0, " lx").on_hover_text(tr("The illuminance under the open, overcast sky at which the rooms are shown with their luminaires and the daylight together"));
        ui.end_row();
        ui.label(tr("Median illuminance outside"));
        field(ui, &mut day.median, 0.0..=150_000.0, 100.0, 0, " lx").on_hover_text(tr("The illuminance outside that half of the daylight hours of a year reach at the place; 0: not known, the rooms ask for the daylight factor of their use"));
        ui.end_row();
    });
    if let Some(factor) = daylight::of_place(&day) {
        ui.label(RichText::new(tr_fmt!("Rooms whose use asks for daylight need a daylight factor of {} %: {} lx at this illuminance outside", daylight::written(f64::from(factor)), daylight::LEVEL)).weak());
    }
    // A field being dragged writes when it is let go.
    if day == now {
        st.edit = None;
        return None;
    }
    if ui.ctx().egui_is_using_pointer() {
        st.edit = Some(Edit::Daylight(day));
        return None;
    }
    st.edit = None;
    run(session, plugins, "set_daylight", json!({ "outside": number(day.outside), "median": number(day.median) })).err()
}

/// The daylight of a room below its figures: what its windows give it under an overcast
/// sky, where a daylight factor is asked for.
fn room_daylight(ui: &mut egui::Ui, day: &Daylight, e: &panel::Enclosure, shown: Option<Shown>, windows: usize) {
    if daylight::target(day, &e.lighting) <= 0.0 {
        return;
    }
    ui.separator();
    ui.strong(tr("Daylight factor"));
    let Some(s) = shown.filter(|s| s.current) else {
        ui.label(RichText::new(tr("Calculating …")).weak());
        return;
    };
    let r = report::daylight_row(day, e, &s.result, windows);
    egui::Grid::new("lighting_room_daylight").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        row(ui, tr("Required"), r.required.clone());
        row(ui, tr("Average"), tr_fmt!("{} %", r.average));
        row(ui, tr("On half of the working plane"), tr_fmt!("{} %", r.median));
        row(ui, tr("Smallest"), tr_fmt!("{} %", r.smallest));
        row(ui, tr("Share of the working plane that has it"), tr_fmt!("{} %", r.share));
    });
    if windows == 0 {
        ui.label(RichText::new(tr("The room has no window to the sky")).color(crate::style::warning()));
    } else {
        let (text, colour) = verdict_text(r.verdict);
        ui.label(RichText::new(text).color(colour.unwrap_or(ui.visuals().text_color())));
    }
}

/// What `set_glazing` is told to turn the glass of window `p` into `v`: what it lets
/// through and the share of its frame.
fn glazing_args(p: &Glass, v: [f32; 2]) -> Value {
    let mut args = Map::new();
    args.insert("id".into(), json!(p.id));
    if v[0] != p.transmittance {
        args.insert("transmittance".into(), number(v[0]));
    }
    if v[1] != p.frame {
        args.insert("frame".into(), number(v[1]));
    }
    Value::Object(args)
}

/// The windows of a room with their glass: what is being typed, and what `set_glazing`
/// is to be told.
fn windows_form(ui: &mut egui::Ui, panes: &[Glass], edit: &Option<Edit>) -> (Option<Edit>, Option<Value>) {
    let (mut typed, mut ask) = (None, None);
    ui.strong(tr("Windows of the room"));
    if panes.is_empty() {
        ui.label(RichText::new(tr("None: no daylight comes into the room")).weak());
        return (typed, ask);
    }
    egui::Grid::new("lighting_room_windows").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
        for title in [tr("Window"), tr("Glass"), tr("Frame"), ""] {
            ui.label(RichText::new(title).strong());
        }
        ui.end_row();
        for p in panes {
            let size = format!("{:.0} × {:.0} mm", p.size[0], p.size[1]);
            let name = match (p.wall, p.open) {
                (0, _) => tr_fmt!("Roof window, {}", size),
                (wall, true) => tr_fmt!("Wall {}, {}", wall, size),
                (wall, false) => tr_fmt!("Wall {}, {}, to another room", wall, size),
            };
            ui.label(name);
            let mut v = match edit {
                Some(Edit::Glazing(id, v)) if *id == p.id => *v,
                _ => [p.transmittance, p.frame],
            };
            field(ui, &mut v[0], 0.01..=1.0, 0.01, 2, "").on_hover_text(tr("The share of the light the glass lets through (light transmittance)"));
            field(ui, &mut v[1], 0.0..=0.95, 0.01, 2, "").on_hover_text(tr("The share of the opening its frame and bars take"));
            if ui.add_enabled(p.typed.contains(&true), egui::Button::new(tr("Reset"))).on_hover_text(tr("Back to what the part of the window says, or to the usual values")).clicked() {
                ask = Some(json!({ "id": p.id, "reset": true }));
            }
            ui.end_row();
            if v != [p.transmittance, p.frame] {
                // A field being dragged writes when it is let go.
                if ui.ctx().egui_is_using_pointer() {
                    typed = Some(Edit::Glazing(p.id, v));
                } else {
                    ask = Some(glazing_args(p, v));
                }
            }
        }
    });
    (typed, ask)
}

/// What `set_blind` is told to turn the blind `now` of window `id` into `b`.
fn blind_args(id: u64, now: &Blind, b: &Blind) -> Value {
    let mut args = Map::new();
    args.insert("id".into(), json!(id));
    if b.kind != now.kind {
        args.insert("kind".into(), json!(blind::key(b.kind)));
    }
    for (key, to, from) in [("lowered", b.lowered, now.lowered), ("transmittance", b.transmittance, now.transmittance), ("openness", b.openness, now.openness), ("width", b.width, now.width), ("spacing", b.spacing, now.spacing), ("angle", b.angle, now.angle), ("reflectance", b.reflectance, now.reflectance)] {
        if to != from {
            args.insert(key.into(), number(to));
        }
    }
    Value::Object(args)
}

/// The blinds of the windows of a room that look to the sky: for each what it is made
/// of, how far it is lowered and its values. Gives the values of a blind while a field
/// of it is dragged, and what `set_blind` is to be told.
fn blinds_form(ui: &mut egui::Ui, panes: &[Glass], edit: &Option<Edit>) -> (Option<Edit>, Option<Value>) {
    let (mut typed, mut ask) = (None, None);
    let open: Vec<&Glass> = panes.iter().filter(|p| p.open).collect();
    if open.is_empty() {
        return (typed, ask);
    }
    ui.strong(tr("Blinds"));
    ui.label(RichText::new(tr("For the daylight at a moment; the daylight factor is calculated without them")).weak());
    for p in open {
        let size = format!("{:.0} × {:.0} mm", p.size[0], p.size[1]);
        let name = if p.wall == 0 { tr_fmt!("Roof window, {}", size) } else { tr_fmt!("Wall {}, {}", p.wall, size) };
        ui.horizontal(|ui| {
            ui.label(name);
            let shown = p.blind.map_or(tr("No blind"), |b| tr(blind::name(b.kind)));
            egui::ComboBox::from_id_salt(("lighting_blind", p.id)).selected_text(shown).show_ui(ui, |ui| {
                if ui.selectable_label(p.blind.is_none(), tr("No blind")).clicked() && p.blind.is_some() {
                    ask = Some(json!({ "id": p.id, "remove": true }));
                }
                for (key, name, _) in blind::PRESETS {
                    if ui.selectable_label(false, tr(name)).clicked() {
                        ask = Some(json!({ "id": p.id, "preset": key }));
                    }
                }
            });
        });
        let Some(now) = p.blind else { continue };
        let mut b = match edit {
            Some(Edit::Blind(id, b)) if *id == p.id => *b,
            _ => now,
        };
        egui::Grid::new(("lighting_blind_values", p.id)).num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
            ui.label(tr("Lowered"));
            let mut percent = b.lowered * 100.0;
            field(ui, &mut percent, 0.0..=100.0, 1.0, 0, " %").on_hover_text(tr("How far the blind is lowered from the upper edge of the window"));
            b.lowered = (percent / 100.0).clamp(0.0, 1.0);
            ui.end_row();
            match b.kind {
                BlindKind::Fabric => {
                    ui.label(tr("Transmittance"));
                    field(ui, &mut b.transmittance, 0.0..=1.0, 0.01, 2, "").on_hover_text(tr("The share of the light the fabric lets through in all"));
                    ui.label(tr("Openings"));
                    field(ui, &mut b.openness, 0.0..=1.0, 0.01, 2, "").on_hover_text(tr("The share of the fabric that is openings: there the light goes straight on, and the sun with it"));
                    b.openness = b.openness.min(b.transmittance);
                    ui.end_row();
                }
                BlindKind::Slats => {
                    ui.label(tr("Slat width"));
                    field(ui, &mut b.width, 5.0..=500.0, 1.0, 0, " mm");
                    ui.label(tr("Slat distance"));
                    field(ui, &mut b.spacing, 5.0..=500.0, 1.0, 0, " mm");
                    ui.end_row();
                    ui.label(tr("Tilt"));
                    field(ui, &mut b.angle, -90.0..=90.0, 1.0, 0, "°").on_hover_text(tr("0: the slats lie flat; 90: closed, the outer edge down; below 0: the outer edge up"));
                    ui.label(tr("Reflectance"));
                    field(ui, &mut b.reflectance, 0.0..=0.95, 0.01, 2, "").on_hover_text(tr("The share of the light the slats reflect"));
                    ui.end_row();
                }
            }
        });
        if b != now {
            // A field being dragged writes when it is let go.
            if ui.ctx().egui_is_using_pointer() {
                typed = Some(Edit::Blind(p.id, b));
            } else {
                ask = Some(blind_args(p.id, &now, &b));
            }
        }
    }
    (typed, ask)
}

/// What `set_room_lighting` is told to turn `now` into `l`.
fn room_args(room: &str, now: &RoomLighting, l: &RoomLighting) -> Value {
    let mut args = Map::new();
    args.insert("room".into(), json!(room));
    if l.usage != now.usage {
        args.insert("use".into(), json!(l.usage));
    }
    let numbers = [
        ("required", now.required, l.required),
        ("uniformity", now.uniformity, l.uniformity),
        ("ugr_limit", now.glare, l.glare),
        ("plane", now.plane, l.plane),
        ("wall_zone", now.wall_zone, l.wall_zone),
        ("ceiling", now.ceiling, l.ceiling),
        ("walls", now.walls, l.walls),
        ("floor", now.floor, l.floor),
        ("maintenance", now.maintenance, l.maintenance),
        ("grid", now.grid, l.grid),
        ("daylight_factor", now.daylight, l.daylight),
        ("glass_dirt", now.glass_dirt, l.glass_dirt),
        ("wall_thickness", now.reveal, l.reveal),
    ];
    for (key, _, to) in numbers.into_iter().filter(|(_, from, to)| from != to) {
        args.insert(key.into(), number(to));
    }
    if l.open_area != now.open_area {
        args.insert("open_area".into(), json!(l.open_area));
    }
    if l.blinds_fixed != now.blinds_fixed {
        args.insert("blinds_fixed".into(), json!(l.blinds_fixed));
    }
    Value::Object(args)
}

/// What a row of the emergency lighting says in its last column, and in which colour.
fn verdict_text(verdict: Verdict) -> (&'static str, Option<egui::Color32>) {
    let colour = match verdict {
        Verdict::NoLight => Some(crate::style::warning()),
        Verdict::NothingRequired => None,
        Verdict::Reached => Some(crate::style::ok()),
        Verdict::NotReached => Some(crate::style::error()),
    };
    (tr(verdict.text()), colour)
}

/// The rows of the emergency lighting below a form: what each asks for and gets.
fn emergency_figures(ui: &mut egui::Ui, salt: &str, rows: &[EmergencyRow]) {
    for (i, r) in rows.iter().enumerate() {
        ui.strong(tr_fmt!("{} in emergency operation", r.kind));
        egui::Grid::new((salt, i)).num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            row(ui, tr("Required"), r.required.clone());
            if !r.average.is_empty() {
                row(ui, tr("Average illuminance"), tr_fmt!("{} lx", r.average));
            }
            row(ui, tr("Smallest illuminance"), tr_fmt!("{} lx", r.smallest));
            if !r.evenness.is_empty() {
                row(ui, tr("Evenness"), r.evenness.clone());
            }
        });
        let (text, colour) = verdict_text(r.verdict);
        ui.label(RichText::new(text).color(colour.unwrap_or(ui.visuals().text_color())));
    }
}

/// The emergency lighting of a room below its figures: as an open area.
fn room_emergency(ui: &mut egui::Ui, e: &panel::Enclosure, shown: Option<Shown>) {
    if !e.lighting.open_area {
        return;
    }
    ui.separator();
    match shown.filter(|s| s.current) {
        Some(s) => {
            emergency_figures(ui, "lighting_room_emergency", &[report::open_row(e, &s.result)]);
            row_text(ui, tr_fmt!("Luminaires that shine in emergency operation: {}", s.result.lights));
        }
        None => {
            ui.label(RichText::new(tr("Calculating …")).weak());
        }
    }
}

fn row_text(ui: &mut egui::Ui, text: String) {
    ui.label(RichText::new(text).weak());
}

fn row(ui: &mut egui::Ui, name: &str, value: String) {
    ui.label(name);
    ui.label(value);
    ui.end_row();
}

/// The figures of a result below the form of its room.
fn room_result(ui: &mut egui::Ui, l: &RoomLighting, shown: Option<Shown>) {
    let Some(shown) = shown else {
        ui.label(RichText::new(tr("Calculating …")).weak());
        return;
    };
    let c: &Calculation = &shown.result;
    egui::Grid::new("lighting_room_result").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        row(ui, tr("Average illuminance"), tr_fmt!("{} lx", format!("{:.0}", c.average)));
        row(ui, tr("Smallest illuminance"), tr_fmt!("{} lx", format!("{:.0}", c.minimum)));
        row(ui, tr("Largest illuminance"), tr_fmt!("{} lx", format!("{:.0}", c.maximum)));
        row(ui, tr("Uniformity"), format!("{:.2}", c.uniformity));
        if let Some(g) = &c.glare {
            ui.label(tr("Glare rating")).on_hover_text(tr("The unified glare rating (UGR) of the luminaires at the seat where they glare most"));
            ui.label(match (g.ugr(), g.limit > 0.0) {
                (Some(ugr), true) => tr_fmt!("UGR {}, at most {}", glare::written(ugr), g.limit),
                (Some(ugr), false) => tr_fmt!("UGR {}", glare::written(ugr)),
                (None, _) => tr("Not rated").to_string(),
            });
            ui.end_row();
        }
        row(ui, tr("Illuminance of the walls"), tr_fmt!("{} lx", format!("{:.0}", c.surfaces[1])));
        row(ui, tr("Illuminance of the ceiling"), tr_fmt!("{} lx", format!("{:.0}", c.surfaces[0])));
        row(ui, tr("Luminaires"), c.lights.to_string());
        row(ui, tr("Luminous flux"), format!("{:.0} lm", c.flux));
        row(ui, tr("Power"), format!("{:.0} W, {:.1} W/m²", c.power, c.power_density()));
    });
    if !shown.current {
        ui.label(RichText::new(tr("Calculating …")).weak());
    } else if let Some(target) = lighting::target(l) {
        if c.meets(&target) && c.meets_glare() != Some(false) {
            ui.label(RichText::new(tr("The required values are reached")).color(crate::style::ok()));
        } else {
            ui.label(RichText::new(tr("The required values are not reached")).color(crate::style::error()));
        }
    }
    if let Some(g) = c.glare.as_ref().filter(|_| shown.current) {
        if g.meets() == Some(false) {
            ui.label(RichText::new(tr_fmt!("The glare rating UGR {} is above its limit of {}", glare::written(g.ugr().unwrap_or(0.0)), g.limit)).color(crate::style::error()));
        }
        if let Some(why) = g.unrated.filter(|u| *u != glare::Unrated::NoLight) {
            ui.label(RichText::new(tr(why.text())).weak());
        } else if g.assumed && g.ugr().is_some() {
            ui.label(RichText::new(tr("The glare is rated at assumed seats: on a grid, seated, looking along both axes of the room")).weak());
        }
    }
    if c.dark > 0 {
        ui.label(RichText::new(tr_fmt!("Luminaires without a light distribution and without a luminous flux stay dark: {}", c.dark)).color(crate::style::warning()));
    }
    if c.estimated {
        ui.label(RichText::new(tr("A luminaire is calculated from its luminous flux alone: give its part a light distribution")).weak());
    }
}

fn room_data(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui, id: u64) -> Option<String> {
    let prj: &Project = &session.prj;
    let ri = room_index(prj, id)?;
    let e = &prj.layout.enclosures[ri];
    let (name, now) = (e.name.clone(), e.lighting.clone());
    let glass = daylight::panes(prj, ri);
    let mut l = match &st.edit {
        Some(Edit::Room(i, l)) if *i == id => l.clone(),
        _ => now.clone(),
    };
    let furniture = e.obstructions.iter().map(|o| (Picked::Furniture(id, o.id), if o.name.is_empty() { tr("Furniture").to_string() } else { o.name.clone() }));
    let tasks = e.task_areas.iter().enumerate().map(|(i, t)| (Picked::TaskArea(id, t.id), furniture::task_name(t, i)));
    let observers = e.observers.iter().enumerate().map(|(i, o)| (Picked::Observer(id, o.id), glare::observer_name(o, i)));
    let things: Vec<(Picked, String)> = furniture.chain(tasks).chain(observers).collect();
    openecraft_ui::ui_kit::card(ui, |ui| {
        openecraft_ui::ui_kit::card_header(ui, &name);
        room_form(ui, &mut l, e.height);
    });
    ui.add_space(6.0);
    openecraft_ui::ui_kit::card(ui, |ui| {
        room_result(ui, &now, st.results.get(id));
        room_emergency(ui, e, st.emergency.get(id));
        room_daylight(ui, &prj.layout.daylight, e, st.daylight.get(id), glass.iter().filter(|p| p.open).count());
        if st.view.show.scene == SceneKind::Moment {
            let key = (session.history.rev, id);
            let hours = match st.sun_hours {
                Some((of, hours)) if of == key => hours,
                _ => {
                    let m = &prj.layout.daylight.moment;
                    let hours = sun::hours(prj, ri, m.month, m.day);
                    st.sun_hours = Some((key, hours));
                    hours
                }
            };
            room_moment(ui, prj, st.moment.get(id), hours);
        }
        room_year(ui, st.years.get(id));
    });
    ui.add_space(6.0);
    let (glazing, glaze, shading, shade) = openecraft_ui::ui_kit::card(ui, |ui| {
        let (glazing, glaze) = windows_form(ui, &glass, &st.edit);
        let (shading, shade) = blinds_form(ui, &glass, &st.edit);
        (glazing, glaze, shading, shade)
    });
    ui.add_space(6.0);
    let ask = openecraft_ui::ui_kit::card(ui, |ui| contents(ui, &things));
    ui.add_space(6.0);
    let arrange = openecraft_ui::ui_kit::card(ui, |ui| field_form(session, st, ui, id));
    st.edit = glazing.or(shading).or_else(|| (l != now).then(|| Edit::Room(id, l.clone())));
    if let Some(args) = glaze {
        st.edit = None;
        return run(session, plugins, "set_glazing", args).err();
    }
    if let Some(args) = shade {
        st.edit = None;
        return run(session, plugins, "set_blind", args).err();
    }
    match ask {
        Some(Ask::Pick(picked)) => {
            st.view.picked = Some(picked);
            return None;
        }
        Some(Ask::Furniture(kind)) => return st.add_furniture(session, plugins, kind),
        Some(Ask::TaskArea) => return st.add_task_area(session, plugins),
        Some(Ask::Observer) => return st.add_observer(session, plugins),
        None => {}
    }
    let mut error = None;
    // A field being dragged writes when it is let go.
    if l != now && !ui.ctx().egui_is_using_pointer() {
        st.edit = None;
        error = run(session, plugins, "set_room_lighting", room_args(&name, &now, &l)).err();
    }
    if arrange && error.is_none() {
        error = st.arrange(session, plugins);
    }
    error
}

/// The furniture, the task areas and the observers of a room, each to pick, and what
/// adds one.
fn contents(ui: &mut egui::Ui, things: &[(Picked, String)]) -> Option<Ask> {
    let mut ask = None;
    ui.strong(tr("Furniture, task areas and observers"));
    for (picked, name) in things {
        if ui.selectable_label(false, name).on_hover_text(tr("Picks it in the lighting view")).clicked() {
            ask = Some(Ask::Pick(*picked));
        }
    }
    if things.is_empty() {
        ui.label(RichText::new(tr("None: the room is calculated empty")).weak());
    }
    ui.horizontal_wrapped(|ui| {
        ui.menu_button(tr("Add furniture"), |ui| {
            for kind in furniture::PRESETS {
                if ui.button(tr(kind.name)).clicked() {
                    ask = Some(Ask::Furniture(kind.key));
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(tr("A box that shades the light and reflects it"));
        if ui.button(tr("Add task area")).on_hover_text(tr("A rectangle where the light is calculated on its own and has to reach values of its own")).clicked() {
            ask = Some(Ask::TaskArea);
        }
        if ui.button(tr("Add observer")).on_hover_text(tr("Someone at a place who looks one way: the glare of the luminaires is rated there, and no longer at assumed seats")).clicked() {
            ask = Some(Ask::Observer);
        }
    });
    ask
}

/// The name of a piece of furniture or a task area; true while it is typed.
fn name_field(ui: &mut egui::Ui, name: &mut String) -> bool {
    ui.label(tr("Name"));
    let typing = ui.add(openecraft_ui::ui_kit::text_field(ui, name, 190.0)).has_focus();
    ui.end_row();
    typing
}

/// Where a piece of furniture or a task area lies and how it is turned.
fn place_fields(ui: &mut egui::Ui, x: &mut f32, z: &mut f32, angle: &mut f32) {
    ui.label(tr("Place"));
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(x).speed(10.0).max_decimals(0).update_while_editing(false).prefix("x ").suffix(" mm"));
        ui.add(egui::DragValue::new(z).speed(10.0).max_decimals(0).update_while_editing(false).prefix("z ").suffix(" mm"));
    })
    .response
    .on_hover_text(tr("Its middle in the floor plan of the room"));
    ui.end_row();
    ui.label(tr("Turn"));
    field(ui, angle, 0.0..=360.0, 1.0, 0, "°").on_hover_text(tr("About the vertical, clockwise on the plan"));
    ui.end_row();
}

fn size_fields(ui: &mut egui::Ui, width: &mut f32, depth: &mut f32, least: f32) {
    ui.label(tr("Width"));
    field(ui, width, least..=100_000.0, 10.0, 0, " mm");
    ui.end_row();
    ui.label(tr("Depth"));
    field(ui, depth, least..=100_000.0, 10.0, 0, " mm");
    ui.end_row();
}

/// The form of a piece of furniture; true while its name is typed.
fn furniture_form(ui: &mut egui::Ui, o: &mut Obstruction, height: f32) -> bool {
    let mut typing = false;
    egui::Grid::new("lighting_furniture").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        typing = name_field(ui, &mut o.name);
        place_fields(ui, &mut o.x, &mut o.z, &mut o.angle);
        size_fields(ui, &mut o.width, &mut o.depth, 10.0);
        ui.label(tr("Height"));
        field(ui, &mut o.height, 10.0..=height.max(10.0), 10.0, 0, " mm");
        ui.end_row();
        ui.label(tr("Above the floor"));
        field(ui, &mut o.lift, 0.0..=height.max(0.0), 10.0, 0, " mm").on_hover_text(tr("Height of its lower edge above the floor: a shelf on a wall, a cabinet that hangs"));
        ui.end_row();
        ui.label(tr("Reflectance"));
        field(ui, &mut o.reflectance, 0.0..=1.0, 0.01, 2, "");
        ui.end_row();
    });
    typing
}

/// What `set_furniture` is told to turn `now` into `o`.
fn furniture_args(now: &Obstruction, o: &Obstruction) -> Value {
    let mut args = Map::new();
    args.insert("id".into(), json!(now.id));
    if o.name != now.name {
        args.insert("name".into(), json!(o.name));
    }
    if (o.x, o.z) != (now.x, now.z) {
        args.insert("x".into(), number(o.x));
        args.insert("z".into(), number(o.z));
    }
    let numbers = [("angle", now.angle, o.angle), ("width", now.width, o.width), ("depth", now.depth, o.depth), ("height", now.height, o.height), ("lift", now.lift, o.lift), ("reflectance", now.reflectance, o.reflectance)];
    for (key, _, to) in numbers.into_iter().filter(|(_, from, to)| from != to) {
        args.insert(key.into(), number(to));
    }
    Value::Object(args)
}

fn furniture_data(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui, room: u64, id: u64) -> Option<String> {
    let prj: &Project = &session.prj;
    let e = &prj.layout.enclosures[room_index(prj, room)?];
    let now = e.obstructions.iter().find(|o| o.id == id)?.clone();
    let mut o = match &st.edit {
        Some(Edit::Furniture(i, o)) if *i == id => o.clone(),
        _ => now.clone(),
    };
    let mut asked = None;
    let typing = openecraft_ui::ui_kit::card(ui, |ui| {
        openecraft_ui::ui_kit::card_header(ui, &if now.name.is_empty() { tr("Furniture").to_string() } else { now.name.clone() });
        ui.label(RichText::new(&e.name).small().weak());
        let typing = furniture_form(ui, &mut o, e.height);
        if now.lift < e.lighting.plane && now.lift + now.height > e.lighting.plane {
            ui.label(RichText::new(tr("It stands through the working plane: the points in it are no part of the plane")).weak());
        }
        openecraft_ui::ui_kit::hairline(ui);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Task area on it")).on_hover_text(tr("Adds a task area on its top, as large as it; it moves with it")).clicked() {
                asked = Some(true);
            }
            if ui.button(tr("Delete")).clicked() {
                asked = Some(false);
            }
        });
        typing
    });
    st.edit = (o != now).then(|| Edit::Furniture(id, o.clone()));
    match asked {
        Some(true) => return st.add_task_area(session, plugins),
        Some(false) => return st.delete_picked(session, plugins),
        None => {}
    }
    // What is typed or dragged is written when it is left or let go.
    if o == now || typing || ui.ctx().egui_is_using_pointer() {
        return None;
    }
    st.edit = None;
    run(session, plugins, "set_furniture", furniture_args(&now, &o)).err()
}

/// The form of a task area; true while its name is typed.
fn task_form(ui: &mut egui::Ui, t: &mut TaskArea, height: f32) -> bool {
    let mut typing = false;
    egui::Grid::new("lighting_task_area").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        typing = name_field(ui, &mut t.name);
        place_fields(ui, &mut t.x, &mut t.z, &mut t.angle);
        size_fields(ui, &mut t.width, &mut t.depth, 100.0);
        ui.label(tr("Height above the floor"));
        field(ui, &mut t.height, 0.0..=height.max(0.0), 10.0, 0, " mm");
        ui.end_row();
        ui.label(tr("Use"));
        let shown = lighting::use_of(&t.usage).map_or(tr("(as the room)"), |u| tr(u.name));
        egui::ComboBox::from_id_salt("lighting_task_use").selected_text(shown).width(190.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut t.usage, String::new(), tr("(as the room)"));
            for u in lighting::USES {
                ui.selectable_value(&mut t.usage, u.key.to_string(), tr(u.name)).on_hover_text(tr_fmt!("{} lx, uniformity {}", u.lux, u.uniformity));
            }
        });
        ui.end_row();
        let of_use = tr("0: that of the use or of the room");
        ui.label(tr("Required illuminance"));
        field(ui, &mut t.required, 0.0..=20_000.0, 10.0, 0, " lx").on_hover_text(of_use);
        ui.end_row();
        ui.label(tr("Required uniformity"));
        field(ui, &mut t.uniformity, 0.0..=1.0, 0.01, 2, "").on_hover_text(of_use);
        ui.end_row();
        ui.label(tr("Emergency lighting"));
        ui.checkbox(&mut t.high_risk, tr(emergency::RISK.name)).on_hover_text(tr("Work that is dangerous in the dark is done there: the area keeps a tenth of its illuminance, at least 15 lx, in emergency operation"));
        ui.end_row();
    });
    typing
}

/// What `set_task_area` is told to turn `now` into `t`.
fn task_args(now: &TaskArea, t: &TaskArea) -> Value {
    let mut args = Map::new();
    args.insert("id".into(), json!(now.id));
    if t.name != now.name {
        args.insert("name".into(), json!(t.name));
    }
    if t.usage != now.usage {
        args.insert("use".into(), json!(t.usage));
    }
    if (t.x, t.z) != (now.x, now.z) {
        args.insert("x".into(), number(t.x));
        args.insert("z".into(), number(t.z));
    }
    let numbers = [("angle", now.angle, t.angle), ("width", now.width, t.width), ("depth", now.depth, t.depth), ("height", now.height, t.height), ("required", now.required, t.required), ("uniformity", now.uniformity, t.uniformity)];
    for (key, _, to) in numbers.into_iter().filter(|(_, from, to)| from != to) {
        args.insert(key.into(), number(to));
    }
    if t.high_risk != now.high_risk {
        args.insert("high_risk".into(), json!(t.high_risk));
    }
    Value::Object(args)
}

/// The figures of a task area below its form.
fn task_result(ui: &mut egui::Ui, shown: Option<Shown>, id: u64) {
    let Some(shown) = shown else {
        ui.label(RichText::new(tr("Calculating …")).weak());
        return;
    };
    let Some(t) = shown.result.tasks.iter().find(|t| t.id == id) else {
        ui.label(RichText::new(tr("Calculating …")).weak());
        return;
    };
    let lx = |v: f64| tr_fmt!("{} lx", format!("{v:.0}"));
    egui::Grid::new("lighting_task_result").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        row(ui, tr("Average illuminance"), lx(t.average));
        row(ui, tr("Smallest illuminance"), lx(t.minimum));
        row(ui, tr("Largest illuminance"), lx(t.maximum));
        row(ui, tr("Uniformity"), format!("{:.2}", t.uniformity));
        if let Some([average, uniformity]) = t.around {
            ui.label(tr("Surroundings")).on_hover_text(tr("The band of 500 mm around the task area, as far as it lies in the room"));
            ui.label(tr_fmt!("{} lx, uniformity {}", format!("{average:.0}"), format!("{uniformity:.2}")));
            ui.end_row();
        }
        if let Some(lux) = t.around_target() {
            row(ui, tr("Required in the surroundings"), tr_fmt!("{} lx, uniformity {}", format!("{lux:.0}"), furniture::BAND_UNIFORMITY));
        }
    });
    if !shown.current {
        ui.label(RichText::new(tr("Calculating …")).weak());
    } else if let Some(reached) = t.meets() {
        if reached {
            ui.label(RichText::new(tr("The required values are reached")).color(crate::style::ok()));
        } else {
            ui.label(RichText::new(tr("The required values are not reached")).color(crate::style::error()));
        }
    }
}

fn task_data(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui, room: u64, id: u64) -> Option<String> {
    let prj: &Project = &session.prj;
    let e = &prj.layout.enclosures[room_index(prj, room)?];
    let (index, now) = e.task_areas.iter().enumerate().find(|(_, t)| t.id == id).map(|(i, t)| (i, t.clone()))?;
    let mut t = match &st.edit {
        Some(Edit::TaskArea(i, t)) if *i == id => t.clone(),
        _ => now.clone(),
    };
    let typing = openecraft_ui::ui_kit::card(ui, |ui| {
        openecraft_ui::ui_kit::card_header(ui, &furniture::task_name(&now, index));
        ui.label(RichText::new(&e.name).small().weak());
        task_form(ui, &mut t, e.height)
    });
    ui.add_space(6.0);
    let delete = openecraft_ui::ui_kit::card(ui, |ui| {
        task_result(ui, st.results.get(room), id);
        if now.high_risk {
            openecraft_ui::ui_kit::hairline(ui);
            match st.emergency.get(room).filter(|s| s.current) {
                Some(s) => {
                    let rows: Vec<EmergencyRow> = s.result.tasks.iter().zip(report::risk_rows(e, &s.result)).filter(|(t, _)| t.id == id).map(|(_, r)| r).collect();
                    emergency_figures(ui, "lighting_task_emergency", &rows);
                }
                None => {
                    ui.label(RichText::new(tr("Calculating …")).weak());
                }
            }
        }
        openecraft_ui::ui_kit::hairline(ui);
        ui.button(tr("Delete")).clicked()
    });
    st.edit = (t != now).then(|| Edit::TaskArea(id, t.clone()));
    if delete {
        return st.delete_picked(session, plugins);
    }
    if t == now || typing || ui.ctx().egui_is_using_pointer() {
        return None;
    }
    st.edit = None;
    run(session, plugins, "set_task_area", task_args(&now, &t)).err()
}

/// The form of an observer; true while its name is typed.
fn observer_form(ui: &mut egui::Ui, o: &mut Observer, height: f32) -> bool {
    let mut typing = false;
    egui::Grid::new("lighting_observer").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        typing = name_field(ui, &mut o.name);
        ui.label(tr("Place"));
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut o.x).speed(10.0).max_decimals(0).update_while_editing(false).prefix("x ").suffix(" mm"));
            ui.add(egui::DragValue::new(&mut o.z).speed(10.0).max_decimals(0).update_while_editing(false).prefix("z ").suffix(" mm"));
        })
        .response
        .on_hover_text(tr("Where the observer is in the floor plan of the room"));
        ui.end_row();
        ui.label(tr("Height of the eyes"));
        ui.horizontal(|ui| {
            field(ui, &mut o.eye, 300.0..=height.max(300.0), 10.0, 0, " mm").on_hover_text(tr("Above the floor"));
            if ui.selectable_label(o.eye == glare::SEATED, tr("Seated")).on_hover_text(tr_fmt!("{} mm", glare::SEATED)).clicked() {
                o.eye = glare::SEATED;
            }
            if ui.selectable_label(o.eye == glare::STANDING, tr("Standing")).on_hover_text(tr_fmt!("{} mm", glare::STANDING)).clicked() {
                o.eye = glare::STANDING;
            }
        });
        ui.end_row();
        ui.label(tr("Direction of view"));
        field(ui, &mut o.angle, 0.0..=360.0, 1.0, 0, "°").on_hover_text(tr("Clockwise on the plan: 0 looks along x"));
        ui.end_row();
    });
    typing
}

/// What `set_observer` is told to turn `now` into `o`.
fn observer_args(now: &Observer, o: &Observer) -> Value {
    let mut args = Map::new();
    args.insert("id".into(), json!(now.id));
    if o.name != now.name {
        args.insert("name".into(), json!(o.name));
    }
    if (o.x, o.z) != (now.x, now.z) {
        args.insert("x".into(), number(o.x));
        args.insert("z".into(), number(o.z));
    }
    for (key, _, to) in [("eye", now.eye, o.eye), ("angle", now.angle, o.angle)].into_iter().filter(|(_, from, to)| from != to) {
        args.insert(key.into(), number(to));
    }
    Value::Object(args)
}

/// The glare from the windows at an observer: at the moment of the plot while the view
/// shows it, and over the year once that was calculated.
fn observer_daylight(ui: &mut egui::Ui, moment: Option<Shown>, year: Option<YearShown>, id: u64) {
    let now = moment.filter(|s| s.current).and_then(|s| s.result.window_glare.as_ref().and_then(|g| g.of(id)).cloned());
    let share = year.and_then(|y| y.year.glare.seats.iter().find(|s| s.id == id).map(|s| s.share));
    if now.is_none() && share.is_none() {
        return;
    }
    egui::Grid::new("lighting_observer_daylight").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        if let Some(seat) = now {
            ui.label(tr("Glare from the windows")).on_hover_text(tr("The daylight glare probability (DGP) of the windows the observer sees, and how it is felt"));
            ui.label(RichText::new(tr_fmt!("DGP {}, {}", format!("{:.2}", seat.dgp), tr(seat.class().name()))).color(glare_colour(seat.class())));
            ui.end_row();
        }
        if let Some(share) = share {
            ui.label(tr("Hours with glare from the windows")).on_hover_text(tr(GLARE_TIP));
            ui.label(tr_fmt!("{} % of the hours of use", format!("{:.0}", share * 100.0)));
            ui.end_row();
        }
    });
}

/// The glare of an observer below its form.
fn observer_result(ui: &mut egui::Ui, shown: Option<Shown>, id: u64) {
    let Some(g) = shown.as_ref().filter(|s| s.current).and_then(|s| s.result.glare.as_ref()) else {
        ui.label(RichText::new(tr("Calculating …")).weak());
        return;
    };
    let Some(seat) = g.of(id) else {
        ui.label(RichText::new(g.unrated.map_or(tr("Not rated"), |u| tr(u.text()))).weak());
        return;
    };
    egui::Grid::new("lighting_observer_result").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        ui.label(tr("Glare rating")).on_hover_text(tr("The unified glare rating (UGR) of the luminaires the observer sees, as new"));
        ui.label(tr_fmt!("UGR {}", glare::written(seat.ugr)));
        ui.end_row();
        if g.limit > 0.0 {
            row(ui, tr("Limit of the glare rating"), tr_fmt!("UGR {}", g.limit));
        }
        ui.label(tr("Luminance of the background")).on_hover_text(tr("From the light the surfaces of the room reflect to the eyes"));
        ui.label(format!("{:.0} cd/m²", seat.background));
        ui.end_row();
    });
    if g.limit > 0.0 {
        if glare::within(seat.ugr, g.limit) {
            ui.label(RichText::new(tr("The required values are reached")).color(crate::style::ok()));
        } else {
            ui.label(RichText::new(tr("The required values are not reached")).color(crate::style::error()));
        }
    }
}

fn observer_data(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui, room: u64, id: u64) -> Option<String> {
    let prj: &Project = &session.prj;
    let e = &prj.layout.enclosures[room_index(prj, room)?];
    let (index, now) = e.observers.iter().enumerate().find(|(_, o)| o.id == id).map(|(i, o)| (i, o.clone()))?;
    let mut o = match &st.edit {
        Some(Edit::Observer(i, o)) if *i == id => o.clone(),
        _ => now.clone(),
    };
    let typing = openecraft_ui::ui_kit::card(ui, |ui| {
        openecraft_ui::ui_kit::card_header(ui, &glare::observer_name(&now, index));
        ui.label(RichText::new(&e.name).small().weak());
        observer_form(ui, &mut o, e.height)
    });
    ui.add_space(6.0);
    let delete = openecraft_ui::ui_kit::card(ui, |ui| {
        observer_result(ui, st.results.get(room), id);
        observer_daylight(ui, st.moment.get(room), st.years.get(room), id);
        openecraft_ui::ui_kit::hairline(ui);
        ui.button(tr("Delete")).clicked()
    });
    st.edit = (o != now).then(|| Edit::Observer(id, o.clone()));
    if delete {
        return st.delete_picked(session, plugins);
    }
    if o == now || typing || ui.ctx().egui_is_using_pointer() {
        return None;
    }
    st.edit = None;
    run(session, plugins, "set_observer", observer_args(&now, &o)).err()
}

/// What a field of luminaires is made of in room `id`, and the button that arranges it;
/// true when it was pressed.
fn field_form(session: &Session, st: &mut LightingPanes, ui: &mut egui::Ui, id: u64) -> bool {
    ui.strong(tr("Field of luminaires"));
    let chosen = st.field_part(session);
    let parts: Vec<(String, String)> = st.field_parts(session).to_vec();
    let Some(chosen) = chosen else {
        ui.label(RichText::new(tr("No luminaire for the ceiling with a light distribution or a luminous flux is known")).weak());
        return false;
    };
    egui::ComboBox::from_id_salt("lighting_field_part").selected_text(&chosen).width(230.0).show_ui(ui, |ui| {
        for (number, description) in &parts {
            if ui.selectable_label(*number == chosen, number).on_hover_text(description).clicked() {
                st.field.part = number.clone();
            }
        }
    });
    ui.checkbox(&mut st.field.keep, tr("Keep the luminaires on the ceiling")).on_hover_text(tr("They stay and shine with the field; otherwise the field takes their place"));
    let pressed = ui.button(tr("Arrange")).on_hover_text(tr("Puts the smallest regular field of this luminaire that reaches the required illuminance on the ceiling of the room")).clicked();
    if let Some((_, text)) = st.field.done.as_ref().filter(|d| d.0 == id) {
        ui.label(RichText::new(text).weak());
    }
    pressed
}

fn luminaire_form(ui: &mut egui::Ui, v: &mut Placing, lum: &lighting::Luminaire, height: f32) {
    egui::Grid::new("lighting_luminaire").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        row(ui, tr("Part"), lum.part.clone());
        if lum.suspension.is_some() {
            ui.label(tr("Place"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut v.at[0]).speed(10.0).max_decimals(0).update_while_editing(false).prefix("x ").suffix(" mm"));
                ui.add(egui::DragValue::new(&mut v.at[1]).speed(10.0).max_decimals(0).update_while_editing(false).prefix("z ").suffix(" mm"));
            })
            .response
            .on_hover_text(tr("Its middle in the floor plan of the room"));
            ui.end_row();
            ui.label(tr("Below the ceiling"));
            field(ui, &mut v.suspension, 0.0..=height.max(0.0), 10.0, 0, " mm").on_hover_text(tr("How far it hangs below the ceiling"));
            ui.end_row();
            ui.label(tr("Turn"));
            let quarter = |turn: f32| ((turn / 90.0).round() as i32).rem_euclid(4);
            egui::ComboBox::from_id_salt("lighting_turn").selected_text(format!("{}°", quarter(v.turn) * 90)).show_ui(ui, |ui| {
                for k in 0..4 {
                    if ui.selectable_label(quarter(v.turn) == k, format!("{}°", k * 90)).clicked() {
                        v.turn = (k * 90) as f32;
                    }
                }
            })
            .response
            .on_hover_text(tr("The plane C0 of its light distribution turns with it"));
            ui.end_row();
        } else {
            row(ui, tr("Place"), tr("On a wall: it is moved in the layout space").to_string());
        }
        row(ui, tr("Height above the floor"), format!("{:.0} mm", lum.height));
        let light = match lum.source {
            Source::File => tr("The light distribution of its part"),
            Source::Flux => tr("Estimated from the luminous flux of its part"),
            Source::Unknown => tr("None: it stays dark"),
        };
        row(ui, tr("Light distribution"), light.to_string());
        if lum.flux > 0.0 {
            row(ui, tr("Luminous flux"), format!("{:.0} lm", lum.flux));
        }
        if lum.power > 0.0 {
            row(ui, tr("Power"), format!("{:.0} W", lum.power));
        }
        ui.label(tr("In emergency operation"));
        ui.label(match (lum.emergency > 0.0, lum.standby) {
            (true, true) => tr_fmt!("{} lm, an emergency luminaire: dark while the mains are there", format!("{:.0}", lum.emergency)),
            (true, false) => tr_fmt!("{} lm", format!("{:.0}", lum.emergency)),
            (false, _) => tr("Dark").to_string(),
        });
        ui.end_row();
        if lum.flux > 0.0 {
            ui.label(tr("Emergency unit"));
            field(ui, &mut v.unit, 0.0..=lum.flux, 10.0, 0, " lm").on_hover_text(tr("Luminous flux this luminaire gives in emergency operation with an emergency unit of its own, whatever its part says; 0: as its part says"));
            ui.end_row();
        }
    });
}

fn luminaire_data(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui, room: u64, item: u64) -> Option<String> {
    let prj: &Project = &session.prj;
    let ri = room_index(prj, room)?;
    let lum = lighting::luminaires(prj, ri).into_iter().find(|l| l.item == item)?;
    let now = Placing { at: lum.at, suspension: lum.suspension.unwrap_or(0.0), turn: lum.turn, unit: emergency::unit(&prj.layout.enclosures[ri], item).unwrap_or(0.0) };
    let mut v = match &st.edit {
        Some(Edit::Luminaire(i, v)) if *i == item => *v,
        _ => now,
    };
    openecraft_ui::ui_kit::card(ui, |ui| {
        openecraft_ui::ui_kit::card_header(ui, lum.name());
        ui.label(RichText::new(&prj.layout.enclosures[ri].name).small().weak());
        luminaire_form(ui, &mut v, &lum, prj.layout.enclosures[ri].height);
    });
    st.edit = (v != now).then_some(Edit::Luminaire(item, v));
    if v == now || ui.ctx().egui_is_using_pointer() {
        return None;
    }
    st.edit = None;
    let mut args = Map::new();
    args.insert("item".into(), json!(item));
    if v.at != now.at {
        args.insert("x".into(), number(v.at[0]));
        args.insert("z".into(), number(v.at[1]));
    }
    if v.suspension != now.suspension {
        args.insert("suspension".into(), number(v.suspension));
    }
    if v.turn != now.turn {
        args.insert("turn".into(), number(v.turn));
    }
    if v.unit != now.unit {
        args.insert("emergency".into(), number(v.unit));
    }
    run(session, plugins, "set_luminaire", Value::Object(args)).err()
}

/// The form of an escape route; true while its name is typed.
fn route_form(ui: &mut egui::Ui, r: &mut EscapeRoute) -> bool {
    let mut typing = false;
    egui::Grid::new("lighting_route").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        typing = name_field(ui, &mut r.name);
        ui.label(tr("Width"));
        field(ui, &mut r.width, emergency::NARROWEST..=emergency::WIDEST, 10.0, 0, " mm").on_hover_text(tr("Its middle band is half as wide; a wider route is an open area or several routes"));
        ui.end_row();
    });
    ui.strong(tr("Points of the centre line"));
    ui.label(RichText::new(tr("From the start to the exit, in the floor plan of the building; in the lighting view they are dragged, a double click on the route adds one")).weak());
    let mut gone = None;
    let several = r.points.len() > 2;
    egui::Grid::new("lighting_route_points").num_columns(3).spacing([10.0, 4.0]).show(ui, |ui| {
        for (k, q) in r.points.iter_mut().enumerate() {
            ui.label((k + 1).to_string());
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut q[0]).speed(10.0).max_decimals(0).update_while_editing(false).prefix("x ").suffix(" mm"));
                ui.add(egui::DragValue::new(&mut q[1]).speed(10.0).max_decimals(0).update_while_editing(false).prefix("z ").suffix(" mm"));
            });
            if ui.add_enabled(several, egui::Button::new(tr("Remove")).small()).on_hover_text(tr("Takes the point out of the route")).clicked() {
                gone = Some(k);
            }
            ui.end_row();
        }
    });
    if let Some(k) = gone {
        r.points.remove(k);
    }
    if ui.button(tr("Add point")).on_hover_text(tr("Adds a point one metre beyond the exit: the new exit")).clicked() {
        if let [.., a, b] = r.points[..] {
            let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(1.0);
            r.points.push([b[0] + (b[0] - a[0]) / len * 1000.0, b[1] + (b[1] - a[1]) / len * 1000.0]);
        }
    }
    typing
}

/// What `set_escape_route` is told to turn `now` into `r`.
fn route_args(now: &EscapeRoute, r: &EscapeRoute) -> Value {
    let mut args = Map::new();
    args.insert("id".into(), json!(now.id));
    if r.name != now.name {
        args.insert("name".into(), json!(r.name));
    }
    if r.width != now.width {
        args.insert("width".into(), number(r.width));
    }
    if r.points != now.points {
        args.insert("points".into(), Value::Array(r.points.iter().map(|q| json!([number(q[0]), number(q[1])])).collect()));
    }
    Value::Object(args)
}

/// The figures of an escape route below its form.
fn route_result(ui: &mut egui::Ui, r: Option<&RouteResult>) {
    let Some(r) = r else {
        ui.label(RichText::new(tr("Calculating …")).weak());
        return;
    };
    egui::Grid::new("lighting_route_result").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
        row(ui, tr("Length"), format!("{:.1} m", r.length));
        row(ui, tr("Required"), report::route_row(r).required);
        ui.label(tr("Smallest illuminance")).on_hover_text(tr("On the centre line, straight from the luminaires that shine in emergency operation"));
        ui.label(tr_fmt!("{} lx", emergency::written(r.minimum)));
        ui.end_row();
        row(ui, tr("Largest illuminance"), tr_fmt!("{} lx", emergency::written(r.maximum)));
        if r.maximum > 0.0 {
            row(ui, tr("Evenness"), emergency::written_ratio(r.ratio()));
        }
        ui.label(tr("Middle band")).on_hover_text(tr("The darkest point on the edges of the band half as wide as the route: half of what the centre line asks for"));
        ui.label(tr_fmt!("{} lx", emergency::written(r.band)));
        ui.end_row();
    });
    let (text, colour) = verdict_text(report::route_row(r).verdict);
    ui.label(RichText::new(text).color(colour.unwrap_or(ui.visuals().text_color())));
    let missing = |kind: emergency::PlaceKind| r.places.iter().filter(|p| p.kind == kind && !p.lit).count();
    let within = f64::from(emergency::NEAR) / 1000.0;
    if missing(emergency::PlaceKind::Exit) > 0 {
        ui.label(RichText::new(tr_fmt!("No emergency luminaire within {} m of the exit", within)).color(crate::style::warning()));
    }
    for (kind, count) in [(emergency::PlaceKind::Bend, missing(emergency::PlaceKind::Bend)), (emergency::PlaceKind::Door, missing(emergency::PlaceKind::Door))] {
        if count > 0 && kind == emergency::PlaceKind::Bend {
            ui.label(RichText::new(tr_fmt!("Bends without an emergency luminaire within {} m: {}", within, count)).color(crate::style::warning()));
        } else if count > 0 {
            ui.label(RichText::new(tr_fmt!("Doors without an emergency luminaire within {} m: {}", within, count)).color(crate::style::warning()));
        }
    }
    if r.gap > 1.0 {
        ui.label(RichText::new(tr_fmt!("{} m of the route lie outside the rooms of its level or in furniture and are not calculated", format!("{:.1}", r.gap))).color(crate::style::warning()));
    }
}

fn route_data(session: &mut Session, plugins: &Plugins, st: &mut LightingPanes, ui: &mut egui::Ui, id: u64) -> Option<String> {
    let prj: &Project = &session.prj;
    let (bi, li, index) = emergency::find_route(prj, id)?;
    let (b, level) = (&prj.layout.buildings[bi], &prj.layout.buildings[bi].levels[li]);
    let now = level.escape_routes[index].clone();
    let mut r = match &st.edit {
        Some(Edit::Route(i, r)) if *i == id => r.clone(),
        _ => now.clone(),
    };
    let typing = openecraft_ui::ui_kit::card(ui, |ui| {
        openecraft_ui::ui_kit::card_header(ui, &emergency::route_name(&now, index));
        ui.label(RichText::new(format!("{} {}", b.name, level.name)).small().weak());
        route_form(ui, &mut r)
    });
    ui.add_space(6.0);
    let delete = openecraft_ui::ui_kit::card(ui, |ui| {
        route_result(ui, st.routes.iter().find(|x| x.id == id));
        openecraft_ui::ui_kit::hairline(ui);
        ui.button(tr("Delete")).clicked()
    });
    st.edit = (r != now).then(|| Edit::Route(id, r.clone()));
    if delete {
        return st.delete_picked(session, plugins);
    }
    if r == now || typing || ui.ctx().egui_is_using_pointer() {
        return None;
    }
    st.edit = None;
    run(session, plugins, "set_escape_route", route_args(&now, &r)).err()
}

/// What the table says of a room in its last column, and in which colour.
fn state(l: &RoomLighting, shown: Option<&Shown>) -> (&'static str, Option<egui::Color32>) {
    let Some(shown) = shown.filter(|s| s.current) else { return (tr("Calculating …"), None) };
    let verdict = Verdict::of(l, &shown.result);
    let colour = match verdict {
        Verdict::NoLight => Some(crate::style::warning()),
        Verdict::NothingRequired => None,
        Verdict::Reached => Some(crate::style::ok()),
        Verdict::NotReached => Some(crate::style::error()),
    };
    (tr(verdict.text()), colour)
}

/// What the table says of a task area in its last column, and in which colour.
fn task_state(shown: Option<&Shown>, t: &lighting::result::TaskResult) -> (&'static str, Option<egui::Color32>) {
    let Some(shown) = shown.filter(|s| s.current) else { return (tr("Calculating …"), None) };
    let verdict = Verdict::of_task(&shown.result, t);
    let colour = match verdict {
        Verdict::NoLight => Some(crate::style::warning()),
        Verdict::NothingRequired => None,
        Verdict::Reached => Some(crate::style::ok()),
        Verdict::NotReached => Some(crate::style::error()),
    };
    (tr(verdict.text()), colour)
}

/// The rooms and below each its task areas and its observers with the values asked for
/// and reached. A click on a room, a task area or an observer shows it in the lighting
/// view: `true` when one was chosen.
pub fn lighting_results_pane(session: &mut Session, st: &mut LightingPanes, ui: &mut egui::Ui) -> bool {
    st.refresh(session, ui.ctx());
    let prj: &Project = &session.prj;
    st.view.settle(prj);
    let rooms = panel::rooms(&prj.layout);
    if rooms.is_empty() {
        ui.label(tr("No rooms: draw the rooms in the layout space and place luminaires on their ceilings"));
        return false;
    }
    let mut chosen = None;
    let mut task = None;
    let mut route = None;
    openecraft_ui::ui_kit::card(ui, |ui| {
        egui::ScrollArea::both().id_salt("lighting_results").auto_shrink([false, false]).show(ui, |ui| {
            openecraft_ui::ui_kit::table("lighting_results").num_columns(10).spacing([14.0, 4.0]).show(ui, |ui| {
                openecraft_ui::ui_kit::table_header(ui, &[tr("Room"), tr("Use"), tr("Required"), tr("Average"), tr("Smallest"), tr("Uniformity"), tr("UGR"), tr("Luminaires"), tr("Power"), tr("Result")]);
                for ri in rooms {
                    let e = &prj.layout.enclosures[ri];
                    let shown = st.results.get(e.id);
                    if ui.selectable_label(st.view.picked == Some(Picked::Room(e.id)), &e.name).on_hover_text(tr("Shows the room in the lighting view")).clicked() {
                        chosen = Some(ri);
                    }
                    ui.label(lighting::use_of(&e.lighting.usage).map_or("", |u| tr(u.name)));
                    ui.label(lighting::report::required(&e.lighting));
                    match shown.as_ref().map(|s| &s.result) {
                        Some(c) => {
                            ui.label(tr_fmt!("{} lx", format!("{:.0}", c.average)));
                            ui.label(tr_fmt!("{} lx", format!("{:.0}", c.minimum)));
                            ui.label(format!("{:.2}", c.uniformity));
                            let why = c.glare.as_ref().and_then(|g| g.unrated).map_or(tr("The glare rating of the luminaires at the seat where they glare most"), |u| tr(u.text()));
                            ui.label(lighting::report::rating(c)).on_hover_text(why);
                            ui.label(if c.dark > 0 { format!("{} + {}", c.lights, c.dark) } else { c.lights.to_string() }).on_hover_text(tr("Luminaires that shine, and those that stay dark for lack of data"));
                            ui.label(format!("{:.1} W/m²", c.power_density()));
                        }
                        None => (0..6).for_each(|_| {
                            ui.label("");
                        }),
                    }
                    let (text, colour) = state(&e.lighting, shown.as_ref());
                    ui.label(RichText::new(text).color(colour.unwrap_or(ui.visuals().text_color())));
                    ui.end_row();
                    // Its task areas below it, each with what it asks for itself.
                    for t in shown.iter().flat_map(|s| &s.result.tasks) {
                        let picked = Picked::TaskArea(e.id, t.id);
                        if ui.selectable_label(st.view.picked == Some(picked), format!("    {}", t.name)).on_hover_text(tr("Shows the task area in the lighting view")).clicked() {
                            task = Some((ri, picked));
                        }
                        ui.label(e.task_areas.iter().find(|a| a.id == t.id).and_then(|a| lighting::use_of(&a.usage)).map_or("", |u| tr(u.name)));
                        ui.label(lighting::report::asked(t.target));
                        ui.label(tr_fmt!("{} lx", format!("{:.0}", t.average)));
                        ui.label(tr_fmt!("{} lx", format!("{:.0}", t.minimum)));
                        ui.label(format!("{:.2}", t.uniformity));
                        ui.label("");
                        ui.label("");
                        ui.label("");
                        let (text, colour) = task_state(shown.as_ref(), t);
                        ui.label(RichText::new(text).color(colour.unwrap_or(ui.visuals().text_color())));
                        ui.end_row();
                    }
                    // Its observers, each with the glare where it is.
                    let glare = shown.as_ref().filter(|s| s.current).and_then(|s| s.result.glare.as_ref());
                    for (i, o) in e.observers.iter().enumerate() {
                        let picked = Picked::Observer(e.id, o.id);
                        if ui.selectable_label(st.view.picked == Some(picked), format!("    {}", glare::observer_name(o, i))).on_hover_text(tr("Shows the observer in the lighting view")).clicked() {
                            task = Some((ri, picked));
                        }
                        let limit = glare.map_or(0.0, |g| g.limit);
                        ui.label("");
                        ui.label(if limit > 0.0 { tr_fmt!("UGR at most {}", limit) } else { String::new() });
                        (0..3).for_each(|_| {
                            ui.label("");
                        });
                        let seat = glare.and_then(|g| g.of(o.id));
                        ui.label(seat.map_or(String::new(), |s| glare::written(s.ugr)));
                        ui.label("");
                        ui.label("");
                        let (text, colour) = match (glare, seat) {
                            (None, _) => (tr("Calculating …"), None),
                            (Some(_), None) => (tr("Not rated"), None),
                            (Some(_), Some(_)) if limit <= 0.0 => (tr(Verdict::NothingRequired.text()), None),
                            (Some(_), Some(s)) if glare::within(s.ugr, limit) => (tr(Verdict::Reached.text()), Some(crate::style::ok())),
                            (Some(_), Some(_)) => (tr(Verdict::NotReached.text()), Some(crate::style::error())),
                        };
                        ui.label(RichText::new(text).color(colour.unwrap_or(ui.visuals().text_color())));
                        ui.end_row();
                    }
                }
                // The emergency lighting below the rooms: escape routes, open areas, high-risk task areas.
                let emergency_row = |ui: &mut egui::Ui, r: &EmergencyRow, picked: bool, current: bool, tip: &str| {
                    let clicked = ui.selectable_label(picked, &r.name).on_hover_text(tip).clicked();
                    ui.label(&r.kind);
                    ui.label(&r.required);
                    for lux in [&r.average, &r.smallest] {
                        ui.label(if lux.is_empty() { String::new() } else { tr_fmt!("{} lx", lux) });
                    }
                    ui.label(&r.evenness);
                    (0..3).for_each(|_| {
                        ui.label("");
                    });
                    let (text, colour) = if current { verdict_text(r.verdict) } else { (tr("Calculating …"), None) };
                    ui.label(RichText::new(text).color(colour.unwrap_or(ui.visuals().text_color())));
                    ui.end_row();
                    clicked
                };
                for r in &st.routes {
                    if emergency_row(ui, &report::route_row(r), st.view.picked == Some(Picked::Route(r.level, r.id)), true, tr("Shows the escape route in the lighting view")) {
                        route = Some(r.id);
                    }
                }
                for ri in emergency::rooms(prj) {
                    let e = &prj.layout.enclosures[ri];
                    let Some(shown) = st.emergency.get(e.id) else { continue };
                    for r in report::room_rows(e, &shown.result) {
                        if emergency_row(ui, &r, false, shown.current, tr("Shows the room in the lighting view")) {
                            chosen = Some(ri);
                        }
                    }
                }
                // The daylight of the rooms a daylight factor is asked of.
                for ri in daylight::rooms(prj) {
                    let e = &prj.layout.enclosures[ri];
                    let Some(shown) = st.daylight.get(e.id) else { continue };
                    let r = report::daylight_row(&prj.layout.daylight, e, &shown.result, daylight::panes(prj, ri).iter().filter(|p| p.open).count());
                    if ui.selectable_label(false, &r.name).on_hover_text(tr("Shows the room in the lighting view")).clicked() {
                        chosen = Some(ri);
                    }
                    ui.label(&r.kind);
                    ui.label(&r.required);
                    ui.label(tr_fmt!("{} %", r.average));
                    ui.label(tr_fmt!("{} %", r.smallest));
                    ui.label(tr_fmt!("Median {} %", r.median));
                    (0..3).for_each(|_| {
                        ui.label("");
                    });
                    let (text, colour) = if shown.current { verdict_text(r.verdict) } else { (tr("Calculating …"), None) };
                    ui.label(RichText::new(text).color(colour.unwrap_or(ui.visuals().text_color())));
                    ui.end_row();
                }
            });
        });
    });
    if let Some(id) = route {
        st.view.show_route(prj, id);
    } else if let Some((ri, picked)) = task {
        st.view.show_room(prj, ri);
        st.view.picked = Some(picked);
    } else if let Some(ri) = chosen {
        st.view.show_room(prj, ri);
    }
    chosen.is_some() || task.is_some() || route.is_some()
}

#[cfg(test)]
mod tests;
