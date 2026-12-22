use super::*;
use egui::{pos2, vec2, Event, Modifiers, RawInput};
use openecraft_core::geom::R;
use openecraft_core::text_fields::FieldKey;

/// Texts kept as place, angle, height and box width; 10 mm wide, `size` high.
#[derive(Clone, Debug, PartialEq)]
struct Note {
    at: P,
    angle: f32,
    size: f32,
    width: f32,
}

#[derive(Default)]
struct Notes(Vec<Note>);

impl TextHost for Notes {
    fn fields(&self) -> Vec<TextField> {
        self.0
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let w = if n.width > 0.0 { n.width } else { 10.0 };
                let c = [p(-w / 2.0, -n.size), p(w / 2.0, -n.size), p(w / 2.0, 0.0), p(-w / 2.0, 0.0)].map(|q| n.at + openecraft_core::text::rotate(q, n.angle));
                let mut b = R::nothing();
                c.iter().for_each(|q| b.extend(*q));
                TextField { owner: i as u64, key: FieldKey::ItemLabel, name: format!("Note {i}"), text: "x".into(), corners: c, bounds: b, empty: false, baseline: n.at, angle: n.angle }
            })
            .collect()
    }
    fn origin(&self, id: u64) -> P {
        self.0[id as usize].at
    }
    fn place(&mut self, id: u64, from: P, delta: P) {
        self.0[id as usize].at = from + delta;
    }
    fn format_of(&self, id: u64) -> Format {
        let n = &self.0[id as usize];
        Format { size: Some(n.size), angle: Some(n.angle), width: Some(n.width), ..Format::default() }
    }
    fn set_format(&mut self, id: u64, f: &Format) {
        let n = &mut self.0[id as usize];
        n.size = f.size.unwrap_or(n.size);
        n.angle = f.angle.unwrap_or(n.angle);
        n.width = f.width.unwrap_or(n.width);
    }
    fn reset(&mut self, id: u64) {
        let n = &mut self.0[id as usize];
        (n.angle, n.size, n.width) = (0.0, 3.0, 0.0);
    }
    fn grid(&self) -> f32 {
        5.0
    }
}

const ZOOM: f32 = 4.0;

struct Run {
    ctx: egui::Context,
    mode: TextMode,
    notes: Notes,
    time: f64,
    left: Option<Outcome>,
}

impl Run {
    fn new() -> Run {
        let notes = Notes(vec![Note { at: p(20.0, 20.0), angle: 0.0, size: 3.0, width: 0.0 }, Note { at: p(60.0, 40.0), angle: 0.0, size: 3.0, width: 0.0 }]);
        let mut mode = TextMode::default();
        mode.update(&notes);
        Run { ctx: egui::Context::default(), mode, notes, time: 0.0, left: None }
    }

    fn screen(q: P) -> Pos2 {
        pos2(q.x * ZOOM, q.y * ZOOM)
    }

    fn frame(&mut self, events: Vec<Event>, m: Modifiers) {
        self.time += 0.5;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))), time: Some(self.time), events: std::iter::once(Event::ModifiersChanged(m)).chain(events).collect(), ..Default::default() };
        let (mode, notes) = (&mut self.mode, &mut self.notes);
        let mut out = Outcome::default();
        self.ctx
            .run_ui(input, |ui| {
                let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
                let (to_screen, to_world) = (|q: P| Run::screen(q), |s: Pos2| p(s.x / ZOOM, s.y / ZOOM));
                let v = Screen { to_screen: &to_screen, to_world: &to_world };
                mode.update(notes);
                out = mode.input(ui, &resp, resp.rect, &v, notes, true);
                mode.draw(ui, &painter, &Palette::new(false), resp.rect, &v, notes);
            })
            .textures_delta
            .clear();
        if out != Outcome::default() {
            self.left = Some(out);
        }
    }

    fn click(&mut self, at: Pos2, m: Modifiers) {
        self.frame(vec![Event::PointerMoved(at)], m);
        self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: m }], m);
        self.frame(vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: m }], m);
    }

    fn drag(&mut self, a: Pos2, b: Pos2, m: Modifiers) {
        self.frame(vec![Event::PointerMoved(a)], m);
        self.frame(vec![Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: m }], m);
        for k in 1..=4 {
            self.frame(vec![Event::PointerMoved(a + (b - a) * (k as f32 / 4.0))], m);
        }
        self.frame(vec![Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: m }], m);
    }

    fn middle(&self, id: usize) -> Pos2 {
        Run::screen(self.notes.0[id].at + p(0.0, -1.5))
    }
}

