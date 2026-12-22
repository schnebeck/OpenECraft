use super::*;
use openecraft_core::engine::Origin;
use openecraft_core::sample;
use openecraft_core::structure::FURTHER_DESIGNATIONS;

fn plugins() -> Plugins {
    Plugins::new(Vec::<String>::new())
}

/// The demo, every example and the demo with further designations.
fn samples() -> Vec<(String, Project)> {
    let mut out = vec![("demo".to_string(), sample::demo_project())];
    out.extend(sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    let mut further = sample::demo_project();
    let tags: Vec<String> = Index::build(&further).sorted_tags().into_iter().take(4).cloned().collect();
    for (tag, d) in tags.iter().zip(["=B2-K5\n=A1.P2", "=B2\nbad one", "+CAB7\n=B2-K5", "-K9"]) {
        further.devices.entry(tag.clone()).or_default().values.insert(FURTHER_DESIGNATIONS.into(), d.to_string());
    }
    out.push(("further".into(), further));
    out
}

/// A line as text: indented by its depth, a group by its title, a device by its title, a place by its text.
fn texts(prj: &Project, idx: &Index, tags: &[String], lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .map(|l| match l {
            Line::Group { depth, title, .. } => format!("{}# {title}", "  ".repeat(*depth)),
            Line::Device { depth, row, structured, .. } => format!("{}{}", "  ".repeat(*depth), openecraft_view::device_title(prj, &tags[*row], *structured)),
            Line::Place { depth, row, place } => format!("{}> {}", "  ".repeat(*depth), openecraft_view::places(prj, &idx.devices[&tags[*row]])[*place].text(|t| t)),
        })
        .collect()
}

/// The lines of the pane for the view, the groups open and the devices open when `devices`.
fn pane_lines(s: &mut Session, by_type: bool, filter: &str, devices: bool) -> Vec<String> {
    let pane = DevicesPane { by_type, ..Default::default() };
    let params = ViewParams { inputs: [("text".to_string(), filter.to_string())].into(), area: None, current: None };
    let (tree, rows) = s.view(&plugins(), pane.view_name(), &params).unwrap();
    let tags: Vec<String> = rows.rows.iter().map(|r| if let Object::Device(t) = &r.object { t.clone() } else { String::new() }).collect();
    let mut out = Vec::new();
    push_lines(&mut out, &mut |_, default, _| default || devices, &s.prj, &s.index, &tree, &tags, root_id(), 0, None, false);
    texts(&s.prj, &s.index, &tags, &out)
}

/// The lines as the pane drew them before it drew a view: grouped while drawing.
fn navigator_lines(prj: &Project, idx: &Index, by_type: bool, filter: &str, devices: bool) -> Vec<String> {
    let f = filter.to_lowercase();
    let matches = |t: &String| t.to_lowercase().contains(&f) || structure::further_designations(prj, t).iter().any(|d| d.to_lowercase().contains(&f));
    let tags: Vec<&String> = idx.sorted_tags().into_iter().filter(|t| f.is_empty() || matches(t)).collect();
    let groups = if by_type { structure::type_groups(prj, tags.iter().copied()) } else { openecraft_view::device_groups_in(prj, tags.iter().copied()) };
    let structured = !by_type && groups.iter().any(|g| !g.0.is_empty());
    let mut out = Vec::new();
    let device = |out: &mut Vec<String>, tag: &String, depth: usize| {
        out.push(format!("{}{}", "  ".repeat(depth), openecraft_view::device_title(prj, tag, structured)));
        if devices {
            out.extend(openecraft_view::places(prj, &idx.devices[tag]).iter().map(|p| format!("{}> {}", "  ".repeat(depth + 1), p.text(|t| t))));
        }
    };
    fn walk(out: &mut Vec<String>, nodes: &[openecraft_view::Node<&String>], depth: usize, device: &dyn Fn(&mut Vec<String>, &String, usize)) {
        for n in nodes {
            let title = if n.structure.is_empty() { tr("(no structure)").to_string() } else { n.title.clone() };
            out.push(format!("{}# {title}", "  ".repeat(depth)));
            for tag in &n.items {
                device(out, tag, depth + 1);
            }
            walk(out, &n.children, depth + 1, device);
        }
    }
    if by_type {
        for (ty, tags) in &groups {
            out.push(format!("# {}", if ty.is_empty() { tr("(no part)") } else { ty.as_str() }));
            for tag in tags {
                device(&mut out, tag, 1);
            }
        }
    } else if structured {
        walk(&mut out, &openecraft_view::structure_tree(prj, groups), 0, &device);
    } else {
        for tag in groups.iter().flat_map(|g| &g.1) {
            device(&mut out, tag, 0);
        }
    }
    out
}

#[test]
fn the_pane_draws_the_rows_groups_and_order_of_before_on_every_sample() {
    for (name, prj) in samples() {
        let mut s = Session::new(prj, None);
        let some = s.index.sorted_tags().get(1).map(|t| t.chars().rev().take(2).collect::<String>().chars().rev().collect::<String>()).unwrap_or_default();
        for by_type in [false, true] {
            for filter in ["", "k", "=b2", some.as_str()] {
                for devices in [false, true] {
                    let found = pane_lines(&mut s, by_type, filter, devices);
                    assert_eq!(found, navigator_lines(&s.prj, &s.index, by_type, filter, devices), "{name}, by type {by_type}, filter {filter:?}, devices open {devices}");
                }
            }
        }
    }
}

/// A frame of the pane as the editor draws it: the view brought up to date, then the pane.
fn frame(ctx: &egui::Context, pane: &mut DevicesPane, s: &mut Session, events: Vec<egui::Event>, selected: Option<&str>) -> DevicesOut {
    pane.update(ctx, s, &plugins(), "");
    let mut out = DevicesOut::default();
    let raw = egui::RawInput { events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))), ..Default::default() };
    ctx.run_ui(raw, |ui| {
        let idx = std::mem::take(&mut s.index);
        out = pane.ui(ui, s, &idx, "", None, selected, selected.is_some());
        s.index = idx;
    })
    .textures_delta
    .clear();
    out
}

