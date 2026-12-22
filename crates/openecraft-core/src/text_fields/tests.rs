use super::*;
use crate::analysis::Analysis;
use crate::model::wiring::WireLabel;

/// A coil `-K1` (id 7) with a placed description that has no value, and a wire (id 9) with a
/// colour label and a core label without a core.
fn sample() -> Project {
    let mut prj = Project::default();
    let mut coil = SymbolInst { id: 7, sym: "coil".into(), pos: p(100.0, 100.0), tag: "-K1".into(), pins: vec!["A1".into(), "A2".into()], ..Default::default() };
    crate::props::add(&prj.symbol_table(), &mut coil, "device.description");
    prj.pages[0].symbols.push(coil);
    let labels = vec![WireLabel { kind: WireLabelKind::Color, ..Default::default() }, WireLabel { kind: WireLabelKind::Core, along: 0.25, ..Default::default() }];
    prj.pages[0].wires.push(Wire { id: 9, a: p(40.0, 60.0), b: p(90.0, 60.0), color: "BU".into(), labels, ..Default::default() });
    prj.fix_next_id();
    prj
}

fn all(prj: &Project, owners: &[u64]) -> Vec<TextField> {
    let an = Analysis::build(prj);
    fields(prj, &an.index, (&an.netlist, &an.open), 0, &owners.iter().copied().collect(), &[])
}

#[test]
fn the_fields_of_a_symbol_and_a_wire_include_the_empty_ones_with_their_names() {
    let prj = sample();
    let f = all(&prj, &[7, 9]);
    let keys: Vec<(u64, FieldKey)> = f.iter().map(|f| (f.owner, f.key)).collect();
    for want in [(7, FieldKey::Tag), (7, FieldKey::Prop(0)), (7, FieldKey::Pin(0)), (7, FieldKey::Pin(1)), (9, FieldKey::Label(0)), (9, FieldKey::Label(1))] {
        assert!(keys.contains(&want), "{want:?} in {keys:?}");
    }
    let desc = f.iter().find(|f| f.key == FieldKey::Prop(0)).unwrap();
    assert!(desc.empty && !desc.name.is_empty() && desc.bounds.width() > 0.0, "{desc:?}");
    let core = f.iter().find(|f| f.key == FieldKey::Label(1)).unwrap();
    assert!(core.empty);
    assert_eq!(f.iter().find(|f| f.key == FieldKey::Label(0)).unwrap().text, "BU");
    assert!(all(&prj, &[7]).iter().all(|f| f.owner == 7), "only the fields of the objects asked for");
}

#[test]
fn fields_come_in_reading_order() {
    let f = all(&sample(), &[7, 9]);
    for w in f.windows(2) {
        let row = |f: &TextField| (f.bounds.min.y / 2.0).floor();
        assert!(row(&w[0]) < row(&w[1]) || (row(&w[0]) == row(&w[1]) && w[0].bounds.min.x <= w[1].bounds.min.x), "{:?} before {:?}", w[0].key, w[1].key);
    }
}

#[test]
fn a_wire_label_and_a_tag_are_moved_from_their_origin() {
    let mut prj = sample();
    let idx = Index::build(&prj);
    let o = origin(&prj, &idx, 0, 9, FieldKey::Label(0), &[]);
    place(&mut prj, &idx, 0, 9, FieldKey::Label(0), o, p(4.0, -2.0));
    assert_eq!(prj.pages[0].wires[0].labels[0].offset, WireLabel::default().offset + p(4.0, -2.0));
    let o = origin(&prj, &idx, 0, 7, FieldKey::Tag, &[]);
    place(&mut prj, &idx, 0, 7, FieldKey::Tag, o, p(-10.0, 0.0));
    assert_eq!(prj.pages[0].symbols[0].tag_offset, Some(o.offset + p(-10.0, 0.0)));
    assert!(reset(&mut prj, 0, 7, FieldKey::Tag));
    assert_eq!(prj.pages[0].symbols[0].tag_offset, None);
    assert!(reset(&mut prj, 0, 9, FieldKey::Label(0)));
    assert_eq!(prj.pages[0].wires[0].labels[0].offset, WireLabel::default().offset);
    assert!(!reset(&mut prj, 0, 9, FieldKey::Label(0)), "nothing left to reset");
}

