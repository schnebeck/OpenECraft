use super::*;
use crate::project::device_groups_in;
use crate::shipped;
use openecraft_core::forms::{Aggregate, ReportColumn, ReportSort, ViewInput, ViewLevel};
use openecraft_core::model::PageKind;
use openecraft_core::sample;
use openecraft_core::structure::{Aspect, FURTHER_DESIGNATIONS};

fn view(name: &str) -> ViewDef {
    shipped().into_iter().find(|v| v.name == name).unwrap()
}

/// A view of the devices by `levels`.
fn by(levels: &[LevelKey]) -> ViewDef {
    ViewDef { name: "test".into(), root: ReportRoot::Device, levels: levels.iter().map(|l| ViewLevel { by: l.clone() }).collect(), ..Default::default() }
}

fn format(f: &str) -> LevelKey {
    LevelKey::Format(f.into())
}

/// A project with devices that have no symbols, and its index.
fn project(tags: &[&str]) -> (Project, Index) {
    let mut prj = Project::default();
    let mut idx = Index::default();
    for tag in tags {
        prj.devices.entry(tag.to_string()).or_default();
        idx.devices.insert(tag.to_string(), Default::default());
    }
    (prj, idx)
}

fn designate(prj: &mut Project, tag: &str, further: &str) {
    prj.devices.entry(tag.to_string()).or_default().values.insert(FURTHER_DESIGNATIONS.into(), further.into());
}

fn whole(prj: &Project, idx: &Index, def: &ViewDef) -> (ViewRows, TreeNode) {
    let rows = rows(prj, idx, def).unwrap();
    let root = tree(prj, def, &rows, &ViewParams::default()).unwrap();
    (rows, root)
}

fn tag(row: &Row) -> &str {
    match &row.object {
        Object::Device(tag) => tag,
        other => panic!("{other:?}"),
    }
}

/// The groups as lines: a group as its key, a row as its title, indented by depth.
fn lines(prj: &Project, def: &ViewDef, rows: &ViewRows, node: &TreeNode) -> Vec<String> {
    let mut out: Vec<String> = node.rows.iter().map(|&i| row_title(prj, def, &rows.rows[i], node.structured)).collect();
    for c in &node.children {
        out.push(c.key.clone());
        out.extend(lines(prj, def, rows, c).into_iter().map(|l| format!("  {l}")));
    }
    out
}

/// The lines of the tree with `text` typed into the input `text`.
fn typed(prj: &Project, idx: &Index, def: &ViewDef, text: &str) -> Vec<String> {
    let rows = rows(prj, idx, def).unwrap();
    let root = tree(prj, def, &rows, &ViewParams { inputs: BTreeMap::from([("text".to_string(), text.to_string())]), area: None, current: None }).unwrap();
    lines(prj, def, &rows, &root)
}

