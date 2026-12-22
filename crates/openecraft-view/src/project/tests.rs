use super::*;
use openecraft_core::sample;
use openecraft_core::model::Page;

#[test]
fn panel_layout_pages_are_gathered_by_enclosure_where_the_first_one_is() {
    let prj = Project {
        pages: vec![
            Page::new(1, "1", "", PageKind::Cover),
            Page::new(2, "8", "", PageKind::Mounting(10)),
            Page::new(3, "2", "", PageKind::Schematic),
            Page::new(4, "9", "", PageKind::Drilling(20)),
            Page::new(5, "8.1", "", PageKind::Model(10)),
        ],
        ..Default::default()
    };
    let panels = |list: &[(u64, &[usize])]| PageRow::Panels(list.iter().map(|(e, p)| PanelPages { enclosure: *e, pages: p.to_vec() }).collect());
    assert_eq!(page_rows(&prj, &[0, 1, 2, 3, 4]), [PageRow::Page(0), panels(&[(10, &[1, 4]), (20, &[3])]), PageRow::Page(2)]);
    // No group without a page of the panel layout, and only the pages shown.
    assert_eq!(page_rows(&prj, &[0, 2]), [PageRow::Page(0), PageRow::Page(2)]);
    assert_eq!(page_rows(&prj, &[2, 3]), [PageRow::Page(2), panels(&[(20, &[3])])]);
    assert!(page_rows(&prj, &[]).is_empty());
}

#[test]
fn panel_pages_are_titled_by_their_enclosure_even_when_it_is_gone() {
    let mut prj = Project::default();
    prj.layout.enclosures.push(openecraft_core::panel::Enclosure { id: 10, name: "+CAB1".into(), ..Default::default() });
    assert_eq!(panel_title(&prj, 10), "+CAB1");
    prj.layout.enclosures[0].name = "+MAIN".into();
    assert_eq!(panel_title(&prj, 10), "+MAIN");
    prj.layout.enclosures.clear();
    assert!(panel_title(&prj, 10).contains("10"));
}

#[test]
fn pages_are_grouped_by_structure_in_their_order() {
    let mut prj = sample::demo_project();
    prj.pages[1].location = "CAB1".into();
    prj.pages[2].location = "CAB1".into();
    let all: Vec<usize> = (0..prj.pages.len()).collect();
    let groups = page_tree(&prj, &all);
    // Pages without structure stay together, wherever they are.
    assert_eq!(groups[0].designation, "");
    assert_eq!(groups[0].pages[0], 0);
    assert_eq!((groups[1].designation.as_str(), groups[1].pages.as_slice()), ("+CAB1", &[1, 2][..]));
    assert_eq!(groups.len(), 2);
    assert_eq!(groups.iter().map(|g| g.pages.len()).sum::<usize>(), prj.pages.len());
    assert_eq!(group_title(&prj, &groups[1]), "+CAB1");
}

#[test]
fn the_view_shows_the_page_tree_with_depths() {
    let mut prj = sample::demo_project();
    prj.structures.page_tree = vec!["location".into(), "document".into()];
    prj.structures.define_code("document", "EFS", "Circuit diagrams", None);
    for pg in &mut prj.pages[1..3] {
        pg.location = "CAB1".into();
        pg.designation.insert("document".into(), "EFS".into());
    }
    let view = project_view(&prj, &Index::build(&prj), Lang::En);
    let rows: Vec<(usize, &str, &str)> = view.structures.iter().map(|g| (g.depth, g.structure.as_str(), g.title.as_str())).collect();
    assert_eq!(rows[..2], [(0, "", ""), (0, "+CAB1", "+CAB1")]);
    assert_eq!(rows[2], (1, "+CAB1&EFS", "&EFS  Circuit diagrams"));
    assert_eq!(view.structures[2].pages, vec![prj.pages[1].id, prj.pages[2].id]);
    assert_eq!(view.pages[1].full_name, format!("+CAB1&EFS/{}", prj.pages[1].name));
}

#[test]
fn devices_are_grouped_by_structure() {
    let tags = ["=A1-K1", "-K2", "=A1-K3"].map(String::from);
    let groups = device_groups(&tags);
    assert_eq!(groups, vec![(String::new(), vec![&tags[1]]), ("=A1".to_string(), vec![&tags[0], &tags[2]])]);
    let mut prj = Project::default();
    assert_eq!(device_title(&prj, "=A1-K1", true), "-K1");
    assert_eq!(device_title(&prj, "=A1-K1", false), "=A1-K1");
    // Shown in the notation of the project, grouped by the stored structure.
    prj.structures.notation.set(Aspect::Function, Some("!"), None);
    prj.structures.notation.set(Aspect::Product, Some("~"), None);
    assert_eq!(device_title(&prj, "=A1-K1", true), "~K1");
    assert_eq!(device_title(&prj, "=A1-K1", false), "!A1~K1");
}

#[test]
fn devices_are_also_in_the_groups_of_their_further_designations() {
    let mut prj = Project::default();
    let tags = ["=A1-K1", "-K2"].map(String::from);
    prj.devices.entry("=A1-K1".into()).or_default().values.insert(structure::FURTHER_DESIGNATIONS.into(), "=B2-K5\n=A1\nbad".into());
    let groups = device_groups_in(&prj, &tags);
    assert_eq!(groups, vec![(String::new(), vec![&tags[1]]), ("=A1".to_string(), vec![&tags[0]]), ("=B2".to_string(), vec![&tags[0]])]);
}

