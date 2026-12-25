//! Laying wires, cables and tubes by hand in the panel layout: the tool that sets control
//! points one after the other on the surfaces of the enclosure, the tool that lets a route
//! follow another one, the control point selected (moved with the arrow keys) and the rays
//! along the axes of the space that go out from a control point and catch the pointer.

use super::routing_ui::{self, ControlDrag, Handle};
use super::{PanelUi, Tool, View};
use crate::commands::Cmd;
use crate::shortcuts::Action;
use egui::{Color32, Key, Painter, Pos2, Rect, Shape, Stroke};
use openecraft_core::analysis::Analysis;
use openecraft_core::engine::CopyOnWrite;
use openecraft_core::geom::{p, P};
use openecraft_core::model::routing3d::{ControlPoint, Joint, Surface};
use openecraft_core::model::Project;
use openecraft_core::panel::{self, Face, SitePose};
use openecraft_core::parts::vec3::{dist, dot, sub, V3};
use openecraft_core::routing3d::{self, manual, over_door::Way, RoutedItem, RouteKind};
use openecraft_i18n::{tr, tr_fmt};

/// How near (pixels) the pointer is caught by a ray, and how far from the control point the
/// rays begin to catch it.
const CATCH: f32 = 8.0;
const CATCH_FROM: f32 = 14.0;
/// From which angle on (radians) control points are set on the door, and how deep what is mounted
/// on it reaches, mm.
const DOOR_AJAR: f32 = 0.1;
const DOOR_REACH: f32 = 200.0;
/// How far a ray reaches, mm.
const RAY: f32 = 4000.0;
/// Colours of the rays along x, y and z.
const AXES: [Color32; 3] = [Color32::from_rgb(214, 70, 60), Color32::from_rgb(60, 160, 70), Color32::from_rgb(60, 110, 225)];
/// How many steps of the grid an arrow key moves a control point, and with Shift.
const STEP: f32 = 1.0;
const JUMP: f32 = 5.0;
/// How near (mm) to the wall of a cable duct a point on a ray lies in it.
const DUCT_REACH: f32 = 5.0;

/// What the ribbon asked for, done where the project can be changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Slant,
    AutoStretch,
    Automatic,
}

/// The state of laying routes by hand.
#[derive(Clone, Debug, Default)]
pub(super) struct Hand {
    /// The control point of the route selected that is selected.
    pub marker: Option<usize>,
    /// The next control points go before it: the route is laid from its end.
    back: bool,
    /// The next stretches run slanted.
    slant: bool,
    /// The automatic routing lays the next stretches.
    auto: bool,
    /// The route last laid by hand or followed, offered to follow.
    leader: Option<String>,
    /// The route that is to follow the one clicked next ([`Tool::FollowRoute`]).
    pub follower: Option<String>,
    /// Where it goes over to that one, or leaves it; without it follows it all its way.
    place: Option<(Joint, V3)>,
    ask: Option<Ask>,
}

/// What a frame of the 3D view gives the tools: how view coordinates come from layout
/// coordinates and the screen from those.
pub(super) struct Space3d<'a> {
    /// Layout to view coordinates, through the enclosure of the control point the rays go out
    /// from.
    pub to_view: &'a dyn Fn(V3) -> V3,
    /// The same through an enclosure, or (`None`) the one shown that the point lies in, and
    /// where it lies on a leaf of its door, with that.
    pub through: &'a dyn Fn(Option<usize>, Option<usize>, V3) -> V3,
    /// How far the doors stand open.
    pub door_angle: f32,
    /// The enclosures shown and where they stand in the view.
    pub shown: &'a [(usize, SitePose)],
    pub screen: &'a dyn Fn(V3) -> Option<(Pos2, f32)>,
    pub eye: V3,
    /// The direction the pointer looks in.
    pub toward: V3,
}

impl Space3d<'_> {
    /// The enclosure the view point `v` lies in, of those the route `it` runs through and
    /// their line-ups (a cabinet before the room it stands in, otherwise the nearest one),
    /// the point in layout coordinates (door closed), and whether it lies on the open door.
    pub fn hit(&self, prj: &Project, it: &RoutedItem, v: V3) -> Option<(usize, V3, bool)> {
        let near: Vec<usize> = it.enclosures.iter().flat_map(|&k| panel::lineup_of(&prj.layout, k).into_iter().chain([k])).collect();
        // How far it lies out of the box; on its outside is in it.
        let out = |l: V3, lo: V3, hi: V3| Some((0..3).map(|a| (lo[a] - l[a]).max(l[a] - hi[a]).max(0.0)).sum::<f32>()).filter(|d| *d >= 1.0).unwrap_or(0.0);
        let of = self.shown.iter().filter(|s| near.contains(&s.0)).flat_map(|&(k, pose)| {
            let (e, l) = (&prj.layout.enclosures[k], pose.local(v));
            let inside = (out(l, [0.0; 3], [e.width, e.height, e.depth]), e.is_room(), false, k, l);
            // The leaves of the door turned back with what is mounted on them.
            let open = self.door_angle > DOOR_AJAR && !e.is_room();
            let leaves = if open { panel::doors::leaves(e) } else { Vec::new() };
            let on_door = leaves.into_iter().map(move |leaf| {
                let l = super::door_unswing(e, &leaf, self.door_angle, l);
                (out(l, [leaf.x, 0.0, e.depth - DOOR_REACH], [leaf.x + leaf.w, e.height, e.depth + DOOR_REACH]), false, true, k, l)
            });
            std::iter::once(inside).chain(on_door)
        });
        let (_, _, door, k, l) = of.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)))?;
        let at = panel::positions(&prj.layout)[k];
        Some((k, [at[0] + l[0], at[1] + prj.layout.enclosures[k].height - l[1], at[2] + l[2]], door))
    }

    /// The control point of the route `it` on the surface at the view point `v`.
    fn surface(&self, prj: &Project, it: &RoutedItem, v: V3) -> Option<ControlPoint> {
        let (k, q, door) = self.hit(prj, it, v)?;
        Some(if door { manual::door_point(prj, k, q) } else { manual::surface_point(prj, k, it.diameter / 2.0, q) })
    }

    /// The ray along `axis` from `from` as drawn: as far to both sides as it is in front of
    /// the eye.
    fn ray(&self, from: V3, axis: usize, reach: f32) -> Option<[Pos2; 2]> {
        let end = |sign: f32| {
            let mut by = reach;
            while by > 1.0 {
                let mut q = from;
                q[axis] += sign * by;
                if let Some(s) = (self.screen)((self.to_view)(q)) {
                    return Some(s.0);
                }
                by *= 0.6;
            }
            None
        };
        Some([end(-1.0)?, end(1.0)?])
    }

    /// The ray from `from` that catches the pointer: its axis and the point on it nearest
    /// to where the pointer looks.
    pub fn caught(&self, from: V3, ptr: Pos2) -> Option<(usize, V3)> {
        let origin = (self.screen)((self.to_view)(from))?.0;
        if origin.distance(ptr) < CATCH_FROM {
            return None;
        }
        let near = |axis: usize| {
            let [a, b] = self.ray(from, axis, RAY)?;
            // An axis that looks at the eye has no length on the screen.
            (a.distance(b) > 60.0).then(|| openecraft_core::geom::dist_to_segment(p(ptr.x, ptr.y), p(a.x, a.y), p(b.x, b.y)))
        };
        let (axis, _) = (0..3).filter_map(|k| near(k).filter(|d| *d <= CATCH).map(|d| (k, d))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        let o = (self.to_view)(from);
        let mut q = from;
        q[axis] += 1.0;
        let u = sub((self.to_view)(q), o);
        let w = sub(o, self.eye);
        let b = dot(u, self.toward);
        let along = 1.0 - b * b;
        if along < 1e-3 {
            return None;
        }
        let t = (b * dot(self.toward, w) - dot(u, w)) / along;
        let mut at = from;
        at[axis] += t;
        Some((axis, at))
    }

    fn draw(&self, painter: &Painter, from: V3, caught: Option<usize>, reach: f32) {
        for (axis, color) in AXES.into_iter().enumerate() {
            if let Some(ends) = self.ray(from, axis, reach) {
                draw_ray(painter, ends, color, caught == Some(axis));
            }
        }
    }
}