#[test]
fn a_field_is_turned_sized_and_given_a_width_where_its_form_keeps_it() {
    let mut prj = sample();
    let f = Format { angle: Some(450.0), size: Some(3.0), bold: Some(true), width: Some(8.0), ..Format::default() };
    assert!(set_format(&mut prj, 0, 9, FieldKey::Label(0), &f));
    let l = &prj.pages[0].wires[0].labels[0];
    assert_eq!((l.angle, l.size, l.text.bold, l.width), (90.0, 3.0, true, 8.0));
    assert!(set_format(&mut prj, 0, 7, FieldKey::Prop(0), &f));
    let pp = &prj.pages[0].symbols[0].props[0];
    assert_eq!((pp.format.angle, pp.size, pp.text.bold, pp.fit.width), (90.0, 3.0, true, 8.0));
    // The designations of a symbol share one arrangement entry: turned together.
    assert!(set_format(&mut prj, 0, 7, FieldKey::Pin(1), &Format { angle: Some(90.0), ..Format::default() }));
    assert_eq!(prj.pages[0].symbols[0].pin_text.as_ref().map(|a| a.angle), Some(90.0));
    assert_eq!(format_of(&prj, 0, 7, FieldKey::Pin(0)).angle, Some(90.0));
    // The tag block too, with its alignment.
    let tag = Format { anchor: Some(Anchor::Center), ..f.clone() };
    assert!(set_format(&mut prj, 0, 7, FieldKey::Tag, &tag));
    let t = prj.pages[0].symbols[0].tag_text.clone().unwrap();
    assert_eq!((t.angle, t.size, t.text.bold, t.width, t.anchor), (90.0, 3.0, true, 8.0, Some(Anchor::Center)));
    assert_eq!(format_of(&prj, 0, 7, FieldKey::Tag).angle, Some(90.0));
    assert!(reset(&mut prj, 0, 7, FieldKey::Tag));
    assert!(prj.pages[0].symbols[0].tag_text.is_none());
}

#[test]
fn a_tag_block_set_by_hand_is_drawn_turned_sized_aligned_and_wrapped_an_untouched_one_is_not_written() {
    let mut prj = sample();
    assert!(!serde_json::to_string(&prj.pages[0].symbols[0]).unwrap().contains("tag_text"));
    let corners = |prj: &Project| all(prj, &[7]).into_iter().find(|f| f.key == FieldKey::Tag).unwrap().corners;
    let before = corners(&prj);
    set_format(&mut prj, 0, 7, FieldKey::Tag, &Format { size: Some(5.0), ..Format::default() });
    let big = corners(&prj);
    assert!(big[0].dist(big[3]) > before[0].dist(before[3]) * 1.5, "{before:?} {big:?}");
    set_format(&mut prj, 0, 7, FieldKey::Tag, &Format { angle: Some(90.0), ..Format::default() });
    let turned = corners(&prj);
    assert!((turned[1].x - turned[0].x).abs() < 1e-3, "the top edge stands upright: {turned:?}");
    assert!(serde_json::to_string(&prj.pages[0].symbols[0]).unwrap().contains("tag_text"));
}