#[test]
fn places_name_the_symbol_and_its_reference() {
    let prj = sample::demo_project();
    let idx = Index::build(&prj);
    let (tag, dev) = idx.devices.iter().find(|(_, d)| !d.mains.is_empty() && !d.auxs.is_empty()).expect("a device with main and auxiliary functions");
    let list = places(&prj, dev);
    assert_eq!(list.len(), dev.mains.len() + dev.auxs.len() + dev.others.len(), "{tag}");
    assert_eq!(list[0].kind, PlaceKind::Main);
    assert!(list.iter().any(|p| p.kind == PlaceKind::Aux));
    let text = list[0].text(|t| t);
    assert!(text.starts_with(&list[0].reference) && text.contains("Main") && text.contains(list[0].symbol), "{text}");
    let de = list[0].text(|t| translate(t, Lang::De));
    assert!(de.contains(translate("Main", Lang::De)), "{de}");
}

#[test]
fn the_view_has_every_page_section_and_device() {
    let prj = sample::example("building_services").expect("example");
    let idx = Index::build(&prj);
    let view = project_view(&prj, &idx, Lang::En);
    assert_eq!(view.title, prj.info.name);
    assert_eq!(view.pages.len(), prj.pages.len());
    assert_eq!(view.pages[0].icon, page_icon(prj.pages[0].kind));
    assert_eq!(view.sections.len(), prj.sections.len());
    assert!(view.pages.iter().any(|p| p.section != 0));
    assert!(view.pages.iter().all(|p| p.section == 0 || view.sections.iter().any(|s| s.id == p.section)));
    let devices: std::collections::BTreeSet<&String> = view.devices.iter().flat_map(|g| &g.devices).map(|d| &d.tag).collect();
    assert_eq!(devices.len(), idx.devices.len());
    let ids: Vec<u64> = view.pages.iter().map(|p| p.id).collect();
    assert!(view.devices.iter().flat_map(|g| &g.devices).flat_map(|d| &d.places).all(|p| ids.contains(&p.page)));
    let json = serde_json::to_string(&view).unwrap();
    assert_eq!(serde_json::from_str::<ProjectView>(&json).unwrap(), view);
}

#[test]
fn structures_form_a_tree_of_their_levels() {
    let mut prj = Project::default();
    prj.structures.define(openecraft_core::structure::Aspect::Function, "A1", "Plant");
    let tags = ["=A1.P2+CAB1-K1", "=A1.P2+CAB1-K2", "=A1+CAB1-F1", "-X1", "=A1.P3-M1"].map(String::from);
    let tree = structure_tree(&prj, device_groups(&tags));
    let outline = |n: &Node<&String>| (n.label.clone(), n.items.iter().map(|t| t.to_string()).collect::<Vec<String>>(), n.children.len());
    assert_eq!(tree.len(), 2);
    assert_eq!(outline(&tree[0]), (String::new(), vec!["-X1".to_string()], 0), "no structure");
    let a1 = &tree[1];
    assert_eq!((a1.title.as_str(), a1.children.len()), ("=A1  Plant", 3));
    let labels: Vec<&str> = a1.children.iter().map(|n| n.label.as_str()).collect();
    assert_eq!(labels, ["+CAB1", ".P2", ".P3"]);
    assert_eq!(outline(&a1.children[0]), ("+CAB1".into(), vec!["=A1+CAB1-F1".to_string()], 0));
    let p2 = &a1.children[1];
    assert_eq!((p2.structure.as_str(), p2.items.len()), ("=A1.P2", 0));
    assert_eq!(outline(&p2.children[0]), ("+CAB1".into(), vec!["=A1.P2+CAB1-K1".to_string(), "=A1.P2+CAB1-K2".to_string()], 0));
    assert_eq!(outline(&a1.children[2]), (".P3".into(), vec!["=A1.P3-M1".to_string()], 0));
}

#[test]
fn devices_of_a_moved_identifier_are_listed_first() {
    use openecraft_core::structure::Aspect::Function;
    let mut prj = Project::default();
    prj.structures.define(Function, "A", "");
    prj.structures.define(Function, "B", "");
    let tags = ["=A-K1", "=B-K2", "-K3"].map(String::from);
    let structures = |prj: &Project| device_groups_in(prj, &tags).into_iter().map(|g| g.0).collect::<Vec<String>>();
    assert_eq!(structures(&prj), ["", "=A", "=B"]);
    prj.structures.move_segment(Function, "B", Some("A")).unwrap();
    assert_eq!(structures(&prj), ["", "=B", "=A"]);
}

#[test]
fn the_view_lists_devices_under_their_further_designations_as_the_editor_does() {
    let mut prj = sample::demo_project();
    let idx = Index::build(&prj);
    let tag = idx.sorted_tags()[0].clone();
    prj.devices.entry(tag.clone()).or_default().values.insert(structure::FURTHER_DESIGNATIONS.into(), "=B2-K5".into());
    let view = project_view(&prj, &idx, Lang::En);
    let groups: Vec<&str> = view.devices.iter().filter(|g| g.devices.iter().any(|d| d.tag == tag)).map(|g| g.structure.as_str()).collect();
    assert_eq!(groups, [Dt::parse(&tag).structure().as_str(), "=B2"]);
    // The groups follow the tree of the editor: those of a structure before the deeper ones.
    let groups = device_groups_in(&prj, idx.sorted_tags());
    let tree = structure_tree(&prj, groups);
    fn order(nodes: &[Node<&String>], out: &mut Vec<String>) {
        for n in nodes {
            if !n.items.is_empty() {
                out.push(n.structure.clone());
            }
            order(&n.children, out);
        }
    }
    let mut expected = Vec::new();
    order(&tree, &mut expected);
    assert_eq!(view.devices.iter().map(|g| g.structure.clone()).collect::<Vec<_>>(), expected);
}