#[test]
fn an_idle_frame_evaluates_no_row_and_a_hidden_pane_nothing() {
    let ctx = egui::Context::default();
    let mut s = Session::new(sample::structured_bench_project(40, 1), None);
    let mut pane = DevicesPane::default();
    frame(&ctx, &mut pane, &mut s, vec![], None);
    assert_eq!(s.views_evaluated(), 0, "the first frame shows the pane, the next one asks for the view");
    frame(&ctx, &mut pane, &mut s, vec![], None);
    let all = s.views_evaluated();
    assert_eq!(all, s.index.devices.len());
    assert!(!pane.kept.as_ref().unwrap().lines.is_empty());
    for _ in 0..3 {
        frame(&ctx, &mut pane, &mut s, vec![], None);
    }
    assert_eq!(s.views_evaluated(), all, "idle frames evaluate no row");
    // Typing in the filter groups again and evaluates nothing.
    pane.filter = "-k1".into();
    frame(&ctx, &mut pane, &mut s, vec![], None);
    assert_eq!(s.views_evaluated(), all);
    assert!(pane.kept.as_ref().unwrap().tree.count < s.index.devices.len());
    // An edit evaluates the devices of its page; a pane not drawn asks for nothing.
    pane.update(&ctx, &mut s, &plugins(), "");
    s.edit(Origin::default(), "move", |p| p.pages[10].symbols[3].pos.x += 8.0);
    pane.update(&ctx, &mut s, &plugins(), "");
    assert_eq!(s.views_evaluated(), all, "not drawn: nothing");
    frame(&ctx, &mut pane, &mut s, vec![], None);
    frame(&ctx, &mut pane, &mut s, vec![], None);
    let after = s.views_evaluated() - all;
    assert!(after > 0 && after < all / 2, "{after} of {all}");
}

#[test]
fn only_the_lines_on_screen_are_drawn_and_the_selected_device_is_scrolled_to() {
    let ctx = egui::Context::default();
    let mut s = Session::new(sample::structured_bench_project(20, 1), None);
    let mut pane = DevicesPane::default();
    frame(&ctx, &mut pane, &mut s, vec![], None);
    frame(&ctx, &mut pane, &mut s, vec![], None);
    let kept = pane.kept.as_ref().unwrap();
    assert!(kept.lines.len() > 100, "{}", kept.lines.len());
    let devices: Vec<(Id, &String)> = kept.lines.iter().filter_map(|l| if let Line::Device { id, row, .. } = l { Some((*id, &kept.tags[*row])) } else { None }).collect();
    let first = devices[0].0;
    // A device far below, listed once (a device with further designations is scrolled to where it is listed first).
    let (last, tag) = devices.iter().rev().find(|(_, t)| devices.iter().filter(|(_, u)| u == t).count() == 1).map(|(id, t)| (*id, t.to_string())).unwrap();
    assert!(ctx.read_response(first).is_some());
    assert!(ctx.read_response(last).is_none(), "a line below the screen is not drawn");
    frame(&ctx, &mut pane, &mut s, vec![], Some(&tag));
    // The scroll area moves there in steps.
    for _ in 0..60 {
        frame(&ctx, &mut pane, &mut s, vec![], None);
    }
    let shown = ctx.read_response(last).expect("scrolled to");
    assert!(shown.rect.bottom() <= 300.0, "{:?}", shown.rect);
    assert!(ctx.read_response(first).is_none());
}