#[test]
fn discard_takes_fields_back_to_how_they_were_when_text_mode_began_reset_to_the_automatic_place() {
    let mut prj = sample();
    let snap = Snapshot::take(&prj, 0, &BTreeSet::from([7]));
    assert!(!snap.changed(&prj, 0, 7, FieldKey::Tag));
    // Moved, turned and formatted.
    let idx = Index::build(&prj);
    place(&mut prj, &idx, 0, 7, FieldKey::Tag, Origin::default(), p(5.0, 5.0));
    set_format(&mut prj, 0, 7, FieldKey::Tag, &Format { angle: Some(30.0), bold: Some(true), ..Format::default() });
    set_format(&mut prj, 0, 7, FieldKey::Prop(0), &Format { size: Some(4.0), ..Format::default() });
    assert!(snap.changed(&prj, 0, 7, FieldKey::Tag) && snap.changed(&prj, 0, 7, FieldKey::Prop(0)));
    assert!(snap.discard(&mut prj, 0, 7, FieldKey::Tag));
    assert!(prj.pages[0].symbols[0].tag_offset.is_none() && prj.pages[0].symbols[0].tag_text.is_none());
    assert!(snap.changed(&prj, 0, 7, FieldKey::Prop(0)), "only the field asked for");
    assert!(snap.discard(&mut prj, 0, 7, FieldKey::Prop(0)));
    assert!(!snap.discard(&mut prj, 0, 7, FieldKey::Prop(0)), "nothing left to discard");

    // An object added later is kept as it was then: Discard goes back there, Reset further.
    let mut snap = snap;
    let label = |prj: &Project| prj.pages[0].wires[0].labels[0].clone();
    let idx = Index::build(&prj);
    place(&mut prj, &idx, 0, 9, FieldKey::Label(0), Origin { offset: p(0.0, -3.0), side: None }, p(10.0, 0.0));
    let added = label(&prj);
    snap.add(&prj, 0, &BTreeSet::from([7, 9]));
    set_format(&mut prj, 0, 9, FieldKey::Label(0), &Format { angle: Some(90.0), ..Format::default() });
    assert!(snap.discard(&mut prj, 0, 9, FieldKey::Label(0)));
    assert_eq!(label(&prj), added);
    assert!(reset(&mut prj, 0, 9, FieldKey::Label(0)));
    assert_ne!(label(&prj), added);
}

#[test]
fn text_typed_into_an_empty_field_goes_to_its_value() {
    let mut prj = sample();
    assert!(takes_text(&prj, 0, 9, FieldKey::Label(1)));
    set_text(&mut prj, 0, 9, FieldKey::Label(1), "BN").unwrap();
    assert_eq!(prj.pages[0].wires[0].core, "BN");
    assert!(takes_text(&prj, 0, 7, FieldKey::Prop(0)));
    set_text(&mut prj, 0, 7, FieldKey::Prop(0), "Pump on").unwrap();
    assert_eq!(value_of(&prj, 0, 7, FieldKey::Prop(0)), "Pump on");
    let f = all(&prj, &[7]);
    assert!(f.iter().any(|f| f.key == FieldKey::Prop(0) && !f.empty && f.text == "Pump on"), "{f:?}");
    assert!(!takes_text(&prj, 0, 7, FieldKey::Tag));
    assert!(set_text(&mut prj, 0, 7, FieldKey::Tag, "x").is_err());
}

#[test]
fn a_wire_label_dropped_near_another_wire_of_its_connection_moves_to_it_and_stays_where_it_was_dropped() {
    let mut prj = Project::default();
    let label = WireLabel { kind: WireLabelKind::Color, ..Default::default() };
    // One connection of three wires around two corners, and a wire of another connection that
    // starts at a junction.
    prj.pages[0].wires.push(Wire { id: 1, a: p(20.0, 20.0), b: p(60.0, 20.0), color: "BU".into(), labels: vec![label], ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 2, a: p(60.0, 20.0), b: p(60.0, 80.0), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 3, a: p(60.0, 80.0), b: p(100.0, 80.0), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 4, a: p(100.0, 80.0), b: p(100.0, 120.0), ..Default::default() });
    prj.pages[0].junctions.push(Junction::new(JunctionKind::Tee, p(100.0, 80.0)));
    prj.fix_next_id();
    assert_eq!(connection_wires(&prj, 0, 1), vec![1, 2, 3], "the junction ends the connection");
    // The label dragged next to the vertical wire.
    prj.pages[0].wires[0].labels[0].offset = p(42.0, 30.0);
    let at = prj.pages[0].wires[0].labels[0].position(&prj.pages[0].wires[0]);
    assert_eq!(label_segment(&prj, 0, 1, at), Some((2, p(60.0, 50.0))));
    assert_eq!(reattach_label(&mut prj, 0, 1, 0), Some((2, 0)));
    assert!(prj.pages[0].wires[0].labels.is_empty());
    let moved = &prj.pages[0].wires[1].labels[0];
    assert_eq!((moved.along, moved.kind), (0.5, WireLabelKind::Color));
    assert_eq!(moved.position(&prj.pages[0].wires[1]), at, "the text stays where it was dropped");
    // Near its own wire again: it stays on it, at its middle.
    assert_eq!(reattach_label(&mut prj, 0, 2, 0), Some((2, 0)));
    // A bent wire is left out.
    prj.pages[0].wires[2].bend = Some([p(0.0, 10.0), p(0.0, 10.0)]);
    assert_eq!(label_segment(&prj, 0, 2, p(80.0, 82.0)).map(|s| s.0), Some(2));
}