fn draw_ray(painter: &Painter, ends: [Pos2; 2], color: Color32, caught: bool) {
    match caught {
        true => {
            painter.line_segment(ends, Stroke::new(2.0, color));
        }
        false => painter.extend(Shape::dashed_line(&ends, Stroke::new(1.0, color.gamma_multiply(0.6)), 6.0, 5.0)),
    }
}

/// The ray along x (0) or y (1) of the face shown from `from` that catches the pointer (on
/// the screen).
fn caught_2d(from: Pos2, ptr: Pos2) -> Option<usize> {
    let d = ptr - from;
    if d.length() < CATCH_FROM {
        None
    } else if d.y.abs() <= CATCH && d.x.abs() > d.y.abs() {
        Some(0)
    } else if d.x.abs() <= CATCH {
        Some(1)
    } else {
        None
    }
}

/// The axes of a face in which a control point goes onto the grid: along the ray it is on,
/// otherwise both.
fn grid_axes(ray: Option<usize>) -> [bool; 2] {
    [ray != Some(1), ray != Some(0)]
}

/// The front view as the tools need it.
pub(super) struct Front<'a> {
    pub ei: usize,
    pub rect: Rect,
    pub to_plate: &'a dyn Fn(Pos2) -> P,
    pub to_screen: &'a dyn Fn(P) -> Pos2,
}

impl PanelUi {
    /// One of the tools that lay routes by hand is chosen.
    pub(super) fn hand_tool(&self) -> bool {
        matches!(self.tool, Tool::RouteByHand | Tool::FollowRoute | Tool::LayUnder)
    }

    /// The 3D view needs what is under the pointer for a control point.
    pub(super) fn hand_needs_faces(&self) -> bool {
        self.tool == Tool::RouteByHand || self.control_drag.is_some()
    }

    /// Lets the stretch to the control point selected, while laying by hand the next ones, run
    /// slanted, or in right angles again (Layout space › Routing).
    pub fn slant_route(&mut self) {
        self.hand.ask = Some(Ask::Slant);
    }

    /// The automatic routing lays the stretch to the control point selected, while laying by hand
    /// the next ones, or that is laid by hand again (Layout space › Routing).
    pub fn automatic_stretch(&mut self) {
        self.hand.ask = Some(Ask::AutoStretch);
    }

    /// The route selected is laid by the automatic routing again (Layout space › Routing).
    pub fn route_automatically(&mut self) {
        self.hand.ask = Some(Ask::Automatic);
    }

    /// The ribbon asked for a change that the next frame of the view makes.
    pub fn hand_asks(&self) -> bool {
        self.hand.ask.is_some()
    }

    /// The next stretches laid by hand run slanted.
    pub fn slanting(&self) -> bool {
        self.hand.slant
    }

    /// The automatic routing lays the next stretches while a route is laid by hand.
    pub fn stretching(&self) -> bool {
        self.hand.auto
    }

    /// A wire, cable or tube is selected.
    pub fn route_selected(&self) -> bool {
        self.selected_route.is_some() || self.selected_wire.is_some()
    }

    /// A control point is selected.
    pub(super) fn hand_marker(&self) -> bool {
        self.hand.marker.is_some()
    }

    /// Esc: ends the tool; without one the control point is no longer selected.
    pub(super) fn stop_hand(&mut self) {
        if self.hand_tool() {
            self.set_tool(Tool::Select);
        }
        self.hand.marker = None;
    }

    pub(super) fn hand_tool_chosen(&mut self) {
        self.hand.follower = None;
        self.hand.place = None;
        self.hand.back = false;
        if self.tool == Tool::RouteByHand && self.hand.marker.is_none() {
            (self.hand.slant, self.hand.auto) = (false, false);
        }
    }