#[test]
fn a_click_opens_a_device_with_its_places_and_star_opens_all_below() {
    let ctx = egui::Context::default();
    let mut s = Session::new(sample::demo_project(), None);
    let mut pane = DevicesPane { by_type: true, ..Default::default() };
    frame(&ctx, &mut pane, &mut s, vec![], None);
    frame(&ctx, &mut pane, &mut s, vec![], None);
    let before = pane_texts(&pane, &s);
    let kept = pane.kept.as_ref().unwrap();
    let at = kept.lines.iter().position(|l| matches!(l, Line::Device { .. })).unwrap();
    let Line::Device { id, .. } = kept.lines[at] else { unreachable!() };
    let click = |ctx: &egui::Context, pane: &mut DevicesPane, s: &mut Session, id: Id| {
        let at = ctx.read_response(id).expect("on screen").rect.center();
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        frame(ctx, pane, s, vec![egui::Event::PointerMoved(at), button(true)], None);
        frame(ctx, pane, s, vec![button(false)], None);
    };
    click(&ctx, &mut pane, &mut s, id);
    let opened = pane_texts(&pane, &s);
    assert!(opened.len() > before.len(), "the places follow the device");
    assert!(opened[at + 1].trim_start().starts_with('>'), "{opened:?}");
    // `-` closes the node clicked last, `*` opens it with every node below.
    frame(&ctx, &mut pane, &mut s, vec![egui::Event::Key { key: egui::Key::Minus, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }], None);
    assert_eq!(pane_texts(&pane, &s), before);
    let group = pane.kept.as_ref().unwrap().lines.iter().find_map(|l| if let Line::Group { id, .. } = l { Some(*id) } else { None }).expect("groups by type");
    click(&ctx, &mut pane, &mut s, group);
    assert!(pane_texts(&pane, &s).len() < before.len(), "the click closes the group");
    frame(&ctx, &mut pane, &mut s, vec![egui::Event::Text("*".into())], None);
    let all = pane_texts(&pane, &s);
    assert!(all.len() > before.len(), "{} lines", all.len());
    let Line::Group { depth, .. } = pane.kept.as_ref().unwrap().lines.iter().find(|l| matches!(l, Line::Group { id, .. } if *id == group)).unwrap().clone() else { unreachable!() };
    assert!(pane.kept.as_ref().unwrap().lines.iter().skip_while(|l| !matches!(l, Line::Group { id, .. } if *id == group)).skip(1).take_while(|l| !matches!(l, Line::Group { depth: d, .. } if *d <= depth)).filter(|l| matches!(l, Line::Device { .. })).all(|l| matches!(l, Line::Device { open: true, .. })), "every device below is open");
}

fn pane_texts(pane: &DevicesPane, s: &Session) -> Vec<String> {
    let kept = pane.kept.as_ref().unwrap();
    texts(&s.prj, &s.index, &kept.tags, &kept.lines)
}

#[test]
fn a_view_that_cannot_be_had_is_asked_for_again_only_after_a_change() {
    let ctx = egui::Context::default();
    let mut s = Session::new(sample::demo_project(), None);
    let mut plugins = plugins();
    plugins.set_enabled("project_views", false);
    let mut pane = DevicesPane { shown: true, ..Default::default() };
    pane.update(&ctx, &mut s, &plugins, "");
    assert!(pane.kept.is_none() && pane.error.is_some());
    assert!(pane.is_current(&s, ""), "the error holds: no repaint and no new request every frame");
    pane.filter = "k".into();
    assert!(!pane.is_current(&s, ""));
    plugins.set_enabled("project_views", true);
    pane.shown = true;
    pane.update(&ctx, &mut s, &plugins, "");
    assert!(pane.kept.is_some() && pane.error.is_none());
}