/// `q` lies in the quadrilateral `c` (either way round), `tol` mm outside counting as in.
fn in_frame(c: &[P; 4], q: P, tol: f32) -> bool {
    (0..4).all(|i| {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        let len = a.dist(b).max(1e-6);
        let side = ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / len;
        // Corners are clockwise on the page (y down) as they read: inside is to the right.
        side >= -tol
    }) || (0..4).all(|i| {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        let len = a.dist(b).max(1e-6);
        ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / len <= tol
    })
}

/// The drawn texts of `owners` (as the renderer measures them) that no frame of their owner
/// encloses.
fn unframed(prj: &Project, owners: &[u64]) -> Vec<String> {
    let an = Analysis::build(prj);
    let drawn = render::readability::drawn(prj, &an.index, &an.netlist, &an.open, 0);
    let frames = all(prj, owners);
    drawn
        .texts
        .iter()
        .filter(|t| owners.contains(&t.owner) && !t.graphic)
        .filter(|t| !frames.iter().filter(|f| f.owner == t.owner).any(|f| t.corners().iter().all(|q| in_frame(&f.corners, *q, 0.05))))
        .map(|t| format!("{:?} at {:?} turned {}: {:?}", t.text, t.at, t.angle, t.corners()))
        .collect()
}

#[test]
fn every_frame_encloses_its_drawn_text_upright_and_turned() {
    let mut prj = sample();
    set_text(&mut prj, 0, 7, FieldKey::Prop(0), "Main pump drive").unwrap();
    prj.pages[0].symbols[0].function_text = "Pump on".into();
    for angle in [0.0, 90.0] {
        let keys: Vec<(u64, FieldKey)> = all(&prj, &[7, 9]).iter().map(|f| (f.owner, f.key)).collect();
        for (owner, key) in keys {
            set_format(&mut prj, 0, owner, key, &Format { angle: Some(angle), ..Format::default() });
        }
        let missing = unframed(&prj, &[7, 9]);
        assert!(missing.is_empty(), "at {angle}°: {missing:#?}");
        // A box narrower than a word and italic letters: still enclosed.
        let narrow = Format { width: Some(4.0), italic: Some(true), ..Format::default() };
        set_format(&mut prj, 0, 7, FieldKey::Tag, &narrow);
        set_format(&mut prj, 0, 7, FieldKey::Prop(0), &narrow);
        let missing = unframed(&prj, &[7, 9]);
        assert!(missing.is_empty(), "narrow at {angle}°: {missing:#?}");
        for key in [FieldKey::Tag, FieldKey::Prop(0)] {
            set_format(&mut prj, 0, 7, key, &Format { width: Some(0.0), italic: Some(false), ..Format::default() });
        }
    }
}

#[test]
fn every_field_of_a_symbol_or_wire_has_a_name_for_the_command_line() {
    let prj = sample();
    let f = page_fields(&prj, 0, None);
    assert!(f.iter().any(|f| f.owner == 7) && f.iter().any(|f| f.owner == 9), "every object of the page");
    for f in &f {
        assert_eq!(FieldKey::parse(&f.key.id()), Some(f.key), "{:?}", f.key);
    }
    for k in [FieldKey::Intr(IntrText::Label), FieldKey::Intr(IntrText::Xref), FieldKey::ContactImage, FieldKey::Symbol(1), FieldKey::OnlyPin, FieldKey::Core(CoreText::Core), FieldKey::Core(CoreText::Cable)] {
        assert_eq!(FieldKey::parse(&k.id()), Some(k));
    }
    assert_eq!(FieldKey::parse(" prop: 2 "), Some(FieldKey::Prop(2)));
    for bad in ["", "prop", "tag:1", "pin:x", "label:-1", "item_label", "element"] {
        assert_eq!(FieldKey::parse(bad), None, "{bad}");
    }
}