    /// What the tool chosen waits for.
    pub(super) fn hand_help(&self, an: &Analysis) -> &'static str {
        match (&self.tool, self.control_key(an).is_some()) {
            (Tool::LayUnder, _) => tr("Click the wire, cable or tube it is to lie under in the cable duct · Esc: stop"),
            (Tool::FollowRoute, _) if self.hand.follower.is_none() => tr("Click the wire, cable or tube that is to follow another one · Esc: stop"),
            (Tool::FollowRoute, _) => match self.hand.place {
                Some((Joint::From, _)) => tr("Click the wire, cable or tube it follows where it goes over to it · Esc: stop"),
                Some((Joint::To, _)) => tr("Click the wire, cable or tube it follows where it leaves it · Esc: stop"),
                None => tr("Click the wire, cable or tube it runs beside · Esc: stop"),
            },
            (_, false) => tr("Click the wire, cable or tube to lay by hand · Esc: stop"),
            _ => tr("Click surfaces: set the next control point, from either end · on a ray: along this axis · arrow keys: move it · Backspace: back · Enter: finish"),
        }
    }

    /// The menu entries of a cable, or a core of it, for where its sheath ends.
    fn strip_menu(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, an: &Analysis, menu: &routing_ui::RouteMenu) {
        let Some(it) = an.routing.item(&menu.key) else { return };
        let (cable, end) = match &it.core {
            Some(c) => (c.cable.clone(), c.end),
            None if it.kind == RouteKind::Cable => (it.key.clone(), manual::end_near(prj, it, menu.at)),
            None => return,
        };
        let set = manual::control(&prj.layout, &cable).is_some_and(|c| c.strip[end].is_some());
        let parts = set || an.routing.item(&cable).is_some_and(|c| manual::parts_at(c, end));
        let mut done = None;
        if ui.add_enabled(parts, egui::Button::new(tr("Strip the sheath from here"))).on_hover_text(tr("The cable ends here; from here on its cores run one by one to their connection points, through the slots of the cable ducts too")).clicked() {
            done = Some(manual::joint_at(prj, &an.routing, &menu.key, menu.at).and_then(|p| manual::strip(prj.write(), &an.routing, &cable, end, Some(p))));
        }
        if set && ui.button(tr("Sheath up to the device")).on_hover_text(tr("The cores part at the device again")).clicked() {
            done = Some(manual::strip(prj.write(), &an.routing, &cable, end, None));
        }
        if let Some(done) = done {
            match done {
                Ok(()) => {
                    self.select_key(an, &cable);
                    self.watch(an, &cable);
                }
                Err(e) => self.status = e,
            }
            ui.close();
        }
    }

    /// Selects the route `key` of the analysis: its wire, or the cable or tube.
    pub(super) fn select_key(&mut self, an: &Analysis, key: &str) {
        match an.routing.item(key).filter(|i| i.kind == RouteKind::Wire).and_then(|i| i.wire) {
            Some(wi) => self.select_wire(an.wiring[wi].key()),
            None => self.select_route(an, key),
        }
    }

    /// The control point selected of the route selected.
    pub(super) fn marker_selected(&self, prj: &Project, an: &Analysis) -> Option<(String, usize, ControlPoint)> {
        let n = self.hand.marker?;
        let key = self.control_key(an)?;
        let point = *manual::control(&prj.layout, &key)?.points.get(n)?;
        Some((key, n, point))
    }

    /// Where the rays of the control point selected go out from: the point and its
    /// enclosure.
    pub(super) fn ray_origin(&self, prj: &Project, an: &Analysis) -> Option<Handle> {
        let n = self.control_drag.as_ref().map(|d| d.index).or(self.hand.marker)?;
        self.control_handles(prj, an).into_iter().find(|h| h.index == n)
    }

    fn watch(&mut self, an: &Analysis, key: &str) {
        self.control_watch = Some((key.to_string(), an.id));
        self.hand.leader = Some(key.to_string());
    }

    /// Does what the ribbon asked for, which shows how the stretch to the control point selected
    /// is laid (undo changes it too).
    pub(super) fn hand_asked(&mut self, prj: &mut CopyOnWrite<'_>, an: &Analysis) {
        match self.hand.ask.take() {
            None => {}
            Some(Ask::Slant) => match self.marker_selected(prj, an).filter(|_| self.tool != Tool::RouteByHand) {
                Some((key, n, point)) => self.set_slant(prj.write(), an, &key, n, !point.slant),
                None => (self.hand.slant, self.hand.auto) = (!self.hand.slant, false),
            },
            Some(Ask::AutoStretch) => match self.marker_selected(prj, an).filter(|_| self.tool != Tool::RouteByHand) {
                Some((key, n, point)) => self.set_auto(prj.write(), an, &key, n, !point.auto),
                None => (self.hand.slant, self.hand.auto) = (false, !self.hand.auto),
            },
            Some(Ask::Automatic) => {
                if let Some(key) = self.control_key(an) {
                    self.lay_automatically(prj.write(), an, &key);
                }
            }
        }
        if let Some((_, _, point)) = self.marker_selected(prj, an).filter(|_| self.tool == Tool::Select) {
            (self.hand.slant, self.hand.auto) = (point.slant, point.auto);
        }
    }

    fn lay_automatically(&mut self, prj: &mut Project, an: &Analysis, key: &str) {
        self.hand.marker = None;
        self.status = match routing3d::remove_control(prj, key, None) {
            Ok(_) => {
                self.control_watch = Some((key.to_string(), an.id));
                tr_fmt!("{} is laid by the automatic routing again", key)
            }
            Err(e) => e,
        };
    }

    fn set_slant(&mut self, prj: &mut Project, an: &Analysis, key: &str, n: usize, slant: bool) {
        (self.hand.slant, self.hand.auto) = (slant, false);
        match manual::set_slant(prj, &an.routing, key, n, slant) {
            Ok(()) => self.watch(an, key),
            Err(e) => self.status = e,
        }
    }

    fn set_auto(&mut self, prj: &mut Project, an: &Analysis, key: &str, n: usize, auto: bool) {
        (self.hand.slant, self.hand.auto) = (false, auto);
        match manual::set_auto(prj, &an.routing, key, n, auto) {
            Ok(()) => self.watch(an, key),
            Err(e) => (self.status, self.hand.auto) = (e, false),
        }
    }

    /// The route `key` runs beside `leader` from now on (`on`: where that one was clicked).
    pub(super) fn follow(&mut self, prj: &mut Project, an: &Analysis, key: &str, leader: &str, on: Option<V3>) {
        if self.tool == Tool::LayUnder {
            self.stack(prj, an, key, &manual::Place::Under(leader.to_string()));
            return;
        }
        if let Some((joint, at)) = self.hand.place.take() {
            self.join(prj, an, key, Some((leader, on.unwrap_or(at))), joint, at);
            return;
        }
        self.status = match manual::follow(prj, &an.routing, &an.wiring, key, leader) {
            Ok(()) => {
                self.control_watch = Some((key.to_string(), an.id));
                self.hand.leader = Some(leader.to_string());
                self.hand.marker = None;
                tr_fmt!("{} follows {}: routing again…", key, leader)
            }
            Err(e) => e,
        };
    }

    /// Puts the route `key` under or over others in the cable ducts.
    fn stack(&mut self, prj: &mut Project, an: &Analysis, key: &str, place: &manual::Place) {
        self.status = match manual::stack(prj, &an.routing, key, place) {
            Ok(0) => tr_fmt!("{} is stacked automatically in the cable ducts", key),
            Ok(n) => tr_fmt!("{} lies in layer {} of the cable ducts", key, n),
            Err(e) => e,
        };
    }

    /// The menu entries that put the route right-clicked under or over the others in the
    /// cable ducts; one led through control points lies where those are.
    fn stack_menu(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, an: &Analysis, key: &str) {
        use manual::Place;
        let layer = manual::layer(&prj.layout, key);
        if manual::in_space(&prj.layout, key) {
            return;
        }
        ui.menu_button(tr("Layer in the cable duct"), |ui| {
            let entry = |ui: &mut egui::Ui, on: bool, text: &str, hint: &str| ui.add_enabled(on, egui::Button::new(text)).on_hover_text(hint).clicked();
            let place = if entry(ui, true, tr("To the bottom"), tr("Under all other wires and cables, on the floor of the duct")) {
                Some(Place::Bottom)
            } else if entry(ui, true, tr("To the top"), tr("Over all other wires and cables")) {
                Some(Place::Top)
            } else if entry(ui, layer != 0, tr("Automatic"), tr("With the wires and cables nothing is set for")) {
                Some(Place::Automatic)
            } else {
                None
            };
            if let Some(place) = place {
                self.stack(prj.write(), an, key, &place);
                ui.close();
            }
            if entry(ui, true, tr("Under another one…"), tr("Click the wire, cable or tube it is to lie under")) {
                self.set_tool(Tool::LayUnder);
                self.hand.follower = Some(key.to_string());
                ui.close();
            }
        });
    }

    /// Sets the next control point of the route `key`: beside the one selected.
    fn set_marker(&mut self, prj: &mut Project, an: &Analysis, key: &str, point: ControlPoint) {
        let Some(it) = an.routing.item(key).filter(|i| i.routed()) else { return };
        let none = manual::control(&prj.layout, key).is_none_or(|c| c.points.is_empty() && c.follow.is_none());
        if none {
            // Laid from the end the first point is nearer to.
            let at = manual::shown_at(prj, &point, it.diameter / 2.0).unwrap_or_default();
            let ends = it.whole_ends(&prj.layout, &panel::positions(&prj.layout));
            self.hand.back = ends.is_some_and(|[first, last]| dist(at, last) < dist(at, first));
        }
        let beside = self.hand.marker.map(|n| (n, self.hand.back));
        match manual::place_beside(prj, &an.routing, key, point, beside) {
            Ok(n) => {
                // The stretch laid now: to the point, from the end of the route on.
                let laid = if self.hand.back { n + 1 } else { n };
                let _ = manual::set_auto(prj, &an.routing, key, laid, self.hand.auto).and_then(|()| manual::set_slant(prj, &an.routing, key, laid, self.hand.slant));
                self.hand.marker = Some(n);
                self.watch(an, key);
                self.status = tr_fmt!("Control point {} added to {}: routing again…", n + 1, key);
            }
            Err(e) => self.status = e,
        }
    }

    /// Removes the control point selected; the one before it is selected then.
    fn remove_marker(&mut self, prj: &mut Project, an: &Analysis) {
        let Some((key, n, _)) = self.marker_selected(prj, an) else { return };
        match routing3d::remove_control(prj, &key, Some(n)) {
            Ok(_) => {
                let left = manual::control(&prj.layout, &key).map_or(0, |c| c.points.len());
                let next = if self.hand.back { n } else { n.saturating_sub(1) };
                self.hand.marker = (left > 0).then(|| next.min(left - 1));
                self.control_watch = Some((key, an.id));
            }
            Err(e) => self.status = e,
        }
    }

    /// The keys of the control point selected and of the tools: the arrows move it, Delete
    /// and Backspace remove it, Enter ends the tool. True where a key was taken.
    pub(super) fn hand_keys(&mut self, ui: &egui::Ui, prj: &mut CopyOnWrite<'_>, an: &Analysis) -> bool {
        let sc = crate::shortcuts::get(ui.ctx());
        let (by, delete, back, enter) = ui.input(|i| {
            let mut by = [0.0f32; 2];
            for (action, d) in [
                (Action::NudgeLeft, [-STEP, 0.0]),
                (Action::NudgeRight, [STEP, 0.0]),
                (Action::NudgeUp, [0.0, -STEP]),
                (Action::NudgeDown, [0.0, STEP]),
                (Action::JumpLeft, [-JUMP, 0.0]),
                (Action::JumpRight, [JUMP, 0.0]),
                (Action::JumpUp, [0.0, -JUMP]),
                (Action::JumpDown, [0.0, JUMP]),
            ] {
                if sc.action_pressed(i, action) {
                    by = [by[0] + d[0], by[1] + d[1]];
                }
            }
            (by, sc.cmd_pressed(i, Cmd::Delete), i.key_pressed(Key::Backspace), sc.action_pressed(i, Action::FinishPolyline))
        });
        if self.tool == Tool::RouteByHand && enter {
            self.set_tool(Tool::Select);
            return true;
        }
        let Some((key, n, point)) = self.marker_selected(prj, an) else { return false };
        if delete || (back && self.tool == Tool::RouteByHand) {
            self.remove_marker(prj.write(), an);
            return true;
        }
        if by == [0.0; 2] {
            return false;
        }
        // The open door is seen from its inside.
        let by = if point.on_door() && self.view == View::ThreeD { [-by[0], by[1]] } else { by };
        let moved = manual::nudged(prj, &point, by);
        match manual::put(prj.write(), &an.routing, &key, n, moved) {
            Ok(()) => self.watch(an, &key),
            Err(e) => self.status = e,
        }
        true
    }

    /// The control point dragged ends where it was dropped: on the surface it was moved to.
    pub(super) fn drop_marker(&mut self, prj: &mut Project, an: &Analysis, d: &ControlDrag, point: ControlPoint) {
        self.hand.marker = Some(d.index);
        self.status = match manual::put(prj, &an.routing, &d.key, d.index, point) {
            Ok(()) => {
                self.watch(an, &d.key);
                tr_fmt!("Control point {} of {} moved: routing again…", d.index + 1, d.key)
            }
            Err(e) => e,
        };
    }

    // ------------------------------------------------------------------ front view

    /// The place on the face shown the pointer points at: on a ray of `from` where one
    /// catches it.
    fn aimed_2d(&self, f: &Front, from: Option<P>, ptr: Pos2) -> (P, Option<usize>) {
        let q = (f.to_plate)(ptr);
        let axis = from.and_then(|o| caught_2d((f.to_screen)(o), ptr));
        match (axis, from) {
            (Some(0), Some(o)) => (p(q.x, o.y), axis),
            (Some(_), Some(o)) => (p(o.x, q.y), axis),
            _ => (q, None),
        }
    }

    /// The control point at the place `q` aimed at ([`Self::aimed_2d`]), on the grid; on a ray
    /// (`axis`) it stays in line with the one the ray comes from.
    fn marker_2d(&self, prj: &Project, f: &Front, q: P, axis: Option<usize>) -> ControlPoint {
        let reach = if axis.is_some() { DUCT_REACH } else { 6.0 / self.zoom };
        manual::on_grid(prj, manual::face_marker(prj, f.ei, self.face, [q.x, q.y], reach), grid_axes(axis))
    }

    /// The control point dragged on the face shown follows the pointer.
    pub(super) fn drag_marker_2d(&mut self, prj: &Project, an: &Analysis, f: &Front, ptr: Pos2) {
        let Some(mut d) = self.control_drag.take() else { return };
        let pos = panel::positions(&prj.layout);
        let from = routing_ui::face_xy(prj, &pos, f.ei, self.face, d.from);
        let (q, axis) = self.aimed_2d(f, Some(from), ptr);
        let [x, y] = manual::face_grid(&prj.layout.enclosures[f.ei], self.face, [q.x, q.y], prj.layout.routing.point_grid, grid_axes(axis));
        let half = an.routing.item(&d.key).map_or(0.0, |i| i.diameter / 2.0);
        let old = manual::control(&prj.layout, &d.key).and_then(|c| c.points.get(d.index)).copied();
        d.at = routing_ui::moved_on_face(prj, &pos, f.ei, self.face, d.from, p(x, y));
        // One on the face shown (or in a cable duct on it) moves on it.
        let here = |on: Surface| match on {
            Surface::Face(face) => face == self.face,
            Surface::Duct(id, _) => prj.layout.enclosures[f.ei].item(id).is_some_and(|i| i.face == self.face),
        };
        d.point = old.filter(|o| o.on.is_some_and(here)).map(|o| {
            let new = self.marker_2d(prj, f, q, axis);
            match (o.on, new.on) {
                (Some(Surface::Face(_)), Some(Surface::Face(_))) => ControlPoint { at: [new.at[0], new.at[1], o.at[2]], ..new },
                _ => new,
            }
        });
        if let Some(at) = d.point.and_then(|p| manual::shown_at(prj, &p, half)) {
            d.at = at;
        }
        let shift = routing_ui::face_xy(prj, &pos, f.ei, self.face, d.at) - from;
        self.status = format!("ΔX {:.0}  ΔY {:.0} mm", shift.x, shift.y);
        self.control_drag = Some(d);
    }

    /// The input of the tools that lay routes by hand, on the face shown.
    pub(super) fn hand_2d(&mut self, resp: &egui::Response, prj: &mut CopyOnWrite<'_>, an: &Analysis, f: &Front) {
        let Some(ptr) = resp.interact_pointer_pos().filter(|_| resp.clicked_by(egui::PointerButton::Primary)) else { return };
        let (q, tol) = ((f.to_plate)(ptr), 6.0 / self.zoom);
        if matches!(self.tool, Tool::FollowRoute | Tool::LayUnder) {
            if self.hand.follower.is_none() {
                self.hand.follower = self.control_key(an);
            }
            match self.hand.follower.clone() {
                None => self.hand.follower = self.pick_route_2d(prj, an, f.ei, q, tol),
                Some(key) => {
                    if let Some(leader) = self.other_route_2d(prj, an, f.ei, q, tol, &key) {
                        let on = self.route_point_2d(prj, an, f.ei, &leader, q).map(|p| p.0);
                        self.follow(prj.write(), an, &key, &leader, on);
                        self.set_tool(Tool::Select);
                    }
                }
            }
            return;
        }
        let Some(key) = self.control_key(an) else {
            self.hand.marker = None;
            self.pick_route_2d(prj, an, f.ei, q, tol);
            return;
        };
        let pos = panel::positions(&prj.layout);
        let from = self.ray_origin(prj, an).map(|h| routing_ui::face_xy(prj, &pos, f.ei, self.face, h.at));
        let (q, axis) = self.aimed_2d(f, from, ptr);
        let point = self.marker_2d(prj, f, q, axis);
        self.set_marker(prj.write(), an, &key, point);
    }

    /// A route drawn at the face point `q` other than `key`, the nearest.
    fn other_route_2d(&self, prj: &Project, an: &Analysis, ei: usize, q: P, tol: f32, key: &str) -> Option<String> {
        let wires = if self.face == Face::Plate && self.show_wires { panel::wires_at(&an.wiring, ei, self.face, q, tol) } else { Vec::new() };
        let wires = wires.into_iter().map(|wi| routing3d::wire_key(&an.wiring[wi])).filter(|k| an.routing.item(k).is_some_and(|i| i.routed()));
        let others = self.cables_at(prj, an, ei, q, tol).into_iter().map(|i| an.routing.items[i].key.clone());
        wires.chain(others).find(|k| k != key)
    }

    /// Draws over the face shown: the control points of the route selected, the stretches of it
    /// the automatic routing laid, the rays of the point selected and where the next one goes.
    pub(super) fn draw_hand_2d(&self, painter: &Painter, prj: &Project, an: &Analysis, f: &Front, ptr: Option<Pos2>) {
        let pos = panel::positions(&prj.layout);
        let flat = |q: &V3| (f.to_screen)(routing_ui::face_xy(prj, &pos, f.ei, self.face, *q));
        let (routes, door) = (self.routes_on_face(prj, f.ei), self.face == Face::Door);
        if routes || door {
            self.draw_automatic(painter, prj, an, &|w, q| (w.door.map(|d| d.0) == door.then_some(f.ei)).then(|| flat(&q)));
        }
        let lineup = panel::lineup_of(&prj.layout, f.ei);
        for h in self.control_handles(prj, an).into_iter().filter(|h| routes && lineup.contains(&h.enclosure)) {
            routing_ui::draw_handle(painter, flat(&h.at), &h);
        }
        if self.hand_tool() {
            painter.text(f.rect.left_bottom() + egui::vec2(10.0, -10.0), egui::Align2::LEFT_BOTTOM, self.hand_help(an), egui::FontId::proportional(12.0), painter.ctx().global_style().visuals.weak_text_color());
        }
        let from = match &self.control_drag {
            Some(d) => Some(routing_ui::face_xy(prj, &pos, f.ei, self.face, d.from)),
            None => self.ray_origin(prj, an).map(|h| routing_ui::face_xy(prj, &pos, f.ei, self.face, h.at)),
        };
        let laying = self.tool == Tool::RouteByHand && self.control_key(an).is_some();
        let active = laying || self.control_drag.is_some();
        let aim = ptr.filter(|_| active).map(|s| self.aimed_2d(f, from, s));
        if let Some(o) = from {
            let o = (f.to_screen)(o);
            let reach = if active { f.rect.width().max(f.rect.height()) } else { 45.0 };
            for (axis, by) in [egui::vec2(reach, 0.0), egui::vec2(0.0, reach)].into_iter().enumerate() {
                draw_ray(painter, [o - by, o + by], AXES[axis], aim.as_ref().is_some_and(|a| a.1 == Some(axis)));
            }
        }
        let half = self.control_key(an).and_then(|k| an.routing.item(&k)).map_or(0.0, |i| i.diameter / 2.0);
        let next = aim.filter(|_| laying && self.control_drag.is_none()).and_then(|(q, axis)| manual::shown_at(prj, &self.marker_2d(prj, f, q, axis), half));
        if let Some(at) = next {
            painter.circle_stroke(flat(&at), 5.0, Stroke::new(1.5, super::wire_highlight()));
        }
    }

    /// Marks the stretches of the route selected the automatic routing laid: those that found no
    /// way by hand and those it was asked for. `screen`: where a place of a part of its way is drawn.
    pub(super) fn draw_automatic(&self, painter: &Painter, prj: &Project, an: &Analysis, screen: &dyn Fn(&Way, V3) -> Option<Pos2>) {
        let Some(it) = self.control_key(an).and_then(|k| an.routing.item(&k)) else { return };
        for way in manual::automatic_ways(&prj.layout, it) {
            for s in way.points.windows(2) {
                if let (Some(a), Some(b)) = (screen(&way, s[0]), screen(&way, s[1])) {
                    painter.line_segment([a, b], Stroke::new(3.0, crate::style::warning()));
                }
            }
        }
        for way in manual::asked_ways(&prj.layout, it) {
            draw_asked(painter, &way.points.iter().filter_map(|q| screen(&way, *q)).collect::<Vec<_>>());
        }
    }

    // ------------------------------------------------------------------ 3D view

    /// The control point dragged in the 3D view: along a ray that catches the pointer, over
    /// the surface under it (`under`, view coordinates), or, for one free in space, as deep as
    /// it was (`level`).
    pub(super) fn drag_marker_3d(&mut self, prj: &Project, an: &Analysis, space: &Space3d, ptr: Pos2, under: Option<V3>, level: Option<V3>) {
        let Some(mut d) = self.control_drag.take() else { return };
        let old = manual::control(&prj.layout, &d.key).and_then(|c| c.points.get(d.index)).copied();
        if let (Some(it), Some(old)) = (an.routing.item(&d.key), old) {
            let half = it.diameter / 2.0;
            let k = prj.layout.enclosures.iter().position(|e| e.id == old.enclosure).unwrap_or(0);
            let on_ray = space.caught(d.from, ptr).map(|(axis, at)| manual::axis_grid(prj, k, at, axis));
            d.point = None;
            match (on_ray, old.on, under, level) {
                (Some(at), Some(_), ..) => (d.at, d.point) = (at, Some(manual::moved_to(prj, &old, at, half))),
                (Some(at), None, ..) => d.at = at,
                (None, None, _, Some(at)) => d.at = (0..3).fold(at, |q, axis| manual::axis_grid(prj, k, q, axis)),
                // Behind the closed door: it stays on that.
                (None, Some(_), Some(v), _) if old.on_door() && space.door_angle <= DOOR_AJAR => d.point = space.hit(prj, it, v).map(|h| manual::door_point(prj, h.0, h.1)),
                (None, Some(_), Some(v), _) => d.point = space.surface(prj, it, v),
                _ => {}
            }
            if let Some(at) = d.point.and_then(|p| manual::shown_at(prj, &p, half)) {
                d.at = at;
            }
        }
        let shift = sub(d.at, d.from);
        self.status = format!("ΔX {:.0}  ΔY {:.0}  ΔZ {:.0} mm", shift[0], shift[1], shift[2]);
        self.control_drag = Some(d);
    }

    /// Where the next control point of the route selected goes in the 3D view: on a ray of
    /// the one selected that catches the pointer, otherwise on the surface under it.
    pub(super) fn aimed_3d(&self, prj: &Project, an: &Analysis, space: &Space3d, ptr: Pos2, under: Option<V3>) -> Option<(ControlPoint, V3)> {
        let it = self.control_key(an).and_then(|k| an.routing.item(&k)).filter(|i| i.routed())?;
        let half = it.diameter / 2.0;
        let on_ray = self.ray_origin(prj, an).and_then(|h| space.caught(h.at, ptr).map(|(axis, at)| (manual::axis_grid(prj, h.enclosure, at, axis), h)));
        let point = match on_ray {
            Some((at, h)) if h.leaf.is_some() => manual::door_point(prj, h.enclosure, at),
            Some((at, h)) => manual::point_at(prj, h.enclosure, at, half, manual::ON_SURFACE),
            None => space.surface(prj, it, under?)?,
        };
        Some((point, manual::shown_at(prj, &point, half)?))
    }

    /// A click of the tool that lays a route by hand in the 3D view: the control point
    /// aimed at ([`Self::aimed_3d`]).
    pub(super) fn hand_3d(&mut self, prj: &mut CopyOnWrite<'_>, an: &Analysis, point: Option<ControlPoint>) {
        if let (Some(key), Some(point)) = (self.control_key(an), point) {
            self.set_marker(prj.write(), an, &key, point);
        }
    }

    /// What was clicked in the 3D view with the tool that lets a route follow another one
    /// (`picked`: the route selected by the click; `on`: where it was clicked).
    pub(super) fn follow_3d(&mut self, prj: &mut CopyOnWrite<'_>, an: &Analysis, picked: Option<String>, on: Option<V3>) {
        match (self.hand.follower.clone(), picked) {
            (None, Some(key)) => self.hand.follower = Some(key),
            (Some(key), Some(leader)) if key != leader => {
                self.follow(prj.write(), an, &key, &leader, on);
                self.set_tool(Tool::Select);
                self.select_kept(an, &key);
            }
            (Some(key), _) => self.select_kept(an, &key),
            _ => {}
        }
    }

    /// The route that is to follow the one clicked next: the one selected as the tool was
    /// chosen.
    pub(super) fn take_follower(&mut self, an: &Analysis) {
        if self.hand.follower.is_none() {
            self.hand.follower = self.control_key(an);
        }
    }

    /// Selects a route without telling its length in the status.
    fn select_kept(&mut self, an: &Analysis, key: &str) {
        let status = std::mem::take(&mut self.status);
        self.select_key(an, key);
        self.status = status;
    }

    /// Draws over the 3D view: the stretches the automatic routing laid, the rays and where
    /// the next control point goes.
    pub(super) fn draw_hand_3d(&self, painter: &Painter, prj: &Project, an: &Analysis, space: &Space3d, hover: Option<Pos2>, under: Option<V3>) {
        let laying = self.tool == Tool::RouteByHand && self.control_drag.is_none();
        let Some(from) = self.control_drag.as_ref().map(|d| d.from).or_else(|| self.ray_origin(prj, an).map(|h| h.at)) else {
            if let Some(aim) = hover.filter(|_| laying).and_then(|s| self.aimed_3d(prj, an, space, s, under)) {
                self.draw_aim(painter, prj, space, None, aim);
            }
            return;
        };
        let active = laying || self.control_drag.is_some();
        let caught = hover.filter(|_| active).and_then(|s| space.caught(from, s)).map(|c| c.0);
        space.draw(painter, from, caught, if active { RAY } else { 60.0 });
        if let Some(aim) = hover.filter(|_| laying).and_then(|s| self.aimed_3d(prj, an, space, s, under)) {
            self.draw_aim(painter, prj, space, Some(from), aim);
        }
    }

    fn draw_aim(&self, painter: &Painter, prj: &Project, space: &Space3d, from: Option<V3>, (point, at): (ControlPoint, V3)) {
        let k = prj.layout.enclosures.iter().position(|e| e.id == point.enclosure);
        let Some((s, _)) = (space.screen)((space.through)(k, routing_ui::leaf_of(prj, &point), at)) else { return };
        let color = super::wire_highlight();
        if let Some((o, _)) = from.and_then(|q| (space.screen)((space.to_view)(q))) {
            painter.extend(Shape::dashed_line(&[o, s], Stroke::new(1.5, color), 5.0, 4.0));
        }
        painter.circle_stroke(s, 5.0, Stroke::new(1.5, color));
    }

    // ------------------------------------------------------------------ menu

    /// The entries of the context menu of a route for laying it by hand: slanted stretches,
    /// following another route, the automatic routing.
    pub(super) fn hand_menu(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, an: &Analysis, menu: &routing_ui::RouteMenu) {
        let Some(it) = an.routing.item(&menu.key).filter(|i| i.routed()) else { return };
        let c = manual::control(&prj.layout, &menu.key).cloned().unwrap_or_default();
        let any = c.leads();
        if !c.points.is_empty() && (c.follow.is_none() || c.joined()) {
            let n = menu.handle.unwrap_or_else(|| manual::stretch_at(prj, it, menu.at)).min(c.points.len());
            let (mut slant, mut auto) = c.points.get(n).map_or((c.slant_end, c.auto_end), |p| (p.slant, p.auto));
            if c.follow.is_none() || manual::beside_joints(&prj.layout, &menu.key, n) {
                if ui.checkbox(&mut slant, tr("Slanted stretch")).on_hover_text(tr("This stretch runs straight at any angle instead of in right angles")).changed() {
                    self.set_slant(prj.write(), an, &menu.key, n, slant);
                    ui.close();
                }
                if ui.checkbox(&mut auto, tr("Automatic stretch")).on_hover_text(tr("The automatic routing lays this stretch, through the cable ducts where that is best: the route stays laid by hand before and after it")).changed() {
                    self.set_auto(prj.write(), an, &menu.key, n, auto);
                    ui.close();
                }
            }
        }
        if ui.button(tr("Route by hand")).on_hover_text(tr("Set the control points of the route one after the other")).clicked() {
            self.hand.marker = menu.handle;
            self.set_tool(Tool::RouteByHand);
            ui.close();
        }
        self.follow_menu(ui, prj, an, menu, it);
        self.strip_menu(ui, prj, an, menu);
        self.stack_menu(ui, prj, an, &menu.key);
        if ui.add_enabled(any, egui::Button::new(tr("Route automatically"))).on_hover_text(tr("Remove its control points and what it follows: the automatic routing lays it again")).clicked() {
            self.lay_automatically(prj.write(), an, &menu.key);
            ui.close();
        }
    }

    /// The menu entries for following other routes: one all its way, or each from and up to where
    /// it was right-clicked.
    fn follow_menu(&mut self, ui: &mut egui::Ui, prj: &mut CopyOnWrite<'_>, an: &Analysis, menu: &routing_ui::RouteMenu, it: &RoutedItem) {
        let c = manual::control(&prj.layout, &menu.key).cloned().unwrap_or_default();
        let label = |key: &str| an.routing.item(key).map_or_else(|| key.to_string(), |i| i.label.clone());
        let follows = |key: &str| c.leaders().any(|l| *l == key);
        if let Some(leader) = self.hand.leader.clone().filter(|l| *l != menu.key && !follows(l) && an.routing.item(l).is_some()) {
            if ui.button(tr_fmt!("Follow {}", label(&leader))).on_hover_text(tr("Lay it beside this route: it goes along when that one changes")).clicked() {
                self.hand.place = None;
                self.follow(prj.write(), an, &menu.key, &leader, None);
                ui.close();
            }
        }
        if ui.button(tr("Follow a route…")).on_hover_text(tr("Click the route it is laid beside: it goes along when that one changes")).clicked() {
            self.set_tool(Tool::FollowRoute);
            ui.close();
        }
        for joint in [Joint::From, Joint::To] {
            let Some(leader) = manual::leader_from(prj, it, joint, menu.at) else { continue };
            let (text, hint) = match joint {
                Joint::From => (tr_fmt!("Follow {} from here", label(&leader)), tr("It goes over to the other route here; before that it runs through control points of its own")),
                Joint::To => (tr_fmt!("Follow {} up to here", label(&leader)), tr("It leaves the other route here; from there on it runs through control points of its own")),
            };
            if ui.button(text).on_hover_text(hint).clicked() {
                self.join(prj.write(), an, &menu.key, None, joint, menu.at);
                ui.close();
            }
        }
        let others = [
            (Joint::From, tr("Follow another route from here…"), tr("Then click the route it goes over to, where it does so. It can follow several routes one after the other; the automatic routing lays what is between")),
            (Joint::To, tr("Follow another route up to here…"), tr("Then click the route it follows up to here, where it leaves it. It can follow several routes one after the other; the automatic routing lays what is between")),
        ];
        for (joint, text, hint) in others {
            if ui.button(text).on_hover_text(hint).clicked() {
                self.set_tool(Tool::FollowRoute);
                self.hand.follower = Some(menu.key.clone());
                self.hand.place = Some((joint, menu.at));
                ui.close();
            }
        }
        // One of several stretches beside others.
        let n = manual::stretch_at(prj, it, menu.at);
        if let Some(leader) = manual::followed_at(&prj.layout, &menu.key, n).filter(|_| c.beside().len() > 1) {
            if ui.button(tr_fmt!("Do not follow {} here", label(&leader))).on_hover_text(tr("The automatic routing lays this stretch; it follows the others as before")).clicked() {
                if manual::unfollow(prj.write(), &menu.key, n) {
                    self.hand.marker = None;
                    self.watch(an, &menu.key);
                }
                ui.close();
            }
        }
        if c.follow.is_some() && ui.button(tr("Stop following")).on_hover_text(tr("It keeps its way as control points of its own")).clicked() {
            if manual::settle(prj.write(), &an.routing, &menu.key) {
                self.watch(an, &menu.key);
            }
            ui.close();
        }
    }

    /// The route `key` goes over to `leader` (without: to the one it follows there), or leaves it,
    /// where that one runs nearest to `at`.
    fn join(&mut self, prj: &mut Project, an: &Analysis, key: &str, leader: Option<(&str, V3)>, joint: Joint, at: V3) {
        let told = leader.map(|l| l.0.to_string()).or_else(|| an.routing.item(key).and_then(|it| manual::leader_from(prj, it, joint, at))).unwrap_or_default();
        match manual::follow_from(prj, &an.routing, &an.wiring, key, leader, joint, at) {
            Ok(()) => {
                self.hand.marker = None;
                self.control_watch = Some((key.to_string(), an.id));
                let label = an.routing.item(&told).map_or(told.clone(), |i| i.label.clone());
                self.hand.leader = Some(told);
                self.status = tr_fmt!("{} follows {}: routing again…", key, label);
            }
            Err(e) => self.status = e,
        }
    }

    /// Selects the control point clicked; true where there was one.
    pub(super) fn click_marker(&mut self, h: Option<&Handle>, prj: &Project, an: &Analysis) -> bool {
        let Some(h) = h else {
            if self.tool == Tool::Select {
                self.hand.marker = None;
            }
            return false;
        };
        self.hand.marker = Some(h.index);
        self.hand.back = false;
        if let Some((_, _, point)) = self.marker_selected(prj, an) {
            (self.hand.slant, self.hand.auto) = (point.slant, point.auto);
        }
        self.status = tr_fmt!("Control point {}: the arrow keys move it, Del removes it", h.index + 1);
        true
    }

    /// The tools lay routes on the face shown and in the 3D view.
    pub(super) fn hand_allowed(&self) -> bool {
        self.view == View::ThreeD || self.in_room || matches!(self.face, Face::Plate | Face::Plane(..))
    }
}