#[test]
fn several_texts_move_on_the_grid_together_and_turn_in_steps_of_15_degrees_or_free_with_alt() {
    let mut r = Run::new();
    r.click(r.middle(0), Modifiers::default());
    r.click(r.middle(1), Modifiers::COMMAND);
    assert_eq!(r.mode.active, vec![0, 1]);
    // A click on one of several keeps the others and puts the handles on it.
    r.click(r.middle(0), Modifiers::default());
    assert_eq!(r.mode.active, vec![1, 0]);
    r.drag(r.middle(0), r.middle(0) + vec2(7.0 * ZOOM, 3.0 * ZOOM), Modifiers::default());
    assert_eq!((r.notes.0[0].at, r.notes.0[1].at), (p(25.0, 25.0), p(65.0, 45.0)), "on the grid of 5 mm");
    // Off the grid, the text taken hold of lands on it; the other moves by as much.
    r.notes.0[0].at = p(26.2, 23.9);
    r.drag(r.middle(0), r.middle(0) + vec2(4.0 * ZOOM, 1.0 * ZOOM), Modifiers::default());
    assert!(r.notes.0[0].at.dist(p(30.0, 25.0)) < 0.01 && r.notes.0[1].at.dist(p(68.8, 46.1)) < 0.01, "{:?}", r.notes.0);
    // The turning handle: steps of 15° (a pull to 40° gives 45°) on both.
    let to_screen = |q: P| Run::screen(q);
    let v = Screen { to_screen: &to_screen, to_world: &|s: Pos2| p(s.x / ZOOM, s.y / ZOOM) };
    let (_, (_, knob, pivot), _) = r.mode.handles(&v).unwrap();
    let c = Run::screen(pivot);
    let to = |deg: f32| c + vec2((90.0 + deg).to_radians().cos(), -(90.0 + deg).to_radians().sin()) * (knob - c).length();
    let baselines = |r: &Run| r.notes.0.iter().map(|n| n.at).collect::<Vec<P>>();
    let pivot = pivot.snap(5.0);
    let before = baselines(&r);
    r.drag(knob, to(40.0), Modifiers::default());
    assert_eq!((r.notes.0[0].angle, r.notes.0[1].angle), (45.0, 45.0));
    // As a group, about the middle of the frame around them.
    for (b, now) in before.iter().zip(baselines(&r)) {
        assert!(now.dist(text_frames::turned(*b, pivot, 45.0)) < 0.01, "{b:?} -> {now:?}");
    }
    // With Alt: whole degrees.
    r.mode.active = vec![0];
    let (_, (_, knob, pivot), _) = r.mode.handles(&v).unwrap();
    let c = Run::screen(pivot);
    let d = (knob - c).length();
    let to = c + vec2((90.0f32 + 45.0 + 7.0).to_radians().cos(), -(90.0f32 + 45.0 + 7.0).to_radians().sin()) * d;
    r.drag(knob, to, Modifiers::ALT);
    assert!((r.notes.0[0].angle - 52.0).abs() <= 1.0, "{}", r.notes.0[0].angle);
}

#[test]
fn discard_takes_texts_back_to_how_they_were_reset_to_their_automatic_look_and_only_esc_leaves() {
    let mut r = Run::new();
    r.notes.0[1].size = 4.0;
    r.mode = TextMode::default();
    let before = r.notes.0.clone();
    r.click(r.middle(0), Modifiers::default());
    r.click(r.middle(1), Modifiers::COMMAND);
    r.drag(r.middle(1), r.middle(1) + vec2(10.0 * ZOOM, 0.0), Modifiers::default());
    for id in [0, 1] {
        r.notes.set_format(id, &Format { angle: Some(30.0), size: Some(5.0), ..Format::default() });
    }
    assert!(r.mode.changed(&r.notes, 0) && r.mode.changed(&r.notes, 1));
    let mode = r.mode.clone();
    for id in [0, 1] {
        mode.discard(&mut r.notes, id);
    }
    assert_eq!(r.notes.0, before);
    r.notes.reset(1);
    assert_eq!(r.notes.0[1].size, 3.0, "Reset: the automatic look, not the one it began with");
    // Tab steps to the next text; a click beside every text takes the handles away and stays in
    // text mode, the view shows the texts of what was clicked; Esc ends.
    r.mode.active = vec![0];
    let key = |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::default() };
    r.frame(vec![key(Key::Tab)], Modifiers::default());
    assert_eq!(r.mode.active, vec![1]);
    r.click(pos2(700.0, 500.0), Modifiers::default());
    let out = r.left.take().unwrap();
    assert_eq!((out.leave, out.pick), (false, Some(p(175.0, 125.0))));
    assert!(r.mode.active.is_empty());
    r.frame(vec![key(Key::Escape)], Modifiers::default());
    assert!(r.left.take().unwrap().leave);
}