#[test]
fn move_by_moves_a_field_from_where_it_is_now() {
    let mut prj = sample();
    let from = origin(&prj, &Index::build(&prj), 0, 7, FieldKey::Tag, &[]);
    move_by(&mut prj, 0, 7, FieldKey::Tag, p(8.0, -4.0));
    assert_eq!(prj.pages[0].symbols[0].tag_offset, Some(from.offset + p(8.0, -4.0)));
    // Then from its place set by hand.
    let before = page_fields(&prj, 0, None).into_iter().find(|f| f.owner == 7 && f.key == FieldKey::Tag).unwrap();
    move_by(&mut prj, 0, 7, FieldKey::Tag, p(4.0, 0.0));
    let after = page_fields(&prj, 0, None).into_iter().find(|f| f.owner == 7 && f.key == FieldKey::Tag).unwrap();
    let d = after.bounds.min - before.bounds.min;
    assert!((d.x - 4.0).abs() < 1e-3 && d.y.abs() < 1e-3, "{d:?}");
    move_by(&mut prj, 0, 9, FieldKey::Label(0), p(0.0, 4.0));
    assert_eq!(prj.pages[0].wires[0].labels[0].offset, WireLabel::default().offset + p(0.0, 4.0));
}

/// The baselines of the texts of page 0 as the exports draw them.
fn drawn_baselines(prj: &Project) -> Vec<(String, (P, f32))> {
    use crate::render::{Draw, Ink};
    #[derive(Default)]
    struct Rec(Vec<(String, (P, f32))>);
    impl Draw for Rec {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, ink: Ink) {
            self.styled_text(pos, text, &TextStyle::plain(size, h, v), ink);
        }
        fn styled_text(&mut self, pos: P, shown: &str, style: &TextStyle, _: Ink) {
            self.0.push((shown.to_string(), baseline_of(pos, style)));
        }
    }
    let an = Analysis::build(prj);
    let mut rec = Rec::default();
    render::draw_page(&mut rec, prj, &an.index, &an, 0, &render::Opts::default());
    rec.0
}

/// The baseline of a field is that of the text drawn, not taken from the frame: texts of every
/// kind and height brought onto one grid line stand on one line.
#[test]
fn the_baseline_of_every_kind_of_field_is_the_one_its_text_is_drawn_on() {
    let mut prj = sample();
    prj.pages[0].symbols[0].values.insert("device.description".into(), "Pump".into());
    prj.pages[0].symbols.push(SymbolInst { id: 20, sym: "no".into(), pos: p(180.0, 100.0), tag: "-K1".into(), pins: vec!["13".into(), "14".into()], ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 21, sym: "intr".into(), pos: p(200.0, 40.0), label: "L1".into(), ..Default::default() });
    prj.pages[0].wires.push(Wire { id: 22, a: p(40.0, 160.0), b: p(120.0, 160.0), cable: "-W1".into(), core: "1".into(), ..Default::default() });
    prj.fix_next_id();
    let check = |prj: &Project, want: &[FieldKey]| {
        let an = Analysis::build(prj);
        let cores = render::core_labels(prj, 0);
        let f = fields(prj, &an.index, (&an.netlist, &an.open), 0, &BTreeSet::from([7, 9, 20, 21, 22]), &cores);
        let drawn = drawn_baselines(prj);
        for k in want {
            assert!(f.iter().any(|f| f.key == *k && !f.empty), "{k:?} in {:?}", f.iter().map(|f| (f.key, f.empty)).collect::<Vec<_>>());
        }
        for f in f.iter().filter(|f| !f.empty) {
            assert!(drawn.iter().any(|(_, (q, a))| q.dist(f.baseline) < 0.002 && *a == f.angle), "{:?} {:?} at {:?} in {drawn:?}", f.key, f.text, f.baseline);
        }
    };
    let kinds = [FieldKey::Tag, FieldKey::Pin(0), FieldKey::ContactImage, FieldKey::Intr(IntrText::Label), FieldKey::Label(0), FieldKey::Core(CoreText::Core), FieldKey::Core(CoreText::Cable)];
    check(&prj, &kinds);
    // Turned and in another height and alignment.
    for (id, key) in [(7, FieldKey::Tag), (7, FieldKey::Pin(0)), (7, FieldKey::Prop(0)), (21, FieldKey::Intr(IntrText::Label)), (9, FieldKey::Label(0))] {
        set_format(&mut prj, 0, id, key, &Format { angle: Some(90.0), size: Some(4.0), anchor: Some(Anchor::Center), ..Format::default() });
    }
    check(&prj, &kinds);
}