/// How a route laid by hand is laid, in its properties: what it follows, and what the
/// routing could not do as asked.
pub(super) fn hand_summary(ui: &mut egui::Ui, prj: &mut Project, an: &Analysis, it: &RoutedItem) {
    let Some(c) = manual::control(&prj.layout, &it.key).filter(|c| c.follow.is_some()).cloned() else { return };
    for b in c.beside() {
        let leader = b.route.to_string();
        let text = match (an.routing.item(&leader).map(|i| &i.label), b.from, b.to) {
            (None, ..) => tr_fmt!("Led by the control points of {}, which is gone", leader),
            (Some(l), None, None) => tr_fmt!("Follows {}", l),
            (Some(l), Some(f), None) => tr_fmt!("Follows {} from control point {} on", l, f + 1),
            (Some(l), None, Some(t)) => tr_fmt!("Follows {} up to control point {}", l, t + 1),
            (Some(l), Some(f), Some(t)) => tr_fmt!("Follows {} from control point {} to {}", l, f + 1, t + 1),
        };
        ui.label(text);
    }
    if ui.small_button(tr("Stop following")).on_hover_text(tr("It keeps its way as control points of its own")).clicked() {
        manual::settle(prj, &an.routing, &it.key);
    }
}

/// A stretch the automatic routing is to lay between those laid by hand: dashed.
fn draw_asked(painter: &Painter, way: &[Pos2]) {
    painter.extend(Shape::dashed_line(way, Stroke::new(2.0, Color32::WHITE), 6.0, 6.0));
}

#[cfg(test)]
mod tests;