/// The demo, the examples and a project whose devices have further designations.
fn samples() -> Vec<(String, Project)> {
    let mut out = vec![("demo".to_string(), sample::demo_project())];
    out.extend(sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    let mut further = sample::demo_project();
    let tags: Vec<String> = Index::build(&further).sorted_tags().into_iter().take(4).cloned().collect();
    for (tag, d) in tags.iter().zip(["=B2-K5\n=A1.P2", "=B2\nbad one", "+CAB7\n=B2-K5", "-K9"]) {
        designate(&mut further, tag, d);
    }
    out.push(("further".into(), further));
    out
}

/// The tree the navigator of the editor draws, as [`lines`].
fn navigator_lines(nodes: &[Node<&String>]) -> Vec<String> {
    let mut out = Vec::new();
    for n in nodes {
        out.push(format!("1:{}", n.structure));
        out.extend(n.items.iter().map(|t| format!("  {}", device_title(&Project::default(), t, true))));
        out.extend(navigator_lines(&n.children).into_iter().map(|l| format!("  {l}")));
    }
    out
}

fn assert_titles(nodes: &[Node<&String>], tree: &[TreeNode], name: &str) {
    assert_eq!(nodes.len(), tree.len(), "{name}");
    for (n, t) in nodes.iter().zip(tree) {
        let title = if n.structure.is_empty() { tr("(no structure)") } else { &n.title };
        assert_eq!(title, t.title, "{name}");
        assert_titles(&n.children, &t.children, name);
    }
}

#[test]
fn devices_by_structure_equals_the_navigator_on_every_sample() {
    let def = view("devices_by_structure");
    let mut structured = 0;
    for (name, prj) in samples() {
        let idx = Index::build(&prj);
        let groups = device_groups_in(&prj, idx.sorted_tags());
        let (rows, root) = whole(&prj, &idx, &def);
        assert_eq!(rows.error, None, "{name}");
        assert_eq!(root.count, groups.iter().map(|g| g.1.len()).sum::<usize>(), "{name}");
        if groups.iter().any(|g| !g.0.is_empty()) {
            structured += 1;
            let expected = structure_tree(&prj, groups);
            assert_eq!(lines(&prj, &def, &rows, &root), navigator_lines(&expected), "{name}");
            assert_titles(&expected, &root.children, &name);
        } else {
            let tags: Vec<String> = groups.iter().flat_map(|g| &g.1).map(|t| t.to_string()).collect();
            assert_eq!(lines(&prj, &def, &rows, &root), tags, "{name}");
        }
    }
    assert!(structured >= 2, "{structured}");
}

#[test]
fn devices_by_type_equals_the_type_groups_on_every_sample() {
    let def = view("devices_by_type");
    for (name, prj) in samples() {
        let idx = Index::build(&prj);
        let (rows, root) = whole(&prj, &idx, &def);
        assert!(root.rows.is_empty(), "{name}");
        let titles = |c: &TreeNode| c.rows.iter().map(|&i| row_title(&prj, &def, &rows.rows[i], c.structured)).collect::<Vec<_>>();
        let found: Vec<(String, Vec<String>)> = root.children.iter().map(|c| (c.title.clone(), titles(c))).collect();
        let expected: Vec<(String, Vec<String>)> = structure::type_groups(&prj, idx.sorted_tags())
            .into_iter()
            .map(|(ty, tags)| (if ty.is_empty() { tr("(no part)").to_string() } else { ty }, tags.into_iter().cloned().collect()))
            .collect();
        assert_eq!(found, expected, "{name}");
    }
}

#[test]
fn a_device_is_listed_under_its_further_designations_after_the_groups_own() {
    let (mut prj, idx) = project(&["=A1-K1", "=B2-K9", "-K2"]);
    // Its own structure, a structure named twice and what is no designation add nothing.
    designate(&mut prj, "=A1-K1", "=B2-K5\n=A1\n=B2-K6\nbad");
    let def = view("devices_by_structure");
    let (rows, root) = whole(&prj, &idx, &def);
    assert_eq!(lines(&prj, &def, &rows, &root), ["1:", "  -K2", "1:=A1", "  -K1", "1:=B2", "  -K9", "  -K1"]);
    assert_eq!(root.count, 4, "once per place");
    assert_eq!(root.children[0].title, tr("(no structure)"));
}

#[test]
fn a_project_without_structure_gives_a_flat_list_with_full_tags() {
    let (prj, idx) = project(&["-K10", "-K2"]);
    let def = view("devices_by_structure");
    let (rows, root) = whole(&prj, &idx, &def);
    assert_eq!(lines(&prj, &def, &rows, &root), ["-K2", "-K10"]);
    assert!(!root.structured && root.children.is_empty() && root.count == 2);
    // The level is left out, the next one is not.
    let def = by(&[LevelKey::Structure, LevelKey::Type]);
    let (rows, root) = whole(&prj, &idx, &def);
    assert_eq!(lines(&prj, &def, &rows, &root), ["2:", "  -K2", "  -K10"]);
    assert_eq!(root.children[0].title, tr("(no part)"));
}

#[test]
fn a_moved_identifier_moves_its_group() {
    let (mut prj, idx) = project(&["=A-K1", "=B-K2"]);
    prj.structures.define(Aspect::Function, "A", "");
    prj.structures.define(Aspect::Function, "B", "Pumps");
    let def = view("devices_by_structure");
    let keys = |prj: &Project| whole(prj, &idx, &def).1.children.into_iter().map(|c| c.key).collect::<Vec<_>>();
    assert_eq!(keys(&prj), ["1:=A", "1:=B"]);
    prj.structures.move_segment(Aspect::Function, "B", Some("A")).unwrap();
    assert_eq!(keys(&prj), ["1:=B", "1:=A"]);
    assert_eq!(whole(&prj, &idx, &def).1.children[0].title, "=B  Pumps");
}

#[test]
fn a_level_below_a_structure_level_groups_the_rows_of_each_node_under_paths_of_their_own() {
    let (prj, idx) = project(&["=A1-K1", "=A1-F1", "=A1.P2-K1", "=A1.P2+C1-K3"]);
    let def = by(&[LevelKey::Structure, format("left(device.tag, 3)")]);
    let (rows, root) = whole(&prj, &idx, &def);
    assert_eq!(
        lines(&prj, &def, &rows, &root),
        ["1:=A1", "  2:=A1", "    -F1", "    -K1", "  1:=A1.P2", "    2:=A1", "      -K1", "    1:=A1.P2+C1", "      2:=A1", "        -K3"]
    );
    let path = ["1:=A1", "1:=A1.P2", "2:=A1"].map(String::from);
    let node = root.at(&path).unwrap();
    assert_eq!(node.rows.iter().map(|&i| tag(&rows.rows[i])).collect::<Vec<_>>(), ["=A1.P2-K1"]);
    assert_eq!((root.at(&path[..2]).unwrap().count, root.at(&path[..1]).unwrap().count, root.count), (2, 4, 4));
    assert!(root.at(&["2:=A1".to_string()]).is_none());
    assert_eq!(root.at(&[]), Some(&root));
}

#[test]
fn an_input_matches_tags_and_further_designations_without_case() {
    let (mut prj, idx) = project(&["-K1", "-F2", "-M3"]);
    designate(&mut prj, "-F2", "-Kx7");
    let def = view("devices_by_type");
    assert_eq!(typed(&prj, &idx, &def, "k"), ["1:", "  -F2", "  -K1"]);
    assert_eq!(typed(&prj, &idx, &def, "KX"), ["1:", "  -F2"]);
    assert_eq!(typed(&prj, &idx, &def, "").len(), 4);
    assert!(typed(&prj, &idx, &def, "nothing").is_empty());
    let rows = rows(&prj, &idx, &def).unwrap();
    let unknown = ViewParams { inputs: BTreeMap::from([("other".to_string(), String::new())]), area: None, current: None };
    assert_eq!(tree(&prj, &def, &rows, &unknown).unwrap_err(), tr_fmt!("The view {} has no input named {}", "devices_by_type", "other"));
}

#[test]
fn a_work_area_limits_the_devices() {
    let (prj, idx) = project(&["=A1-K1", "=A1.P2-K2", "=B1-K3", "-K4"]);
    let area = WorkArea { name: "A1".into(), filter: Dt::parse_structure("=A1") };
    let def = view("devices_by_structure");
    let all = rows(&prj, &idx, &def).unwrap();
    let root = tree(&prj, &def, &all, &ViewParams { area: Some(&area), ..Default::default() }).unwrap();
    assert_eq!(lines(&prj, &def, &all, &root), ["1:=A1", "  -K1", "  1:=A1.P2", "    -K2"]);
}

#[test]
fn inputs_and_work_area_run_no_format() {
    let prj = sample::demo_project();
    let idx = Index::build(&prj);
    let mut def = by(&[LevelKey::Structure, LevelKey::Type, format("left(device.tag, 2)")]);
    def.filter = "device.tag".into();
    def.sorts = vec![ReportSort { format: "device.tag".into(), descending: true }];
    def.inputs = vec![ViewInput { name: "text".into(), label: "".into(), of: vec!["device.tag".into(), "device.parts".into()] }];
    let evaluated = || EVALUATED.with(|n| n.get());
    let before = evaluated();
    let all = rows(&prj, &idx, &def).unwrap();
    // The filter, the level, the sort and both texts of the input, once per device.
    assert_eq!((evaluated() - before, all.rows.len()), (5 * idx.devices.len(), idx.devices.len()));
    assert_eq!(all.error, None);
    let before = evaluated();
    let area = WorkArea::default();
    for text in ["", "k", "K1"] {
        let params = ViewParams { inputs: BTreeMap::from([("text".to_string(), text.to_string())]), area: Some(&area), current: None };
        assert!(tree(&prj, &def, &all, &params).unwrap().count > 0, "{text}");
    }
    assert_eq!(evaluated(), before);
}

#[test]
fn a_failing_format_is_shown_as_its_key_and_reported() {
    let (prj, idx) = project(&["-K1", "-K2"]);
    let bad = "device.no_such_property";
    let mut def = by(&[format(bad)]);
    def.leaf = bad.into();
    def.columns = vec![ReportColumn { format: "device.tag".into(), ..Default::default() }, ReportColumn { format: bad.into(), ..Default::default() }, ReportColumn::default()];
    def.inputs = vec![ViewInput { name: "text".into(), label: "".into(), of: vec![bad.into()] }];
    let (rows, root) = whole(&prj, &idx, &def);
    assert!(rows.error.as_ref().is_some_and(|e| e.contains("no_such_property")), "{:?}", rows.error);
    assert_eq!((root.children.len(), root.children[0].title.as_str(), root.children[0].count), (1, ERROR_TEXT, 2));
    assert_eq!(row_title(&prj, &def, &rows.rows[0], false), ERROR_TEXT);
    assert_eq!(cells(&prj, &def, &rows.rows[0]), ["-K1", ERROR_TEXT, ""]);
    // As a search text it is empty, as a filter it drops the rows.
    assert!(typed(&prj, &idx, &def, "err").is_empty());
    let filtered = ViewDef { filter: bad.into(), ..by(&[]) };
    let (rows, _) = whole(&prj, &idx, &filtered);
    assert!(rows.rows.is_empty() && rows.error.is_some());
}

#[test]
fn sorts_order_the_rows_of_a_group() {
    let (prj, idx) = project(&["=A1-K1", "=A1-K2", "=A1-K10", "=B1-K3"]);
    let mut def = view("devices_by_structure");
    def.sorts = vec![ReportSort { format: "device.tag".into(), descending: true }];
    let (rows, root) = whole(&prj, &idx, &def);
    assert_eq!(lines(&prj, &def, &rows, &root), ["1:=A1", "  -K10", "  -K2", "  -K1", "1:=B1", "  -K3"]);
    // Rows equal in all sorts keep the order of the tags.
    def.sorts = vec![ReportSort { format: "left(device.tag, 3)".into(), descending: true }];
    let (rows, _) = whole(&prj, &idx, &def);
    assert_eq!(rows.rows.iter().map(tag).collect::<Vec<_>>(), ["=B1-K3", "=A1-K1", "=A1-K2", "=A1-K10"]);
}

#[test]
fn the_target_of_a_row_is_the_first_place_of_its_device() {
    use openecraft_core::index::{DeviceEntry, Loc};
    let (prj, mut idx) = project(&["-K1"]);
    let (rows, _) = whole(&prj, &idx, &view("devices_by_structure"));
    let row = &rows.rows[0];
    assert_eq!(target(&idx, row), None);
    let at = |page: usize, sym_id: u64| vec![Loc { page, sym_id, pos: openecraft_core::geom::p(0.0, 0.0) }];
    let mut entry = DeviceEntry { boxes: at(5, 50), ..Default::default() };
    let mut check = |entry: &DeviceEntry, place: (usize, u64)| {
        idx.devices.insert("-K1".into(), entry.clone());
        assert_eq!(target(&idx, row), Some(place));
    };
    check(&entry, (5, 50));
    entry.overviews = at(4, 40);
    check(&entry, (4, 40));
    entry.others = at(3, 30);
    check(&entry, (3, 30));
    entry.auxs = at(2, 20);
    check(&entry, (2, 20));
    entry.mains = at(1, 10);
    check(&entry, (1, 10));
}

#[test]
fn check_refuses_what_a_view_cannot_hold() {
    for def in shipped() {
        assert_eq!(check(&def), Ok(()), "{}", def.name);
    }
    let input = |name: &str, of: &[&str]| ViewInput { name: name.into(), label: "".into(), of: of.iter().map(|f| f.to_string()).collect() };
    let column = |c: ReportColumn| ViewDef { columns: vec![c], ..by(&[]) };
    let needed = tr("A level, a sort and an input of a view need a format");
    let names = tr("The inputs of a view need names of their own");
    let columns = tr("A column of a view has only a header, a format and a width");
    for (def, message) in [
        (ViewDef { root: ReportRoot::Function, ..by(&[]) }, tr("A view cannot list this kind of object yet")),
        (by(&[LevelKey::Section]), tr("A level of the view does not group this kind of object")),
        (ViewDef { root: ReportRoot::Page, ..by(&[LevelKey::Type]) }, tr("A level of the view does not group this kind of object")),
        (ViewDef { root: ReportRoot::Cable, ..by(&[LevelKey::Section]) }, tr("A level of the view does not group this kind of object")),
        (by(&[format(" ")]), needed),
        (ViewDef { sorts: vec![ReportSort::default()], ..by(&[]) }, needed),
        (ViewDef { inputs: vec![input("a", &[""])], ..by(&[]) }, needed),
        (ViewDef { inputs: vec![input("a", &[])], ..by(&[]) }, needed),
        (ViewDef { inputs: vec![input("", &["device.tag"])], ..by(&[]) }, names),
        (ViewDef { inputs: vec![input("a", &["device.tag"]), input("a", &["device.tag"])], ..by(&[]) }, names),
        (column(ReportColumn { aggregate: Some(Aggregate::Count), ..Default::default() }), columns),
        (column(ReportColumn { optional: true, ..Default::default() }), columns),
        (column(ReportColumn { tags: true, ..Default::default() }), columns),
        (column(ReportColumn { device_links: true, ..Default::default() }), columns),
    ] {
        assert_eq!(check(&def).unwrap_err(), message);
    }
    // A format that does not parse is refused with its place, wherever it is.
    let broken = "left(";
    let message = describe(broken, &block_format::parse(broken).unwrap_err());
    let (prj, idx) = project(&["-K1"]);
    for def in [
        by(&[format(broken)]),
        ViewDef { filter: broken.into(), ..by(&[]) },
        ViewDef { leaf: broken.into(), ..by(&[]) },
        ViewDef { sorts: vec![ReportSort { format: broken.into(), descending: false }], ..by(&[]) },
        ViewDef { inputs: vec![input("a", &[broken])], ..by(&[]) },
        column(ReportColumn { format: broken.into(), ..Default::default() }),
    ] {
        assert_eq!(check(&def).unwrap_err(), message);
        assert_eq!(rows(&prj, &idx, &def).unwrap_err(), message);
    }
}

#[test]
fn the_shipped_views_are_local_and_formats_beyond_the_device_are_not() {
    // Those of the devices: the pages, the numbering units and the cables are evaluated whole.
    assert!(shipped().iter().all(|v| is_local(v) == (v.root == ReportRoot::Device)));
    assert!(is_local(&by(&[format("device.tag"), format(FURTHER_DESIGNATIONS)])));
    assert!(!is_local(&by(&[format("device.function_text")])));
    let mut sorted = by(&[LevelKey::Structure]);
    sorted.sorts = vec![ReportSort { format: "device.tag".into(), descending: true }];
    assert!(!is_local(&sorted), "a sort of its own: rows move on any change");
    let mut filtered = by(&[LevelKey::Type]);
    filtered.filter = "device.part_number".into();
    assert!(!is_local(&filtered));
}

#[test]
fn updated_rows_equal_fresh_ones_and_only_the_named_tags_are_evaluated() {
    let (mut prj, mut idx) = project(&["-K10", "-K2", "=A1-K1", "-F1", "+C1-X3"]);
    for def in shipped().into_iter().filter(is_local) {
        let mut rows = rows(&prj, &idx, &def).unwrap();
        let names = |t: &[&str]| t.iter().map(|t| t.to_string()).collect::<BTreeSet<String>>();
        // Added, removed, changed and a tag that is in neither.
        idx.devices.insert("-K3".into(), Default::default());
        idx.devices.remove("-F1");
        designate(&mut prj, "-K2", "=B7-K2");
        let before = EVALUATED.with(|n| n.get());
        let evaluated = update_rows(&prj, &idx, &def, &mut rows, &names(&["-K3", "-F1", "-K2", "-Q9"]));
        assert_eq!(evaluated, 2, "{}: -K3 and -K2", def.name);
        assert!(EVALUATED.with(|n| n.get()) - before <= 2 * 2, "{}: the inputs of two rows", def.name);
        assert_eq!(rows, super::rows(&prj, &idx, &def).unwrap(), "{}", def.name);
        idx.devices.insert("-F1".into(), Default::default());
        idx.devices.remove("-K3");
        update_rows(&prj, &idx, &def, &mut rows, &names(&["-K3", "-F1"]));
        assert_eq!(rows, super::rows(&prj, &idx, &def).unwrap(), "{} back", def.name);
    }
}

/// The page list the pane drew before the views, as [`page_lines`]: the pages shown by
/// [`crate::project::page_rows`] and within the sections or the groups of the page tree.
fn pane_lines(prj: &Project, shown: &[usize], by_structure: bool) -> Vec<String> {
    fn rows(prj: &Project, shown: &[usize]) -> Vec<String> {
        let mut out = Vec::new();
        for row in crate::project::page_rows(prj, shown) {
            match row {
                crate::project::PageRow::Page(i) => out.push(format!("p{i}")),
                crate::project::PageRow::Panels(panels) => {
                    out.push(format!("panels {}", tr("Panel layout")));
                    for p in panels {
                        out.push(format!("  enclosure {}", crate::project::panel_title(prj, p.enclosure)));
                        out.extend(p.pages.iter().map(|i| format!("    p{i}")));
                    }
                }
            }
        }
        out
    }
    fn section(prj: &Project, shown: &[usize], id: u64) -> Vec<String> {
        let mut out = rows(prj, &shown.iter().copied().filter(|&i| sections::of_page(prj, i) == id).collect::<Vec<_>>());
        for c in sections::children(prj, id) {
            out.push(format!("section {}", sections::title(prj, c)));
            out.extend(section(prj, shown, c).into_iter().map(|l| format!("  {l}")));
        }
        out
    }
    fn group(prj: &Project, g: &crate::project::Group) -> Vec<String> {
        let title = if g.designation.is_empty() { tr("(no structure)").to_string() } else { crate::project::group_title(prj, g) };
        let mut out = vec![format!("group {title}")];
        let inner = rows(prj, &g.pages).into_iter().chain(g.children.iter().flat_map(|c| group(prj, c)));
        out.extend(inner.map(|l| format!("  {l}")));
        out
    }
    if by_structure {
        crate::project::page_tree(prj, shown).iter().flat_map(|g| group(prj, g)).collect()
    } else if prj.sections.is_empty() {
        rows(prj, shown)
    } else {
        section(prj, shown, 0)
    }
}

/// The tree of a view of the pages as [`pane_lines`], the groups among the pages at their place.
fn page_lines(prj: &Project, def: &ViewDef, rows: &ViewRows, node: &TreeNode) -> Vec<String> {
    let page = |r: usize| match rows.rows[r].object {
        Object::Page(id) => format!("p{}", prj.pages.iter().position(|p| p.id == id).unwrap()),
        ref other => panic!("{other:?}"),
    };
    let child = |c: &TreeNode| {
        let kind = match &def.levels[c.level().unwrap()].by {
            LevelKey::PanelLayout if c.id().is_empty() => "panels",
            LevelKey::PanelLayout => "enclosure",
            LevelKey::Section => "section",
            _ => "group",
        };
        let mut out = vec![format!("{kind} {}", c.title)];
        out.extend(page_lines(prj, def, rows, c).into_iter().map(|l| format!("  {l}")));
        out
    };
    let mut out = Vec::new();
    let mut children = node.children.iter().peekable();
    for (n, &r) in node.rows.iter().enumerate() {
        while let Some(c) = children.next_if(|c| c.among == Some(n)) {
            out.extend(child(c));
        }
        out.push(page(r));
    }
    out.extend(children.flat_map(child));
    out
}

/// The samples with sections (one nested, one empty) and with pages of the panel layout.
fn page_samples() -> Vec<(String, Project)> {
    let mut out = samples();
    let mut sectioned = sample::demo_project();
    let section = |id, parent, number: &str| openecraft_core::model::Section { id, parent, number: number.into(), description: format!("Part {number}") };
    sectioned.sections = vec![section(1, 0, "1"), section(2, 1, "2"), section(3, 0, "3")];
    for (i, p) in sectioned.pages.iter_mut().enumerate() {
        p.section = [0, 1, 2, 1][i % 4];
    }
    let n = sectioned.pages.len();
    sectioned.pages.push(openecraft_core::model::Page::new(9001, "M1", "", PageKind::Mounting(77)));
    sectioned.pages.insert(n / 2, openecraft_core::model::Page::new(9002, "M2", "", PageKind::Drilling(78)));
    out.push(("sectioned".into(), sectioned));
    out
}

#[test]
fn the_page_views_equal_the_page_list_of_the_pane_on_every_sample() {
    for (name, prj) in page_samples() {
        let idx = Index::build(&prj);
        for (view_name, by_structure) in [("pages", false), ("pages_by_structure", true)] {
            let def = view(view_name);
            let all = rows(&prj, &idx, &def).unwrap();
            let root = tree(&prj, &def, &all, &ViewParams::default()).unwrap();
            let shown: Vec<usize> = (0..prj.pages.len()).collect();
            assert_eq!(page_lines(&prj, &def, &all, &root), pane_lines(&prj, &shown, by_structure), "{name} {view_name}");
            assert_eq!(root.count, prj.pages.len(), "{name} {view_name}");
            // A work area hides the schematic pages but the one open.
            let area = WorkArea { name: "none".into(), filter: Dt::parse_structure("=NOWHERE") };
            let Some(open) = prj.pages.iter().rposition(|p| p.kind == PageKind::Schematic) else { continue };
            let params = ViewParams { area: Some(&area), current: Some(Object::Page(prj.pages[open].id)), ..Default::default() };
            let root = tree(&prj, &def, &all, &params).unwrap();
            let shown: Vec<usize> = (0..prj.pages.len()).filter(|&i| i == open || area.shows_page(&prj.pages[i])).collect();
            assert_eq!(page_lines(&prj, &def, &all, &root), pane_lines(&prj, &shown, by_structure), "{name} {view_name} in a work area");
        }
    }
}

#[test]
fn the_panel_layout_stands_among_the_pages_where_its_first_page_is() {
    use openecraft_core::model::Page;
    let prj = Project {
        pages: vec![Page::new(1, "1", "", PageKind::Cover), Page::new(2, "8", "", PageKind::Mounting(10)), Page::new(3, "2", "", PageKind::Schematic), Page::new(4, "9", "", PageKind::Drilling(20))],
        ..Default::default()
    };
    let def = view("pages");
    let (all, root) = whole(&prj, &Index::default(), &def);
    assert_eq!(root.rows.len(), 2);
    let panels = &root.children[0];
    assert_eq!((panels.among, panels.level(), panels.id()), (Some(1), Some(1), ""));
    assert_eq!(panels.children.iter().map(TreeNode::id).collect::<Vec<_>>(), ["10", "20"]);
    assert_eq!(page_lines(&prj, &def, &all, &root)[1], format!("panels {}", tr("Panel layout")));
}

#[test]
fn a_view_of_cables_or_numbering_units_has_no_level_of_devices_and_the_units_need_the_analysis() {
    let (prj, idx) = project(&[]);
    assert_eq!(rows(&prj, &idx, &view("connections")).unwrap_err(), tr("A view of numbering units needs the analysis of the project"));
    let mut cables = view("cables");
    cables.levels = vec![ViewLevel { by: LevelKey::Type }];
    assert_eq!(check(&cables).unwrap_err(), tr("A level of the view does not group this kind of object"));
    cables.levels = vec![ViewLevel { by: format("cable.type") }];
    assert!(check(&cables).is_ok());
}

#[test]
fn the_rows_of_numbering_units_read_their_names_and_lead_to_their_first_wire() {
    let prj = sample::demo_project();
    let (an, idx) = (Analysis::build(&prj), Index::build(&prj));
    let def = ViewDef {
        name: "test".into(),
        root: ReportRoot::WireUnit,
        levels: vec![ViewLevel { by: format("wire.name") }],
        leaf: "wire.number".into(),
        columns: vec![ReportColumn { format: "wire.points".into(), ..Default::default() }],
        ..Default::default()
    };
    let found = rows_in(&prj, &idx, Some(&an), &def).unwrap();
    let units = wire_units(&prj, &an);
    assert!(units.len() > 10 && found.error.is_none(), "{} units, {:?}", units.len(), found.error);
    assert_eq!(found.rows.len(), units.len());
    for (row, unit) in found.rows.iter().zip(&units) {
        assert_eq!(row.object, Object::Wire(unit.wires[0].1));
        assert_eq!(row_title(&prj, &def, row, false), unit.number);
        assert_eq!(cells(&prj, &def, row), std::slice::from_ref(&unit.points));
        assert_eq!(target(&idx, row), Some(unit.wires[0]));
    }
    let root = tree(&prj, &def, &found, &ViewParams::default()).unwrap();
    assert_eq!(root.count, units.len());
    assert!(root.children.iter().all(|c| c.rows.iter().all(|&i| units[i].name == c.title || (units[i].name.is_empty() && c.title == tr("(none)")))));
}

#[test]
fn a_cable_leads_to_its_first_core() {
    let prj = sample::demo_project();
    let idx = Index::build(&prj);
    let found = rows(&prj, &idx, &view("cables")).unwrap();
    assert_eq!(found.rows.iter().map(|r| r.object.clone()).collect::<Vec<_>>(), prj.cables.iter().map(|c| Object::Cable(c.tag.clone())).collect::<Vec<_>>());
    let cored = found.rows.iter().find(|r| matches!(&r.object, Object::Cable(t) if idx.cable_cores.contains_key(t))).expect("a cable with cores");
    let Object::Cable(tag) = &cored.object else { unreachable!() };
    let first = &idx.cable_cores[tag][0];
    assert_eq!(target(&idx, cored), Some((first.0, first.1)));
}