/// Two terminals side by side, far enough apart that each shows its strip tag.
fn terminals() -> Project {
    let mut prj = Project::default();
    for (id, x, label) in [(7, 60.0, "71"), (8, 140.0, "72")] {
        prj.pages[0].symbols.push(SymbolInst { id, sym: "term".into(), pos: p(x, 100.0), tag: "-X1".into(), label: label.into(), pins: vec!["1".into(), "2".into()], ..Default::default() });
    }
    prj.fix_next_id();
    prj
}

/// The field of the graphics of `owner` that shows `text`.
fn graphic(prj: &Project, owner: u64, text: &str) -> TextField {
    let all = page_fields(prj, 0, None);
    all.iter().find(|f| f.owner == owner && matches!(f.key, FieldKey::Symbol(_)) && f.text == text).cloned().unwrap_or_else(|| panic!("{text} of {owner} in {:?}", all.iter().map(|f| (f.owner, f.key, &f.text)).collect::<Vec<_>>()))
}

#[test]
fn a_text_of_the_symbol_graphics_is_moved_at_one_placed_symbol_only() {
    let mut prj = terminals();
    let before = serde_json::to_string(&prj.pages[0].symbols).unwrap();
    assert!(!before.contains("user_defined"), "nothing is written where nothing is set");
    let (one, two) = (graphic(&prj, 7, "71"), graphic(&prj, 8, "72"));
    move_by(&mut prj, 0, 7, one.key, p(8.0, -4.0));
    let now = graphic(&prj, 7, "71");
    assert!((now.baseline - one.baseline).dist(p(8.0, -4.0)) < 1e-3, "{:?} -> {:?}", one.baseline, now.baseline);
    assert_eq!(graphic(&prj, 8, "72"), two, "the other terminal keeps the place its symbol gives");
    // Drawn there, once, by every export.
    let drawn: Vec<_> = drawn_baselines(&prj).into_iter().filter(|(t, _)| t == "71").collect();
    assert_eq!(drawn.len(), 1, "{drawn:?}");
    assert!(drawn[0].1 .0.dist(now.baseline) < 1e-3, "{drawn:?}");
    // It still shows what the device says, and is kept with the project.
    prj.pages[0].symbols[0].label = "712".into();
    let mut back = prj.clone();
    back.pages[0].symbols = serde_json::from_str(&serde_json::to_string(&prj.pages[0].symbols).unwrap()).unwrap();
    assert_eq!(graphic(&back, 7, "712").baseline, now.baseline);
    // Reset takes it out again.
    back.pages[0].symbols[0].label = "71".into();
    assert!(reset(&mut back, 0, 7, one.key));
    assert_eq!(serde_json::to_string(&back.pages[0].symbols).unwrap(), before);
}

#[test]
fn only_the_settings_changed_at_the_placed_symbol_are_user_defined() {
    let mut prj = terminals();
    let key = graphic(&prj, 7, "71").key;
    let snap = Snapshot::take(&prj, 0, &BTreeSet::from([7]));
    let usual = format_of(&prj, 0, 7, key);
    assert!(set_format(&mut prj, 0, 7, key, &Format { size: Some(5.0), ..Format::default() }));
    let texts = &prj.pages[0].symbols[0].user_defined.texts;
    assert_eq!(texts.get("LABEL"), Some(&TextSettings { size: Some(5.0), ..Default::default() }), "{texts:?}");
    assert_eq!(format_of(&prj, 0, 7, key), Format { size: Some(5.0), ..usual });
    assert!(snap.changed(&prj, 0, 7, key) && snap.discard(&mut prj, 0, 7, key));
    assert!(prj.pages[0].symbols[0].user_defined.is_empty());
}

