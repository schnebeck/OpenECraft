use super::*;
use egui::{Event, Modifiers, PointerButton as B};
use openecraft_core::model::panel::ItemLabel;

const SCREEN: Rect = Rect { min: Pos2::ZERO, max: Pos2 { x: 800.0, y: 600.0 } };

/// A device `-K1` (id 1) and a second device `-K2` (id 3) on the plate.
fn sample() -> Project {
    let mut prj = Project::default();
    let k1 = PanelItem { id: 1, kind: ItemKind::Device, tag: "-K1".into(), x: 100.0, y: 100.0, w: 45.0, h: 90.0, ..Default::default() };
    let k2 = PanelItem { id: 3, kind: ItemKind::Device, tag: "-K2".into(), x: 200.0, y: 100.0, w: 45.0, h: 90.0, ..Default::default() };
    prj.layout.enclosures.push(Enclosure { width: 600.0, height: 600.0, items: vec![k1, k2], ..Default::default() });
    prj
}

struct Run {
    ctx: egui::Context,
    ui: PanelUi,
    prj: Project,
    time: f64,
}

impl Run {
    fn new(selection: &[u64]) -> Run {
        let ui = PanelUi { offset: egui::Vec2::ZERO, zoom: 1.0, fit_pending: false, selection: selection.iter().copied().collect(), ..Default::default() };
        Run { ctx: egui::Context::default(), ui, prj: sample(), time: 0.0 }
    }

    fn frame(&mut self, events: Vec<Event>, m: Modifiers) {
        self.time += 0.5;
        let input = egui::RawInput { screen_rect: Some(SCREEN), time: Some(self.time), events: std::iter::once(Event::ModifiersChanged(m)).chain(events).collect(), ..Default::default() };
        let an = Analysis::build(&self.prj);
        let (ui, prj) = (&mut self.ui, &mut self.prj);
        self.ctx.run_ui(input, |u| ui.front_view(u, &mut openecraft_core::engine::CopyOnWrite::direct(prj), 0, &an, &PartsDb::default())).textures_delta.clear();
    }

    fn screen(&self, q: P) -> Pos2 {
        self.ui.view_2d(SCREEN, &self.prj.layout.enclosures[0]).screen(q)
    }

    fn label(&self, id: u64) -> TextField {
        self.ui.text.as_ref().and_then(|t| t.fields.iter().find(|f| f.owner == id)).cloned().expect("label shown")
    }

    fn click(&mut self, at: Pos2, m: Modifiers) {
        self.frame(vec![Event::PointerMoved(at)], m);
        self.frame(vec![Event::PointerButton { pos: at, button: B::Primary, pressed: true, modifiers: m }], m);
        self.frame(vec![Event::PointerButton { pos: at, button: B::Primary, pressed: false, modifiers: m }], m);
    }

    fn drag(&mut self, a: Pos2, b: Pos2) {
        let m = Modifiers::default();
        self.frame(vec![Event::PointerMoved(a)], m);
        self.frame(vec![Event::PointerButton { pos: a, button: B::Primary, pressed: true, modifiers: m }], m);
        for k in 1..=4 {
            self.frame(vec![Event::PointerMoved(a + (b - a) * (k as f32 / 4.0))], m);
        }
        self.frame(vec![Event::PointerButton { pos: b, button: B::Primary, pressed: false, modifiers: m }], m);
    }

    fn item_label(&self, id: u64) -> ItemLabel {
        self.prj.layout.enclosures[0].items.iter().find(|i| i.id == id).unwrap().label.clone()
    }
}

#[test]
fn text_mode_shows_the_labels_of_the_selection_a_label_is_dragged_on_the_grid_and_esc_ends_it() {
    let mut r = Run::new(&[]);
    assert!(!r.ui.set_text_mode(&r.prj, true), "nothing selected");
    r.ui.selection = BTreeSet::from([1]);
    assert!(r.ui.set_text_mode(&r.prj, true));
    r.frame(vec![], Modifiers::default());
    let f = r.label(1);
    assert_eq!(r.ui.text.as_ref().unwrap().fields.len(), 1, "only the labels of the selection");
    let at = r.screen(f.bounds.center());
    r.drag(at, at + vec2(12.0, -31.0));
    let l = r.item_label(1);
    assert_eq!(l.offset, Some(p(10.0, -30.0)), "on the grid of the layout");
    assert_eq!(r.ui.text.as_ref().unwrap().active, vec![1]);
    r.frame(vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::default() }], Modifiers::default());
    assert!(!r.ui.text_mode());
}

#[test]
fn several_labels_turn_together_discard_takes_them_back_and_reset_to_the_drawing() {
    let mut r = Run::new(&[1]);
    assert!(r.ui.set_text_mode(&r.prj, true));
    r.frame(vec![], Modifiers::default());
    // A further item by Ctrl-click: its label is shown, then given a handle by Ctrl-click.
    let k2 = r.screen(p(222.0, 180.0));
    r.click(k2, Modifiers::COMMAND);
    r.frame(vec![], Modifiers::default());
    r.click(r.screen(r.label(1).bounds.center()), Modifiers::default());
    r.click(r.screen(r.label(3).bounds.center()), Modifiers::COMMAND);
    assert_eq!(r.ui.text.as_ref().unwrap().active, vec![1, 3]);
    // The turning handle of the one clicked last turns both by as much.
    let v = r.ui.view_2d(SCREEN, &r.prj.layout.enclosures[0]);
    let (_, (_, knob, pivot), _) = r.ui.label_handles(&v).expect("handles");
    r.drag(knob, r.screen(pivot) + vec2(-60.0, 0.0));
    for id in [1, 3] {
        let a = r.item_label(id).angle.unwrap_or(0.0);
        assert!((a - 90.0).abs() <= 2.0, "{id}: {a}");
    }
    // Discard: as they were when text mode began, or when the item joined it.
    let ei = 0;
    let t = r.ui.text.clone().unwrap();
    for id in [1, 3] {
        assert!(t.snapshot.changed(&r.prj, ei, id));
        assert!(t.snapshot.discard(&mut r.prj, ei, id));
        assert!(r.item_label(id).is_auto());
    }
    labels::set_format(&mut r.prj, ei, 1, &Format { size: Some(8.0), ..Format::default() });
    assert!(labels::reset(&mut r.prj, ei, 1) && r.item_label(1).is_auto());
}