#[test]
fn a_text_of_the_symbol_graphics_moves_along_the_page_and_turns_with_its_symbol() {
    for (rot, mirror) in [(0, false), (1, false), (2, true), (3, true)] {
        let mut prj = terminals();
        (prj.pages[0].symbols[0].rot, prj.pages[0].symbols[0].mirror) = (rot, mirror);
        let was = graphic(&prj, 7, "71");
        move_by(&mut prj, 0, 7, was.key, p(8.0, -4.0));
        let now = graphic(&prj, 7, "71");
        assert!((now.baseline - was.baseline).dist(p(8.0, -4.0)) < 1e-3, "{rot} {mirror}: {:?} -> {:?}", was.baseline, now.baseline);
        let drawn = drawn_baselines(&prj);
        assert!(drawn.iter().any(|(t, (q, a))| t == "71" && q.dist(now.baseline) < 1e-3 && *a == now.angle), "{rot} {mirror}: {drawn:?}");
    }
}

/// Moved or not, every text of the graphics of every shipped symbol is framed where it is drawn.
#[test]
fn every_text_of_the_graphics_of_the_shipped_symbols_is_found_where_it_is_drawn() {
    let mut checked = 0;
    for def in crate::symbols::library().iter().filter(|d| d.prims.iter().any(|q| matches!(q, crate::symbols::Prim::Field { .. }))) {
        for rot in 0..4 {
            let mut prj = Project::default();
            prj.pages[0].symbols.push(SymbolInst { id: 7, sym: def.key.to_string(), pos: p(200.0, 140.0), rot, tag: "-X1".into(), label: "L77".into(), function_text: "Pump".into(), ..Default::default() });
            prj.fix_next_id();
            for moved in [false, true] {
                let found: Vec<TextField> = page_fields(&prj, 0, None).into_iter().filter(|f| matches!(f.key, FieldKey::Symbol(_))).collect();
                let drawn = drawn_baselines(&prj);
                for f in found.iter().filter(|f| !f.empty) {
                    let first = f.text.lines().next().unwrap_or_default();
                    assert!(drawn.iter().any(|(t, (q, _))| t == first && q.dist(f.baseline) < 0.01), "{} turned {rot}, moved {moved}: {first} at {:?} not in {drawn:?}", def.key, f.baseline);
                    checked += 1;
                }
                for f in &found {
                    move_by(&mut prj, 0, 7, f.key, p(12.0, 8.0));
                }
            }
        }
    }
    assert!(checked > 100, "{checked}");
}

/// Taken back by hand to what the symbol gives, a text is not user defined any more once the work
/// on it ends: setting by setting, and without a trace once the last one is back.
#[test]
fn a_text_taken_back_to_what_its_symbol_gives_is_not_user_defined_any_more() {
    for (rot, mirror) in [(0, false), (1, false), (2, true)] {
        let mut prj = terminals();
        (prj.pages[0].symbols[0].rot, prj.pages[0].symbols[0].mirror) = (rot, mirror);
        let before = prj.pages[0].symbols.clone();
        let owners = BTreeSet::from([7]);
        let key = graphic(&prj, 7, "71").key;
        let usual = format_of(&prj, 0, 7, key);
        // Taken hold of and let go where it is.
        move_by(&mut prj, 0, 7, key, P::default());
        assert!(!prj.pages[0].symbols[0].user_defined.is_empty() && has_given(&prj, &owners), "kept while it is worked on");
        drop_given(&mut prj, &owners);
        assert_eq!(prj.pages[0].symbols, before);
        move_by(&mut prj, 0, 7, key, p(8.0, -4.0));
        set_format(&mut prj, 0, 7, key, &Format { size: Some(5.0), angle: Some(30.0), bold: Some(true), ..Format::default() });
        assert!(!has_given(&prj, &owners));
        move_by(&mut prj, 0, 7, key, p(-8.0, 4.0));
        let drawn = drawn_baselines(&prj);
        drop_given(&mut prj, &owners);
        assert_eq!(drawn_baselines(&prj), drawn, "nothing is drawn differently");
        let set = prj.pages[0].symbols[0].user_defined.texts["LABEL"].clone();
        assert_eq!(set, TextSettings { size: Some(5.0), angle: Some(30.0), bold: Some(true), ..Default::default() }, "the place is as given again, the rest stays");
        set_format(&mut prj, 0, 7, key, &Format { size: usual.size, angle: usual.angle, bold: usual.bold, ..Format::default() });
        drop_given(&mut prj, &owners);
        assert_eq!(prj.pages[0].symbols, before, "{rot} {mirror}");
    }
}

#[test]
fn the_settings_of_the_texts_of_one_symbol_are_copied_to_the_others_of_its_kind() {
    let mut prj = terminals();
    let other = SymbolInst { id: 9, sym: "lamp".into(), pos: p(220.0, 100.0), tag: "-P1".into(), ..Default::default() };
    prj.pages[0].symbols.push(other.clone());
    prj.fix_next_id();
    let key = graphic(&prj, 7, "71").key;
    move_by(&mut prj, 0, 7, key, p(8.0, -4.0));
    set_format(&mut prj, 0, 7, key, &Format { size: Some(5.0), ..Format::default() });
    move_by(&mut prj, 0, 7, FieldKey::Tag, p(-12.0, 6.0));
    // What is set at the other one is replaced.
    set_format(&mut prj, 0, 8, key, &Format { bold: Some(true), ..Format::default() });
    assert_eq!(copy_settings(&mut prj, 0, 7, &BTreeSet::from([7, 8, 9])), 1, "the lamp is something else");
    let [a, b, c] = prj.pages[0].symbols.as_slice() else { panic!() };
    assert_eq!((&a.user_defined, a.tag_offset, &a.tag_text), (&b.user_defined, b.tag_offset, &b.tag_text));
    assert_eq!((b.label.as_str(), b.tag.as_str(), b.pos), ("72", "-X1", p(140.0, 100.0)), "what it is stays");
    assert_eq!(*c, other);
    let at = |prj: &Project, id, t| graphic(prj, id, t).baseline - prj.pages[0].symbols.iter().find(|s| s.id == id).unwrap().pos;
    assert!(at(&prj, 7, "71").dist(at(&prj, 8, "72")) < 1e-3);
    // A symbol without a setting of its own takes the others back to the default.
    let plain = terminals();
    prj.pages[0].symbols[0] = plain.pages[0].symbols[0].clone();
    copy_settings(&mut prj, 0, 7, &BTreeSet::from([8]));
    assert_eq!(prj.pages[0].symbols[1], plain.pages[0].symbols[1]);
}

#[test]
fn copied_places_go_along_with_the_orientation_of_the_symbol() {
    for (rot, mirror) in [(1, false), (2, false), (3, true), (0, true)] {
        let mut prj = terminals();
        // Lamps, whose tag is a block of its own; the same texts, so that their middles can be compared.
        prj.pages[0].symbols.iter_mut().for_each(|s| (s.sym, s.label) = ("lamp".into(), String::new()));
        (prj.pages[0].symbols[1].rot, prj.pages[0].symbols[1].mirror) = (rot, mirror);
        move_by(&mut prj, 0, 7, FieldKey::Tag, p(-12.0, 6.0));
        copy_settings(&mut prj, 0, 7, &BTreeSet::from([8]));
        let middle = |id: u64| {
            let s = prj.pages[0].symbols.iter().find(|s| s.id == id).unwrap();
            let f = page_fields(&prj, 0, Some(&BTreeSet::from([id]))).into_iter().find(|f| f.key == FieldKey::Tag).unwrap();
            (f.bounds.center() - s.pos).untransform(s.rot, s.mirror)
        };
        assert!(middle(7).dist(middle(8)) < 0.05, "{rot} {mirror}: {:?} {:?}", middle(7), middle(8));
        assert_eq!(prj.pages[0].symbols[1].tag_text, prj.pages[0].symbols[0].tag_text, "read as before");
    }
}
